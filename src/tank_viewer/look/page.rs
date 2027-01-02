//! How the page with the hits a player took looks (`crate::damage_cam::pen_cam::game`): `page` in
//! `assets/ui/tank_viewer.ron`, whose text says what each entry is. Sizes are UI pixels; its picture looks as the corner
//! does ([`super::HitLook`]). The game's damage model, game state only.

use serde::Deserialize;

use crate::checked::{Positive, Positives, Share};
use crate::provenance::Sourced;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PageLook {
    pub(crate) ground_share: Sourced<Share>,
    pub(crate) small_px: Sourced<Positive>,
    /// How far off the edges of the picture its words keep, and off what stands at its top and at its bottom.
    pub(crate) edge_px: Sourced<Positive>,
    pub(crate) clear_px: Sourced<Positives>,
    /// How far a hand may bring the eye, of what the whole tank needs.
    pub(crate) farthest: Sourced<Positive>,
    pub(crate) list: ListLook,
    pub(crate) verdict: VerdictLook,
    pub(crate) names: NamesLook,
    pub(crate) angle: AngleLook,
    pub(crate) sizes: SizesLook,
    pub(crate) pointed: PointedLook,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ListLook {
    pub(crate) width_px: Sourced<Positive>,
    pub(crate) title_px: Sourced<Positive>,
    pub(crate) head_px: Sourced<Positive>,
    pub(crate) padding_px: Sourced<Positives>,
    pub(crate) row_px: Sourced<Positive>,
    pub(crate) time_px: Sourced<Positive>,
    pub(crate) sign_px: Sourced<Positive>,
    pub(crate) sign_box_px: Sourced<Positives>,
    pub(crate) link_px: Sourced<Positive>,
    pub(crate) gap_px: Sourced<Positive>,
    pub(crate) by_px: Sourced<Positive>,
    pub(crate) text_px: Sourced<Positive>,
}

/// The card with a hit's verdict.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct VerdictLook {
    pub(crate) off_px: Sourced<Positives>,
    pub(crate) along_scar_m: Sourced<Positive>,
    pub(crate) padding_px: Sourced<Positives>,
    pub(crate) edge_px: Sourced<Positive>,
    pub(crate) gap_px: Sourced<Positive>,
    pub(crate) title_px: Sourced<Positive>,
    pub(crate) name_px: Sourced<Positive>,
    pub(crate) label_px: Sourced<Positive>,
    pub(crate) bar_px: Sourced<Positives>,
    pub(crate) bar_gap_px: Sourced<Positive>,
    pub(crate) figure_px: Sourced<Positive>,
    pub(crate) crew_px: Sourced<Positives>,
    pub(crate) line_px: Sourced<Positive>,
    pub(crate) line_share: Sourced<Share>,
}

/// The names at what went out of action.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NamesLook {
    pub(crate) text_px: Sourced<Positive>,
    pub(crate) padding_px: Sourced<Positives>,
    pub(crate) over_px: Sourced<Positive>,
    pub(crate) apart_px: Sourced<Positive>,
}

/// The angle of a bounce.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AngleLook {
    pub(crate) radius_px: Sourced<Positive>,
    pub(crate) arm_px: Sourced<Positive>,
    pub(crate) square_px: Sourced<Positive>,
    pub(crate) line_px: Sourced<Positive>,
    pub(crate) under_px: Sourced<Positive>,
    pub(crate) under_share: Sourced<Share>,
    pub(crate) figure_px: Sourced<Positive>,
    pub(crate) off_px: Sourced<Positive>,
    pub(crate) point_px: Sourced<Positive>,
    pub(crate) point_edge_px: Sourced<Positive>,
    pub(crate) normal_px: Sourced<Positive>,
    pub(crate) normal_off_px: Sourced<Positive>,
}

/// The sizes of a plate that is pointed at, drawn on it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SizesLook {
    pub(crate) radius_px: Sourced<Positive>,
    pub(crate) past_round_px: Sourced<Positive>,
    pub(crate) foot_px: Sourced<Positive>,
    pub(crate) aside_px: Sourced<Positive>,
    pub(crate) tick_px: Sourced<Positive>,
    pub(crate) figure_px: Sourced<Positive>,
    pub(crate) off_px: Sourced<Positives>,
}

/// What is pointed at, and the card that says more of it, beside the mouse like the viewer's own name of a part.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PointedLook {
    pub(crate) near_px: Sourced<Positive>,
    pub(crate) width_px: Sourced<Positive>,
    pub(crate) gap_px: Sourced<Positive>,
    pub(crate) hp_px: Sourced<Positive>,
    pub(crate) apart_px: Sourced<Positive>,
}
