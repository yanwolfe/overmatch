//! The digits and letters of the Gunner's glass: strokes from one small table, so that they are
//! drawn as the marks beside them are, at any size and any turn.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use bevy::math::Vec2;
use serde::Deserialize;

use crate::provenance::{Sourced, from_shipped_str};

const FILE: &str = "assets/ui/sight_glyphs.ron";

/// Lengths in digit heights.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Glyphs {
    gap: Sourced<f32>,
    glyphs: Sourced<BTreeMap<char, Glyph>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Glyph {
    width: f32,
    /// Lines through each point in turn, right and up of the foot of the glyph's left edge.
    strokes: Vec<Vec<(f32, f32)>>,
}

impl Glyphs {
    pub(super) fn shipped() -> &'static Self {
        static SHIPPED: LazyLock<Glyphs> = LazyLock::new(|| {
            Glyphs::parse(include_str!("../../assets/ui/sight_glyphs.ron"))
                .unwrap_or_else(|error| panic!("{error}"))
        });
        &SHIPPED
    }

    fn parse(text: &str) -> Result<Self, String> {
        let glyphs: Self = from_shipped_str(FILE, text)?;
        if !(glyphs.gap.0.is_finite() && glyphs.gap.0 >= 0.0) {
            return Err(format!("{FILE}: gap must be finite and not negative"));
        }
        // Every range is written with them.
        if let Some(missing) = glyphs.missing("0123456789") {
            return Err(format!("{FILE}: glyphs has no {missing:?}"));
        }
        for (character, glyph) in &glyphs.glyphs.0 {
            let whole = glyph.width.is_finite()
                && glyph.width > 0.0
                && !glyph.strokes.is_empty()
                && glyph.strokes.iter().all(|stroke| {
                    stroke.len() > 1 && stroke.iter().all(|(x, y)| x.is_finite() && y.is_finite())
                });
            if !whole {
                return Err(format!(
                    "{FILE}: glyphs[{character:?}] needs a positive width and strokes of two finite places \
                     or more"
                ));
            }
        }
        Ok(glyphs)
    }

    /// The first character of `text` the table lacks.
    pub(super) fn missing(&self, text: &str) -> Option<char> {
        text.chars()
            .find(|character| !self.glyphs.0.contains_key(character))
    }

    /// How wide `text` stands.
    pub(super) fn width(&self, text: &str) -> f32 {
        let widths: f32 = text.chars().map(|character| self.of(character).width).sum();
        widths + self.gap.0 * (text.chars().count().saturating_sub(1)) as f32
    }

    /// The strokes of `text`, right and up of its middle.
    pub(super) fn strokes(&self, text: &str) -> Vec<Vec<Vec2>> {
        let mut left = -self.width(text) / 2.0;
        let mut strokes = Vec::new();
        for character in text.chars() {
            let glyph = self.of(character);
            strokes.extend(glyph.strokes.iter().map(|stroke| {
                stroke
                    .iter()
                    .map(|&(x, y)| Vec2::new(left + x, y - 0.5))
                    .collect()
            }));
            left += glyph.width + self.gap.0;
        }
        strokes
    }

    fn of(&self, character: char) -> &Glyph {
        self.glyphs.0.get(&character).unwrap_or_else(|| {
            panic!("{FILE} has no {character:?}, yet the instruments' gate let it through")
        })
    }
}
