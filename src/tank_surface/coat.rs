//! What each shown tank wears, as the shader reads it: one [`Coat`] a [`Slot`], in one buffer every
//! surface binds. A tank's material is its kind's, so what tells two tanks of a kind apart is here.
//!
//! [`write`] writes a record in the frame its tank is first drawn, and again when the tank's paint or
//! combatant changes. The buffer never changes size: a write of the same size lands in the same GPU
//! buffer (`GpuShaderBuffer::prepare_asset`), so every material's bind group stays valid.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{ShaderType, encase};
use bevy::render::storage::ShaderBuffer;

use super::weather::{Strengths, Weather};
use crate::CombatantId;
use crate::kind::Kind;
use crate::kind::livery::{Livery, PATTERN_COLOURS, TurretNumber, WornPaint};
use crate::tank_slot::{SLOTS, Slot};

/// A tank's paint, its number and how weathered and worn both are (`Coat` in
/// `assets/shaders/tank_surface.wesl`).
#[derive(ShaderType, Reflect, Clone, Copy, Debug, PartialEq)]
pub(crate) struct Coat {
    /// As [`Paint::coat`](crate::kind::livery::Paint::coat).
    paint: Vec4,
    /// As [`Paint::pattern_colours`](crate::kind::livery::Paint::pattern_colours).
    pattern_colours: [Vec4; PATTERN_COLOURS],
    ink: Vec3,
    /// The number's middle along the turret, m.
    middle: f32,
    line: Vec3,
    /// A digit's height, m; 0 for a tank without a number.
    height: f32,
    /// Each digit: x along the row from its middle, y up (m), z its lean (rad), w which digit it is.
    digits: [Vec4; 3],
    /// Repeats of the pattern per metre, 0 for a paint without one.
    repeats_per_metre: f32,
    /// The pattern's layer of the marks.
    pattern: u32,
    /// The layer of the hand that writes the number.
    hand: u32,
    /// As [`Livery::worn`].
    worn: f32,
    /// As [`Livery::primer`].
    primer: Vec3,
    weather: Weather,
}

impl Coat {
    /// White paint, no pattern and no number: what is no tank.
    pub(super) const BARE: Self = Self {
        paint: Vec4::ONE,
        pattern_colours: [Vec4::ZERO; PATTERN_COLOURS],
        ink: Vec3::ZERO,
        middle: 0.0,
        line: Vec3::ZERO,
        height: 0.0,
        digits: [Vec4::ZERO; 3],
        repeats_per_metre: 0.0,
        pattern: 0,
        hand: 0,
        worn: 0.0,
        primer: Vec3::ZERO,
        weather: Weather::NONE,
    };

    fn of(
        livery: &Livery,
        weather: &Strengths,
        worn: WornPaint,
        number: Option<TurretNumber>,
    ) -> Self {
        let paint = (livery.paint(worn))
            .expect("the Garage picks from the list, and the wire's door refuses a place past it");
        let painted = Self {
            paint: paint.coat,
            pattern_colours: paint.pattern_colours,
            repeats_per_metre: paint.repeats_per_metre,
            pattern: paint.pattern,
            worn: livery.worn,
            primer: livery.primer,
            weather: weather.on(livery.weathered, livery.soil),
            ..Self::BARE
        };
        let Some(number) = number else {
            return painted;
        };
        let place = &livery.number;
        Self {
            ink: place.ink,
            middle: place.middle,
            line: place.line,
            height: place.height,
            digits: (place.row(number))
                .map(|digit| digit.middle.extend(digit.lean).extend(digit.digit.into())),
            hand: place.layer,
            ..painted
        }
    }
}

/// `worn` as the shader reads it.
fn table(worn: &[Coat]) -> ShaderBuffer {
    let mut bytes = encase::StorageBuffer::new(Vec::<u8>::new());
    (bytes.write(worn)).expect("a vector grows to what is written");
    ShaderBuffer::new(bytes.into_inner(), RenderAssetUsages::default())
}

/// Every slot's record, and the buffer that holds them on the GPU.
#[derive(Resource)]
pub(crate) struct Coats {
    worn: Vec<Coat>,
    weather: Strengths,
    buffer: Handle<ShaderBuffer>,
}

impl FromWorld for Coats {
    fn from_world(world: &mut World) -> Self {
        let worn = vec![Coat::BARE; SLOTS];
        let mut buffers = world.resource_mut::<Assets<ShaderBuffer>>();
        let buffer = buffers.add(table(&worn));
        Self {
            worn,
            weather: Strengths::shipped(),
            buffer,
        }
    }
}

impl Coats {
    pub(super) fn buffer(&self) -> &Handle<ShaderBuffer> {
        &self.buffer
    }

    /// The paint the parts tagged with `slot` are drawn in.
    #[cfg(test)]
    pub(crate) fn paint(&self, slot: usize) -> Vec4 {
        self.worn[slot].paint
    }
}

/// Write the record of every tank that took its slot, its paint or its combatant since the last frame.
/// One without a combatant, the Garage's, has no number.
pub(super) fn write(
    mut coats: ResMut<Coats>,
    changed: Query<
        (&Slot, &Kind, &WornPaint, Option<&CombatantId>),
        Or<(Added<Slot>, Changed<WornPaint>, Changed<CombatantId>)>,
    >,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
) {
    if changed.is_empty() {
        return;
    }
    for (slot, kind, &worn, combatant) in &changed {
        let number = combatant.map(|&combatant| TurretNumber::of(combatant));
        coats.worn[slot.index()] = Coat::of(kind.livery(), &coats.weather, worn, number);
    }
    let mut buffer = buffers
        .get_mut(&coats.buffer)
        .expect("held by the resource");
    *buffer = table(&coats.worn);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tank_slot::Slots;

    /// EACH TANK'S RECORD IS ITS OWN AND FOLLOWS IT. The shader finds a tank's paint and number by slot
    /// alone. Mutants: two tanks written to one slot, a repaint in the Garage or a combatant not written, a
    /// buffer that changes size.
    #[test]
    fn a_slot_says_what_its_tank_wears_now() {
        let kind = crate::kind::shipped_kinds()
            .find(|kind| kind.livery().paints().len() > 1)
            .expect("the fixture needs a tank of two paints");
        let livery = kind.livery();
        let mut world = World::new();
        world.init_resource::<Slots>();
        world.init_resource::<Assets<ShaderBuffer>>();
        world.init_resource::<Coats>();
        let write = world.register_system(write);
        let shown = |world: &mut World, paint: WornPaint| {
            let slot = world.resource_mut::<Slots>().take();
            world.spawn((kind.share(), paint, slot)).id()
        };
        let record = |world: &World, tank: Entity| {
            let slot = world.get::<Slot>(tank).expect("a shown tank has a slot");
            world.resource::<Coats>().worn[slot.index()]
        };
        let [first, second] = [0, 1].map(WornPaint);
        let size = |world: &World| {
            let buffer = world.resource::<Coats>().buffer();
            let buffers = world.resource::<Assets<ShaderBuffer>>();
            buffers.get(buffer).expect("held").buffer_size()
        };
        let weather = Strengths::shipped();
        let coat = |paint, number| Coat::of(livery, &weather, paint, number);
        let whole = size(&world);
        assert_eq!(whole, SLOTS as u64 * Coat::min_size().get());

        let (garage, fielded) = (shown(&mut world, first), shown(&mut world, second));
        world.entity_mut(fielded).insert(CombatantId(7));
        world.run_system(write).expect("the system runs");
        assert_eq!(record(&world, garage), coat(first, None));
        let number = TurretNumber::of(CombatantId(7));
        let numbered = coat(second, Some(number));
        assert_eq!(record(&world, fielded), numbered);
        assert!(numbered.height > 0.0);

        world.entity_mut(garage).insert(second);
        world.run_system(write).expect("the system runs");
        assert_eq!(record(&world, garage), coat(second, None));
        assert_eq!(world.resource::<Coats>().worn[0], Coat::BARE);
        assert_eq!(size(&world), whole);
    }
}
