//! Required audio tastes, independent of any vehicle or networking composition.

use crate::provenance::{Sourced, from_shipped_str};
use std::sync::LazyLock;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Mix {
    /// Metres. Nearer than this a sound is no louder; past it the law of distance takes over.
    pub authored_level_within_m: Sourced<f32>,
    /// 0 is both ears alike, 1 a sound at the side heard in one ear only.
    pub panning: Sourced<f32>,
    pub limiter_release_s: Sourced<f32>,
    pub click_level_db: Sourced<f32>,
    pub report_level_db: Sourced<f32>,
    pub engine_level_db: Sourced<f32>,
    pub engine_speed_tau: Sourced<f32>,
    /// How many times as high the governed crank sounds as the idling one.
    pub engine_pitch_span: Sourced<f32>,
    pub engine_lug_fraction: Sourced<f32>,
    pub engine_overshoot_fraction: Sourced<f32>,
}

pub(super) fn mix() -> &'static Mix {
    static MIX: LazyLock<Mix> = LazyLock::new(|| {
        let mix: Mix = from_shipped_str("assets/sfx.ron", include_str!("../../assets/sfx.ron"))
            .unwrap_or_else(|error| {
                panic!("{error}; fix the required audio tastes and provenance")
            });
        for (field, value) in [
            ("authored_level_within_m", mix.authored_level_within_m.0),
            ("limiter_release_s", mix.limiter_release_s.0),
            ("engine_speed_tau", mix.engine_speed_tau.0),
            ("engine_pitch_span", mix.engine_pitch_span.0),
            ("engine_lug_fraction", mix.engine_lug_fraction.0),
            ("engine_overshoot_fraction", mix.engine_overshoot_fraction.0),
        ] {
            assert!(
                value.is_finite() && value > 0.0,
                "assets/sfx.ron: {field} must be finite and positive; fix the mix data"
            );
        }
        for (field, level) in [
            ("click_level_db", mix.click_level_db.0),
            ("report_level_db", mix.report_level_db.0),
            ("engine_level_db", mix.engine_level_db.0),
        ] {
            assert!(
                level.is_finite(),
                "assets/sfx.ron: {field} must be a finite level in decibels; fix the mix data"
            );
        }
        assert!(
            (0.0..=1.0).contains(&mix.panning.0),
            "assets/sfx.ron: panning must be from 0 to 1; fix the mix data"
        );
        assert!(
            mix.engine_lug_fraction.0 <= 1.0 && mix.engine_overshoot_fraction.0 >= 1.0,
            "assets/sfx.ron: playback floor must be at or below idle, ceiling at or above governed; fix the playback fractions"
        );
        mix
    });
    &MIX
}
