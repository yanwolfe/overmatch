//! What each shown tank wears, as the shader reads it: one [`Coat`] a [`Slot`], in the table every
//! surface binds. A tank's material is its kind's, so what tells two tanks of a kind apart is here.
//!
//! [`write`] writes a record in the frame its tank is first drawn, and again when the tank's paint or
//! combatant changes.

use bevy::asset::uuid_handle;
use bevy::prelude::*;
use bevy::render::render_resource::ShaderType;
use bevy::render::storage::ShaderBuffer;

use super::weather::{Strengths, Weather};
use crate::CombatantId;
use crate::kind::Kind;
use crate::kind::livery::{Livery, PATTERN_COLOURS, TurretNumber, WornPaint};
use crate::tank_slot::{Slot, SlotRow, SlotTable, SlotTablePlugin};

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

/// The table.
pub(super) const TABLE: Handle<ShaderBuffer> = uuid_handle!("e8f1a6c3-52d7-4be0-8f39-0b6a7d94c215");

impl SlotRow for Coat {
    const TABLE: Handle<ShaderBuffer> = TABLE;
}

/// The paint the parts tagged with `slot` are drawn in.
#[cfg(test)]
pub(crate) fn paint(world: &World, slot: usize) -> Vec4 {
    world.resource::<SlotTable<Coat>>().said(slot).paint
}

pub(super) fn plugin(app: &mut App) {
    app.insert_resource(Strengths::shipped())
        .add_plugins(SlotTablePlugin(Coat::BARE))
        .add_systems(PostUpdate, write);
}

/// Write the record of every tank that took its slot, its paint or its combatant since the last frame.
/// One without a combatant, the Garage's, has no number.
fn write(
    mut coats: ResMut<SlotTable<Coat>>,
    weather: Res<Strengths>,
    changed: Query<
        (&Slot, &Kind, &WornPaint, Option<&CombatantId>),
        Or<(Added<Slot>, Changed<WornPaint>, Changed<CombatantId>)>,
    >,
) {
    for (slot, kind, &worn, combatant) in &changed {
        let number = combatant.map(|&combatant| TurretNumber::of(combatant));
        coats.write(slot, Coat::of(kind.livery(), &weather, worn, number));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tank_slot::Slots;

    /// EACH TANK'S RECORD IS ITS OWN AND FOLLOWS IT. The shader finds a tank's paint and number by slot
    /// alone. Mutants: two tanks written to one slot, a repaint in the Garage or a combatant not written,
    /// what is no tank left black.
    #[test]
    fn a_slot_says_what_its_tank_wears_now() {
        let kind = crate::kind::shipped_kinds()
            .find(|kind| kind.livery().paints().len() > 1)
            .expect("the fixture needs a tank of two paints");
        let livery = kind.livery();
        let mut app = App::new();
        app.init_resource::<Assets<ShaderBuffer>>()
            .add_plugins(plugin);
        let shown = |app: &mut App, paint: WornPaint| {
            let world = app.world_mut();
            let slot = world.resource_mut::<Slots>().take();
            world.spawn((kind.share(), paint, slot)).id()
        };
        let record = |app: &App, tank: Entity| {
            let slot = (app.world().get::<Slot>(tank)).expect("a shown tank has a slot");
            *app.world().resource::<SlotTable<Coat>>().said(slot.index())
        };
        let [first, second] = [0, 1].map(WornPaint);
        let weather = Strengths::shipped();
        let coat = |paint, number| Coat::of(livery, &weather, paint, number);

        let (garage, fielded) = (shown(&mut app, first), shown(&mut app, second));
        app.world_mut().entity_mut(fielded).insert(CombatantId(7));
        app.update();
        assert_eq!(record(&app, garage), coat(first, None));
        let number = TurretNumber::of(CombatantId(7));
        let numbered = coat(second, Some(number));
        assert_eq!(record(&app, fielded), numbered);
        assert!(numbered.height > 0.0);

        app.world_mut().entity_mut(garage).insert(second);
        app.update();
        assert_eq!(record(&app, garage), coat(second, None));
        assert_eq!(paint(app.world(), 0), Coat::BARE.paint);
    }
}
