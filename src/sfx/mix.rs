//! `assets/sfx.ron`: every level, law and taste of the mix. It names no vehicle.

use std::sync::LazyLock;

use serde::Deserialize;

use crate::provenance::{Sourced, from_shipped_str};
use crate::sight::SightMode;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Mix {
    /// Metres. Nearer than this a sound is no louder; past it the law of distance takes over.
    pub authored_level_within_m: Sourced<f32>,
    /// 0 is both ears alike, 1 a sound at the side heard in one ear only.
    pub panning: Sourced<f32>,
    pub limiter_release_s: Sourced<f32>,
    pub click_level_db: Sourced<f32>,
    pub engine_level_db: Sourced<f32>,
    pub engine_speed_tau: Sourced<f32>,
    /// How many times as high the governed crank sounds as the idling one.
    pub engine_pitch_span: Sourced<f32>,
    pub engine_lug_fraction: Sourced<f32>,
    pub engine_overshoot_fraction: Sourced<f32>,
    pub gun: GunMix,
    pub edge_rounds_at: Sourced<f32>,
    pub body_rounds_at: Sourced<f32>,
    pub small_speakers: Sourced<SmallSpeakers>,
    pub deepest_hz: Sourced<f32>,
    pub seats: Seats,
    pub filters_ring: Sourced<f32>,
    pub ear: EarMix,
}

/// The one law of every gun ([`super::gun`]).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GunMix {
    pub blast_j: Sourced<f32>,
    pub bore_m: Sourced<f32>,
    pub speed_mps: Sourced<f32>,
    pub edge: Sourced<Piece>,
    pub edge_sharpens: Sourced<f32>,
    pub shot: Sourced<Piece>,
    pub shot_sizes: Sourced<(f32, f32, f32)>,
    pub slap: Sourced<Piece>,
    pub hull: Sourced<Piece>,
    pub land: Sourced<Piece>,
    pub run_out: Sourced<Piece>,
    pub run_out_lasts_s: Sourced<f32>,
    pub breech: Sourced<Piece>,
    pub case: Sourced<Piece>,
    pub case_lands_after_s: Sourced<f32>,
    pub passing: Sourced<Piece>,
    pub passing_within_m: Sourced<f32>,
    pub passing_falls: Sourced<f32>,
    pub far_falls: Sourced<f32>,
    pub far_dulls_hz_m: Sourced<f32>,
    pub sound_speed_mps: Sourced<f32>,
}

/// One piece of a gun's sound, by the gun's size.
#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub(super) struct Piece {
    level: f32,
    grows: f32,
    deepens: f32,
    wanders: f32,
}

impl Piece {
    /// Amplitude, for a gun of `size`.
    pub(super) fn level(&self, size: f32) -> f32 {
        self.level * size.powf(self.grows)
    }

    /// Playback speed, for a gun of `size`; `stray`, from -1 to 1, is this shot's own.
    pub(super) fn speed(&self, size: f32, stray: f32) -> f32 {
        size.powf(-self.deepens) * (1.0 + self.wanders * stray)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SmallSpeakers {
    pub below_hz: f32,
    pub drive: f32,
    pub bias: f32,
    pub from_hz: f32,
    pub to_hz: f32,
    pub level: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Seats {
    hatch: Sourced<Seat>,
    inside: Sourced<Seat>,
}

impl Seats {
    pub(super) fn of(&self, view: SightMode) -> &Seat {
        match view {
            SightMode::ThirdPerson => &self.hatch.0,
            SightMode::Gunner => &self.inside.0,
        }
    }
}

/// What each piece loses on its way to a seat: dB, and the highest note let through in Hz.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Seat {
    pub edge: (f32, f32),
    pub shot: (f32, f32),
    pub hull: (f32, f32),
    pub land: (f32, f32),
    pub run_out: (f32, f32),
    pub breech: (f32, f32),
    pub case: (f32, f32),
    /// The room's answer, whose recording is far louder than what it answers.
    pub room_db: f32,
}

/// What a loud peak does ([`super::ear`]).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EarMix {
    pub peak: Sourced<Peak>,
    pub brake_db: Sourced<f32>,
    pub shuts_at_db: Sourced<f32>,
    pub world_drops_db: Sourced<f32>,
    pub gun_drops_db: Sourced<f32>,
    /// Until a fall is within 1 % of its end, as the library counts it.
    pub world_falls_s: Sourced<f32>,
    pub gun_falls_s: Sourced<f32>,
    pub dulls_to_hz: Sourced<f32>,
    pub stays_shut_s: Sourced<(f32, f32)>,
    pub opens_in_s: Sourced<f32>,
    pub clears_in_s: Sourced<f32>,
    pub rings: Sourced<f32>,
    pub ring_notes_hz: Sourced<[(u16, f32); 3]>,
    pub ring_rises_s: Sourced<f32>,
    pub ring_stays_s: Sourced<f32>,
    pub ring_fades_s: Sourced<f32>,
}

/// The peak of a gun of `size` at `at_m` from its muzzle, dB re 20 µPa.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Peak {
    pub db: f32,
    pub size: f32,
    pub at_m: f32,
}

impl Mix {
    /// The first number the laws cannot take, and why.
    fn refused(&self) -> Option<String> {
        let (gun, ear) = (&self.gun, &self.ear);
        let (small, middle, big) = gun.shot_sizes.0;
        let speakers = &self.small_speakers.0;
        let positive = [
            ("authored_level_within_m", self.authored_level_within_m.0),
            ("limiter_release_s", self.limiter_release_s.0),
            ("engine_speed_tau", self.engine_speed_tau.0),
            ("engine_pitch_span", self.engine_pitch_span.0),
            ("engine_lug_fraction", self.engine_lug_fraction.0),
            (
                "engine_overshoot_fraction",
                self.engine_overshoot_fraction.0,
            ),
            ("gun.blast_j", gun.blast_j.0),
            ("gun.bore_m", gun.bore_m.0),
            ("gun.speed_mps", gun.speed_mps.0),
            ("gun.run_out_lasts_s", gun.run_out_lasts_s.0),
            ("gun.passing_within_m", gun.passing_within_m.0),
            ("gun.passing_falls", gun.passing_falls.0),
            ("gun.far_falls", gun.far_falls.0),
            ("gun.far_dulls_hz_m", gun.far_dulls_hz_m.0),
            ("gun.sound_speed_mps", gun.sound_speed_mps.0),
            ("gun.shot_sizes", small),
            ("edge_rounds_at", self.edge_rounds_at.0),
            ("body_rounds_at", self.body_rounds_at.0),
            ("small_speakers.below_hz", speakers.below_hz),
            ("small_speakers.drive", speakers.drive),
            ("small_speakers.from_hz", speakers.from_hz),
            ("small_speakers.to_hz", speakers.to_hz),
            ("deepest_hz", self.deepest_hz.0),
            ("filters_ring", self.filters_ring.0),
            ("ear.peak.size", ear.peak.0.size),
            ("ear.peak.at_m", ear.peak.0.at_m),
            ("ear.world_falls_s", ear.world_falls_s.0),
            ("ear.gun_falls_s", ear.gun_falls_s.0),
            ("ear.dulls_to_hz", ear.dulls_to_hz.0),
            ("ear.opens_in_s", ear.opens_in_s.0),
            ("ear.clears_in_s", ear.clears_in_s.0),
            ("ear.ring_rises_s", ear.ring_rises_s.0),
            ("ear.ring_fades_s", ear.ring_fades_s.0),
        ];
        let bad = |value: &f32| !(value.is_finite() && *value > 0.0);
        if let Some((field, _)) = positive.iter().find(|(_, value)| bad(value)) {
            return Some(format!("{field} must be finite and positive"));
        }
        if !(0.0..=1.0).contains(&self.panning.0) {
            return Some("panning must be from 0 to 1".into());
        }
        if self.engine_lug_fraction.0 > 1.0 || self.engine_overshoot_fraction.0 < 1.0 {
            return Some(
                "the engine's playback floor must be at or below idle, its ceiling at or above \
                 governed"
                    .into(),
            );
        }
        if !(small < middle && middle < big) {
            return Some("gun.shot_sizes must rise".into());
        }
        (ear.stays_shut_s.0.0 < 0.0 || ear.stays_shut_s.0.1 < 0.0 || ear.ring_stays_s.0 < 0.0)
            .then(|| "ear.stays_shut_s and ear.ring_stays_s must not be negative".into())
    }
}

pub(super) fn mix() -> &'static Mix {
    static MIX: LazyLock<Mix> = LazyLock::new(|| {
        let mix: Mix = from_shipped_str("assets/sfx.ron", include_str!("../../assets/sfx.ron"))
            .unwrap_or_else(|error| panic!("{error}; fix the mix data"));
        if let Some(refused) = mix.refused() {
            panic!("assets/sfx.ron: {refused}; fix the mix data");
        }
        mix
    });
    &MIX
}
