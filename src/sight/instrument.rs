//! Gunners' instruments: one file each (`assets/sights/<key>.ron`), the file stem its key, which a
//! tank's sheet names ([`crate::spec::SightSpec`]). Several tanks may carry one.
//!
//! An instrument shows its true field as a round glass. On the glass stand its **mark**, which
//! slides down by the main gun's superelevation at the set range, and what the range is read off
//! ([`Reading`]). Every place on the glass is in the instrument's own mils, right and up. A tick or a
//! number for a range is placed by the range table of the weapon it is for, never typed in.

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};

use serde::Deserialize;

use super::glyphs::Glyphs;
use crate::provenance::Sourced;

/// Right and up on the glass, in mils.
pub(crate) type Place = (f32, f32);

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Instrument {
    magnification: Sourced<f32>,
    /// The true field, edge to edge.
    field_deg: Sourced<f32>,
    /// How far the glass's axis runs below the line that is lined up with the bore, the mark's at
    /// range zero.
    glass_axis_below_zero_deg: Sourced<f32>,
    /// How many mils its country divides the circle into.
    mils_in_circle: Sourced<f32>,
    /// The mark, from the point that is laid on the target. Its first figure, the main mark, also
    /// stands for the gun outside the glass ([`Self::main_mark`]).
    pub(crate) mark: Vec<Figure>,
    pub(crate) divisions: Sourced<Divisions>,
    pub(crate) reading: Reading,
}

/// How the ranges are divided and numbered.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Divisions {
    /// From one tick, or dot, to the next (m).
    pub(crate) every_m: f32,
    /// Every so many of them one carries its range in hundreds of metres.
    pub(crate) numbered: u32,
}

/// One shape, drawn once at each of its places.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Figure {
    pub(crate) shape: Sourced<Shape>,
    pub(crate) at: Sourced<Vec<Place>>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) enum Shape {
    /// A line this wide through each point in turn.
    Stroke(f32, Vec<Place>),
    /// A filled triangle.
    Triangle(Place, Place, Place),
}

impl Shape {
    fn points(&self) -> Vec<Place> {
        match self {
            Self::Stroke(_, points) => points.clone(),
            &Self::Triangle(a, b, c) => vec![a, b, c],
        }
    }

    /// The longer side of the box it fills, in mils.
    pub(crate) fn span(&self) -> f32 {
        let width = match self {
            Self::Stroke(width, _) => *width,
            Self::Triangle(..) => 0.0,
        };
        let points = self.points();
        let side = |along: fn(&Place) -> f32| {
            let places = || points.iter().map(along);
            places().fold(f32::MIN, f32::max) - places().fold(f32::MAX, f32::min)
        };
        width + side(|place| place.0).max(side(|place| place.1))
    }
}

/// How the set range is read.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) enum Reading {
    /// Scales that slide with the mark behind one thread fixed across the glass. The range set
    /// stands where the thread crosses the scale.
    Thread {
        thread_above_centre_deg: Sourced<f32>,
        ticks: Sourced<ScaleTicks>,
        main: Scale,
        /// For the `Secondary` weapon that hangs under the gun's pitch servo.
        #[serde(deserialize_with = "crate::spec::declared")]
        coaxial: Option<Scale>,
    },
    /// A ring round the glass that turns clockwise as the range grows. The range set stands at
    /// the index on top.
    Ring {
        end_m: Sourced<f32>,
        ring: Sourced<RingLook>,
    },
}

/// One weapon's scale.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Scale {
    /// Drawn under the scale's zero.
    pub(crate) name: Sourced<String>,
    /// Right of the mark, in mils. Its ticks and numbers stand on the side away from the mark.
    pub(crate) right_mil: Sourced<f32>,
    pub(crate) end_m: Sourced<f32>,
}

/// The thread and the scales' ticks and numbers, lengths in mils.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ScaleTicks {
    pub(crate) short_mil: f32,
    /// A tick for a number, which stands by it where the one before leaves room.
    pub(crate) long_mil: f32,
    pub(crate) line_mil: f32,
    pub(crate) digit_mil: f32,
    /// From a long tick's end to its number. Two numbers keep half of it between them.
    pub(crate) gap_mil: f32,
    /// From the scale's zero down to the middle of its name.
    pub(crate) name_below_mil: f32,
}

/// The ring's dots and numbers, lengths in mils and places from the glass's centre.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RingLook {
    pub(crate) turn_deg_per_km: f32,
    /// Every so many dots one is large.
    pub(crate) large: u32,
    pub(crate) dots_out_mil: f32,
    pub(crate) small_radius_mil: f32,
    pub(crate) large_radius_mil: f32,
    pub(crate) numbers_out_mil: f32,
    pub(crate) digit_mil: f32,
    pub(crate) line_mil: f32,
    /// The index, a triangle on the rim: half its width, and how far it points in.
    pub(crate) index_mil: (f32, f32),
}

impl Instrument {
    pub(crate) fn magnification(&self) -> f32 {
        self.magnification.0
    }

    /// The true field, edge to edge (radians).
    pub(crate) fn field(&self) -> f32 {
        self.field_deg.0.to_radians()
    }

    /// How far the glass's axis runs below the zero line (radians).
    pub(crate) fn axis_below_zero(&self) -> f32 {
        self.glass_axis_below_zero_deg.0.to_radians()
    }

    /// One mil (radians).
    pub(crate) fn mil(&self) -> f32 {
        std::f32::consts::TAU / self.mils_in_circle.0
    }

    /// The figure whose point is laid on the target.
    pub(crate) fn main_mark(&self) -> &Shape {
        let main = self.mark.first();
        &main
            .expect("the gate refuses an instrument without a mark")
            .shape
            .0
    }

    /// The farthest range the gunner can set (m).
    pub(crate) fn scale_end_m(&self) -> f32 {
        match &self.reading {
            Reading::Thread { main, .. } => main.end_m.0,
            Reading::Ring { end_m, .. } => end_m.0,
        }
    }

    /// Where the scale of the weapon beside the gun ends (m), if there is one.
    pub(crate) fn coaxial_end_m(&self) -> Option<f32> {
        match &self.reading {
            Reading::Thread { coaxial, .. } => coaxial.as_ref().map(|scale| scale.end_m.0),
            Reading::Ring { .. } => None,
        }
    }

    fn parse(text: &str) -> Result<Self, String> {
        let instrument: Self = ron::de::from_str(text).map_err(|error| error.to_string())?;
        instrument.validate()?;
        Ok(instrument)
    }

    fn validate(&self) -> Result<(), String> {
        let positive = |fields: &[(&str, f32)]| {
            fields
                .iter()
                .find(|(_, value)| !(value.is_finite() && *value > 0.0))
                .map_or(Ok(()), |(field, value)| {
                    Err(format!("{field} must be finite and positive (got {value})"))
                })
        };
        positive(&[
            ("magnification", self.magnification.0),
            ("field_deg", self.field_deg.0),
            ("mils_in_circle", self.mils_in_circle.0),
        ])?;
        let shown = self.magnification.0 * self.field_deg.0;
        if shown >= 180.0 {
            return Err(format!(
                "magnification x field_deg is the field the eyepiece shows, {shown} degrees; no \
                 eyepiece shows half a circle"
            ));
        }
        if !self.glass_axis_below_zero_deg.0.is_finite() {
            return Err("glass_axis_below_zero_deg must be finite".into());
        }
        for (index, figure) in self.mark.iter().enumerate() {
            let points = figure.shape.0.points();
            if let Shape::Stroke(width, _) = figure.shape.0 {
                positive(&[("mark's stroke width", width)])?;
            }
            if points.is_empty() || figure.at.0.is_empty() {
                return Err(format!(
                    "mark[{index}] draws nothing; author its points and places"
                ));
            }
            if points
                .iter()
                .chain(&figure.at.0)
                .any(|(right, up)| !right.is_finite() || !up.is_finite())
            {
                return Err(format!("mark[{index}] has a place that is not finite"));
            }
            if figure.shape.0.span() <= 0.0 {
                return Err(format!("mark[{index}] has no size; set its corners apart"));
            }
        }
        if self.mark.is_empty() {
            return Err("mark is empty; author the main mark first".into());
        }
        let Divisions { every_m, numbered } = self.divisions.0;
        positive(&[
            ("divisions.every_m", every_m),
            ("divisions.numbered", numbered as f32),
        ])?;
        // The numbers count hundreds of metres, and there is no stroke for a decimal point.
        let apart = every_m * numbered as f32;
        if apart % 100.0 != 0.0 {
            return Err(format!(
                "divisions puts a number each {apart} m; make it whole hundreds"
            ));
        }
        match &self.reading {
            Reading::Thread {
                thread_above_centre_deg,
                ticks: Sourced(ticks),
                main,
                coaxial,
            } => {
                if thread_above_centre_deg.0.abs() >= self.field_deg.0 / 2.0 {
                    return Err("reading.thread_above_centre_deg lies outside the glass".into());
                }
                positive(&[
                    ("reading.ticks.short_mil", ticks.short_mil),
                    ("reading.ticks.long_mil", ticks.long_mil),
                    ("reading.ticks.line_mil", ticks.line_mil),
                    ("reading.ticks.digit_mil", ticks.digit_mil),
                    ("reading.ticks.gap_mil", ticks.gap_mil),
                    ("reading.ticks.name_below_mil", ticks.name_below_mil),
                    ("reading.main.end_m", main.end_m.0),
                    ("reading.main.right_mil's distance", main.right_mil.0.abs()),
                ])?;
                if let Some(coaxial) = coaxial {
                    positive(&[
                        ("reading.coaxial.end_m", coaxial.end_m.0),
                        (
                            "reading.coaxial.right_mil's distance",
                            coaxial.right_mil.0.abs(),
                        ),
                    ])?;
                }
                for scale in std::iter::once(main).chain(coaxial) {
                    if let Some(missing) = Glyphs::shipped().missing(&scale.name.0) {
                        return Err(format!(
                            "a scale's name {:?} has no strokes for {missing:?}; draw it in \
                             assets/ui/sight_glyphs.ron",
                            scale.name.0
                        ));
                    }
                }
            }
            Reading::Ring {
                end_m,
                ring: Sourced(ring),
            } => {
                positive(&[
                    ("reading.end_m", end_m.0),
                    ("reading.ring.turn_deg_per_km", ring.turn_deg_per_km),
                    ("reading.ring.large", ring.large as f32),
                    ("reading.ring.dots_out_mil", ring.dots_out_mil),
                    ("reading.ring.small_radius_mil", ring.small_radius_mil),
                    ("reading.ring.large_radius_mil", ring.large_radius_mil),
                    ("reading.ring.numbers_out_mil", ring.numbers_out_mil),
                    ("reading.ring.digit_mil", ring.digit_mil),
                    ("reading.ring.line_mil", ring.line_mil),
                    ("reading.ring.index_mil.0", ring.index_mil.0),
                    ("reading.ring.index_mil.1", ring.index_mil.1),
                ])?;
            }
        }
        Ok(())
    }

    /// A glass of `field_deg` whose axis runs `below_zero_deg` below the zero line, with a mark of
    /// one stroke and a ring that ends at `end_m`.
    #[cfg(test)]
    pub(crate) fn test(field_deg: f32, below_zero_deg: f32, end_m: f32) -> Self {
        Self::parse(&format!(
            r#"(
                magnification: (1.0, Fixture("test")),
                field_deg: ({field_deg:?}, Fixture("test")),
                glass_axis_below_zero_deg: ({below_zero_deg:?}, Fixture("test")),
                mils_in_circle: (6000.0, Fixture("test")),
                mark: [(shape: (Stroke(2.0, [(0.0, 0.0), (0.0, -4.0)]), Fixture("test")), at: ([(0.0, 0.0)], Fixture("test")))],
                divisions: ((every_m: 100.0, numbered: 4), Fixture("test")),
                reading: Ring(
                    end_m: ({end_m:?}, Fixture("test")),
                    ring: ((
                        turn_deg_per_km: 40.0, large: 2,
                        dots_out_mil: 50.0, small_radius_mil: 1.0, large_radius_mil: 2.0,
                        numbers_out_mil: 45.0, digit_mil: 4.0, line_mil: 0.5, index_mil: (3.0, 5.0),
                    ), Fixture("test")),
                ),
            )"#
        ))
        .expect("the fixture instrument is whole")
    }

    /// A 16-degree glass whose axis runs 2 degrees below the zero line, with one tick each 100 m of
    /// two scales that are read at a thread 4 degrees up: the main gun's to 3,000 m, and one for the
    /// weapon beside it to 1,500 m.
    #[cfg(test)]
    pub(crate) fn threaded() -> Self {
        Self::parse(tests::THREADED).expect("the fixture instrument is whole")
    }
}

/// Every instrument, by its file's stem.
pub(crate) struct InstrumentRegistry(BTreeMap<String, Arc<Instrument>>);

impl InstrumentRegistry {
    fn from_files(files: &[(&str, &str)]) -> Result<Self, String> {
        files
            .iter()
            .map(|&(key, text)| {
                let instrument = Instrument::parse(text)
                    .map_err(|error| format!("assets/sights/{key}.ron: {error}"))?;
                Ok((key.to_owned(), Arc::new(instrument)))
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }

    #[cfg(test)]
    pub(crate) fn test<const N: usize>(instruments: [(&str, Instrument); N]) -> Self {
        Self(
            instruments
                .map(|(key, one)| (key.to_owned(), Arc::new(one)))
                .into(),
        )
    }

    /// The embedded files, parsed once. A malformed one is a build defect, as for the guns.
    pub(crate) fn shipped() -> &'static Self {
        static REGISTRY: LazyLock<InstrumentRegistry> = LazyLock::new(|| {
            crate::provenance::with_shipped_policy(|| {
                InstrumentRegistry::from_files(crate::armaments_index::SIGHT_FILES)
            })
            .unwrap_or_else(|error| panic!("{error}"))
        });
        &REGISTRY
    }

    /// The instrument `key`, or why there is none.
    pub(crate) fn get(&self, key: &str) -> Result<Arc<Instrument>, String> {
        self.0.get(key).cloned().ok_or_else(|| {
            let known: Vec<_> = self.0.keys().map(String::as_str).collect();
            format!(
                "unknown instrument {key:?}; assets/sights/ holds [{}]",
                known.join(", ")
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) const THREADED: &str = r#"(
            magnification: (4.0, Fixture("test")),
            field_deg: (16.0, Fixture("test")),
            glass_axis_below_zero_deg: (2.0, Fixture("test")),
            mils_in_circle: (6000.0, Fixture("test")),
            mark: [(shape: (Triangle((0.0, 0.0), (1.0, -1.0), (-1.0, -1.0)), Fixture("test")), at: ([(0.0, 0.0)], Fixture("test")))],
            divisions: ((every_m: 100.0, numbered: 2), Fixture("test")),
            reading: Thread(
                thread_above_centre_deg: (4.0, Fixture("test")),
                ticks: ((short_mil: 4.0, long_mil: 8.0, line_mil: 0.5, digit_mil: 4.0, gap_mil: 3.0, name_below_mil: 7.0), Fixture("test")),
                main: (name: ("0", Fixture("test")), right_mil: (-40.0, Fixture("test")), end_m: (3000.0, Fixture("test"))),
                coaxial: Some((name: ("1", Fixture("test")), right_mil: (40.0, Fixture("test")), end_m: (1500.0, Fixture("test")))),
            ),
        )"#;

    /// Every plate and every bound divides by, or draws at, these numbers, so a file that states
    /// an impossible one is refused by name before any tank loads with it.
    #[test]
    fn a_malformed_instrument_is_refused_by_file_and_field() {
        let whole = THREADED;
        InstrumentRegistry::from_files(&[("whole", whole)]).unwrap();
        let coaxial = whole
            .lines()
            .find(|line| line.contains("coaxial:"))
            .expect("the fixture has a second scale");
        let mark = (whole.lines())
            .find(|line| line.contains("mark: ["))
            .expect("the fixture has a mark");
        for (whole_part, part, named) in [
            ("4.0, Fixture", "0.0, Fixture", "magnification"),
            ("(16.0,", "(45.0,", "eyepiece"),
            ("(6000.0,", "(-1.0,", "mils_in_circle"),
            ("line_mil: 0.5", "line_mil: 0.0", "ticks.line_mil"),
            ("at: ([(0.0, 0.0)]", "at: ([]", "mark[0]"),
            (
                "(1.0, -1.0), (-1.0, -1.0)",
                "(0.0, 0.0), (0.0, 0.0)",
                "no size",
            ),
            (mark, "mark: [],", "mark is empty"),
            ("deg: (4.0", "deg: (9.0", "thread_above_centre_deg"),
            ("numbered: 2", "numbered: 0", "divisions.numbered"),
            ("every_m: 100.0", "every_m: 75.0", "whole hundreds"),
            ("(-40.0,", "(0.0,", "main.right_mil"),
            ("(3000.0,", "(NaN,", "main.end_m"),
            (coaxial, "", "coaxial"),
            ("name: (\"0\"", "name: (\"~\"", "no strokes"),
        ] {
            let text = whole.replacen(whole_part, part, 1);
            assert_ne!(text, whole, "the fixture states `{whole_part}`");
            let error = InstrumentRegistry::from_files(&[("bad", &text)])
                .err()
                .unwrap_or_else(|| panic!("`{part}` loads"));
            assert!(
                error.contains("assets/sights/bad.ron") && error.contains(named),
                "{error}"
            );
        }
    }
}
