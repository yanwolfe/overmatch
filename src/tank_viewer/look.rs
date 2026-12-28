//! How the viewer looks: `assets/ui/tank_viewer.ron`, whose text says what each entry is.

use std::sync::LazyLock;

use bevy::prelude::*;
use serde::Deserialize;

use crate::checked::{Positive, Positives, Share};
use crate::kind::words::{Layer, legible};
use crate::provenance::{Sourced, from_shipped_str};
use crate::tank_surface::Srgb;

pub(super) fn get() -> &'static ViewerLook {
    static LOOK: LazyLock<ViewerLook> = LazyLock::new(|| {
        const FILE: &str = "assets/ui/tank_viewer.ron";
        from_shipped_str(FILE, include_str!("../../assets/ui/tank_viewer.ron"))
            .and_then(|look: ViewerLook| look.checked().map_err(|fault| format!("{FILE}: {fault}")))
            .unwrap_or_else(|error| panic!("{error}"))
    });
    &LOOK
}

pub(super) fn colour(srgb: Srgb, share: f32) -> Color {
    Color::srgb_from_array(srgb.channels().to_array()).with_alpha(share)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ViewerLook {
    pub(super) pointed: Sourced<Srgb>,
    pub(super) open: Sourced<Srgb>,
    pub(super) ground: Sourced<Srgb>,
    pub(super) quiet: Sourced<Srgb>,
    pub(super) line: Sourced<Srgb>,
    pub(super) tip: TipLook,
    pub(super) panel: PanelLook,
    pub(super) card: CardLook,
}

impl ViewerLook {
    /// Refuses a layer in two rows and a name the font cannot draw. That no part is in a layer without a row
    /// is held against each tank (`super::inside`).
    fn checked(self) -> Result<Self, String> {
        let layers = &self.panel.layers;
        for (nth, (layer, name)) in layers.iter().enumerate() {
            legible(name).map_err(|fault| format!("panel.layers: {fault}"))?;
            if layers[..nth].iter().any(|(above, _)| above == layer) {
                return Err(format!("panel.layers: {layer:?} has two rows"));
            }
        }
        Ok(self)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TipLook {
    pub(super) ground_share: Sourced<Share>,
    pub(super) padding_px: Sourced<Positives>,
    pub(super) name_px: Sourced<Positive>,
    pub(super) line_px: Sourced<Positive>,
    pub(super) off_mouse_px: Sourced<Positives>,
    pub(super) edge_px: Sourced<Positive>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PanelLook {
    /// From the outside in.
    pub(super) layers: Vec<(Layer, String)>,
    pub(super) ground_share: Sourced<Share>,
    pub(super) width_px: Sourced<Positive>,
    pub(super) padding_px: Sourced<Positives>,
    pub(super) text_px: Sourced<Positive>,
    pub(super) row_px: Sourced<Positive>,
    pub(super) head_gap_px: Sourced<Positive>,
    pub(super) switch_px: Sourced<Positives>,
    pub(super) knob_px: Sourced<Positive>,
    pub(super) edge_px: Sourced<Positive>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CardLook {
    pub(super) width_px: Sourced<Positive>,
    pub(super) padding_px: Sourced<Positives>,
    pub(super) under_title_px: Sourced<Positive>,
    pub(super) name_px: Sourced<Positive>,
    pub(super) text_px: Sourced<Positive>,
    pub(super) gap_px: Sourced<Positive>,
    pub(super) row_gap_px: Sourced<Positive>,
    pub(super) row_name_px: Sourced<Positive>,
    pub(super) close_px: Sourced<Positive>,
    pub(super) line_px: Sourced<Positive>,
}
