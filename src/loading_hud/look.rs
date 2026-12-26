//! How the loading display looks: `assets/ui/loading.ron`, whose text says what each entry is.

use std::sync::LazyLock;

use serde::Deserialize;

use crate::provenance::{Sourced, from_shipped_str};

const FILE: &str = "assets/ui/loading.ron";

pub(super) fn get() -> &'static Look {
    static LOOK: LazyLock<Look> = LazyLock::new(|| {
        from_shipped_str(FILE, include_str!("../../assets/ui/loading.ron"))
            .unwrap_or_else(|error| panic!("{error}"))
    });
    &LOOK
}

/// A length, a time or a scale as authored: finite and positive.
#[derive(Clone, Copy, Deserialize)]
#[serde(try_from = "Sourced<f32>")]
pub(super) struct Size(pub(super) f32);

impl TryFrom<Sourced<f32>> for Size {
    type Error = String;
    fn try_from(Sourced(size): Sourced<f32>) -> Result<Self, String> {
        if size.is_finite() && size > 0.0 {
            Ok(Self(size))
        } else {
            Err(format!("{size} must be finite and positive"))
        }
    }
}

/// An opacity as authored: in (0, 1].
#[derive(Clone, Copy, Deserialize)]
#[serde(try_from = "Sourced<f32>")]
pub(super) struct Tone(pub(super) f32);

impl TryFrom<Sourced<f32>> for Tone {
    type Error = String;
    fn try_from(Sourced(tone): Sourced<f32>) -> Result<Self, String> {
        if tone > 0.0 && tone <= 1.0 {
            Ok(Self(tone))
        } else {
            Err(format!("{tone} must be an opacity in (0, 1]"))
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Look {
    pub(super) ink_srgb: Sourced<[f32; 3]>,
    pub(super) amber_srgb: Sourced<[f32; 3]>,
    pub(super) rim: Tone,
    pub(super) rim_px: Size,
    pub(super) edge_px: Size,
    pub(super) word_shade: Tone,
    pub(super) word_shade_px: Size,
    pub(super) outside: ArcLook,
    pub(super) glass: ArcLook,
    pub(super) track: Tone,
    pub(super) ready: Tone,
    pub(super) faint: Tone,
    pub(super) far_side: Tone,
    pub(super) pop_secs: Size,
    pub(super) pop_px: Size,
    pub(super) kick_secs: Size,
    pub(super) kick_px: Size,
    pub(super) seconds_px: Size,
    pub(super) next_px: Size,
    pub(super) next: Tone,
    pub(super) range_px: Size,
    pub(super) range: Tone,
    pub(super) message_px: Size,
    pub(super) message_below: Size,
    pub(super) card: CardLook,
    pub(super) pile: PileLook,
    pub(super) bars: BarsLook,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ArcLook {
    /// Outside in UI pixels, in the sight as a share of the glass's.
    pub(super) radius: Size,
    pub(super) span_deg: Size,
    pub(super) track_px: Size,
    pub(super) filled_px: Size,
    pub(super) words_gap_px: Size,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CardLook {
    pub(super) bottom_px: Size,
    pub(super) side_px: Size,
    pub(super) least_px: Size,
    pub(super) height_px: Size,
    pub(super) inset_px: Size,
    pub(super) cell_px: Size,
    pub(super) backing_srgba: Sourced<[f32; 4]>,
    pub(super) icon_at_px: Sourced<[f32; 2]>,
    pub(super) icon_px: Sourced<[f32; 2]>,
    pub(super) icon_unit_px: Size,
    pub(super) icon_shade: Tone,
    pub(super) icon_shade_px: Size,
    pub(super) filled_px: Size,
    pub(super) level_px: Sourced<[f32; 2]>,
    pub(super) key_at_px: Sourced<[f32; 2]>,
    pub(super) key_px: Size,
    pub(super) count_at_px: Sourced<[f32; 2]>,
    pub(super) count_px: Size,
    pub(super) mark_at_px: Sourced<[f32; 2]>,
    pub(super) mark_px: Sourced<[f32; 2]>,
    pub(super) mark_edge_px: Size,
    pub(super) idle_icon: Tone,
    pub(super) waiting_icon: Tone,
    pub(super) gone_icon: Tone,
    pub(super) idle_count: Tone,
    pub(super) gone_count: Tone,
    pub(super) key: Tone,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PileLook {
    pub(super) gap_px: Size,
    pub(super) rows: Sourced<std::num::NonZeroU16>,
    pub(super) row_px: Size,
    pub(super) columns: Sourced<std::num::NonZeroU16>,
    pub(super) column_px: Size,
    pub(super) fading: Sourced<std::num::NonZeroU16>,
    pub(super) number_px: Size,
    pub(super) seconds_px: Size,
    pub(super) beside_px: Size,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BarsLook {
    pub(super) length_px: Size,
    pub(super) height_px: Size,
    pub(super) gap_px: Size,
    pub(super) over_px: Size,
    pub(super) rim_px: Size,
    pub(super) rim: Tone,
    pub(super) spent: Tone,
    pub(super) idle: Tone,
    pub(super) firing: Tone,
    pub(super) silent: Tone,
}
