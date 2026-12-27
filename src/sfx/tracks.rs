//! The running gear of the loudest tanks, each heard from its tank: what its belts do and what the
//! ground does under them. One law ([`synth`]) makes both from the belts' speed, the hull's and the
//! ground's paint; the numbers are the mix's.

use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;
use bevy_seedling::prelude::{AudioSample, SpatialBasicNode, SpatialListener3D};
use firewheel::collector::ArcGc;

use super::clips::{Clips, Takes};
use super::graph::{Desk, GOES_ALONG, Stands, stand};
use super::mix::mix;
use crate::ground_field::GroundField;
use crate::ground_types::GroundTypes;
use crate::kind::Kind;
use crate::tank::Controlled;
use crate::track::rig_geom::RoadStation;
use crate::track::side::Side;
use crate::track::sim::TrackDrive;
use crate::unattended::Unattended;
use crate::vfx::ViewRng;

pub(super) mod synth;

use synth::{Ground, Make, Recorded, TracksNode};

/// Resolution: running gears at once, the loudest around the player, a bound on what they cost: at
/// top speed 5 to 6 % of the sound thread's time (MEASURED on hosted machines), and for as long as
/// one that has lost its place fades, a little more.
const LOUDEST: usize = 8;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            // A run nobody sits at has no recordings but silence.
            gather
                .run_if(not(resource_exists::<Bank>))
                .run_if(not(resource_exists::<Unattended>)),
            (fit, follow).chain().run_if(resource_exists::<Bank>),
        )
            .chain(),
    );
}

/// What every running gear is made of. There is none while the recordings load.
#[derive(Resource)]
struct Bank {
    recorded: ArcGc<Recorded>,
    /// In the order of [`GroundField::weights_at`].
    grounds: [Ground; 4],
}

/// Puts the recordings together, once the last of them has loaded.
fn gather(clips: Res<Clips>, samples: Res<Assets<AudioSample>>, mut commands: Commands) {
    let all = |takes: &Takes| -> Option<Vec<_>> {
        (takes.all().iter())
            .map(|clip| Some(samples.get(clip)?.get()))
            .collect()
    };
    let one = |takes: &Takes| Some(samples.get(takes.first())?.get());
    let recorded = || {
        Some(Recorded {
            links: all(&clips.link)?,
            clunks: all(&clips.clunk)?,
            squeaks: all(&clips.squeak)?,
            bumps: all(&clips.bump)?,
            clods: all(&clips.clod)?,
            dirt: one(&clips.ground_dirt)?,
            mud: one(&clips.ground_mud)?,
            rumble: one(&clips.rumble)?,
        })
    };
    let Some(recorded) = recorded() else {
        return; // They still load.
    };
    let softness = GroundTypes::load_shipped();
    commands.insert_resource(Bank {
        recorded: ArcGc::new(recorded),
        grounds: crate::terrain_surface::surface().grounds().map(|name| {
            let print = &softness.get(name).print;
            Ground::named(name, print.softness_mm_per_kpa.value, &mix().tracks)
        }),
    });
}

/// Gives every tank that has come into the match its running gear's nodes. One whose place or speeds
/// the server has not told yet waits for them.
fn fit(
    bank: Res<Bank>,
    desk: Res<Desk>,
    tanks: Query<
        (Entity, &Kind),
        (
            With<GlobalTransform>,
            With<TrackDrive>,
            With<LinearVelocity>,
            Without<Stands<TracksNode>>,
        ),
    >,
    mut rng: ResMut<ViewRng>,
    mut commands: Commands,
) {
    for (tank, kind) in &tanks {
        let rig = kind.running_gear().geometry();
        let make = Make {
            recorded: bank.recorded.clone(),
            pitch_m: rig.pitch,
            links: rig.link_count,
            shoes_kg: (kind.sheet().track.shoes.iter())
                .map(|shoe| shoe.mass.0.0)
                .collect(),
            wheels_m: behind_the_first(rig.stations.get(Side::Left)),
            grounds: bank.grounds,
            seed: u64::from(rng.next_f32().to_bits()),
        };
        // `follow` tells it the rest before it sounds.
        let node = TracksNode {
            make: ArcGc::new(make),
            belts: [0.0; 2],
            rolls: 0.0,
            weights: [0.0; 4],
            own: false,
            heard: false,
        };
        let place = SpatialBasicNode {
            downmix: false,
            ..mix().engine.placed()
        };
        // The middle of the tank, whose tracks are as far to one side as to the other.
        let place = (place, Vec3::ZERO);
        stand(node, tank, place, &desk.tracks, &mut commands);
    }
}

/// How far behind the foremost of one side's road wheels each stands, m, front to rear.
fn behind_the_first(stations: &[RoadStation]) -> Vec<f32> {
    let front = stations[0].centre.z;
    stations
        .iter()
        .map(|wheel| wheel.centre.z - front)
        .collect()
}

/// The [`LOUDEST`] running gears sound as their tanks move, by the view's own clock.
fn follow(
    field: Res<GroundField>,
    ears: Query<&GlobalTransform, With<SpatialListener3D>>,
    tanks: Query<(
        &TrackDrive,
        &LinearVelocity,
        &GlobalTransform,
        &Stands<TracksNode>,
        Has<Controlled>,
    )>,
    mut nodes: Query<&mut TracksNode>,
) {
    let mut loudness = Vec::new();
    for (drive, hull, at, stands, own) in &tanks {
        let mut node = nodes.get_mut(stands.node).expect(GOES_ALONG);
        let [left, right] = drive.sides.map(|side| side.speed);
        node.belts = [left, right];
        // Along the ground, as steep as it is: a hull that drops passes over none. One that turns on
        // the spot goes nowhere, and grinds the ground all the same.
        let along = hull.reject_from_normalized(*at.up());
        node.rolls = along.length().max(0.5 * (left - right).abs());
        node.weights = field.weights_at(at.translation().xz()).to_array();
        node.own = own;
        // Near enough: the mix's levels grow about as the speed, and fall about as the distance.
        let ears = (ears.single()).expect("the player's camera wears the one pair of ears");
        let off_m = at.translation().distance(ears.translation());
        let fastest = left.abs().max(right.abs()).max(node.rolls);
        let loud = fastest / off_m.max(mix().engine.near_m.0.0);
        loudness.push((if own { f32::INFINITY } else { loud }, stands.node));
    }
    loudness.sort_by(|(one, _), (other, _)| other.total_cmp(one));
    for (place, (_, node)) in loudness.into_iter().enumerate() {
        nodes.get_mut(node).expect(GOES_ALONG).heard = place < LOUDEST;
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::super::output::RATE;
    use super::super::studio::{Studio, peak, peaks};
    use super::synth::fixture::{clip, recorded};
    use super::*;
    use crate::battle_mode::Lineup;
    use crate::track::sim::{TankTransmission, TrackDriveSide};

    const SILENCE: f32 = 1e-4;
    /// Seconds for the seat, the limiter and what a tank that has stopped still has to say.
    const SETTLE: f32 = 2.0;

    /// A battle whose links are a tone, and a tank of its first kind at `at`, on the move.
    fn battle(at: Vec3) -> (Studio, Entity) {
        let mut studio = Studio::new(100);
        let ground = Ground::named(
            crate::terrain_surface::surface().grounds()[0],
            0.0,
            &mix().tracks,
        );
        let tone = (0..4800).map(|n| (n as f32 * 0.05).sin()).collect();
        studio.app.insert_resource(Bank {
            recorded: recorded(|recorded| recorded.links = vec![clip(tone)]),
            grounds: [ground; 4],
        });
        (studio.app).insert_resource(GroundField::unpainted(&GroundTypes::load_shipped()));
        studio.app.insert_resource(ViewRng::seeded(7));
        let tank = tank(&mut studio, at);
        (studio, tank)
    }

    fn tank(studio: &mut Studio, at: Vec3) -> Entity {
        let world = studio.app.world_mut();
        let kind = world.resource::<Lineup>().kinds().next().unwrap().share();
        let gearbox = TankTransmission::from_spec(kind.drivetrain().trans());
        let tank = world
            .spawn((
                kind,
                gearbox,
                TrackDrive::default(),
                LinearVelocity::default(),
                Transform::from_translation(at),
            ))
            .id();
        drive(studio, tank, [5.0; 2]);
        tank
    }

    fn drive(studio: &mut Studio, tank: Entity, belts: [f32; 2]) {
        let mut tank = studio.app.world_mut().entity_mut(tank);
        tank.get_mut::<TrackDrive>().unwrap().sides =
            belts.map(|speed| TrackDriveSide { speed, phase: 0.0 });
        tank.get_mut::<LinearVelocity>().unwrap().0 = Vec3::NEG_Z * 0.5 * (belts[0] + belts[1]);
    }

    /// Tracks are heard from their tank for as long as it moves and stands in the battle. Mutants: a
    /// place left at the world's origin, tracks that run on, or without their tank.
    #[test]
    fn tracks_are_heard_from_a_tank_on_the_move() {
        let (mut studio, tank) = battle(Vec3::X * 20.0);
        studio.roll(0.5);
        let [left, right] = peaks(&studio.roll(1.0));
        assert!(right > 1.2 * left && left > SILENCE, "{left}, {right}");
        assert!(!node(&mut studio).own);
        drive(&mut studio, tank, [0.0; 2]);
        studio.roll(SETTLE);
        assert!(peak(&studio.roll(0.5)) < SILENCE);
        drive(&mut studio, tank, [5.0; 2]);
        studio.roll(0.5);
        assert!(peak(&studio.roll(0.5)) > SILENCE);
        studio.app.world_mut().entity_mut(tank).despawn();
        studio.roll(SETTLE);
        assert!(peak(&studio.roll(0.5)) < SILENCE);
    }

    fn node(studio: &mut Studio) -> TracksNode {
        let world = studio.app.world_mut();
        world.query::<&TracksNode>().single(world).unwrap().clone()
    }

    /// The ground is heard as fast as it passes under the tracks, whatever the belts do: one that
    /// spins in mud digs in and does not roll, one that turns on the spot grinds the ground, and one
    /// that drops off a ledge passes over none.
    #[test]
    fn a_tank_rolls_as_the_ground_passes_under_it() {
        let (mut studio, tank) = battle(Vec3::ZERO);
        for (belts, hull, rolls) in [
            ([3.0, 3.0], Vec3::ZERO, 0.0),
            ([2.0, -2.0], Vec3::ZERO, 2.0),
            ([3.0, 3.0], Vec3::NEG_Z * 2.5, 2.5),
            ([0.0, 0.0], Vec3::NEG_Y * 9.0, 0.0),
        ] {
            drive(&mut studio, tank, belts);
            let mut tank = studio.app.world_mut().entity_mut(tank);
            tank.get_mut::<LinearVelocity>().unwrap().0 = hull;
            studio.app.update();
            let node = node(&mut studio);
            assert_eq!((node.belts, node.rolls), (belts, rolls));
        }
    }

    /// Only who sits in a tank feels it shake.
    #[test]
    fn a_tank_is_told_that_the_player_sits_in_it() {
        let (mut studio, tank) = battle(Vec3::ZERO);
        studio.app.world_mut().entity_mut(tank).insert(Controlled);
        studio.app.update();
        assert!(node(&mut studio).own);
    }

    /// Of a battle's tanks the player hears the loudest, and their own even as it pulls away. Mutants:
    /// all of them, the nearest whatever their speed, or their own left out while it stands.
    #[test]
    fn the_loudest_tracks_are_heard() {
        let (mut studio, own) = battle(Vec3::ZERO);
        studio.app.world_mut().entity_mut(own).insert(Controlled);
        drive(&mut studio, own, [0.0; 2]);
        let others: Vec<_> = (1..=LOUDEST)
            .map(|n| tank(&mut studio, Vec3::X * 20.0 * n as f32))
            .collect();
        // A tank has its place from its second frame on.
        studio.app.update();
        let heard = |studio: &mut Studio| -> Vec<bool> {
            studio.app.update();
            let world = studio.app.world();
            (std::iter::once(&own).chain(&others))
                .map(|tank| world.get::<Stands<TracksNode>>(*tank).unwrap().node)
                .map(|node| world.get::<TracksNode>(node).unwrap().heard)
                .collect()
        };
        let but = |unheard: usize| -> Vec<bool> { (0..=LOUDEST).map(|n| n != unheard).collect() };
        assert_eq!(heard(&mut studio), but(LOUDEST));
        drive(&mut studio, others[LOUDEST - 1], [14.0; 2]);
        assert_eq!(heard(&mut studio), but(LOUDEST - 1));
    }

    /// Each recording comes to the sound it is of: swapped, a squeak is a clod. Mutants: two banks
    /// swapped, a take left out.
    #[test]
    fn every_recording_comes_to_its_own_sound() {
        let mut studio = Studio::new(0);
        let world = studio.app.world_mut();
        let mut samples = world.resource_mut::<Assets<AudioSample>>();
        // Each is one number all through: which it is.
        let mut names = Vec::new();
        let clips = Clips::of(|name| {
            names.push(name.to_owned());
            samples.add(AudioSample::new(vec![vec![names.len() as f32]], RATE))
        });
        world.insert_resource(clips);
        world.run_system_once(gather).unwrap();
        let recorded = &world.resource::<Bank>().recorded;
        let one = |clip: &synth::Clip| vec![clip.clone()];
        for (file, takes) in [
            ("link", recorded.links.clone()),
            ("clunk", recorded.clunks.clone()),
            ("squeak", recorded.squeaks.clone()),
            ("bump", recorded.bumps.clone()),
            ("clod", recorded.clods.clone()),
            ("dirt", one(&recorded.dirt)),
            ("mud", one(&recorded.mud)),
            ("rumble", one(&recorded.rumble)),
        ] {
            let heard: Vec<_> = (takes.iter())
                .map(|clip| {
                    let mut first = [0.0];
                    clip.fill_buffers(&mut [&mut first], 0..1, 0);
                    names[first[0] as usize - 1].clone()
                })
                .collect();
            let of_it = |name: &&String| name.trim_end_matches(char::is_numeric) == file;
            let ought: Vec<_> = names.iter().filter(of_it).cloned().collect();
            assert_eq!(heard, ought);
        }
    }

    /// Every shipped kind's wheels stand behind its first, which is where a bump meets them.
    #[test]
    fn the_wheels_follow_the_first() {
        for kind in Lineup::of_every_shipped_kind().kinds() {
            let stations = &kind.running_gear().geometry().stations;
            let wheels = behind_the_first(stations.get(Side::Left));
            assert!(
                wheels[0] == 0.0 && wheels.is_sorted_by(|a, b| a < b),
                "{}: {wheels:?}",
                kind.id()
            );
        }
    }
}
