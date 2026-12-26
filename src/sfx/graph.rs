//! The way every sound takes: its pool, the player's volume, the limiter, the output.
//!
//! The pools stand from `Startup` on. One made by its own first sound would lose that sound's
//! effects.

use bevy::prelude::*;
use bevy_seedling::SeedlingCorePlugin;
use bevy_seedling::prelude::*;
use firewheel::dsp::distance_attenuation::{DistanceAttenuation, DistanceModel};

use super::mix::mix;
use crate::settings::Settings;

/// The player's own hand: heard the same in both ears, wherever the camera is.
#[derive(PoolLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Hand;

/// Weapon reports, each where its gun stood.
#[derive(PoolLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Reports;

/// One loop for each tank with an engine to hear.
#[derive(PoolLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Engines;

/// Resolution: clicks at once. A finger does not get ahead of eight; a ninth ends the oldest.
const HAND: usize = 8;
/// Resolution: reports at once, a bound on what a frame of sound costs. Past it the one that has
/// played longest gives way, by then a tail under all the others.
const REPORTS: usize = 32;
/// Resolution: engine places that stand ready, a full battle's; the pool grows past it by itself,
/// for an engine that found none would stay silent all match.
const ENGINES: usize = 32;
/// Resolution: how far the limiter sees ahead, and so how late every sound is, the player's own
/// click included. The library's own 50 ms is a delay a finger notices.
const LIMITER_ATTACK_S: f32 = 0.005;
/// Resolution: the limiter settles to within 1 % of its ceiling, not onto it (READ in the library);
/// this keeps that rest under full scale.
const LIMITER_HEADROOM: Volume = Volume::Decibels(0.3);

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(SeedlingCorePlugin)
        .insert_resource(AudioGraphTemplate::Empty)
        .add_systems(Startup, build)
        .add_systems(Update, set_volume.run_if(resource_changed::<Settings>));
}

fn build(mut commands: Commands) {
    commands
        .spawn((MainBus, VolumeNode::default()))
        .chain_node((
            LimiterNode::new(LIMITER_ATTACK_S, mix().limiter_release_s.0),
            LimiterConfig {
                headroom: LIMITER_HEADROOM,
                ..default()
            },
        ))
        .connect(AudioGraphOutput);
    commands.spawn((SamplerPool(Hand), PoolSize(HAND..=HAND)));
    commands.spawn((
        SamplerPool(Reports),
        PoolSize(REPORTS..=REPORTS),
        sample_effects![in_the_world()],
    ));
    commands.spawn((
        SamplerPool(Engines),
        PoolSize(ENGINES..=usize::MAX),
        sample_effects![in_the_world()],
    ));
}

/// The one law of distance: in the open, pressure falls as 1/distance.
fn in_the_world() -> SpatialBasicNode {
    SpatialBasicNode {
        panning_threshold: mix().panning.0,
        distance_attenuation: DistanceAttenuation {
            distance_model: DistanceModel::Inverse,
            distance_gain_factor: 1.0,
            reference_distance: mix().authored_level_within_m.0,
            // Off: the library's own takes everything above 20 Hz from a sound 200 m away. What air
            // takes is a law the game does not have yet.
            distance_muffle_factor: 0.0,
            ..default()
        },
        ..default()
    }
}

/// The library's linear volume is itself a slider's scale: it squares it into amplitude, so half
/// way down sounds about half as loud.
fn set_volume(settings: Res<Settings>, mut main: Query<&mut VolumeNode, With<MainBus>>) {
    main.single_mut()
        .expect("`build` spawns the one main volume")
        .volume = Volume::Linear(settings.volume.factor());
}

#[cfg(test)]
mod tests {
    use super::super::studio::{Studio, peak};
    use super::*;
    use crate::settings::VolumePercent;

    /// Seconds a gain needs to settle: past the library's 62 ms smoothing and the limiter's
    /// release.
    const SETTLE: f32 = 1.0;

    fn report(studio: &mut Studio, at: Vec3) {
        let clip = studio.tone(4.0);
        (studio.app.world_mut()).spawn((
            Reports,
            SamplePlayer::new(clip),
            Transform::from_translation(at),
        ));
    }

    /// Players rely on distance to place a gun they hear: twice as far is half the pressure, as far
    /// out as a battle reaches, and it is so from the report's first sample. A mutant that keeps
    /// the library's own muffling fails.
    #[test]
    fn a_report_falls_as_one_over_distance_from_its_first_sample() {
        let near = mix().authored_level_within_m.0;
        let heard = [near, 2.0 * near, 10.0 * near].map(|distance| {
            let mut studio = Studio::new(100);
            report(&mut studio, Vec3::NEG_Z * distance);
            let first = peak(&studio.roll(0.05));
            studio.roll(SETTLE);
            (first, peak(&studio.roll(0.1)))
        });
        let [(_, near), (_, twice), (_, ten)] = heard;
        assert!(near > 0.1, "a report where it is authored is heard: {near}");
        assert!((near / twice - 2.0).abs() < 0.05, "{near} against {twice}");
        assert!((near / ten - 10.0).abs() < 0.3, "{near} against {ten}");
        for (first, settled) in heard {
            assert!(
                (first / settled - 1.0).abs() < 0.1,
                "a report starts at {first} and settles at {settled}"
            );
        }
    }

    /// A platoon firing at once must not clip: the player's device cuts what is over full scale
    /// into noise. A mutant without the limiter, or without its headroom, fails.
    #[test]
    fn a_volley_stays_under_full_scale() {
        let mut studio = Studio::new(100);
        for _ in 0..REPORTS {
            report(&mut studio, Vec3::NEG_Z);
        }
        let loudest = peak(&studio.roll(SETTLE));
        assert!(loudest > 0.5, "the volley is heard: {loudest}");
        assert!(loudest <= 1.0, "the volley peaks at {loudest}");
    }

    /// The setting's ends: 0 is silence, not quiet, for a player who shares a room; and it follows
    /// the setting while the game runs.
    #[test]
    fn volume_zero_is_silence() {
        let mut studio = Studio::new(100);
        report(&mut studio, Vec3::NEG_Z);
        studio.roll(SETTLE);
        assert!(peak(&studio.roll(0.1)) > 0.1);
        studio.app.world_mut().resource_mut::<Settings>().volume = VolumePercent(0);
        studio.roll(SETTLE);
        assert_eq!(peak(&studio.roll(0.1)), 0.0);
    }
}
