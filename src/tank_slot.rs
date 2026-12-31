//! The place each shown tank holds in the tables its shaders read, for as long as it is shown, and
//! the tag by which its parts name that place.
//!
//! A tank's root takes a [`Slot`] with its scene (`kind::look::show_scenes`) and gives it back when it
//! goes. A thrown turret leaves its root and keeps the tag, and goes with it
//! (`tank::integrity::sweep_launched_turret_on_root_despawn`), so no part names a slot given on. A
//! combatant's wreck goes as its next tank comes (`net::server`), so the slots held are bounded by who
//! plays ([`BATTLE_TANKS`]), however long, with the Garage's tank and the x-ray's. Slot 0 is what is no
//! tank and carries no tag, which the shader reads as 0: a warm-up specimen. What a slot says stands in a
//! [`SlotTable`]; [`tag`] packs what a part's `MeshTag` says and `assets/shaders/tank_tag.wesl` takes it
//! apart.

use bevy::mesh::MeshTag;
use bevy::prelude::*;

mod table;
pub(crate) use table::{SlotRow, SlotTable, SlotTablePlugin};

/// Places in every table, slot 0 included. Resolution: 6 bits of the tag, twice what a Battle of 30
/// shows.
pub(crate) const SLOTS: usize = 1 << SLOT_BITS;

/// The most tanks a Battle may hold: every slot but 0, the Garage's and the x-ray's. The server refuses
/// to start for more (`net::server`), for each client shows them all.
pub(crate) const BATTLE_TANKS: usize = SLOTS - 3;

const ROW_BITS: u32 = 24;
const FRAME_BITS: u32 = 2;
const SLOT_BITS: u32 = 6;
const _: () = assert!(ROW_BITS + FRAME_BITS + SLOT_BITS == u32::BITS);

/// A shown tank's place, 1 to `SLOTS - 1`. [`Slots::take`] alone makes one.
#[derive(Component, Debug, PartialEq, Eq)]
#[component(immutable)]
pub(crate) struct Slot(u8);

impl Slot {
    pub(crate) fn index(&self) -> usize {
        usize::from(self.0)
    }
}

/// Which slots are free.
#[derive(Resource)]
pub(crate) struct Slots {
    held: [bool; SLOTS],
}

impl Default for Slots {
    fn default() -> Self {
        let mut held = [false; SLOTS];
        held[0] = true;
        Self { held }
    }
}

impl Slots {
    /// The lowest free slot.
    pub(crate) fn take(&mut self) -> Slot {
        let free = (self.held.iter())
            .position(|held| !held)
            .unwrap_or_else(|| {
                panic!(
                    "{} tanks are shown at once, and a tag names no more; a Battle holds at most \
                     {BATTLE_TANKS}",
                    SLOTS - 1
                )
            });
        self.held[free] = true;
        Slot(free as u8)
    }
}

/// Every world that shows tanks.
pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<Slots>().add_observer(free);
}

fn free(gone: On<Discard<Slot>>, tanks: Query<&Slot>, mut slots: ResMut<Slots>) {
    let slot = tanks
        .get(gone.entity)
        .expect("an observer of its removal still reads it");
    slots.held[slot.index()] = false;
}

/// Whose frame a part rests in, and what it moves with. The gun moves with the turret in a frame of its
/// own, where the same numbers are another place: one bit for the turret would put what lies on the
/// turret's side on the gun as well.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Frame {
    /// The hull's own.
    Hull,
    /// The turret node's own.
    Turret,
    /// One of its own, carried by the hull: a wheel, a hatch.
    OnHull,
    /// One of its own, carried by the turret: the gun, a cupola.
    OnTurret,
}

impl Frame {
    /// The frame of a part with one of its own, on what rests in this one.
    pub(crate) fn of_its_own(self) -> Self {
        match self {
            Self::Hull | Self::OnHull => Self::OnHull,
            Self::Turret | Self::OnTurret => Self::OnTurret,
        }
    }

    /// Whether what rests in it turns with the turret.
    pub(crate) fn rides_turret(self) -> bool {
        matches!(self, Self::Turret | Self::OnTurret)
    }

    /// As the shader reads them (`tank_tag.wesl`).
    fn bits(self) -> u32 {
        match self {
            Self::Hull => 0,
            Self::Turret => 1,
            Self::OnHull => 2,
            Self::OnTurret => 3,
        }
    }
}

/// The slot a part's `tag` names.
#[cfg(test)]
pub(crate) fn slot_of(tag: &MeshTag) -> usize {
    (tag.value >> (ROW_BITS + FRAME_BITS)) as usize
}

/// The tag of a part in `frame` whose rest frame is row `row` of its kind's table, on the tank in
/// `slot`.
pub(crate) fn tag(slot: &Slot, frame: Frame, row: u32) -> MeshTag {
    held(row);
    let slot = u32::from(slot.0);
    MeshTag::new(row | frame.bits() << ROW_BITS | slot << (ROW_BITS + FRAME_BITS))
}

/// The tag of far shape `nth`, the nearest 1, of the part tagged `near`: its row of the rest table follows
/// the near one's.
pub(crate) fn tag_of_shape(near: &MeshTag, nth: usize) -> MeshTag {
    held(near.value % (1 << ROW_BITS) + nth as u32);
    MeshTag::new(near.value + nth as u32)
}

/// Stops on a row no tag can name: it would read as another part's.
fn held(row: u32) {
    assert!(
        row < 1 << ROW_BITS,
        "a kind's rest table outgrows the tag: {row}"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// NO TWO SHOWN TANKS HOLD ONE SLOT, and one that goes gives its slot back: two on one slot would
    /// wear each other's paint and number, and a slot kept would end a long match. Mutants: a slot not
    /// freed, freed twice, or 0 handed out, which would dress every specimen.
    #[test]
    fn every_shown_tank_holds_a_slot_of_its_own_and_gives_it_back() {
        let mut world = World::new();
        world.init_resource::<Slots>();
        world.add_observer(free);
        let show = |world: &mut World| {
            let slot = world.resource_mut::<Slots>().take();
            world.spawn(slot).id()
        };
        let tanks: Vec<Entity> = (1..SLOTS).map(|_| show(&mut world)).collect();
        let held = |world: &World, tank: Entity| world.get::<Slot>(tank).expect("held").index();
        let mut all: Vec<usize> = tanks.iter().map(|&tank| held(&world, tank)).collect();
        all.sort_unstable();
        assert_eq!(all, (1..SLOTS).collect::<Vec<_>>());
        for gone in [tanks[4], tanks[SLOTS - 2]] {
            let slot = held(&world, gone);
            world.despawn(gone);
            let next = show(&mut world);
            assert_eq!(held(&world, next), slot);
        }
    }

    /// A TAG SAYS THREE THINGS AND MIXES NONE, to the largest of each, and the shader takes it apart as
    /// it is packed: it finds the tank's record, whose frame the part rests in, whether the part moves with
    /// the turret and its row by them.
    #[test]
    fn a_tag_keeps_slot_frame_and_row_apart() {
        let last = Slot((SLOTS - 1) as u8);
        let apart = |tag: MeshTag| {
            let bits = tag.value;
            (bits >> 26, bits >> 24 & 3, bits & 0x00ff_ffff)
        };
        let row = (1u32 << ROW_BITS) - 1;
        assert_eq!(apart(tag(&last, Frame::OnTurret, row)), (63, 3, row));
        assert_eq!(apart(tag(&last, Frame::Hull, 0)), (63, 0, 0));
        assert_eq!(apart(tag(&Slot(1), Frame::Turret, 7)), (1, 1, 7));

        let shader = crate::vfx::gpu_layout_tests::shader("tank_tag.wesl");
        let (slot, frames) = (ROW_BITS + FRAME_BITS, (1 << FRAME_BITS) - 1);
        let [on_hull, on_turret] =
            [Frame::Hull, Frame::Turret].map(|frame| (frame.bits(), frame.of_its_own().bits()));
        let rides = on_turret.0 & on_turret.1 & !(on_hull.0 | on_hull.1);
        for said in [
            format!(
                "TankTag(bits >> {slot}u, (bits >> {ROW_BITS}u) & {frames}u, bits & {row:#010x}u)"
            ),
            format!("const FRAME_TURRET: u32 = {}u;", Frame::Turret.bits()),
            format!("return (tag.frame & {rides}u) == {rides}u;"),
        ] {
            assert!(shader.contains(&said), "tank_tag.wesl lacks {said}");
        }
    }
}
