//! What a loud shot does to the player's own ears: for a moment only the deep notes are left, far
//! off, over a small ringing; the level comes back first, the high notes last. Sound only: the
//! game's crew hear nothing of it.

use bevy::prelude::*;
use bevy_seedling::prelude::{AudioSample, PoolLabel, SamplePlayer};
use firewheel::dsp::volume::amp_to_db;

use super::mix::mix;
use super::output::RATE;
use crate::flow::MatchResourceExt;
use crate::guns::MuzzleBlast;

/// The one loop of the ringing, which [`super::graph`] lets through as the ear rings.
#[derive(PoolLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Ringing;

/// A peak of `db` (re 20 µPa) arrives at the player's ears.
#[derive(Event)]
pub(super) struct Struck {
    pub(super) db: f32,
}

/// The peak of a shot fired `along` its bore at an ear that lies `way` (m) from its muzzle, behind
/// `hull_db` of steel.
pub(super) fn peak_db(blast: MuzzleBlast, along: Dir3, way: Vec3, hull_db: f32) -> f32 {
    let brake_db = if blast.braked() {
        // It throws its gas aside and back, none of it ahead.
        mix().ear.brake_db.0.0 * (1.0 - along.dot(way.normalize_or_zero()).max(0.0))
    } else {
        0.0
    };
    blast_db(blast.energy_j, way.length(), hull_db) + brake_db
}

/// The same of a gun's blast that no brake turns.
pub(super) fn blast_db(energy_j: f32, distance_m: f32, hull_db: f32) -> f32 {
    let law = &mix().ear;
    // Resolution: no ear is nearer than this to a blast, and the law has no end there.
    let distance_m = distance_m.max(1.0);
    let size = (energy_j / law.peak_blast_j.0.0).cbrt();
    law.peak_db.0.0 - hull_db + amp_to_db(size * law.peak_at_m.0.0 / distance_m)
}

/// How far an ear is shut, from 0 to 1, and how long before it starts to open.
#[derive(Default, PartialEq, Clone, Copy, Debug)]
struct Shut {
    by: f32,
    stays_s: f32,
}

impl Shut {
    /// A strike weaker than what is left of the last is lost under it, so that a battle's far guns
    /// never keep an ear from opening.
    fn struck(&mut self, strike: f32) {
        if strike > self.by {
            let (stays, longer) = mix().ear.stays_shut_s.0;
            *self = Self {
                by: strike,
                stays_s: stays.0 + longer.0 * strike,
            };
        }
    }

    fn after(self, seconds: f32, opens_in_s: f32) -> Self {
        let opening = (seconds - self.stays_s).max(0.0);
        Self {
            by: (self.by - opening / opens_in_s).max(0.0),
            stays_s: (self.stays_s - seconds).max(0.0),
        }
    }
}

/// The player's ears, and what is left of the last strikes.
#[derive(Resource, Default, PartialEq, Clone, Copy, Debug)]
pub(super) struct Ear {
    level: Shut,
    highs: Shut,
    /// The ringing: its strength, and what it rises to for `rings_s` more.
    ring: f32,
    ring_to: f32,
    rings_s: f32,
}

/// What the ear leaves of what is heard.
pub(super) struct Left {
    pub(super) world_db: f32,
    pub(super) gun_db: f32,
    /// From 0, every note is let through, to 1, only the deepest.
    pub(super) dulled: f32,
    /// Amplitude.
    pub(super) ringing: f32,
}

impl Ear {
    fn struck(&mut self, db: f32) {
        let law = &mix().ear;
        let harms = ((db - law.harms_from_db.0.0) / law.harms_whole_over_db.0.0).clamp(0.0, 1.0);
        // Loudness as heard halves with every 10 dB.
        let strike = harms * ((db - law.shuts_at_db.0.0) / 10.0).exp2().min(1.0);
        self.level.struck(strike);
        self.highs.struck(strike);
        let ring = strike.powf(law.ring_follows.0.0);
        if ring > self.ring.max(self.ring_to) {
            self.ring_to = ring;
            self.rings_s = law.ring_stays_s.0.0;
        }
    }

    fn after(self, seconds: f32) -> Self {
        let law = &mix().ear;
        let near = |over_s: f32| 1.0 - (-seconds / over_s).exp();
        let rises = self.rings_s > 0.0;
        let ring = if rises {
            self.ring + (self.ring_to - self.ring) * near(law.ring_rises_s.0.0)
        } else {
            self.ring * (1.0 - near(law.ring_fades_s.0.0))
        };
        Self {
            level: self.level.after(seconds, law.opens_in_s.0.0),
            highs: self.highs.after(seconds, law.clears_in_s.0.0),
            // Resolution: under a thousandth of its loudest it is far below hearing, and the ear is
            // whole again.
            ring: if rises || ring > 1e-3 { ring } else { 0.0 },
            ring_to: if rises { self.ring_to } else { 0.0 },
            rings_s: (self.rings_s - seconds).max(0.0),
        }
    }

    pub(super) fn left(&self) -> Left {
        let law = &mix().ear;
        Left {
            world_db: -law.world_drops_db.0.0 * self.level.by,
            gun_db: -law.gun_drops_db.0.0 * self.level.by,
            dulled: self.highs.by,
            ringing: law.rings.0.0 * self.ring,
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_match_resource::<Ear>()
        .add_observer(|strike: On<Struck>, mut ear: ResMut<Ear>| ear.struck(strike.db))
        .add_systems(PostStartup, ring)
        // Before the own gun's shot, so that it is heard at its full strike.
        .add_systems(PreUpdate, mend);
}

fn mend(time: Res<Time>, mut ear: ResMut<Ear>) {
    let mended = ear.after(time.delta_secs());
    ear.set_if_neq(mended);
}

/// The ringing sounds all the time, and is let through as the ear rings. Its notes are whole hertz
/// and its loop a whole second, so its end meets its start.
fn ring(mut samples: ResMut<Assets<AudioSample>>, mut commands: Commands) {
    let rate = RATE.get();
    let wave = (0..rate)
        .map(|sample| {
            (mix().ear.ring_notes_hz.0.iter())
                .map(|&(hz, share)| {
                    // Whole turns first: a single float cannot tell the late samples apart.
                    let turns = (u64::from(sample) * u64::from(hz) % u64::from(rate)) as f32;
                    share.0 * (turns / rate as f32 * std::f32::consts::TAU).sin()
                })
                .sum()
        })
        .collect::<Vec<f32>>();
    let loop_ = samples.add(AudioSample::new(vec![wave], RATE));
    commands.spawn((Ringing, SamplePlayer::new(loop_).looping()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guns::MuzzleShape;

    /// Struck at `db`, then left alone for `seconds`.
    fn struck(ear: Ear, db: f32, seconds: f32) -> Ear {
        let mut ear = ear;
        ear.struck(db);
        let frames = (seconds * 60.0) as usize;
        (0..frames).fold(ear, |ear, _| ear.after(1.0 / 60.0))
    }

    /// A deafened player hears again: the level first, then the high notes, and nothing rings on.
    /// A mutant that never mends leaves them deaf for the match.
    #[test]
    fn an_ear_opens_again() {
        let law = &mix().ear;
        let hardest = law.shuts_at_db.0.0;
        let shut = struck(Ear::default(), hardest, 0.0);
        assert_eq!((shut.level.by, shut.highs.by), (1.0, 1.0));
        let opened = shut.level.stays_s + law.opens_in_s.0.0 + 0.1;
        let level_back = struck(Ear::default(), hardest, opened);
        assert!(
            level_back.level.by == 0.0 && level_back.highs.by > 0.0,
            "{level_back:?}"
        );
        let whole = struck(Ear::default(), hardest, 60.0);
        assert_eq!(
            (whole.level.by, whole.highs.by, whole.ring),
            (0.0, 0.0, 0.0)
        );
    }

    /// Guns fire somewhere all match, at any pace. A mutant in which each one starts a wait again
    /// keeps the player's hearing dull for as long as the battle lasts.
    #[test]
    fn far_guns_do_not_keep_an_ear_shut() {
        let law = &mix().ear;
        let (hardest, faint) = (law.shuts_at_db.0.0, law.harms_from_db.0.0 + 1.0);
        for pace_s in [0.1, 0.3, 0.36, 0.7, 2.0] {
            let mut ear = struck(Ear::default(), hardest, 0.0);
            for _ in 0..(20.0 / pace_s) as usize {
                ear = struck(ear, faint, pace_s);
            }
            let dull = ear.level.by.max(ear.highs.by);
            assert!(dull < 0.1 && ear.ring < 0.01, "every {pace_s} s: {ear:?}");
        }
    }

    /// The high notes come back in their own time: a far gun that finds the level open again leaves
    /// them where they are. A mutant that lets one wait stand for both opens them at once.
    #[test]
    fn a_weaker_strike_leaves_the_high_notes_shut() {
        let law = &mix().ear;
        let hardest = law.shuts_at_db.0.0;
        let (stays, longer) = law.stays_shut_s.0;
        let level_open = stays.0 + longer.0 + law.opens_in_s.0.0 + 0.1;
        let before = struck(Ear::default(), hardest, level_open);
        let after = struck(before, law.harms_from_db.0.0 + 1.0, 0.0);
        assert!(before.level.by == 0.0 && after.level.by > 0.0);
        assert!(before.highs.by > after.level.by, "{before:?}");
        assert_eq!(before.highs, after.highs);
    }

    /// Two guns fire almost together: the louder one's ringing is not cut short by the
    /// other. A mutant that measures a strike against the ringing of the moment fails.
    #[test]
    fn a_weaker_strike_leaves_a_ringing_ear_alone() {
        let hardest = mix().ear.shuts_at_db.0.0;
        let (loud, both) = (
            struck(Ear::default(), hardest, 1.0),
            struck(struck(Ear::default(), hardest, 0.02), hardest - 5.0, 0.98),
        );
        assert!((loud.ring - both.ring).abs() < 0.01, "{loud:?}, {both:?}");
    }

    /// A machine gun may fire all match beside the player's head: a peak that harms no ear dims
    /// nothing, however many come, and harm grows from there, so that a step of the camera never
    /// switches the battle's sound. Mutants: a limit that nobody asks about, one that the ear shuts
    /// at with a jump.
    #[test]
    fn harm_to_an_ear_grows_from_nothing() {
        let unharmed = mix().ear.harms_from_db.0.0;
        let burst = (0..100).fold(Ear::default(), |ear, _| struck(ear, unharmed, 0.07));
        assert_eq!(burst, Ear::default());
        let shut = |over_db| struck(Ear::default(), unharmed + over_db, 0.0).level.by;
        let (little, more) = (shut(0.1), shut(1.0));
        assert!(
            0.0 < little && little < more && more < 0.1,
            "{little}, {more}"
        );
    }

    /// The law players feel: the farther the muzzle, the less it hurts, twice as far 6 dB less; and
    /// a brake is felt beside its gun and behind it, not in front.
    #[test]
    fn distance_spares_the_ear_and_a_brake_does_not() {
        let braked = MuzzleBlast::fixture();
        let bare = MuzzleBlast {
            shape: MuzzleShape::Plain,
            ..braked
        };
        let at = |blast, way| peak_db(blast, Dir3::NEG_Z, way, 0.0);
        let (near, far) = (at(bare, Vec3::X * 5.0), at(bare, Vec3::X * 10.0));
        assert!((near - far - 6.02).abs() < 0.01, "{near}, {far}");
        for (way, share) in [(Vec3::NEG_Z, 0.0), (Vec3::X, 1.0), (Vec3::Z, 1.0)] {
            let adds = at(braked, way * 9.0) - at(bare, way * 9.0);
            assert!(
                (adds - share * mix().ear.brake_db.0.0).abs() < 0.01,
                "{way}"
            );
        }
    }
}
