//! `assets/sfx.ron`: every level, law and taste of the mix. It names no vehicle.

use std::sync::LazyLock;

use bevy_seedling::prelude::SpatialBasicNode;
use serde::Deserialize;

use super::graph::placed;
use super::output::RATE;
use crate::checked::{Amount, Finite, Part, Positive, Share};
use crate::provenance::{Sourced, from_shipped_str};
use crate::sight::SightMode;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Mix {
    pub air_dulls_hz_m: Sourced<Positive>,
    /// 0 is both ears alike, 1 a sound at the side heard in one ear only.
    pub panning: Sourced<Share>,
    pub limiter_release_s: Sourced<Positive>,
    pub click_level_db: Sourced<Finite>,
    pub engine: EngineMix,
    pub gun: GunMix,
    pub edge_rounds_at: Sourced<Positive>,
    pub body_rounds_at: Sourced<Positive>,
    pub small_speakers: Sourced<SmallSpeakers>,
    pub deepest_hz: Sourced<Positive>,
    pub seats: Seats,
    pub filters_ring: Sourced<Positive>,
    pub ear: EarMix,
}

/// The one law of every engine ([`super::engine`]).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EngineMix {
    pub pitch: Sourced<Pitch>,
    pub dies_between: Sourced<(Positive, Positive)>,
    pub load_follows_s: Sourced<Positive>,
    pub torque_nm: Sourced<Positive>,
    pub size_grows: Sourced<Positive>,
    pub revs_level: Sourced<(Amount, Amount)>,
    pub notes: Sourced<Notes>,
    pub breath: Sourced<Breath>,
    pub bangs: Sourced<Bangs>,
    pub pipes_ring: Sourced<[(Positive, Positive); 3]>,
    pub torn: Sourced<Torn>,
    pub spits: Sourced<Spits>,
    pub weight_drives: Sourced<Positive>,
    pub near_m: Sourced<Positive>,
    pub far_falls: Sourced<Positive>,
    pub gear_change: Sourced<Piece>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Pitch {
    pub true_to: Positive,
    pub reaches: Positive,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Notes {
    pub growls: (Amount, Amount),
    pub level: (Amount, Amount),
    pub bright_from_hz: Positive,
    pub bright: (Amount, Amount),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Breath {
    pub level: (Amount, Amount),
    pub swells: (Amount, Amount),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Bangs {
    pub level: (Amount, Amount),
    pub grows: Positive,
    pub rise_s: (Positive, Positive),
    pub fall_s: Positive,
    pub uneven: (Amount, Amount),
    pub pulling_strays: Amount,
    pub cylinders_differ: Share,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Torn {
    pub level: (Amount, Amount),
    pub grows: Positive,
    pub silenced: Share,
    pub from_hz: Positive,
    pub to_hz: Positive,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Spits {
    pub under_burn: Share,
    pub chance: Share,
    pub level: Amount,
    pub for_s: Positive,
}

impl EngineMix {
    /// An engine, and the gearbox behind it, in the world.
    pub(super) fn placed(&self) -> SpatialBasicNode {
        placed(self.near_m.0.0, self.far_falls.0.0)
    }
}

/// The one law of every gun ([`super::gun`]).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GunMix {
    pub blast_j: Sourced<Positive>,
    pub bore_m: Sourced<Positive>,
    pub speed_mps: Sourced<Positive>,
    pub edge: Sourced<Piece>,
    pub edge_sharpens: Sourced<Finite>,
    pub shot: Sourced<Piece>,
    pub shot_sizes: Sourced<[Positive; 3]>,
    pub slap: Sourced<Piece>,
    pub hull: Sourced<Piece>,
    pub land: Sourced<Piece>,
    pub run_out: Sourced<Piece>,
    pub run_out_lasts_s: Sourced<Positive>,
    pub breech: Sourced<Piece>,
    pub case: Sourced<Piece>,
    pub case_lands_after_s: Sourced<Amount>,
    pub passing: Sourced<Piece>,
    pub passing_within_m: Sourced<Positive>,
    pub passing_falls: Sourced<Positive>,
    pub near_m: Sourced<Positive>,
    pub far_falls: Sourced<Positive>,
    pub sound_speed_mps: Sourced<Positive>,
}

/// A sound that plays once, by the size of what makes it.
#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub(super) struct Piece {
    level: Amount,
    grows: Finite,
    deepens: Finite,
    wanders: Part,
}

impl Piece {
    /// Amplitude, at `size`.
    pub(super) fn level(&self, size: f32) -> f32 {
        self.level.0 * size.powf(self.grows.0)
    }

    /// Playback speed, at `size`; `stray`, from -1 to 1, is this one's own.
    pub(super) fn speed(&self, size: f32, stray: f32) -> f32 {
        size.powf(-self.deepens.0) * (1.0 + self.wanders.0 * stray)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SmallSpeakers {
    pub below_hz: Positive,
    pub drive: Positive,
    pub bias: Finite,
    pub from_hz: Positive,
    pub to_hz: Positive,
    pub level: Amount,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Seats {
    outside: Sourced<Seat>,
    inside: Sourced<Seat>,
}

impl Seats {
    pub(super) fn of(&self, view: SightMode) -> &Seat {
        match view {
            SightMode::ThirdPerson => &self.outside.0,
            SightMode::Gunner => &self.inside.0,
        }
    }
}

/// What each piece loses on its way to a seat: dB, and the highest note let through in Hz.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Seat {
    pub edge: (Finite, Positive),
    pub shot: (Finite, Positive),
    pub hull: (Finite, Positive),
    pub land: (Finite, Positive),
    pub run_out: (Finite, Positive),
    pub breech: (Finite, Positive),
    pub case: (Finite, Positive),
    pub gear_change: (Finite, Positive),
    pub loader: (Finite, Positive),
    pub exhaust: (Finite, Positive),
    pub engine: (Finite, Positive),
    pub weight: (Finite, Positive),
    /// The room's answer, whose recording is far louder than what it answers.
    pub room_db: Finite,
}

impl GunMix {
    /// A gun, and what is done at it, in the world.
    pub(super) fn placed(&self) -> SpatialBasicNode {
        placed(self.near_m.0.0, self.far_falls.0.0)
    }
}

/// What a loud peak does ([`super::ear`]).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EarMix {
    /// The peak of a gun of `peak_blast_j` at `peak_at_m` from its muzzle, dB re 20 µPa.
    pub peak_db: Sourced<Finite>,
    pub peak_blast_j: Sourced<Positive>,
    pub peak_at_m: Sourced<Positive>,
    pub brake_db: Sourced<Finite>,
    pub shuts_at_db: Sourced<Finite>,
    pub world_drops_db: Sourced<Amount>,
    pub gun_drops_db: Sourced<Amount>,
    /// Until a fall is within 1 % of its end, as the library counts it.
    pub world_falls_s: Sourced<Positive>,
    pub gun_falls_s: Sourced<Positive>,
    pub dulls_to_hz: Sourced<Positive>,
    pub stays_shut_s: Sourced<(Amount, Amount)>,
    pub opens_in_s: Sourced<Positive>,
    pub clears_in_s: Sourced<Positive>,
    pub rings: Sourced<Amount>,
    pub ring_follows: Sourced<Positive>,
    pub ring_notes_hz: Sourced<[(u16, Finite); 3]>,
    pub ring_rises_s: Sourced<Positive>,
    pub ring_stays_s: Sourced<Amount>,
    pub ring_fades_s: Sourced<Positive>,
}

impl Mix {
    pub(super) fn shipped() -> Self {
        from_shipped_str("assets/sfx.ron", include_str!("../../assets/sfx.ron"))
            .unwrap_or_else(|error| panic!("{error}; fix the mix data"))
    }

    /// Why its numbers, each good alone, cannot be played together.
    fn refused(&self) -> Option<String> {
        let (engine, [small, middle, big]) = (&self.engine, self.gun.shot_sizes.0);
        let (pitch, torn, bangs) = (&engine.pitch.0, &engine.torn.0, &engine.bangs.0);
        let rising = [
            ("engine.pitch", (pitch.true_to, pitch.reaches)),
            ("engine.dies_between", engine.dies_between.0),
            ("engine.torn: from_hz to to_hz", (torn.from_hz, torn.to_hz)),
            ("gun.shot_sizes", (small, middle)),
            ("gun.shot_sizes", (middle, big)),
        ];
        if let Some((field, _)) = rising.iter().find(|(_, (from, to))| from.0 >= to.0) {
            return Some(format!("{field} must rise"));
        }
        if bangs.uneven.0.0.max(bangs.uneven.1.0) * (1.0 + bangs.pulling_strays.0) > 1.0 {
            return Some(
                "engine.bangs.uneven, with what pulling_strays adds to it, is a share, of 1 at most"
                    .into(),
            );
        }
        (self.ear.ring_notes_hz.0.iter())
            .any(|(hz, _)| u32::from(*hz) * 2 >= RATE.get())
            .then(|| "ear.ring_notes_hz: each is a note under half the engine's rate".into())
    }
}

pub(super) fn mix() -> &'static Mix {
    static MIX: LazyLock<Mix> = LazyLock::new(|| {
        let mix = Mix::shipped();
        if let Some(refused) = mix.refused() {
            panic!("assets/sfx.ron: {refused}; fix the mix data");
        }
        mix
    });
    &MIX
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checked;

    /// Numbers that are each good alone and make no sound together are named while loading. Let
    /// through, they are a sound nobody can explain. Mutants: a rule left out, a rule turned round.
    #[test]
    fn a_mix_whose_numbers_do_not_go_together_is_refused() {
        type Spoil = fn(&mut Mix);
        let spoiled: [(&str, Spoil); 7] = [
            ("engine.pitch must rise", |mix| {
                mix.engine.pitch.0.reaches = mix.engine.pitch.0.true_to
            }),
            ("engine.dies_between must rise", |mix| {
                mix.engine.dies_between.0.1 = mix.engine.dies_between.0.0
            }),
            ("engine.torn: from_hz to to_hz must rise", |mix| {
                mix.engine.torn.0.to_hz = mix.engine.torn.0.from_hz
            }),
            ("gun.shot_sizes must rise", |mix| {
                mix.gun.shot_sizes.0.swap(0, 1)
            }),
            ("gun.shot_sizes must rise", |mix| {
                mix.gun.shot_sizes.0.swap(1, 2)
            }),
            ("engine.bangs.uneven", |mix| {
                let bangs = &mut mix.engine.bangs.0;
                bangs.uneven.0 = checked::of(1.1 / (1.0 + bangs.pulling_strays.0))
            }),
            ("ear.ring_notes_hz", |mix| {
                mix.ear.ring_notes_hz.0[2].0 = 30_000
            }),
        ];
        for (field, spoil) in spoiled {
            let mut mix = Mix::shipped();
            assert_eq!(mix.refused(), None);
            spoil(&mut mix);
            let refused = mix.refused().unwrap_or_default();
            assert!(refused.contains(field), "{field}: {refused}");
        }
    }
}
