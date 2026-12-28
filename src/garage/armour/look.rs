//! How the armour view looks: `assets/ui/armour.ron`, whose text says what each entry is.

use std::sync::LazyLock;

use bevy::prelude::*;
use serde::Deserialize;

use crate::checked::{Positive, Positives, Share};
use crate::provenance::{Sourced, from_shipped_str};
use crate::tank_surface::Srgb;

const FILE: &str = "assets/ui/armour.ron";

pub(super) fn get() -> &'static Look {
    static LOOK: LazyLock<Look> = LazyLock::new(|| {
        let look: Look = from_shipped_str(FILE, include_str!("../../../assets/ui/armour.ron"))
            .unwrap_or_else(|error| panic!("{error}"));
        let IconsLook {
            size_px,
            straight,
            passed,
            ..
        } = &look.icons;
        for (field, icon) in [("straight", &straight.0), ("passed", &passed.0)] {
            let mut corners = icon.steel.iter().chain(icon.lines.iter().flatten());
            if let Some(corner) = corners.find(|&&at| at != at.clamp(Vec2::ZERO, size_px.0.0)) {
                panic!("{FILE}: icons.{field}: {corner} lies outside icons.size_px");
            }
        }
        look
    });
    &LOOK
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Look {
    pub(super) steel: SteelLook,
    pub(super) pointed: SteelLook,
    pub(super) switch: SwitchLook,
    pub(super) label: LabelLook,
    pub(super) icons: IconsLook,
    pub(super) cut: CutLook,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SteelLook {
    colour: Sourced<Srgb>,
    glow: Sourced<Srgb>,
    metal: Sourced<Share>,
    rough: Sourced<Share>,
}

impl SteelLook {
    pub(super) fn material(&self) -> StandardMaterial {
        StandardMaterial {
            base_color: colour(self.colour.0, 1.0),
            emissive: colour(self.glow.0, 1.0).to_linear(),
            metallic: self.metal.0.0,
            perceptual_roughness: self.rough.0.0,
            ..default()
        }
    }
}

pub(super) fn colour(srgb: Srgb, share: f32) -> Color {
    Color::srgb_from_array(srgb.channels().to_array()).with_alpha(share)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SwitchLook {
    pub(super) gap_px: Sourced<Positive>,
    pub(super) above_strip_px: Sourced<Positive>,
    pub(super) padding_px: Sourced<Positive>,
    pub(super) side_padding_px: Sourced<Positives>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LabelLook {
    pub(super) width_px: Sourced<Positive>,
    pub(super) padding_px: Sourced<Positives>,
    pub(super) radius_px: Sourced<Positive>,
    pub(super) ground: Sourced<Srgb>,
    pub(super) ground_share: Sourced<Share>,
    pub(super) name_px: Sourced<Positive>,
    pub(super) head_px: Sourced<Positive>,
    pub(super) column_px: Sourced<Positive>,
    pub(super) number_px: Sourced<Positive>,
    pub(super) unit_px: Sourced<Positive>,
    pub(super) quiet: Sourced<Srgb>,
    pub(super) row_gap_px: Sourced<Positive>,
    pub(super) icon_gap_px: Sourced<Positive>,
    pub(super) cut_gap_px: Sourced<Positive>,
    pub(super) off_mouse_px: Sourced<Positives>,
    pub(super) edge_px: Sourced<Positive>,
    pub(super) steady_px: Sourced<Positive>,
    pub(super) stays_secs: Sourced<Positive>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct IconsLook {
    pub(super) size_px: Sourced<Positives>,
    pub(super) steel: Sourced<Srgb>,
    pub(super) line: Sourced<Srgb>,
    pub(super) line_px: Sourced<Positive>,
    pub(super) straight: Sourced<Icon>,
    pub(super) passed: Sourced<Icon>,
}

/// A drawing in UI pixels from its top left corner: one piece of steel, and lines from corner to corner
/// over it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Icon {
    pub(super) steel: Vec<Vec2>,
    pub(super) lines: Vec<Vec<Vec2>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CutLook {
    pub(super) size_px: Sourced<Positives>,
    pub(super) at_px: Sourced<Positives>,
    pub(super) px_per_metre: Sourced<Positive>,
    pub(super) radius_px: Sourced<Positive>,
    pub(super) ground: Sourced<Srgb>,
    pub(super) air: Sourced<Srgb>,
    pub(super) pointed: Sourced<Srgb>,
    pub(super) others: Sourced<Srgb>,
    pub(super) edge_px: Sourced<Positive>,
    pub(super) sight: Sourced<Srgb>,
    pub(super) sight_further: Sourced<Srgb>,
    pub(super) sight_px: Sourced<Positive>,
    pub(super) sight_share: Sourced<Share>,
    pub(super) in_steel_px: Sourced<Positive>,
    pub(super) rim_px: Sourced<Positive>,
}
