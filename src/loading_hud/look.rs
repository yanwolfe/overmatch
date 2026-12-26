//! How the loading display looks: `assets/ui/loading.ron`, whose text says what each entry is.

use std::sync::LazyLock;

use bevy::prelude::*;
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

fn checked<T: std::fmt::Debug>(value: T, holds: bool, must: &str) -> Result<T, String> {
    if holds {
        Ok(value)
    } else {
        Err(format!("{value:?} must be {must}"))
    }
}

fn is_size(size: f32) -> bool {
    size.is_finite() && size > 0.0
}

/// A length, a time or a scale as authored: finite and positive.
#[derive(Clone, Copy, Deserialize)]
#[serde(try_from = "Sourced<f32>")]
pub(super) struct Size(pub(super) f32);

impl TryFrom<Sourced<f32>> for Size {
    type Error = String;
    fn try_from(Sourced(size): Sourced<f32>) -> Result<Self, String> {
        checked(size, is_size(size), "finite and positive").map(Self)
    }
}

/// Two lengths as authored, right and down: finite and positive.
#[derive(Clone, Copy, Deserialize)]
#[serde(try_from = "Sourced<Vec2>")]
pub(super) struct Sizes(pub(super) Vec2);

impl TryFrom<Sourced<Vec2>> for Sizes {
    type Error = String;
    fn try_from(Sourced(sizes): Sourced<Vec2>) -> Result<Self, String> {
        let hold = sizes.to_array().into_iter().all(is_size);
        checked(sizes, hold, "finite and positive").map(Self)
    }
}

/// Where something stands from the aim as authored, right and down, as a share of the arcs' radius.
#[derive(Clone, Copy, Deserialize)]
#[serde(try_from = "Sourced<Vec2>")]
pub(super) struct FromAim(pub(super) Vec2);

impl TryFrom<Sourced<Vec2>> for FromAim {
    type Error = String;
    fn try_from(Sourced(place): Sourced<Vec2>) -> Result<Self, String> {
        checked(place, place.is_finite(), "finite").map(Self)
    }
}

/// An opacity as authored: in (0, 1].
#[derive(Clone, Copy, Deserialize)]
#[serde(try_from = "Sourced<f32>")]
pub(super) struct Tone(pub(super) f32);

impl TryFrom<Sourced<f32>> for Tone {
    type Error = String;
    fn try_from(Sourced(tone): Sourced<f32>) -> Result<Self, String> {
        checked(tone, tone > 0.0 && tone <= 1.0, "an opacity in (0, 1]").map(Self)
    }
}

/// Opacities as authored, one after another: each in (0, 1].
#[derive(Clone, Copy, Deserialize)]
#[serde(try_from = "Sourced<[f32; 4]>")]
pub(super) struct Tones(pub(super) [f32; 4]);

impl TryFrom<Sourced<[f32; 4]>> for Tones {
    type Error = String;
    fn try_from(Sourced(tones): Sourced<[f32; 4]>) -> Result<Self, String> {
        let hold = tones.iter().all(|&tone| tone > 0.0 && tone <= 1.0);
        checked(tones, hold, "opacities in (0, 1]").map(Self)
    }
}

/// A colour as authored: sRGB channels in [0, 1].
#[derive(Clone, Copy, Deserialize)]
#[serde(try_from = "Sourced<Vec3>")]
pub(super) struct Srgb(pub(super) Vec3);

impl TryFrom<Sourced<Vec3>> for Srgb {
    type Error = String;
    fn try_from(Sourced(srgb): Sourced<Vec3>) -> Result<Self, String> {
        let hold = (srgb.to_array().iter()).all(|channel| (0.0..=1.0).contains(channel));
        checked(srgb, hold, "sRGB channels in [0, 1]").map(Self)
    }
}

impl Srgb {
    pub(super) fn toned(self, tone: f32) -> Color {
        Color::srgb_from_array(self.0.to_array()).with_alpha(tone)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Look {
    pub(super) ink: Srgb,
    pub(super) amber: Srgb,
    pub(super) rim: Tone,
    pub(super) rim_px: Size,
    pub(super) edge_px: Size,
    pub(super) empty: Tone,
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
    pub(super) next: Tone,
    pub(super) range_px: Size,
    pub(super) range: Tone,
    pub(super) message_px: Size,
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
    pub(super) next_px: Size,
    pub(super) message_at: FromAim,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CardLook {
    pub(super) bottom_px: Size,
    pub(super) side_px: Size,
    pub(super) least_kinds: Sourced<std::num::NonZeroUsize>,
    pub(super) height_px: Size,
    pub(super) inset_px: Size,
    pub(super) cell_px: Size,
    pub(super) backing: Srgb,
    pub(super) backing_tone: Tone,
    pub(super) icon_at_px: Sizes,
    pub(super) icon_px: Sizes,
    pub(super) icon_unit_px: Size,
    pub(super) icon_shade: Tone,
    pub(super) icon_shade_px: Size,
    pub(super) filled_px: Size,
    pub(super) level_px: Sizes,
    pub(super) key_at_px: Sizes,
    pub(super) key_px: Size,
    pub(super) count_at_px: Sizes,
    pub(super) count_px: Size,
    pub(super) mark_at_px: Sizes,
    pub(super) mark_px: Sizes,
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
    pub(super) columns: Sourced<std::num::NonZeroU16>,
    pub(super) column_px: Size,
    /// From the hindmost shell drawn on.
    pub(super) fading: Tones,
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
    pub(super) spare_px: Size,
    pub(super) spare_gap_px: Size,
    pub(super) spare: Tone,
    pub(super) no_spare: Tone,
}
