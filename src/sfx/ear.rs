//! What a loud shot does to the player's own ears: for a moment only the deep notes are left, far
//! off, over a small ringing; the level comes back first, the high notes last. Sound only: the
//! game's crew hear nothing of it.

use bevy::prelude::*;
use bevy_seedling::prelude::{AudioSample, PoolLabel, SamplePlayer};

use super::mix::mix;
use super::output::RATE;
use crate::guns::MuzzleBlast;

/// The one loop of the ringing, which [`super::graph`] lets through as the ear rings.
#[derive(PoolLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Ringing;

/// A peak of `db` (re 20 µPa) arrives at the player's ears.
#[derive(Event)]
pub(super) struct Struck {
    pub(super) db: f32,
}

/// The peak of a shot of `size` at `distance_m` from its muzzle, through `hull_db` of steel.
pub(super) fn peak_db(size: f32, blast: MuzzleBlast, distance_m: f32, hull_db: f32) -> f32 {
    let measured = &mix().ear.peak.0;
    // Resolution: no ear is nearer than this to a muzzle, and the law has no end there.
    let distance_m = distance_m.max(1.0);
    let brake_db = if blast.brake {
        mix().ear.brake_db.0
    } else {
        0.0
    };
    measured.db + brake_db - hull_db
        + 20.0 * (size / measured.size * measured.at_m / distance_m).log10()
}

/// How far the player's ears are shut, from 0 to 1, and what is left of the last strike.
#[derive(Resource, Default, PartialEq, Clone, Copy, Debug)]
pub(super) struct Ear {
    /// Of the level, and of the high notes.
    level: f32,
    highs: f32,
    /// Seconds before they open again.
    shut_s: f32,
    /// The ringing: its strength now and where it is going for `rings_s` more.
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
    /// A weaker strike than the one the ear is still shut by is lost under it. Mended is only what
    /// a hard strike left, so a battle's far guns never keep an ear from opening.
    fn struck(&mut self, db: f32) {
        let law = &mix().ear;
        // Loudness as heard halves with every 10 dB.
        let strike = ((db - law.shuts_at_db.0) / 10.0).exp2().min(1.0);
        if strike > self.level {
            let (stays, longer) = law.stays_shut_s.0;
            self.level = strike;
            self.shut_s = stays + longer * strike;
        }
        self.highs = self.highs.max(strike);
        let ring = strike * strike;
        if ring > self.ring {
            self.ring_to = ring;
            self.rings_s = law.ring_stays_s.0;
        }
    }

    fn after(self, seconds: f32) -> Self {
        let law = &mix().ear;
        let opening = (seconds - self.shut_s).max(0.0);
        let near = |over_s: f32| 1.0 - (-seconds / over_s).exp();
        let ring = if self.rings_s > 0.0 {
            self.ring + (self.ring_to - self.ring) * near(law.ring_rises_s.0)
        } else {
            self.ring * (1.0 - near(law.ring_fades_s.0))
        };
        Self {
            level: (self.level - opening / law.opens_in_s.0).max(0.0),
            highs: (self.highs - opening / law.clears_in_s.0).max(0.0),
            shut_s: (self.shut_s - seconds).max(0.0),
            // Resolution: under a thousandth of its loudest it is far below hearing, and the ear is
            // whole again.
            ring: if self.rings_s > 0.0 || ring > 1e-3 {
                ring
            } else {
                0.0
            },
            ring_to: self.ring_to,
            rings_s: (self.rings_s - seconds).max(0.0),
        }
    }

    pub(super) fn left(&self) -> Left {
        let law = &mix().ear;
        Left {
            world_db: -law.world_drops_db.0 * self.level,
            gun_db: -law.gun_drops_db.0 * self.level,
            dulled: self.highs,
            ringing: law.rings.0 * self.ring,
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Ear>()
        .add_observer(|strike: On<Struck>, mut ear: ResMut<Ear>| ear.struck(strike.db))
        .add_systems(PostStartup, ring)
        // Before the frame's shots, so that one is heard at its full strike.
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
                    share * (turns / rate as f32 * std::f32::consts::TAU).sin()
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

    /// Struck at `db`, then left alone for `seconds`.
    fn struck(ear: Ear, db: f32, seconds: f32) -> Ear {
        let mut ear = ear;
        ear.struck(db);
        let frames = (seconds * 60.0) as usize;
        (0..frames).fold(ear, |ear, _| ear.after(1.0 / 60.0))
    }

    /// A deafened player hears again: the level first, then the high notes, then the ringing ends.
    /// A mutant that never mends leaves them deaf for the match.
    #[test]
    fn an_ear_opens_again() {
        let law = &mix().ear;
        let hardest = law.shuts_at_db.0;
        let shut = struck(Ear::default(), hardest, 0.0);
        assert_eq!((shut.level, shut.highs), (1.0, 1.0));
        let (stays, longer) = law.stays_shut_s.0;
        let opened = stays + longer + law.opens_in_s.0 + 0.1;
        let level_back = struck(Ear::default(), hardest, opened);
        assert!(
            level_back.level == 0.0 && level_back.highs > 0.0,
            "{level_back:?}"
        );
        let whole = struck(Ear::default(), hardest, 60.0);
        assert_eq!((whole.level, whole.highs, whole.ring), (0.0, 0.0, 0.0));
    }

    /// Guns fire somewhere all match. A mutant in which each one starts the wait again keeps the
    /// player deaf for as long as the battle lasts.
    #[test]
    fn far_guns_do_not_keep_an_ear_shut() {
        let law = &mix().ear;
        let mut ear = struck(Ear::default(), law.shuts_at_db.0, 0.0);
        for _ in 0..60 {
            ear = struck(ear, law.shuts_at_db.0 - 40.0, 0.3);
        }
        assert!(ear.level < 0.1 && ear.ring < 0.01, "{ear:?}");
    }

    /// The law players feel: the farther the muzzle, the less it hurts, twice as far 6 dB less; and
    /// a shut hull keeps out what its sheet says.
    #[test]
    fn distance_and_steel_spare_the_ear() {
        let blast = MuzzleBlast::fixture();
        let at = |metres, hull| peak_db(1.0, blast, metres, hull);
        assert!((at(5.0, 0.0) - at(10.0, 0.0) - 6.02).abs() < 0.01);
        assert!((at(5.0, 0.0) - at(5.0, 20.0) - 20.0).abs() < 0.01);
    }
}
