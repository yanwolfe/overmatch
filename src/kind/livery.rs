//! A tank's livery (`assets/<tank>/<tank>.livery.ron`), one for all its years: the paints its player
//! picks from, the number on its turret, the parts no pattern is sprayed on, how weathered and how worn it is
//! and the dirt it comes with.
//! The server counts the paints and reads nothing else of it. Drawn by `tank_surface`; design:
//! `.agents/docs/design/tank-surfaces.md`.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::provenance::Sourced;
use crate::tank_surface::marks::Marks;
use crate::tank_surface::{Srgb, positive, share};
use crate::terrain_blend::Soil;

/// The most colours a pattern carries: its R, G and B coverage.
pub(crate) const PATTERN_COLOURS: usize = 3;

/// The paint a tank wears, by its place in its livery's list; the first where nobody picked.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
pub(crate) struct WornPaint(pub(crate) u8);

#[derive(Debug)]
pub(crate) struct Livery {
    /// In the Garage's order and the wire's; never empty.
    paints: Vec<Paint>,
    /// The painted parts every pattern leaves alone, each with what hangs from it, beside the running
    /// gear ([`crate::spec::TankSpec::running_gear_nodes`]).
    pub(crate) unpatterned: Vec<String>,
    pub(crate) number: Number,
    /// How much sun and rain have left on its paint, 0 new .. 1 all there is (`crate::tank_surface`).
    pub(crate) weathered: f32,
    /// How worn it is, 0 new .. 1 years in the field.
    pub(crate) worn: f32,
    /// The colour under its paint, linear.
    pub(crate) primer: Vec3,
    /// The colour of the soil it has lived in, dry, linear.
    pub(crate) soil: Vec3,
    /// What it carries of that before it has driven anywhere, all of it dry (`crate::tank_dirt`).
    pub(crate) dirt: Soil,
}

/// One paint, its colours linear.
#[derive(Debug)]
pub(crate) struct Paint {
    /// The Garage's two lines: what the paint is called, and when it was worn.
    pub(crate) name: String,
    pub(crate) worn: String,
    /// rgb: the paint. a: its perceptual roughness, `1 − sheen`.
    pub(crate) coat: Vec4,
    /// rgb: the colour of the pattern's R, G or B coverage. a: 1 where the paint names it, else 0.
    pub(crate) pattern_colours: [Vec4; PATTERN_COLOURS],
    /// Repeats of the pattern per metre, 0 for a paint without one.
    pub(crate) repeats_per_metre: f32,
    /// The pattern's layer of [`Marks`].
    pub(crate) pattern: u32,
}

/// Where a number stands on both sides of the turret, in the turret node's frame (m), and how it is
/// written.
#[derive(Debug)]
pub(crate) struct Number {
    /// The hand's layer of [`Marks`].
    pub(crate) layer: u32,
    /// As the hand's, in heights of a digit.
    pitch: f32,
    uneven: f32,
    /// The row's middle along the turret.
    pub(crate) middle: f32,
    foot: f32,
    pub(crate) height: f32,
    /// Linear.
    pub(crate) ink: Vec3,
    pub(crate) line: Vec3,
}

impl Paint {
    /// Whether it has a pattern.
    pub(crate) fn patterned(&self) -> bool {
        self.repeats_per_metre > 0.0
    }
}

impl Livery {
    /// Refuses a list without a paint, two paints of one name, words the game's font lacks, a mark
    /// `marks` lacks or draws in more or fewer colours, and a colour, sheen, size or amount of dirt that
    /// cannot be drawn.
    pub(crate) fn parse(text: &str, marks: &Marks) -> Result<Self, String> {
        let file: File = ron::de::from_str(text).map_err(|err| err.to_string())?;
        let paints = (file.paints.into_iter())
            .map(|paint| {
                let name = paint.name.clone();
                (paint.read(marks)).map_err(|err| format!("paint {name:?}: {err}"))
            })
            .collect::<Result<Vec<Paint>, String>>()?;
        if !(1..=usize::from(u8::MAX)).contains(&paints.len()) {
            let count = paints.len();
            return Err(format!(
                "`paints` lists {count}; a tank has 1 to {}",
                u8::MAX
            ));
        }
        for (nth, paint) in paints.iter().enumerate() {
            if paints[..nth].iter().any(|other| other.name == paint.name) {
                return Err(format!("two paints are named {:?}", paint.name));
            }
        }
        Ok(Self {
            paints,
            unpatterned: file.unpatterned,
            number: (file.number.read(marks)).map_err(|err| format!("number: {err}"))?,
            weathered: share("weathered", file.weathered.0)?,
            worn: share("worn", file.worn.0)?,
            primer: file.primer.0.linear(),
            soil: file.dirt.colour.0.linear(),
            dirt: file.dirt.read().map_err(|err| format!("dirt: {err}"))?,
        })
    }

    pub(crate) fn paints(&self) -> &[Paint] {
        &self.paints
    }

    /// The paint `worn` names, `None` for a place the list has not.
    pub(crate) fn paint(&self, worn: WornPaint) -> Option<&Paint> {
        self.paints.get(usize::from(worn.0))
    }

    /// The paint called `name`.
    pub(crate) fn named(&self, name: &str) -> Option<WornPaint> {
        let place = self.paints.iter().position(|paint| paint.name == name)?;
        Some(WornPaint(place as u8))
    }
}

/// A Battle's tanks take their numbers from these in turn, each number before any comes twice. Three
/// digits is the form `tank_surface::coat` draws.
const NUMBERS: std::ops::Range<u64> = 100..1000;

/// The number painted on a tank's turret, by whoever spawns it for a combatant. It is the tank's from
/// then on, whoever has it. A tank without one, the Garage's, shows none.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
#[serde(try_from = "u16")]
pub(crate) struct TurretNumber(u16);

/// A peer sent a number no turret is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NoTurretNumber(u16);

impl std::fmt::Display for NoTurretNumber {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} is no turret number", self.0)
    }
}

impl std::error::Error for NoTurretNumber {}

impl TryFrom<u16> for TurretNumber {
    type Error = NoTurretNumber;

    fn try_from(number: u16) -> Result<Self, NoTurretNumber> {
        if NUMBERS.contains(&u64::from(number)) {
            Ok(Self(number))
        } else {
            Err(NoTurretNumber(number))
        }
    }
}

impl TurretNumber {
    /// The number of a combatant's tank in every life. Tanks that join one after another do not count up.
    pub(crate) fn of(combatant: crate::CombatantId) -> Self {
        const COUNT: u64 = NUMBERS.end - NUMBERS.start;
        // Resolution: the golden section of `COUNT`, by which numbers given in turn lie far apart. It
        // shares no factor with `COUNT`, so every number comes before one comes twice.
        const STRIDE: u64 = 557;
        let nth = combatant.0 % COUNT * STRIDE % COUNT;
        Self((NUMBERS.start + nth) as u16)
    }

    /// Its digits as they are read.
    fn digits(self) -> [u8; 3] {
        [self.0 / 100, self.0 / 10 % 10, self.0 % 10].map(|digit| digit as u8)
    }
}

/// One digit of a row: its middle, along the row from [`Number::middle`] and up the turret's own Y
/// (m), its lean (rad) and which digit it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Digit {
    pub(crate) middle: Vec2,
    pub(crate) lean: f32,
    pub(crate) digit: u8,
}

/// How wide the box is that every hand draws its digits in, in heights of a digit
/// (`scripts/visuals/turret_digits.py`).
const DIGIT_WIDTH: f32 = 0.55;

impl Number {
    /// The row that writes `number`. Every digit stands a little off its place, by the number and the
    /// place, so that two equal digits are never one stencil.
    pub(crate) fn row(&self, number: TurretNumber) -> [Digit; 3] {
        let digits = number.digits();
        std::array::from_fn(|place| {
            // Three unlike amounts in −1..1 of one number and place. Resolution: the constants of the
            // usual sine hash; others would scatter as well.
            let off = |nth: f32| {
                let seed = f32::from(number.0) + 0.37 * place as f32;
                ((seed * (12.9898 + 7.233 * nth)).sin() * 437.585).fract() * self.uneven
            };
            let row = Vec2::new((place as f32 - 1.0) * self.pitch, 0.5);
            Digit {
                middle: (row + Vec2::new(off(0.0), off(1.0))) * self.height + Vec2::Y * self.foot,
                lean: off(2.0),
                digit: digits[place],
            }
        })
    }

    /// What any number may cover of the turret's side: along (Z) and up (Y), m.
    pub(crate) fn reach(&self) -> Rect {
        let lean = self.uneven.sin();
        let half = Vec2::new(
            self.pitch + 0.5 * (DIGIT_WIDTH + lean) + self.uneven,
            0.5 + 0.5 * DIGIT_WIDTH * lean + self.uneven,
        );
        let middle = Vec2::new(self.middle, self.foot + 0.5 * self.height);
        Rect::from_center_half_size(middle, half * self.height)
    }
}

// ---------------------------------------------------------------------------------------------
// The file
// ---------------------------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    paints: Vec<PaintEntry>,
    unpatterned: Vec<String>,
    number: NumberEntry,
    weathered: Sourced<f32>,
    worn: Sourced<f32>,
    primer: Sourced<Srgb>,
    dirt: DirtEntry,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DirtEntry {
    /// Of the dry soil.
    colour: Sourced<Srgb>,
    /// How much of each, 0 none .. 1 all a tank carries.
    dust: Sourced<f32>,
    mud: Sourced<f32>,
    /// What is left of its albedo when it is wet.
    damp_albedo: Sourced<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PaintEntry {
    name: String,
    worn: String,
    paint: Ground,
    #[serde(deserialize_with = "Option::deserialize")]
    camouflage: Option<Camouflage>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ground {
    colour: Sourced<Srgb>,
    /// 0 dead flat .. 1 mirror gloss.
    sheen: Sourced<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Camouflage {
    pattern: String,
    metres_per_repeat: Sourced<f32>,
    /// The pattern's R, G and B coverage in turn.
    colours: Vec<Sourced<Srgb>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NumberEntry {
    hand: String,
    middle: Sourced<f32>,
    foot: Sourced<f32>,
    height: Sourced<f32>,
    ink: Sourced<Srgb>,
    /// The colour of the hand's second line, `None` for a hand that draws none.
    #[serde(deserialize_with = "Option::deserialize")]
    line: Option<Sourced<Srgb>>,
}

impl PaintEntry {
    fn read(self, marks: &Marks) -> Result<Paint, String> {
        for (field, words) in [("name", &self.name), ("worn", &self.worn)] {
            if crate::ui_font::drawable(words).as_deref() != Some(words.as_str()) {
                return Err(format!(
                    "{field} {words:?} has letters the game's font lacks"
                ));
            }
        }
        let sheen = share("sheen", self.paint.sheen.0)?;
        let mut paint = Paint {
            name: self.name,
            worn: self.worn,
            coat: self.paint.colour.0.linear().extend(1.0 - sheen),
            pattern_colours: [Vec4::ZERO; PATTERN_COLOURS],
            repeats_per_metre: 0.0,
            pattern: 0,
        };
        if let Some(camouflage) = self.camouflage {
            positive("metres_per_repeat", camouflage.metres_per_repeat.0)?;
            let (layer, pattern) = marks.pattern(&camouflage.pattern)?;
            let (count, lays) = (camouflage.colours.len(), pattern.colours.0);
            if count != lays {
                let name = &camouflage.pattern;
                return Err(format!(
                    "`colours` lists {count}; the pattern {name:?} lays {lays}"
                ));
            }
            paint.pattern = layer;
            paint.repeats_per_metre = 1.0 / camouflage.metres_per_repeat.0;
            for (slot, colour) in paint.pattern_colours.iter_mut().zip(&camouflage.colours) {
                *slot = colour.0.linear().extend(1.0);
            }
        }
        Ok(paint)
    }
}

impl NumberEntry {
    fn read(self, marks: &Marks) -> Result<Number, String> {
        positive("height", self.height.0)?;
        for (field, place) in [("middle", self.middle.0), ("foot", self.foot.0)] {
            if !place.is_finite() {
                return Err(format!("{field} must be finite (got {place})"));
            }
        }
        let (layer, hand) = marks.hand(&self.hand)?;
        let line = match (self.line, hand.line) {
            (Some(line), true) => line.0.linear(),
            // Its layer covers nothing with it.
            (None, false) => Vec3::ZERO,
            (Some(_), false) => {
                return Err(format!("`line`: the hand {:?} draws none", self.hand));
            }
            (None, true) => return Err(format!("`line`: the hand {:?} draws one", self.hand)),
        };
        Ok(Number {
            layer,
            pitch: hand.pitch.0,
            uneven: hand.uneven.0,
            middle: self.middle.0,
            foot: self.foot.0,
            height: self.height.0,
            ink: self.ink.0.linear(),
            line,
        })
    }
}

impl DirtEntry {
    fn read(self) -> Result<Soil, String> {
        let coat = self.colour.0.linear().extend(1.0);
        let mud = coat * share("mud", self.mud.0)?;
        Ok(Soil {
            dust: coat * share("dust", self.dust.0)?,
            mud,
            wet_mud: mud.truncate() * share("damp_albedo", self.damp_albedo.0)?,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A livery of two paints, the first plain, the second patterned; the number of `number`.
    pub(crate) fn text(unpatterned: &str, number: &str) -> String {
        let ground = r##"paint: (colour: ("#9A8952", Fixture("fixture")), sheen: (0.1, Fixture("fixture")))"##;
        format!(
            r##"(paints: [
                    (name: "Plain", worn: "Then", {ground}, camouflage: None),
                    (name: "Patched", worn: "Later", {ground}, camouflage: Some((pattern: "patches",
                        metres_per_repeat: (4.0, Fixture("fixture")), colours: [("#808080", Fixture("fixture"))]))),
                ], unpatterned: [{unpatterned}], number: ({number}), {WORN}, {DIRT})"##
        )
    }

    const WORN: &str = r##"weathered: (0.5, Fixture("fixture")), worn: (0.7, Fixture("fixture")),
        primer: ("#602020", Fixture("fixture"))"##;
    const DIRT: &str = r##"dirt: (colour: ("#808080", Fixture("fixture")),
        dust: (0.3, Fixture("fixture")), mud: (0.6, Fixture("fixture")),
        damp_albedo: (0.4, Fixture("fixture")))"##;

    pub(crate) const NUMBER: &str = r##"hand: "german", middle: (0.1, Fixture("fixture")),
        foot: (0.2, Fixture("fixture")), height: (0.4, Fixture("fixture")),
        ink: ("#101010", Fixture("fixture")), line: Some(("#D0D0D0", Fixture("fixture")))"##;

    /// A LIVERY THAT LOADS CAN BE PICKED, READ AND DRAWN. The Garage lists the names, the wire sends a
    /// place, the shader draws what the record says, and none of them looks again: each refusal names
    /// what its author must change.
    #[test]
    fn a_livery_no_tank_can_wear_is_refused_by_field() {
        let whole = text("", NUMBER);
        let livery = Livery::parse(&whole, Marks::shipped()).expect("the fixture loads");
        assert_eq!(livery.named("Patched"), Some(WornPaint(1)));
        assert_eq!(livery.named("Gone"), None);
        assert!(livery.paint(WornPaint(2)).is_none());
        let [plain, patched] = livery.paints() else {
            panic!("two paints");
        };
        let covers = |paint: &Paint| paint.pattern_colours.map(|colour| colour.w);
        assert_eq!((covers(plain), plain.repeats_per_metre), ([0.0; 3], 0.0));
        assert_eq!(
            (covers(patched), patched.repeats_per_metre),
            ([1.0, 0.0, 0.0], 0.25)
        );
        for (from, to, named) in [
            ("Patched", "Plain", "two paints"),
            ("\"Later\"", "\"\u{0416}\"", "worn"),
            ("\"Plain\"", "\" \"", "name"),
            ("\"patches\"", "\"dots\"", "dots"),
            ("\"german\"", "\"french\"", "french"),
            ("\"german\"", "\"soviet\"", "line"),
            ("Some((\"#D0D0D0\", Fixture(\"fixture\")))", "None", "line"),
            ("(4.0,", "(0.0,", "metres_per_repeat"),
            ("[(\"#808080\", Fixture(\"fixture\"))]", "[]", "colours"),
            (
                "(0.1, Fixture(\"fixture\")))",
                "(1.1, Fixture(\"fixture\")))",
                "sheen",
            ),
            ("height: (0.4", "height: (-0.4", "height"),
            ("weathered: (0.5", "weathered: (1.5", "weathered"),
            ("worn: (0.7", "worn: (1.7", "worn"),
            ("dust: (0.3", "dust: (1.3", "dust"),
            ("mud: (0.6", "mud: (-0.6", "mud"),
            ("damp_albedo: (0.4", "damp_albedo: (1.4", "damp_albedo"),
        ] {
            let text = whole.replacen(from, to, 1);
            assert_ne!(text, whole, "{from}");
            let refused = Livery::parse(&text, Marks::shipped()).expect_err(named);
            assert!(refused.contains(named), "{refused}");
        }
        let none = r#"(paints: [], unpatterned: [], "#.to_owned()
            + &format!("number: ({NUMBER}), {WORN}, {DIRT})");
        assert!(
            Livery::parse(&none, Marks::shipped())
                .unwrap_err()
                .contains("paints")
        );
    }

    /// NO TWO TANKS OF A BATTLE WEAR ONE NUMBER, and each has three digits: players call a tank by it,
    /// and the shader draws three cells. A mutant stride sharing a factor with the count repeats.
    #[test]
    fn a_battle_hands_out_every_number_before_one_comes_twice() {
        let count = NUMBERS.end - NUMBERS.start;
        for first in [0, 7, u64::from(u32::MAX)] {
            let numbers: std::collections::HashSet<u16> = (first..first + count)
                .map(|id| TurretNumber::of(crate::CombatantId(id)).0)
                .collect();
            assert_eq!(numbers.len() as u64, count);
            assert!(
                numbers
                    .iter()
                    .all(|&number| NUMBERS.contains(&u64::from(number)))
            );
        }
        assert_eq!(TurretNumber(407).digits(), [4, 0, 7]);
    }

    /// A NUMBER OFF THE WIRE HAS THREE DIGITS: the shader draws three cells, and a fourth digit would
    /// index past the hand's ten. A mutant that takes the bare integer lets the others in.
    #[test]
    fn a_number_that_is_not_three_digits_is_unreadable() {
        for (sent, reads) in [(99, false), (100, true), (999, true), (1000, false)] {
            let bytes = postcard::to_allocvec(&TurretNumber(sent)).unwrap();
            let read = postcard::from_bytes(&bytes).ok();
            assert_eq!(read, reads.then_some(TurretNumber(sent)));
        }
    }

    /// EVERY NUMBER STAYS IN THE PLACE ITS LIVERY WAS CHECKED FOR. A view file is held against
    /// [`Number::reach`] once, for all numbers, by the width the shader draws a digit in; one past it
    /// could leave the part it stands on.
    #[test]
    fn no_number_leaves_its_reach() {
        let shader = crate::vfx::gpu_layout_tests::shader("tank_surface.wesl");
        assert!(shader.contains(&format!("const WIDE: f32 = {DIGIT_WIDTH};")));
        for kind in crate::kind::shipped_kinds() {
            let number = &kind.livery().number;
            let reach = number.reach();
            for id in 0..NUMBERS.end - NUMBERS.start {
                for digit in number.row(TurretNumber::of(crate::CombatantId(id))) {
                    let half = 0.5 * number.height * Vec2::new(DIGIT_WIDTH, 1.0);
                    let turn = Vec2::from_angle(digit.lean);
                    for corner in [half, half * Vec2::new(-1.0, 1.0)] {
                        for corner in [corner, -corner] {
                            let middle = digit.middle + Vec2::X * number.middle;
                            let at = middle + turn.rotate(corner);
                            assert!(reach.inflate(1e-5).contains(at), "{at} of {reach:?}");
                        }
                    }
                }
            }
        }
    }
}
