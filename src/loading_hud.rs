//! How the player sees the guns being loaded, as `.agents/docs/design/loading.md` has it: the
//! reticle ([`reticle`]) with the load's arc and its seconds, and the card at the bottom ([`card`])
//! with the shells of every kind, the pile of ready ones and the machine guns' belts.
//!
//! View only: it reads the controlled tank's gate at the client's weapon clock and writes UI nodes.

mod arc;
mod card;
mod look;
mod pictures;
mod reticle;

use std::collections::HashMap;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::battle_mode::Lineup;
use crate::damage::{Part, TankKnockedOut, TankVolumes, VolumeFacets, evaluate, part_facts};
use crate::flow::{Flow, InMatchSystems};
use crate::kind::Kind;
use crate::sim_tick::SimTick;
use crate::spec::FireCycle;
use crate::tank::loading::{BeltGate, CrewWork, LoadView, OF_ITS_CYCLE, Racks, ShellSupply};
use crate::tank::{Controlled, TankRoot, Weapon, WeaponGate, WeaponGateState, WeaponIndex};
use crate::ui_font::UiFonts;

pub(crate) use card::top_px;
pub(crate) use pictures::icon;

/// Mount the display. The mounting root owes it a [`crate::WeaponClock`], which every load is read at.
pub(crate) fn plugin(app: &mut App) {
    crate::flow::require(app, "loading_hud");
    look::get();
    app.add_plugins(reticle::plugin)
        .add_systems(Startup, check_icons)
        .add_systems(OnEnter(Flow::InMatch), card::spawn)
        .add_systems(
            Update,
            (card::paint, card::fit, card::draw)
                .chain()
                // The view the player has just switched to.
                .after(crate::command::TankDeviceSet)
                .in_set(InMatchSystems),
        );
}

/// The rounds, by key, that a card may have to show, each with a tank that carries it.
fn shells(lineup: &Lineup) -> impl Iterator<Item = (&Kind, &str)> {
    lineup.kinds().flat_map(|kind| {
        (kind.sheet().weapons.values())
            .flat_map(|weapon| weapon.stowage())
            .map(move |entry| (kind, entry.round.as_str()))
    })
}

/// Refuse to start with a tank whose shells the card cannot show.
fn check_icons(lineup: Res<Lineup>) {
    for (kind, round) in shells(&lineup) {
        pictures::check(round).unwrap_or_else(|error| panic!("{}: {error}", kind.file()));
    }
}

/// The controlled tank's guns, as its own player may see them.
#[derive(SystemParam)]
struct Guns<'w, 's> {
    clock: Res<'w, crate::WeaponClock>,
    tank:
        Query<'w, 's, (Entity, &'static TankVolumes), (With<Controlled>, Without<TankKnockedOut>)>,
    gates: Query<'w, 's, &'static WeaponGate>,
    weapons: Query<'w, 's, (&'static Weapon, &'static WeaponIndex, &'static TankRoot)>,
    facets: Query<'w, 's, VolumeFacets>,
}

/// One tank's guns at one instant.
struct Armed<'a> {
    now: SimTick,
    /// In the order of their gates.
    weapons: Vec<(&'a Weapon, &'a WeaponGateState)>,
    /// The belt rounds beside the guns.
    spare: u32,
    quality: HashMap<Part, f32>,
}

/// The gun loaded shell by shell.
struct MainGun<'a> {
    weapon: &'a Weapon,
    supply: &'a ShellSupply,
    racks: &'a Racks,
    view: LoadView,
    can_fire: bool,
}

/// A gun fed from a belt.
struct Belt<'a> {
    gate: &'a BeltGate,
    /// The rounds of a whole one.
    unit: u32,
    /// How far the change of its belt has come, 0 to 1, while there is one.
    change: Option<f32>,
    /// Dry, with a belt to spare and nobody to put it on.
    waits: bool,
    can_fire: bool,
    /// Its last round left no more than one cycle after the mechanism was ready again.
    firing: bool,
}

impl Guns<'_, '_> {
    /// `None` without a tank in play: before spawn, between possessions, and knocked out.
    fn tank(&self) -> Option<(Entity, &TankVolumes)> {
        crate::tank::controlled_one(self.tank.single())
    }

    /// `None` as [`Self::tank`].
    fn armed(&self) -> Option<Armed<'_>> {
        let (tank, volumes) = self.tank()?;
        let gate = self
            .gates
            .get(tank)
            .expect("complete tank roots carry their weapon gate");
        let mut weapons: Vec<_> = (self.weapons.iter())
            .filter(|(_, _, root)| root.0 == tank)
            .map(|(weapon, slot, _)| (slot.0, weapon))
            .collect();
        weapons.sort_by_key(|(slot, _)| *slot);
        Some(Armed {
            now: self.clock.0,
            weapons: (weapons.into_iter())
                .map(|(slot, weapon)| (weapon, &gate.weapons[slot]))
                .collect(),
            spare: gate.spare,
            quality: part_facts(volumes, &self.facets).quality,
        })
    }
}

impl<'a> Armed<'a> {
    fn can_fire(&self, weapon: &Weapon) -> bool {
        evaluate(&weapon.fire, &self.quality) > 0.0
    }

    /// The belt-fed guns, in the order of their gates.
    fn belts(&self) -> impl Iterator<Item = Belt<'a>> {
        self.weapons.iter().filter_map(|&(weapon, gate)| {
            Belt::of(weapon, gate, self.spare, self.now, self.can_fire(weapon))
        })
    }

    /// The units to spare, a rest of one counted whole; `None` on a tank without belts.
    fn spare_units(&self) -> Option<u32> {
        self.belts()
            .next()
            .map(|belt| self.spare.div_ceil(belt.unit))
    }

    /// `None` on a tank armed with belts alone. The sheet's gate refuses a second such gun.
    fn main_gun(&self) -> Option<MainGun<'a>> {
        self.weapons.iter().find_map(|&(weapon, gate)| {
            let load = evaluate(&weapon.load, &self.quality);
            MainGun::of(weapon, gate, self.now, load, self.can_fire(weapon))
        })
    }
}

impl<'a> Belt<'a> {
    /// `None` for a gun loaded shell by shell.
    fn of(
        weapon: &Weapon,
        gate: &'a WeaponGateState,
        spare: u32,
        now: SimTick,
        can_fire: bool,
    ) -> Option<Self> {
        match (gate, &weapon.fire_cycle) {
            (
                WeaponGateState::Belt(gate),
                &FireCycle::Automatic {
                    unit,
                    change,
                    cyclic,
                    ..
                },
            ) => Some(Self {
                gate,
                unit,
                change: gate.changed(change, now),
                // A change begins the tick after the last shot, well inside the gun's cycle.
                waits: gate.rounds == 0
                    && spare > 0
                    && now.has_reached(gate.cycled)
                    && !matches!(gate.change, Some(CrewWork::Running { .. })),
                can_fire,
                firing: gate.rounds < unit && !now.has_reached(gate.cycled.after(cyclic)),
            }),
            (WeaponGateState::Shells(_), FireCycle::Single(_)) => None,
            _ => panic!("{OF_ITS_CYCLE}"),
        }
    }
}

impl<'a> MainGun<'a> {
    /// `None` for a gun fed from a belt. `load` is the rate its load is served at.
    fn of(
        weapon: &'a Weapon,
        gate: &'a WeaponGateState,
        now: SimTick,
        load: f32,
        can_fire: bool,
    ) -> Option<Self> {
        match (gate, &weapon.fire_cycle) {
            (WeaponGateState::Shells(supply), FireCycle::Single(racks)) => Some(Self {
                weapon,
                supply,
                racks,
                view: supply.view(racks, now, load),
                can_fire,
            }),
            (WeaponGateState::Belt(_), FireCycle::Automatic { .. }) => None,
            _ => panic!("{OF_ITS_CYCLE}"),
        }
    }
}

/// Where text stands about its place: its middle is at the place's height.
#[derive(Clone, Copy)]
enum Beside {
    Left,
    Middle,
    Right,
}

/// A line of the display's text, `px` high, at `place` from its parent's corner.
fn word(fonts: &UiFonts, px: f32, place: Vec2, beside: Beside) -> impl Bundle {
    let look = look::get();
    let share = match beside {
        Beside::Left => -100.0,
        Beside::Middle => -50.0,
        Beside::Right => 0.0,
    };
    (
        Text::default(),
        TextFont {
            font: fonts.hud.clone().into(),
            font_size: FontSize::Px(px),
            ..default()
        },
        TextLayout::no_wrap(),
        TextShadow {
            offset: Vec2::splat(look.word_shade_px.0),
            color: Color::BLACK.with_alpha(look.word_shade.0),
        },
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(place.x),
            top: Val::Px(place.y),
            ..default()
        },
        UiTransform::from_translation(Val2::percent(share, -50.0)),
    )
}

fn ink(tone: f32) -> Color {
    look::get().ink.toned(tone)
}

fn amber(tone: f32) -> Color {
    look::get().amber.toned(tone)
}

/// A shipped tank's main gun, put through its states for the tests of what each shows.
#[cfg(test)]
struct GunFixture {
    weapon: Weapon,
    /// Of that gun alone.
    gate: WeaponGate,
    now: SimTick,
}

#[cfg(test)]
impl GunFixture {
    fn new() -> Self {
        let body = crate::kind::fixture().body();
        let weapon = (body.weapons())
            .find(|weapon| matches!(weapon.fire_cycle, FireCycle::Single(_)))
            .expect("a shipped tank has a gun loaded by shells");
        let load = vec![2; weapon.rounds.len()];
        Self {
            weapon: weapon.clone(),
            gate: WeaponGate {
                weapons: vec![WeaponGateState::stowed(&weapon.fire_cycle, &load)],
                spare: 0,
            },
            now: SimTick::new(0),
        }
    }

    fn racks(&self) -> &Racks {
        match &self.weapon.fire_cycle {
            FireCycle::Single(racks) => racks,
            FireCycle::Automatic { .. } => unreachable!("chosen for its shells"),
        }
    }

    fn fire(&mut self) {
        self.gate.weapons[0] = self.gate.weapons[0].fired(&self.weapon, self.now, |_| 1.0);
    }

    fn pick(&mut self, kind: u8) {
        self.gate.weapons[0] = (self.gate.weapons[0])
            .picked(&self.weapon, self.now, kind, |_| 1.0)
            .expect("the pick changes something");
    }

    fn work(&mut self, ticks: u32, rate: f32) {
        for _ in 0..ticks {
            self.now = self.now.after(crate::sim_tick::TickSpan::ONE);
            let mut crew = crate::damage::CrewAtWork::new(|_| rate);
            if let Some(next) = self.gate.worked(&[&self.weapon], self.now, &mut crew) {
                self.gate = next;
            }
        }
    }

    fn seen(&self, load: f32, can_fire: bool) -> MainGun<'_> {
        MainGun::of(
            &self.weapon,
            &self.gate.weapons[0],
            self.now,
            load,
            can_fire,
        )
        .expect("chosen for its shells")
    }
}

/// The display without a tank, for the tests that lay the HUD out: the card of the widest shipped
/// tank's, and the reticle with the widest words it shows.
#[cfg(test)]
pub(crate) mod fixture {
    use super::*;
    use crate::settings::ReticleSizePercent;
    use crate::sight::SightMode;

    pub(crate) fn mount(app: &mut App) {
        app.init_asset::<arc::ArcMaterial>()
            .add_systems(Startup, (card::spawn_fixture, reticle::spawn));
    }

    /// Lay it out as it stands in `mode`, in a view of `view` UI pixels.
    pub(crate) fn stand(world: &mut World, mode: SightMode, size: ReticleSizePercent, view: Vec2) {
        card::stand_fixture(world, mode);
        reticle::stand_fixture(world, mode, size, view);
    }

    /// Its boxes: the card's, the arcs' and the words'.
    pub(crate) fn boxes(world: &mut World) -> Vec<Entity> {
        let card = world
            .query_filtered::<Entity, With<card::Card>>()
            .single(world)
            .expect("one card is mounted");
        let mut boxes = vec![card];
        boxes.extend(reticle::boxes(world));
        boxes
    }
}
