//! How the loading display looks: `assets/ui/loading.ron`, whose text says what each entry is.

use std::sync::LazyLock;

use bevy::prelude::*;
use serde::Deserialize;

use crate::checked::{Finite, Positive, Positives, Share};
use crate::provenance::{Sourced, from_shipped_str};

const FILE: &str = "assets/ui/loading.ron";

pub(super) fn get() -> &'static Look {
    static LOOK: LazyLock<Look> = LazyLock::new(|| {
        from_shipped_str(FILE, include_str!("../../assets/ui/loading.ron"))
            .unwrap_or_else(|error| panic!("{error}"))
    });
    &LOOK
}

#[derive(Clone, Copy, Deserialize)]
#[serde(transparent)]
pub(super) struct Srgb([Share; 3]);

impl Srgb {
    pub(super) fn channels(self) -> Vec3 {
        Vec3::from(self.0.map(|channel| channel.0))
    }

    pub(super) fn toned(self, tone: f32) -> Color {
        Color::srgb_from_array(self.channels().to_array()).with_alpha(tone)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Look {
    pub(super) ink: Sourced<Srgb>,
    pub(super) amber: Sourced<Srgb>,
    pub(super) rim: Sourced<Share>,
    pub(super) rim_px: Sourced<Positive>,
    pub(super) edge_px: Sourced<Positive>,
    pub(super) empty: Sourced<Share>,
    pub(super) word_shade: Sourced<Share>,
    pub(super) word_shade_px: Sourced<Positive>,
    pub(super) outside: ArcLook,
    pub(super) glass: ArcLook,
    pub(super) track: Sourced<Share>,
    pub(super) ready: Sourced<Share>,
    pub(super) faint: Sourced<Share>,
    pub(super) far_side: Sourced<Share>,
    pub(super) pop_secs: Sourced<Positive>,
    pub(super) pop_px: Sourced<Positive>,
    pub(super) kick_secs: Sourced<Positive>,
    pub(super) kick_px: Sourced<Positive>,
    pub(super) seconds_px: Sourced<Positive>,
    pub(super) next: Sourced<Share>,
    pub(super) range_px: Sourced<Positive>,
    pub(super) range: Sourced<Share>,
    pub(super) message_px: Sourced<Positive>,
    pub(super) card: CardLook,
    pub(super) pile: PileLook,
    pub(super) bars: BarsLook,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ArcLook {
    /// Outside in UI pixels, in the sight as a share of the glass's.
    pub(super) radius: Sourced<Positive>,
    pub(super) span_deg: Sourced<Positive>,
    pub(super) track_px: Sourced<Positive>,
    pub(super) filled_px: Sourced<Positive>,
    pub(super) words_gap_px: Sourced<Positive>,
    pub(super) next_px: Sourced<Positive>,
    /// Right of the aim and down, as shares of the arcs' radius.
    pub(super) message_at: Sourced<(Finite, Finite)>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CardLook {
    pub(super) bottom_px: Sourced<Positive>,
    pub(super) side_px: Sourced<Positive>,
    pub(super) least_kinds: Sourced<std::num::NonZeroUsize>,
    pub(super) height_px: Sourced<Positive>,
    pub(super) inset_px: Sourced<Positive>,
    pub(super) cell_px: Sourced<Positive>,
    pub(super) backing: Sourced<Srgb>,
    pub(super) backing_tone: Sourced<Share>,
    pub(super) icon_at_px: Sourced<Positives>,
    pub(super) icon_px: Sourced<Positives>,
    pub(super) icon_unit_px: Sourced<Positive>,
    pub(super) icon_shade: Sourced<Share>,
    pub(super) icon_shade_px: Sourced<Positive>,
    pub(super) filled_px: Sourced<Positive>,
    pub(super) level_px: Sourced<Positives>,
    pub(super) key_at_px: Sourced<Positives>,
    pub(super) key_px: Sourced<Positive>,
    pub(super) count_at_px: Sourced<Positives>,
    pub(super) count_px: Sourced<Positive>,
    pub(super) mark_at_px: Sourced<Positives>,
    pub(super) mark_px: Sourced<Positives>,
    pub(super) mark_edge_px: Sourced<Positive>,
    pub(super) idle_icon: Sourced<Share>,
    pub(super) waiting_icon: Sourced<Share>,
    pub(super) gone_icon: Sourced<Share>,
    pub(super) idle_count: Sourced<Share>,
    pub(super) gone_count: Sourced<Share>,
    pub(super) key: Sourced<Share>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PileLook {
    pub(super) gap_px: Sourced<Positive>,
    pub(super) rows: Sourced<std::num::NonZeroU16>,
    pub(super) columns: Sourced<std::num::NonZeroU16>,
    pub(super) column_px: Sourced<Positive>,
    /// From the hindmost shell drawn on.
    pub(super) fading: Sourced<[Share; 4]>,
    pub(super) number_px: Sourced<Positive>,
    pub(super) seconds_px: Sourced<Positive>,
    pub(super) beside_px: Sourced<Positive>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BarsLook {
    pub(super) length_px: Sourced<Positive>,
    pub(super) height_px: Sourced<Positive>,
    pub(super) gap_px: Sourced<Positive>,
    pub(super) over_px: Sourced<Positive>,
    pub(super) rim_px: Sourced<Positive>,
    pub(super) rim: Sourced<Share>,
    pub(super) spent: Sourced<Share>,
    pub(super) idle: Sourced<Share>,
    pub(super) firing: Sourced<Share>,
    pub(super) silent: Sourced<Share>,
    pub(super) spare_px: Sourced<Positive>,
    pub(super) spare_gap_px: Sourced<Positive>,
    pub(super) spare: Sourced<Share>,
    pub(super) no_spare: Sourced<Share>,
}
