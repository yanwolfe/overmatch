//! `assets/sfx.ron`: every level, law and taste of the mix. It names no vehicle.

use std::sync::LazyLock;

use bevy::prelude::FloatExt;
use serde::Deserialize;

use super::breaking::law::BreakingMix;
use super::hearing::{PlacedNode, placed};
use super::output::RATE;
use super::shell_burst::ShellBurstMix;
use super::synth::FASTEST;
use super::tracks::synth::STILL;
use crate::checked::{Amount, Finite, Part, Positive, Share};
use crate::keyed_map::KeyedMap;
use crate::provenance::{Sourced, from_shipped_str};
use crate::sight::SightMode;
use crate::substances::SubstanceRegistry;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Mix {
    pub air_dulls_hz_m: Sourced<Positive>,
    /// How far under the crown of a head its ears are.
    pub ears_under_crown_m: Sourced<Positive>,
    /// Through speakers: 0 is both alike, 1 a sound at the side from one of them only.
    pub panning: Sourced<Share>,
    pub limiter_release_s: Sourced<Positive>,
    pub click_level_db: Sourced<Finite>,
    pub engine: EngineMix,
    pub tracks: TracksMix,
    pub turret: TurretMix,
    pub gun: GunMix,
    pub burst: BurstMix,
    pub breaking: BreakingMix,
    pub shell_burst: ShellBurstMix,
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
    /// Of the way from the idling revs to the governed.
    pub moves_by: Sourced<Positive>,
    pub torque_nm: Sourced<Positive>,
    pub size_grows: Sourced<Positive>,
    pub revs_level: Sourced<(Amount, Amount)>,
    pub notes: Sourced<Notes>,
    pub breath: Sourced<Breath>,
    pub bangs: Sourced<Bangs>,
    pub pipes_ring: Sourced<[(Positive, Positive); 3]>,
    pub torn: Sourced<Torn>,
    pub spits: Sourced<Spits>,
    pub sings: Sourced<Singing>,
    pub fans: Sourced<Blowing>,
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

/// The gears of [`crate::spec::Sings`]: louder as their teeth mesh faster, by that to the power
/// `grows`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Singing {
    pub with_crank: Gear,
    pub with_sprocket: Gear,
    pub grows: Positive,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Gear {
    pub level: Amount,
    /// The teeth a second from which on it is as loud as that.
    pub whole_hz: Positive,
    /// What is left of it with no load on its teeth.
    pub unloaded: Share,
}

/// The cooling fans, whose level is that at the governed revs. The pair of `grows` is of their deep
/// half and of the high one, which is `high` as loud.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Blowing {
    pub level: Amount,
    pub high: Amount,
    pub grows: (Positive, Positive),
}

impl EngineMix {
    /// An engine, the gearbox behind it and the tracks beside it, in the world.
    pub(super) fn placed(&self) -> PlacedNode {
        placed(self.near_m.0.0, self.far_falls.0.0)
    }
}

/// The one law of every running gear ([`super::tracks`]).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TracksMix {
    pub pace: Sourced<Pace>,
    pub hard: Sourced<Hard>,
    pub strays: Sourced<Share>,
    pub links: Sourced<Links>,
    pub heavier: Sourced<Heavier>,
    pub clunks: Sourced<Clunks>,
    pub dry_pins: Sourced<Share>,
    pub squeaks: Sourced<Squeaks>,
    pub bumps: Sourced<Bumps>,
    pub clods: Sourced<Clods>,
    pub beds: Sourced<Beds>,
    /// Each one's Hz and its Q.
    pub hull_notes: Sourced<[(Positive, Positive); 2]>,
    pub hull_note_levels: Sourced<[Amount; 2]>,
    pub kicks: Sourced<Kicks>,
    pub rumble: Sourced<Roar>,
    pub stops: Sourced<Stops>,
    /// By the name a terrain pack gives its ground.
    pub grounds: KeyedMap<Ground>,
}

/// What a level grows by: 1 at `mps`, and with the speed to the power `grows`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Pace {
    pub mps: Positive,
    pub grows: Positive,
}

/// How a ground answers a link, from 0 to 1, by how soft it is: `at` where a track prints 1 mm for
/// every kPa, and less as the softness to the power `falls`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Hard {
    pub at: Positive,
    pub falls: Positive,
}

/// A level that is `least` as the tank begins to roll, gains `gains` for every 1 of the pace, and
/// stops at `most`.
#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub(super) struct Swell {
    pub least: Amount,
    pub gains: Amount,
    pub most: Amount,
}

/// A level that grows as the speed to the power `grows`, from `level` at [`Pace::mps`], up to `most`.
#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub(super) struct Roar {
    pub level: Amount,
    pub grows: Positive,
    pub most: Amount,
}

/// How much is left of a sound of slow going. It rises from `from` at rest to all of it at `whole`,
/// m/s, and falls from `until` to `leaves` of it at `gone_by`. The two may overlap, and then it is
/// never whole.
#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub(super) struct Slow {
    pub from: Share,
    pub whole: Positive,
    pub until: Positive,
    pub gone_by: Positive,
    pub leaves: Share,
}

/// A link laid on the ground.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Links {
    pub level: Swell,
    pub on_soft: Share,
    /// The weakest link's strength, against 1; the share that strike harder still, and by how much.
    pub weakest: Share,
    pub loud: Share,
    pub louder: Amount,
    pub wanders: Part,
}

/// What a shoe's mass does. One of `as_recorded_kg` sounds as deep as the recordings, a heavier one
/// deeper, as its mass to the power `deepens`. Of a belt's shoes the lighter knock softer, as their
/// share of the heaviest's mass to the power `softens`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Heavier {
    pub as_recorded_kg: Positive,
    pub deepens: Amount,
    pub softens: Amount,
}

/// The knock of a link put down slowly: of each under the first of `heard`, m/s, and of none from
/// the second on.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Clunks {
    pub level: Amount,
    pub slow: Slow,
    pub heard: (Positive, Positive),
    pub wanders: Part,
}

/// A dry pin that turns. The pairs are of the deepest pin and of the highest.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Squeaks {
    pub level: (Amount, Amount),
    pub slow: Slow,
    pub speed: (Positive, Positive),
    /// How much of that speed as the belt starts, and how much from `rises_by`, m/s, on.
    pub rises: (Positive, Positive),
    pub rises_by: Positive,
    pub late_s: Amount,
    pub wanders: Part,
}

/// A bump the road wheels run over one after another. The smallest is `least` of the biggest, and
/// the greater `rarer`, the fewer are big.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Bumps {
    pub level: Swell,
    pub least: Share,
    pub rarer: Positive,
    pub later_wheels: Share,
    pub wanders: Part,
}

/// A lump of earth that falls off, up to `late_s` after it was thrown. Its size is as a bump's.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Clods {
    pub level: Swell,
    pub least: Share,
    pub rarer: Positive,
    pub late_s: Amount,
    pub wanders: Part,
}

/// The ground's own sound under the tracks.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Beds {
    pub level: Roar,
    pub swells: Share,
    /// How fast it plays at rest, and how much faster for every m/s.
    pub speed: (Positive, Amount),
}

/// What strikes the hull's notes, against a link of strength 1 on hard ground at the pace's speed.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Kicks {
    pub link_on_soft: Share,
    pub first_wheel: Amount,
    pub last_wheel: Amount,
    pub settling: Amount,
}

/// A tank has stopped once it is slower than `under`, m/s, and has pulled away once it is faster
/// than `over`. A squeak and the hull settling each have a level and a playing speed.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Stops {
    pub under: Positive,
    pub over: Positive,
    pub squeak: (Amount, Positive),
    pub settling: (Amount, Positive),
}

/// What a ground does under the tracks, besides being hard or soft.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Ground {
    /// How many a metre, and how big.
    pub bumps: Sourced<(Amount, Amount)>,
    pub sounds: Sourced<Sounds>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Sounds {
    /// How loud each of the two recorded grounds is on it.
    pub dirt: Amount,
    pub mud: Amount,
    /// Lumps a metre.
    pub clods: Amount,
    pub shakes: Amount,
    /// How many of the dry pins still squeak on it.
    pub squeaks: Share,
}

impl Pace {
    pub(super) fn at(&self, mps: f32) -> f32 {
        (mps / self.mps.0).powf(self.grows.0)
    }
}

impl Hard {
    pub(super) fn of(&self, softness_mm_per_kpa: f32) -> f32 {
        (self.at.0 * softness_mm_per_kpa.powf(-self.falls.0)).min(1.0)
    }
}

impl Swell {
    pub(super) fn at(&self, pace: f32) -> f32 {
        (self.least.0 + self.gains.0 * pace).min(self.most.0)
    }
}

impl Roar {
    pub(super) fn at(&self, mps: f32, pace: &Pace) -> f32 {
        (self.level.0 * (mps / pace.mps.0).powf(self.grows.0)).min(self.most.0)
    }
}

impl Slow {
    pub(super) fn at(&self, mps: f32) -> f32 {
        let comes = self.from.0.lerp(1.0, (mps / self.whole.0).min(1.0));
        let goes = ((mps - self.until.0) / (self.gone_by.0 - self.until.0)).clamp(0.0, 1.0);
        comes * 1.0_f32.lerp(self.leaves.0, goes)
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

/// The one law of every machine gun ([`super::burst`]).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BurstMix {
    pub blast_j: Sourced<Positive>,
    pub bore_m: Sourced<Positive>,
    pub round: Sourced<Piece>,
    pub bolt_back: Sourced<Piece>,
    pub bolt_home: Sourced<Piece>,
    pub belt: Sourced<Piece>,
    pub drum: Sourced<Piece>,
    pub case: Sourced<Piece>,
    pub when: Sourced<Cycle>,
    /// The least and the most.
    pub case_lands_after_s: Sourced<(Amount, Amount)>,
    pub bag_full_by: Sourced<Positive>,
    pub strays_db: Sourced<Strays>,
    pub walk: Sourced<Walk>,
}

/// Moments between two rounds, as shares of the time from one to the next.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Cycle {
    pub bolt_back: Positive,
    pub belt: Positive,
    pub drum: Positive,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Strays {
    pub round: Amount,
    pub action: Amount,
    pub case: Amount,
}

/// How a shot is heard behind its round, by a delay that wanders.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Walk {
    /// At most, by the first machine gun of a tank; each further one walks in as much again behind it.
    pub within_s: Positive,
    /// From one random height to the next, in each of two layers.
    pub turns_s: (Positive, Positive),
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

/// The one law of every turret ([`super::turret`]).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TurretMix {
    pub electric: Sourced<Whirl>,
    pub oil: Sourced<Whirl>,
    /// Its `speed` goes by the crank's, as a share of the governed.
    pub pump: Sourced<Whirl>,
    pub teeth: Sourced<Whirl>,
    pub ring: Sourced<Whirl>,
    pub knocks: Sourced<Knocks>,
}

/// The knock of a turret's gearing.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Knocks {
    /// Degrees/s: slower than the first it stands, and from the second on it has set out.
    pub between_deg_s: (Positive, Positive),
    pub sets_out: Piece,
    /// Its size is the fastest the turret went since it set out, of `whole_deg_s`.
    pub halts: Piece,
    pub whole_deg_s: Positive,
}

/// A loop that sounds as a turret turns.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Whirl {
    /// The turret's speed, degrees/s, from which on it is at its `level`; slower it falls as that speed
    /// to the power `grows`.
    pub whole_deg_s: Positive,
    pub level: Amount,
    pub grows: Positive,
    pub speed: Paces,
}

/// How fast a loop plays at rest, and how much faster for every whole of what it goes by: at most
/// [`FASTEST`] at the first whole.
#[derive(Deserialize)]
#[serde(try_from = "(Positive, Amount)")]
pub(super) struct Paces {
    rests: f32,
    gains: f32,
}

impl TryFrom<(Positive, Amount)> for Paces {
    type Error = String;

    fn try_from((rests, gains): (Positive, Amount)) -> Result<Self, String> {
        let (rests, gains) = (rests.0, gains.0);
        if rests + gains > FASTEST as f32 {
            return Err(format!(
                "a loop plays at most {FASTEST} times as fast as it was made, not {}",
                rests + gains
            ));
        }
        Ok(Self { rests, gains })
    }
}

impl Whirl {
    pub(super) fn loud(&self, deg_s: f32) -> f32 {
        let share = (deg_s / self.whole_deg_s.0).min(1.0);
        self.level.0 * share.powf(self.grows.0)
    }

    /// How fast it plays at `share` of what its `speed` goes by, capped because a late picture makes a
    /// turret jump.
    pub(super) fn pace(&self, share: f32) -> f32 {
        (self.speed.rests + self.speed.gains * share).min(FASTEST as f32)
    }

    /// How fast it plays while the turret turns at `deg_s`, and how loud.
    pub(super) fn at(&self, deg_s: f32) -> (f32, f32) {
        (self.pace(deg_s / self.whole_deg_s.0), self.loud(deg_s))
    }
}

/// What one sound loses on its way to each seat, where it is not its whole layer that does: dB, and
/// the highest note let through in Hz.
#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub(super) struct BySeat {
    outside: (Finite, Positive),
    inside: (Finite, Positive),
}

impl BySeat {
    pub(super) fn of(&self, view: SightMode) -> (f32, f32) {
        let (db, hz) = match view {
            SightMode::ThirdPerson => self.outside,
            SightMode::Gunner => self.inside,
        };
        (db.0, hz.0)
    }
}

/// What each piece loses on its way to a seat: dB, and the highest note let through in Hz.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Seat {
    pub edge: (Finite, Positive),
    pub shot: (Finite, Positive),
    pub land: (Finite, Positive),
    pub own_edge: (Finite, Positive),
    pub own_shot: (Finite, Positive),
    pub own_land: (Finite, Positive),
    pub hull: (Finite, Positive),
    pub run_out: (Finite, Positive),
    pub breech: (Finite, Positive),
    pub case: (Finite, Positive),
    pub round: (Finite, Positive),
    pub own_round: (Finite, Positive),
    pub action: (Finite, Positive),
    pub cases: (Finite, Positive),
    pub gear_change: (Finite, Positive),
    pub loader: (Finite, Positive),
    pub exhaust: (Finite, Positive),
    pub fans: (Finite, Positive),
    /// The gear that sings.
    pub sings: (Finite, Positive),
    /// The engine itself, as its crew hears it.
    pub engine: (Finite, Positive),
    pub weight: (Finite, Positive),
    pub links: (Finite, Positive),
    pub ground: (Finite, Positive),
    pub bumps: (Finite, Positive),
    pub shake: (Finite, Positive),
    pub traverse: (Finite, Positive),
    pub ring: (Finite, Positive),
    pub knock: (Finite, Positive),
    /// All that breaks, each of which has a [`BySeat`] of its own too.
    pub breaking: (Finite, Positive),
    /// The room's answer, whose recording is far louder than what it answers.
    pub room_db: Finite,
}

impl GunMix {
    /// A gun, and what is done at it, in the world.
    pub(super) fn placed(&self) -> PlacedNode {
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
    pub harms_from_db: Sourced<Finite>,
    pub harms_whole_over_db: Sourced<Positive>,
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
        let tracks = &self.tracks;
        let (clunks, squeaks, stops) = (&tracks.clunks.0, &tracks.squeaks.0, &tracks.stops.0);
        let when = &self.burst.when.0;
        let sizes = &self.breaking.sizes.0;
        let (masonry, timber, green) = (&sizes.masonry, &sizes.timber, &sizes.green_timber);
        let [dragged, rolled] = &self.breaking.snaps_by.0;
        let rising = [
            ("engine.pitch", (pitch.true_to, pitch.reaches)),
            ("engine.dies_between", engine.dies_between.0),
            ("engine.torn: from_hz to to_hz", (torn.from_hz, torn.to_hz)),
            (
                "tracks.clunks: until to gone_by",
                (clunks.slow.until, clunks.slow.gone_by),
            ),
            ("tracks.clunks: heard", clunks.heard),
            (
                "tracks.squeaks: until to gone_by",
                (squeaks.slow.until, squeaks.slow.gone_by),
            ),
            ("tracks.stops: under to over", (stops.under, stops.over)),
            (
                "turret.knocks: between_deg_s",
                self.turret.knocks.0.between_deg_s,
            ),
            ("gun.shot_sizes", (small, middle)),
            ("gun.shot_sizes", (middle, big)),
            ("burst.when: bolt_back to belt", (when.bolt_back, when.belt)),
            ("burst.when: bolt_back to drum", (when.bolt_back, when.drum)),
            ("breaking.sizes: masonry", (masonry[0], masonry[1])),
            ("breaking.sizes: masonry", (masonry[1], masonry[2])),
            ("breaking.sizes: timber", (timber[0], timber[1])),
            ("breaking.sizes: green_timber", (green[0], green[1])),
            (
                "breaking.snaps_by: dragged",
                (dragged.least_j, dragged.most_j),
            ),
            ("breaking.snaps_by: rolled", (rolled.least_j, rolled.most_j)),
        ];
        if let Some((field, _)) = rising.iter().find(|(_, (from, to))| from.0 >= to.0) {
            return Some(format!("{field} must rise"));
        }
        if when.belt.0.max(when.drum.0) >= 1.0 {
            return Some(
                "burst.when: a feed moves before the next round, at a share under 1".into(),
            );
        }
        if bangs.uneven.0.0.max(bangs.uneven.1.0) * (1.0 + bangs.pulling_strays.0) > 1.0 {
            return Some(
                "engine.bangs.uneven, with what pulling_strays adds to it, is a share, of 1 at most"
                    .into(),
            );
        }
        if stops.under.0 <= STILL {
            return Some(format!(
                "tracks.stops.under must be over the {STILL} m/s at which a running gear rests"
            ));
        }
        let higher = |(one, other): (Positive, Positive)| one.0.max(other.0);
        let quickest = higher(squeaks.speed) * higher(squeaks.rises) * (1.0 + squeaks.wanders.0);
        for (field, speed) in [
            ("squeaks: speed and what it rises and wanders by", quickest),
            ("stops.squeak", stops.squeak.1.0),
            ("stops.settling", stops.settling.1.0),
            ("beds.speed", tracks.beds.0.speed.0.0),
        ] {
            if speed > FASTEST as f32 {
                return Some(format!(
                    "tracks.{field}: a recording plays at most {FASTEST} times as fast as it was made"
                ));
            }
        }
        for ground in crate::terrain_surface::surface().grounds() {
            if !tracks.grounds.0.contains_key(ground) {
                return Some(format!(
                    "tracks.grounds lacks {ground:?}, which a terrain pack is made of"
                ));
            }
        }
        // What a construction may be made of is what states a mass.
        let substances = SubstanceRegistry::shipped_static();
        for name in substances.keys() {
            let bulk = (substances.get(name).ok()).and_then(|row| row.hard()?.bulk);
            if bulk.is_some() && !self.breaking.stuff.0.contains_key(name) {
                return Some(format!(
                    "breaking.stuff lacks {name:?}, which a construction may be made of"
                ));
            }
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

    /// A loop that would have to play faster than it can stops the loading. A mutant that lets it
    /// through is a turret that keeps one note.
    #[test]
    fn a_loop_plays_no_faster_than_it_can() {
        let paces = |rests, gains| Paces::try_from((checked::of(rests), checked::of(gains)));
        let most = FASTEST as f32;
        assert!(paces(0.5 * most, 0.5 * most).is_ok());
        assert!(paces(0.5 * most, 0.6 * most).is_err());
    }

    /// Numbers that are each good alone and make no sound together are named while loading. Let
    /// through, they are a sound nobody can explain. Mutants: a rule left out, a rule turned round.
    #[test]
    fn a_mix_whose_numbers_do_not_go_together_is_refused() {
        type Spoil = fn(&mut Mix);
        let spoiled: [(&str, Spoil); 27] = [
            ("engine.pitch must rise", |mix| {
                mix.engine.pitch.0.reaches = mix.engine.pitch.0.true_to
            }),
            ("engine.dies_between must rise", |mix| {
                mix.engine.dies_between.0.1 = mix.engine.dies_between.0.0
            }),
            ("engine.torn: from_hz to to_hz must rise", |mix| {
                mix.engine.torn.0.to_hz = mix.engine.torn.0.from_hz
            }),
            ("tracks.clunks: until to gone_by must rise", |mix| {
                let slow = &mut mix.tracks.clunks.0.slow;
                slow.gone_by = slow.until
            }),
            ("tracks.clunks: heard must rise", |mix| {
                let heard = &mut mix.tracks.clunks.0.heard;
                heard.1 = heard.0
            }),
            ("tracks.squeaks: until to gone_by must rise", |mix| {
                let slow = &mut mix.tracks.squeaks.0.slow;
                slow.gone_by = slow.until
            }),
            ("tracks.stops: under to over must rise", |mix| {
                let stops = &mut mix.tracks.stops.0;
                stops.over = stops.under
            }),
            ("tracks.stops.under", |mix| {
                mix.tracks.stops.0.under = checked::of(STILL)
            }),
            ("tracks.squeaks: speed", |mix| {
                mix.tracks.squeaks.0.speed.0 = checked::of(1.1 * FASTEST as f32)
            }),
            ("tracks.stops.squeak", |mix| {
                mix.tracks.stops.0.squeak.1 = checked::of(1.1 * FASTEST as f32)
            }),
            ("tracks.stops.settling", |mix| {
                mix.tracks.stops.0.settling.1 = checked::of(1.1 * FASTEST as f32)
            }),
            ("tracks.beds.speed", |mix| {
                mix.tracks.beds.0.speed.0 = checked::of(1.1 * FASTEST as f32)
            }),
            ("turret.knocks: between_deg_s must rise", |mix| {
                let between = &mut mix.turret.knocks.0.between_deg_s;
                between.1 = between.0
            }),
            ("tracks.grounds lacks", |mix| mix.tracks.grounds.0.clear()),
            ("gun.shot_sizes must rise", |mix| {
                mix.gun.shot_sizes.0.swap(0, 1)
            }),
            ("gun.shot_sizes must rise", |mix| {
                mix.gun.shot_sizes.0.swap(1, 2)
            }),
            ("burst.when: bolt_back to belt must rise", |mix| {
                let when = &mut mix.burst.when.0;
                when.belt = when.bolt_back
            }),
            ("burst.when: bolt_back to drum must rise", |mix| {
                let when = &mut mix.burst.when.0;
                when.drum = when.bolt_back
            }),
            ("burst.when: a feed", |mix| {
                mix.burst.when.0.belt = checked::of(1.0)
            }),
            ("burst.when: a feed", |mix| {
                mix.burst.when.0.drum = checked::of(1.0)
            }),
            ("engine.bangs.uneven", |mix| {
                let bangs = &mut mix.engine.bangs.0;
                bangs.uneven.0 = checked::of(1.1 / (1.0 + bangs.pulling_strays.0))
            }),
            ("breaking.sizes: masonry must rise", |mix| {
                mix.breaking.sizes.0.masonry.swap(1, 2)
            }),
            ("breaking.sizes: timber must rise", |mix| {
                mix.breaking.sizes.0.timber.swap(0, 1)
            }),
            ("breaking.sizes: green_timber must rise", |mix| {
                mix.breaking.sizes.0.green_timber.swap(0, 1)
            }),
            ("breaking.snaps_by: rolled must rise", |mix| {
                let rolled = &mut mix.breaking.snaps_by.0[1];
                rolled.least_j = rolled.most_j
            }),
            ("breaking.stuff lacks", |mix| mix.breaking.stuff.0.clear()),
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
