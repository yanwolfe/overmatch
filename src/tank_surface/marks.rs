//! The marks a livery names (`assets/materials/marks.ron`): the camouflage patterns and the hands
//! that write turret numbers, each one layer of [`PICTURE`].

use serde::Deserialize;

use crate::kind::livery::PATTERN_COLOURS;
use crate::provenance::Sourced;

/// The layered picture, relative to the asset root (`scripts/encode-visuals-ktx2.sh marks`).
pub(crate) const PICTURE: &str = "materials/marks.ktx2";
const FILE: &str = "materials/marks.ron";
const MARKS_RON: &str = include_str!("../../assets/materials/marks.ron");

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) struct Marks {
    patterns: Vec<Pattern>,
    hands: Vec<Hand>,
}

/// A camouflage pattern.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pattern {
    name: String,
    /// How many colours it lays, one a channel from red on.
    pub(crate) colours: Sourced<usize>,
}

/// Who writes a turret number.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) struct Hand {
    name: String,
    /// Whether it draws a second colour's line over what it painted.
    pub(crate) line: bool,
    /// From one digit's middle to the next, in heights of a digit.
    pub(crate) pitch: Sourced<f32>,
    /// How far a digit may stand off its place, in heights of a digit, and lean, in radians.
    pub(crate) uneven: Sourced<f32>,
}

impl Marks {
    pub(crate) fn shipped() -> &'static Self {
        static SHIPPED: std::sync::LazyLock<Marks> = std::sync::LazyLock::new(|| {
            crate::provenance::shipped(FILE, || Marks::parse(MARKS_RON))
                .unwrap_or_else(|err| panic!("marks: {err}"))
        });
        &SHIPPED
    }

    /// Two marks of one name would leave a livery's choice open.
    fn parse(text: &str) -> Result<Self, String> {
        let marks: Self = ron::de::from_str(text).map_err(|err| err.to_string())?;
        let names: Vec<&str> = marks.names().collect();
        for (nth, name) in names.iter().enumerate() {
            if names[..nth].contains(name) {
                return Err(format!("two marks are named {name:?}"));
            }
        }
        for pattern in &marks.patterns {
            if !(1..=PATTERN_COLOURS).contains(&pattern.colours.0) {
                let name = &pattern.name;
                return Err(format!(
                    "pattern {name:?}: colours must be 1 to {PATTERN_COLOURS}"
                ));
            }
        }
        for hand in &marks.hands {
            super::positive(&format!("hand {:?}: pitch", hand.name), hand.pitch.0)?;
            let uneven = hand.uneven.0;
            if !(uneven.is_finite() && uneven >= 0.0) {
                return Err(format!("hand {:?}: uneven must be 0 or more", hand.name));
            }
        }
        Ok(marks)
    }

    /// Every mark's name, in the order of the picture's layers.
    fn names(&self) -> impl Iterator<Item = &str> {
        let patterns = self.patterns.iter().map(|pattern| &*pattern.name);
        patterns.chain(self.hands.iter().map(|hand| &*hand.name))
    }

    /// The pattern `name`, and its layer.
    pub(crate) fn pattern(&self, name: &str) -> Result<(u32, &Pattern), String> {
        let nth = (self.patterns.iter()).position(|pattern| pattern.name == name);
        nth.map(|nth| (nth as u32, &self.patterns[nth]))
            .ok_or_else(|| {
                let known: Vec<&str> = (self.patterns.iter()).map(|known| &*known.name).collect();
                let known = known.join(", ");
                format!("{FILE} has no pattern {name:?}; name one of [{known}], or add it there")
            })
    }

    /// The hand `name`, and its layer.
    pub(crate) fn hand(&self, name: &str) -> Result<(u32, &Hand), String> {
        let nth = self.hands.iter().position(|hand| hand.name == name);
        nth.map(|nth| ((self.patterns.len() + nth) as u32, &self.hands[nth]))
            .ok_or_else(|| {
                let known: Vec<&str> = self.hands.iter().map(|hand| &*hand.name).collect();
                let known = known.join(", ");
                format!("{FILE} has no hand {name:?}; name one of [{known}], or add it there")
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// THE PICTURE HAS A LAYER FOR EVERY MARK, the patterns' first: a livery names its marks and the
    /// shader reads layers, so a picture encoded before a mark was added would show another's.
    /// Transcoded to BC, since the engine miscounts a UASTC picture it unpacks to plain texels
    /// (`tests/bevy_ktx2_uastc_fallback.rs`).
    #[test]
    fn the_shipped_picture_has_a_layer_for_every_mark() {
        use bevy::image::{CompressedImageFormats, ktx2_buffer_to_image};
        let marks = Marks::shipped();
        let path = crate::assets::asset_root().join(PICTURE);
        let bytes = std::fs::read(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
        let image = ktx2_buffer_to_image(&bytes, CompressedImageFormats::BC, false)
            .unwrap_or_else(|err| panic!("{PICTURE}: {err:?}; is it a Git LFS pointer?"));
        assert_eq!(
            image.texture_descriptor.size.depth_or_array_layers as usize,
            marks.names().count(),
            "run scripts/encode-visuals-ktx2.sh marks"
        );
        for (layer, name) in marks.names().enumerate() {
            let found = (marks.pattern(name).map(|(layer, _)| layer))
                .or_else(|_| marks.hand(name).map(|(layer, _)| layer));
            assert_eq!(found, Ok(layer as u32), "{name}");
        }
        assert!(marks.pattern("no such mark").is_err() && marks.hand("no such mark").is_err());
    }
}
