//! The player's own turret, by how fast it really turns. [`synth`] is the node and the numbers are
//! the mix's; the design, and why no other tank's is made, is `.agents/docs/design/sound.md`.

use bevy::prelude::*;
use bevy_seedling::prelude::AudioSample;
use firewheel::collector::ArcGc;

use super::clips::{Clips, Takes, to_gather};
use super::graph::Layer;
use super::gun::{Hands, Spot};
use super::hearing::{self, Aboard, GOES_ALONG, Stands, stand};
use super::mix::mix;
use super::places::{self, Heard, Source};
use crate::damage::LaunchedTurret;
use crate::kind::Kind;
use crate::state::AppState;
use crate::tank::{
    Controlled, Rig, ServoIndex, ServoSpec, ServoView, StreamedServoPose, TankServos,
    registered_angle, shortest_angle,
};
use crate::track::sim::EngineRun;

pub(super) mod synth;

use synth::{Make, Recorded, TurretNode};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            gather.run_if(to_gather::<Bank>),
            (
                fit.after(hearing::fit),
                // Nothing turns in a battle that stands still.
                (follow.after(ServoView)).run_if(in_state(AppState::Playing)),
            )
                .chain()
                .run_if(resource_exists::<Bank>),
        )
            .chain(),
    )
    .add_systems(OnExit(AppState::Playing), forget);
}

/// What a turret's sound is made of. There is none while the recordings load.
#[derive(Resource)]
struct Bank(ArcGc<Recorded>);

/// Puts the recordings together, once the last of them has loaded.
fn gather(clips: Res<Clips>, samples: Res<Assets<AudioSample>>, mut commands: Commands) {
    let one = |takes: &Takes| Some(samples.get(takes.first())?.get());
    let recorded = || {
        Some(Recorded {
            electric: one(&clips.traverse_electric)?,
            oil: one(&clips.traverse_oil)?,
            pump: one(&clips.traverse_pump)?,
            teeth: one(&clips.traverse_teeth)?,
            ring: one(&clips.traverse_ring)?,
        })
    };
    let Some(recorded) = recorded() else {
        return; // They still load.
    };
    commands.insert_resource(Bank(ArcGc::new(recorded)));
}

/// A turret as the last picture had it.
#[derive(Component, Default)]
struct Seen {
    /// Radians. None before its first picture, and before the first after a pause.
    angle: Option<f32>,
    /// The fastest it has turned since it set out, degrees/s. None while it stands.
    swings: Option<f32>,
}

/// Where each port of a turret's node is heard from.
pub(super) fn heard() -> [Heard; synth::PORTS] {
    let drive = Heard {
        from: Source::TraverseGear,
        seat: |seat| seat.traverse,
        beside: |seat| seat.exhaust,
        in_the_room: false,
    };
    let ring = Heard {
        from: Source::AllRound,
        seat: |seat| seat.ring,
        ..drive
    };
    [drive, ring]
}

/// Gives the player's tank its turret's node. One whose rig or engine the server has not told yet
/// waits for them, and one without its turret gets none.
fn fit(
    bank: Res<Bank>,
    tanks: Query<
        (Entity, &Kind, &Rig, &Aboard),
        (
            With<Controlled>,
            With<EngineRun>,
            Without<Stands<TurretNode>>,
        ),
    >,
    turrets: Turrets,
    mut commands: Commands,
) {
    for (tank, kind, rig, aboard) in &tanks {
        let Some((servo, _)) = turrets.servo(rig) else {
            continue;
        };
        let engine = &kind.sheet().track.powertrain.transmission.engine;
        let make = Make {
            recorded: bank.0.clone(),
            motor: servo.motor(),
            idle_rpm: engine.idle_rpm.0,
            governed_rpm: engine.governed_rpm.0,
        };
        // `follow` tells it the rest before it sounds.
        let node = TurretNode {
            make: ArcGc::new(make),
            deg_s: 0.0,
            rpm: 0.0,
        };
        stand(node, (tank, aboard), &mut commands);
        commands.entity(tank).insert(Seen::default());
    }
}

/// A turret sounds as it turns, and its gearing knocks as the load comes on its teeth and goes off
/// them.
fn follow(
    time: Res<Time>,
    mut tanks: Query<(
        Entity,
        &Kind,
        &Rig,
        &EngineRun,
        &Stands<TurretNode>,
        &mut Seen,
        Has<Controlled>,
    )>,
    turrets: Turrets,
    mut nodes: Query<&mut TurretNode>,
    mut hands: Hands,
) {
    let passed_s = time.delta_secs();
    if passed_s == 0.0 {
        return; // A capture holds the clock until its tanks are drawn.
    }
    for (tank, kind, rig, run, stands, mut seen, own) in &mut tanks {
        let mut node = nodes.get_mut(stands.node).expect(GOES_ALONG);
        // The player goes over to another tank, or is left without a turret.
        let Some(angle) = turrets.angle(tank, rig).filter(|_| own) else {
            (node.deg_s, *seen) = (0.0, Seen::default());
            continue;
        };
        let Some(was) = seen.angle.replace(angle) else {
            continue;
        };
        let deg_s = shortest_angle(angle - was).abs().to_degrees() / passed_s;
        (node.deg_s, node.rpm) = (deg_s, run.rpm());

        let law = &mix().turret.knocks.0;
        let (stands_under, sets_out_at) = law.between_deg_s;
        let (piece, size) = match seen.swings {
            None if deg_s >= sets_out_at.0 => {
                seen.swings = Some(deg_s);
                (law.sets_out, 1.0)
            }
            Some(fastest) if deg_s < stands_under.0 => {
                seen.swings = None;
                (law.halts, (fastest / law.whole_deg_s.0).min(1.0))
            }
            Some(fastest) => {
                seen.swings = Some(fastest.max(deg_s));
                continue;
            }
            None => continue,
        };
        let knock = hands.voice(Layer::Knock, |clips| &mut clips.traverse_knock, piece, size);
        let gear = Spot {
            on: rig.turret,
            at: places::traverse_gear(kind),
        };
        hands.play_at(knock, gear, mix().engine.placed());
    }
}

/// Ticks go on through a pause: what a turret turns in them was never seen.
fn forget(mut turrets: Query<&mut Seen>) {
    for mut seen in &mut turrets {
        seen.angle = None;
    }
}

/// Where every tank's turret stands, on the authority and on a client.
#[derive(bevy::ecs::system::SystemParam)]
struct Turrets<'w, 's> {
    fixed: Res<'w, Time<Fixed>>,
    servos: Query<'w, 's, (&'static ServoSpec, &'static ServoIndex)>,
    authority: Query<'w, 's, &'static TankServos>,
    streamed: Query<'w, 's, &'static StreamedServoPose>,
    launched: Query<'w, 's, (), With<LaunchedTurret>>,
}

impl Turrets<'_, '_> {
    /// What turns it. In the game's damage model a launched turret takes its servo with it.
    fn servo(&self, rig: &Rig) -> Option<(&ServoSpec, &ServoIndex)> {
        let there = !self.launched.contains(rig.turret);
        there.then(|| (self.servos.get(rig.gunner_yaw)).expect("a rig's gunner turns a servo"))
    }

    /// Radians, as it is drawn in this picture.
    fn angle(&self, tank: Entity, rig: &Rig) -> Option<f32> {
        let slot = self.servo(rig)?.1.0;
        let drawn = Some(self.fixed.overstep_fraction());
        Some(registered_angle(
            tank,
            slot,
            &self.authority,
            &self.streamed,
            drawn,
        ))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::ecs::system::RunSystemOnce;
    use bevy::time::TimeUpdateStrategy;
    use bevy_seedling::prelude::SamplePlayer;

    use super::super::output::{BLOCK, EARS, RATE};
    use super::super::studio::{Studio, built, numbered, peak};
    use super::synth::fixture::{recorded, tone};
    use super::*;
    use crate::kind::shipped_with;
    use crate::sim_tick::SIM_STEP;
    use crate::spec::TankSpec;
    use crate::tank::{Motor, ServoRole, ServoState};
    use crate::track::sim::TankTransmission;

    const SILENCE: f32 = 1e-4;
    const PICTURE_S: f32 = BLOCK as f32 / RATE.get() as f32;

    /// A battle whose turrets are silent but for what `heard` puts in, and a tank that turns its own by
    /// its engine, which stands.
    fn battle(mut studio: Studio, heard: fn(&mut Recorded)) -> (Studio, Entity) {
        fn by_engine(sheet: &TankSpec) -> Option<&ServoSpec> {
            (sheet.servos.values()).find(|servo| {
                servo.role() == ServoRole::Yaw && servo.motor() == Some(Motor::OnTheCrank)
            })
        }
        let world = studio.app.world_mut();
        world.insert_resource(Bank(recorded(heard)));
        let kind = shipped_with("a traverse its engine powers", |sheet| {
            by_engine(sheet).is_some()
        });
        let turret = by_engine(kind.sheet()).unwrap().clone();
        let turned = StreamedServoPose(vec![0.0]);
        let gearbox = TankTransmission::from_spec(kind.drivetrain().trans());
        let run = EngineRun::at_rpm(0);
        let tank = (kind.share(), gearbox, turned, run, Transform::default());
        let tank = world.spawn(tank).id();
        built(world, tank);
        let yaw = world.get::<Rig>(tank).unwrap().gunner_yaw;
        world.entity_mut(yaw).insert((turret, ServoIndex(0)));
        (studio, tank)
    }

    /// `seconds` of its turning at `deg_s`.
    fn turn(studio: &mut Studio, tank: Entity, deg_s: f32, seconds: f32) -> Vec<[f32; EARS]> {
        (0..(seconds / PICTURE_S) as usize)
            .flat_map(|_| {
                let mut tank = studio.app.world_mut().entity_mut(tank);
                let angle = &mut tank.get_mut::<StreamedServoPose>().unwrap().0[0];
                *angle = shortest_angle(*angle + (deg_s * PICTURE_S).to_radians());
                studio.roll(PICTURE_S)
            })
            .collect()
    }

    /// The player takes the tank over, and it has its nodes: from its second frame on.
    fn take_over(studio: &mut Studio, tank: Entity) {
        (studio.app.world_mut().entity_mut(tank)).insert(Controlled);
        turn(studio, tank, 0.0, 0.1);
    }

    /// How loud each knock is that has begun since this was last asked.
    fn knocks(studio: &mut Studio) -> Vec<f32> {
        let world = studio.app.world_mut();
        let mut sounds = world.query::<(Entity, &Layer, &SamplePlayer)>();
        let (knocks, loud): (Vec<_>, Vec<_>) = (sounds.iter(world))
            .filter(|(_, layer, _)| **layer == Layer::Knock)
            .map(|(knock, _, player)| (knock, player.volume.linear()))
            .unzip();
        for knock in knocks {
            world.despawn(knock);
        }
        loud
    }

    /// How fast the one turret's node is told it turns, degrees/s.
    fn told(studio: &mut Studio) -> f32 {
        let world = studio.app.world_mut();
        let mut nodes = world.query::<&TurretNode>();
        nodes.single(world).unwrap().deg_s
    }

    /// The player hears their own turret for as long as it turns, by its true speed, whichever way
    /// round and past straight behind, where its angle starts over. Mutants: another tank's turret,
    /// one that sounds on, a speed below 0, a whole turn heard in one picture.
    #[test]
    fn the_players_turret_is_heard_as_it_turns() {
        let (mut studio, tank) = battle(Studio::new(100), |all| all.teeth = tone());
        assert!(peak(&turn(&mut studio, tank, 90.0, 0.5)) < SILENCE);
        take_over(&mut studio, tank);
        for deg_s in [90.0_f32, -90.0] {
            let mut heard = Vec::new();
            for _ in 0..(3.0 / PICTURE_S) as usize {
                heard.extend(turn(&mut studio, tank, deg_s, PICTURE_S));
                let told = told(&mut studio);
                assert!((told - deg_s.abs()).abs() < 0.1, "{told}");
            }
            let (tenths, _) = heard.as_chunks::<{ RATE.get() as usize / 10 }>();
            assert!(tenths.iter().all(|tenth| peak(tenth) > SILENCE));
        }
        turn(&mut studio, tank, 0.0, 0.5);
        assert!(peak(&turn(&mut studio, tank, 0.0, 0.1)) < SILENCE);
    }

    /// The motor that the sheet names is heard, by the revs of the tank's own engine. Mutants: a
    /// turret whose motor is lost on the way, one that is not told the revs.
    #[test]
    fn the_engine_that_turns_it_is_heard_in_it() {
        let (mut studio, tank) = battle(Studio::new(100), |all| all.oil = tone());
        take_over(&mut studio, tank);
        for (rpm, heard) in [(0, false), (1000, true)] {
            let world = studio.app.world_mut();
            world.entity_mut(tank).insert(EngineRun::at_rpm(rpm));
            turn(&mut studio, tank, 20.0, 0.5);
            let loud = peak(&turn(&mut studio, tank, 20.0, 0.1));
            assert_eq!(loud > SILENCE, heard, "{rpm}: {loud}");
        }
    }

    /// The gearing knocks once as the turret sets out and once as it halts, the harder the faster it
    /// went, and never at the gunner's small corrections. Mutants: a knock a picture, one of a turret
    /// that creeps, another as it slows, a halt by the speed it had last.
    #[test]
    fn a_turret_knocks_as_it_sets_out_and_halts() {
        let (mut studio, tank) = battle(Studio::sounding(100), |_| {});
        take_over(&mut studio, tank);
        let law = &mix().turret.knocks.0;
        let (stands, sets_out) = law.between_deg_s;
        let creeps = 0.5 * (stands.0 + sets_out.0);
        let mut knock = |deg_s| {
            turn(&mut studio, tank, deg_s, 0.1);
            knocks(&mut studio)
        };
        assert!(knock(creeps).is_empty() && knock(0.0).is_empty());
        let halts = [2.0 * sets_out.0, law.whole_deg_s.0].map(|fastest| {
            assert_eq!(knock(fastest).len(), 1);
            assert!(knock(creeps).is_empty());
            let halt = knock(0.0);
            assert_eq!(halt.len(), 1);
            halt[0]
        });
        assert!(halts[0] < halts[1], "{halts:?}");
    }

    /// On the authority a turret goes by the tick and is drawn between two: it sets out once. A mutant
    /// that hears the ticks themselves knocks at each.
    #[test]
    fn a_turret_that_goes_by_the_tick_sets_out_once() {
        let (mut studio, tank) = battle(Studio::sounding(100), |_| {});
        take_over(&mut studio, tank);
        let mut servos = TankServos::for_count(1);
        let mut root = studio.app.world_mut().entity_mut(tank);
        root.remove::<StreamedServoPose>().insert(servos.clone());
        studio
            .app
            .insert_resource(Time::<Fixed>::from_duration(SIM_STEP.timestep))
            .add_systems(FixedUpdate, move |mut tank: Single<&mut TankServos>| {
                let was = servos.states[0].current();
                let now = was + (20.0 * SIM_STEP.dt()).to_radians();
                servos.states[0] = ServoState::test_new(now, was, 0.0);
                **tank = servos.clone();
            });
        studio.roll(0.5);
        assert_eq!(knocks(&mut studio).len(), 1);
    }

    /// A pause, or a clock that is held, says nothing of how fast a turret turns. Mutants: a speed made
    /// of no time, which is no number and never leaves the node; all that turned in a pause heard in
    /// the first picture after it.
    #[test]
    fn a_pause_is_no_swing() {
        let (mut studio, tank) = battle(Studio::sounding(100), |_| {});
        take_over(&mut studio, tank);
        turn(&mut studio, tank, 20.0, 0.1);
        assert_eq!(knocks(&mut studio).len(), 1);
        let clock = |studio: &mut Studio, picture_s| {
            let picture = TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(picture_s));
            studio.app.insert_resource(picture);
        };
        clock(&mut studio, 0.0);
        studio.app.update();
        clock(&mut studio, PICTURE_S);
        let set = |studio: &mut Studio, state| {
            (studio.app.world_mut().resource_mut::<NextState<AppState>>()).set(state);
        };
        set(&mut studio, AppState::Paused);
        turn(&mut studio, tank, 90.0, 0.1);
        set(&mut studio, AppState::Playing);
        for _ in 0..10 {
            turn(&mut studio, tank, 20.0, PICTURE_S);
            let told = told(&mut studio);
            assert!((told - 20.0).abs() < 0.1, "{told}");
        }
        assert!(knocks(&mut studio).is_empty());
    }

    /// In the game's damage model a turret can be launched off its tank, and takes its servo along. It
    /// falls silent and knocks no more, as does the turret of a tank that the player has left. Mutants:
    /// a launched turret that is still asked for its angle, a lost one that sounds on.
    #[test]
    fn a_turret_the_player_has_lost_is_silent() {
        let launch: fn(&mut World, Entity) = |world, tank| {
            let turret = world.get::<Rig>(tank).unwrap().turret;
            let mut turret = world.entity_mut(turret);
            turret.remove::<(ServoIndex, ServoSpec)>();
            turret.insert(LaunchedTurret);
        };
        let leave: fn(&mut World, Entity) = |world, tank| {
            world.entity_mut(tank).remove::<Controlled>();
        };
        for (taken_over, lose) in [(true, launch), (true, leave), (false, launch)] {
            let (mut studio, tank) = battle(Studio::sounding(100), |all| all.teeth = tone());
            if taken_over {
                take_over(&mut studio, tank);
                assert!(peak(&turn(&mut studio, tank, 20.0, 0.3)) > SILENCE);
            }
            lose(studio.app.world_mut(), tank);
            if !taken_over {
                take_over(&mut studio, tank);
            }
            knocks(&mut studio);
            turn(&mut studio, tank, 20.0, 0.5);
            assert!(peak(&turn(&mut studio, tank, 20.0, 0.1)) < SILENCE);
            assert!(knocks(&mut studio).is_empty());
        }
    }

    /// Each recording comes to the sound it is of. A mutant that swaps two fails.
    #[test]
    fn every_recording_comes_to_its_own_sound() {
        let mut studio = Studio::new(0);
        let names = studio.number();
        let world = studio.app.world_mut();
        world.run_system_once(gather).unwrap();
        let recorded = &world.resource::<Bank>().0;
        for (name, clip) in [
            ("electric1", &recorded.electric),
            ("oil1", &recorded.oil),
            ("pump1", &recorded.pump),
            ("teeth1", &recorded.teeth),
            ("ring1", &recorded.ring),
        ] {
            assert_eq!(names[numbered(clip)], name);
        }
    }
}
