//! `assets/sfx.ron`: every level, law and taste of the mix. It names no vehicle.

use std::sync::LazyLock;

use serde::Deserialize;

use super::output::RATE;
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
    pub engine: EngineMix,
    pub gun: GunMix,
    pub edge_rounds_at: Sourced<f32>,
    pub body_rounds_at: Sourced<f32>,
    pub small_speakers: Sourced<SmallSpeakers>,
    pub deepest_hz: Sourced<f32>,
    pub seats: Seats,
    pub filters_ring: Sourced<f32>,
    pub ear: EarMix,
}

/// The one law of every engine ([`super::engine`]). A pair is a number while the engine burns
/// nothing and while it burns all it can, unless it says otherwise.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EngineMix {
    pub pitch: Sourced<Pitch>,
    /// Shares of the idling revs: silent at the first, whole at the second.
    pub dies_between: Sourced<(f32, f32)>,
    pub load_follows_s: Sourced<f32>,
    /// Idling and governed.
    pub revs_level: Sourced<(f32, f32)>,
    pub notes: Sourced<Notes>,
    pub breath: Sourced<Breath>,
    pub bangs: Sourced<Bangs>,
    /// Of each of an exhaust pipe's notes: how many of its periods it rings on for, times pi, and
    /// how loud it is.
    pub pipes_ring: Sourced<[(f32, f32); 3]>,
    pub torn: Sourced<Torn>,
    pub spits: Sourced<Spits>,
    pub weight_drives: Sourced<f32>,
    pub near_m: Sourced<f32>,
    pub far_falls: Sourced<f32>,
    pub far_dulls_hz_m: Sourced<f32>,
    /// By how many seconds the change takes.
    pub gear_change: Sourced<Piece>,
}

/// Shares of the highest recording's revs: played true up to the first, and the second at the
/// governor.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Pitch {
    pub true_to: f32,
    pub reaches: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Notes {
    pub growls: (f32, f32),
    pub level: (f32, f32),
    pub bright_from_hz: f32,
    pub bright: (f32, f32),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Breath {
    pub level: (f32, f32),
    pub swells: (f32, f32),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Bangs {
    pub level: (f32, f32),
    pub grows: f32,
    pub rise_s: (f32, f32),
    pub fall_s: f32,
    /// Idling and governed: how far one bang strays from the next, as a share. Pulling doubles it.
    pub uneven: (f32, f32),
    /// How far one cylinder's stray from another's, as a share.
    pub cylinders_differ: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Torn {
    pub level: (f32, f32),
    pub from_hz: f32,
    pub to_hz: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Spits {
    pub under_burn: f32,
    pub chance: f32,
    pub level: f32,
    pub for_s: f32,
}

impl EngineMix {
    /// What is wrong with it. Its numbers are divided by, raised to powers and played, so each is
    /// above 0.
    fn refused(&self) -> Option<&'static str> {
        let Self {
            pitch: Sourced(pitch),
            dies_between,
            load_follows_s,
            revs_level,
            notes: Sourced(notes),
            breath: Sourced(breath),
            bangs: Sourced(bangs),
            pipes_ring,
            torn: Sourced(torn),
            spits: Sourced(spits),
            weight_drives,
            near_m,
            far_falls,
            far_dulls_hz_m,
            gear_change: _, // Checked with the guns' pieces.
        } = self;
        let pairs = [
            (pitch.true_to, pitch.reaches),
            dies_between.0,
            revs_level.0,
            notes.growls,
            notes.level,
            notes.bright,
            breath.level,
            breath.swells,
            bangs.level,
            bangs.rise_s,
            bangs.uneven,
            torn.level,
        ];
        let others = [
            load_follows_s.0,
            notes.bright_from_hz,
            bangs.grows,
            bangs.fall_s,
            bangs.cylinders_differ,
            torn.from_hz,
            torn.to_hz,
            spits.under_burn,
            spits.chance,
            spits.level,
            spits.for_s,
            weight_drives.0,
            near_m.0,
            far_falls.0,
            far_dulls_hz_m.0,
        ];
        if !(pairs.iter().chain(&pipes_ring.0))
            .flat_map(|(one, other)| [one, other])
            .chain(&others)
            .all(|number| number.is_finite() && *number > 0.0)
        {
            return Some("every number must be above 0");
        }
        if pitch.true_to >= pitch.reaches || dies_between.0.0 >= dies_between.0.1 {
            return Some("`pitch` and `dies_between` must rise");
        }
        (bangs.uneven.0.max(bangs.uneven.1) > 0.5 || bangs.cylinders_differ >= 1.0).then_some(
            "a bang may stray by half, doubled by the load, and a cylinder by less than all",
        )
    }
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
    pub shot_sizes: Sourced<[f32; 3]>,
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

/// A sound that plays once, by the size of what makes it.
#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub(super) struct Piece {
    level: f32,
    grows: f32,
    deepens: f32,
    wanders: f32,
}

impl Piece {
    fn sounds(&self) -> bool {
        (self.level.is_finite() && self.level >= 0.0)
            && (self.grows.is_finite() && self.deepens.is_finite())
            && (0.0..1.0).contains(&self.wanders)
    }

    /// Amplitude, at `size`.
    pub(super) fn level(&self, size: f32) -> f32 {
        self.level * size.powf(self.grows)
    }

    /// Playback speed, at `size`; `stray`, from -1 to 1, is this one's own.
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
    pub gear_change: (f32, f32),
    pub exhaust: (f32, f32),
    pub engine: (f32, f32),
    pub weight: (f32, f32),
    /// The room's answer, whose recording is far louder than what it answers.
    pub room_db: f32,
}

impl Seat {
    fn lets_sound_through(&self) -> bool {
        self.room_db.is_finite()
            && [
                self.edge,
                self.shot,
                self.hull,
                self.land,
                self.run_out,
                self.breech,
                self.case,
                self.gear_change,
                self.exhaust,
                self.engine,
                self.weight,
            ]
            .iter()
            .all(|(db, hz)| db.is_finite() && hz.is_finite() && *hz > 0.0)
    }
}

/// What a loud peak does ([`super::ear`]).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EarMix {
    /// The peak of a gun of `peak_blast_j` at `peak_at_m` from its muzzle, dB re 20 µPa.
    pub peak_db: Sourced<f32>,
    pub peak_blast_j: Sourced<f32>,
    pub peak_at_m: Sourced<f32>,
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
    pub ring_follows: Sourced<f32>,
    pub ring_notes_hz: Sourced<[(u16, f32); 3]>,
    pub ring_rises_s: Sourced<f32>,
    pub ring_stays_s: Sourced<f32>,
    pub ring_fades_s: Sourced<f32>,
}

impl Mix {
    /// The first number the laws cannot take, and why. One that is not finite would stay in the
    /// filters every sound goes through.
    fn refused(&self) -> Option<String> {
        let (gun, ear, speakers) = (&self.gun, &self.ear, &self.small_speakers.0);
        let [small, middle, big] = gun.shot_sizes.0;
        let positive = [
            ("authored_level_within_m", self.authored_level_within_m.0),
            ("limiter_release_s", self.limiter_release_s.0),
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
            ("ear.peak_blast_j", ear.peak_blast_j.0),
            ("ear.peak_at_m", ear.peak_at_m.0),
            ("ear.world_falls_s", ear.world_falls_s.0),
            ("ear.gun_falls_s", ear.gun_falls_s.0),
            ("ear.dulls_to_hz", ear.dulls_to_hz.0),
            ("ear.opens_in_s", ear.opens_in_s.0),
            ("ear.clears_in_s", ear.clears_in_s.0),
            ("ear.ring_follows", ear.ring_follows.0),
            ("ear.ring_rises_s", ear.ring_rises_s.0),
            ("ear.ring_fades_s", ear.ring_fades_s.0),
        ];
        let not_negative = [
            ("gun.case_lands_after_s", gun.case_lands_after_s.0),
            ("small_speakers.level", speakers.level),
            ("ear.stays_shut_s", ear.stays_shut_s.0.0),
            ("ear.stays_shut_s", ear.stays_shut_s.0.1),
            ("ear.world_drops_db", ear.world_drops_db.0),
            ("ear.gun_drops_db", ear.gun_drops_db.0),
            ("ear.rings", ear.rings.0),
            ("ear.ring_stays_s", ear.ring_stays_s.0),
        ];
        let finite = [
            ("click_level_db", self.click_level_db.0),
            ("gun.edge_sharpens", gun.edge_sharpens.0),
            ("small_speakers.bias", speakers.bias),
            ("ear.peak_db", ear.peak_db.0),
            ("ear.brake_db", ear.brake_db.0),
            ("ear.shuts_at_db", ear.shuts_at_db.0),
        ];
        let numbers = (positive
            .map(|(field, value)| (field, value, f32::MIN_POSITIVE))
            .into_iter())
        .chain(not_negative.map(|(field, value)| (field, value, 0.0)))
        .chain(finite.map(|(field, value)| (field, value, f32::MIN)));
        for (field, value, least) in numbers {
            if !(value.is_finite() && value >= least) {
                return Some(format!("{field} must be a number of at least {least:e}"));
            }
        }
        let pieces = [
            ("gun.edge", gun.edge.0),
            ("gun.shot", gun.shot.0),
            ("gun.slap", gun.slap.0),
            ("gun.hull", gun.hull.0),
            ("gun.land", gun.land.0),
            ("gun.run_out", gun.run_out.0),
            ("gun.breech", gun.breech.0),
            ("gun.case", gun.case.0),
            ("gun.passing", gun.passing.0),
            ("engine.gear_change", self.engine.gear_change.0),
        ];
        if let Some((piece, _)) = pieces.iter().find(|(_, piece)| !piece.sounds()) {
            return Some(format!(
                "{piece}: `level` is an amplitude of at least 0, `grows` and `deepens` are \
                 powers, and `wanders` is a share under 1"
            ));
        }
        for (seat, through) in [
            ("hatch", &self.seats.hatch.0),
            ("inside", &self.seats.inside.0),
        ] {
            if !through.lets_sound_through() {
                return Some(format!(
                    "seats.{seat}: every piece wants (dB, a highest note above 0 Hz)"
                ));
            }
        }
        if !(0.0..=1.0).contains(&self.panning.0) {
            return Some("panning must be from 0 to 1".into());
        }
        if let Some(wrong) = self.engine.refused() {
            return Some(format!("engine: {wrong}"));
        }
        if !(small < middle && middle < big && big.is_finite()) {
            return Some("gun.shot_sizes must rise".into());
        }
        (ear.ring_notes_hz.0.iter())
            .any(|(hz, share)| u32::from(*hz) * 2 >= RATE.get() || !share.is_finite())
            .then(|| {
                "ear.ring_notes_hz: each is a note under half the engine's rate and a finite share"
                    .into()
            })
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A number the laws cannot take is named while loading. Let through, it is a sound that never
    /// ends or a silence nobody can explain. Mutants: a group of fields left out of the check.
    #[test]
    fn a_mix_the_laws_cannot_take_is_refused() {
        type Spoil = fn(&mut Mix);
        let spoiled: [(&str, Spoil); 12] = [
            ("gun.blast_j", |mix| mix.gun.blast_j.0 = 0.0),
            ("ear.shuts_at_db", |mix| mix.ear.shuts_at_db.0 = f32::NAN),
            ("panning", |mix| mix.panning.0 = 1.5),
            ("engine: every number", |mix| {
                mix.engine.bangs.0.rise_s.1 = 0.0
            }),
            ("engine: every number", |mix| mix.engine.near_m.0 = f32::NAN),
            ("engine: `pitch`", |mix| mix.engine.pitch.0.true_to = 1.5),
            ("engine: a bang", |mix| mix.engine.bangs.0.uneven.0 = 0.8),
            ("ear.ring_notes_hz", |mix| {
                mix.ear.ring_notes_hz.0[2].0 = 30_000
            }),
            ("ear.stays_shut_s", |mix| mix.ear.stays_shut_s.0.1 = -1.0),
            ("gun.slap", |mix| mix.gun.slap.0.level = -6.0),
            ("seats.inside", |mix| mix.seats.inside.0.case.1 = 0.0),
            ("gun.shot_sizes", |mix| {
                mix.gun.shot_sizes.0 = [0.5, 1.5, 1.0]
            }),
        ];
        for (field, spoil) in spoiled {
            let text = include_str!("../../assets/sfx.ron");
            let mut mix: Mix = from_shipped_str("assets/sfx.ron", text).unwrap();
            assert_eq!(mix.refused(), None);
            spoil(&mut mix);
            let refused = mix.refused().unwrap_or_default();
            assert!(refused.contains(field), "{field}: {refused}");
        }
    }
}
