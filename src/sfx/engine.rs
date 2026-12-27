//! What an engine sounds like. One law makes every engine's sound from how fast it turns and how
//! much it burns ([`EngineRun`]), which every client is told of every tank; what differs between
//! tanks is on their sheets, and the numbers of the law are the mix's. [`synth`] is the node.
//!
//! A tank brings its engine's node with it and takes it along when it goes, so a stopped engine is a
//! silent node and none is ever started over.

use bevy::prelude::*;
use bevy_seedling::prelude::{AudioSample, SpatialBasicNode, SpatialListener3D, sample_effects};
use firewheel::collector::ArcGc;
use serde::Deserialize;

use super::clips::{Clips, Takes};
use super::graph::{Desk, Layer, OPEN_HZ, around};
use super::gun::Hands;
use super::mix::mix;
use crate::kind::Kind;
use crate::provenance::from_shipped_str;
use crate::sim_tick::SIM_STEP;
use crate::spec::Fuel;
use crate::tank::{Controlled, controlled_one};
use crate::track::sim::{EngineRun, TankTransmission};
use crate::unattended::Unattended;
use crate::vfx::ViewRng;

pub(super) mod synth;

use synth::{EngineNode, Loop, Make, Recorded};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            gather
                .run_if(not(resource_exists::<Engines>))
                .run_if(not(resource_exists::<Unattended>)),
            (fit, follow).chain().run_if(resource_exists::<Engines>),
        )
            .chain(),
    )
    .add_systems(Update, change_gears);
}

/// The recordings of each kind of engine. There are none while they load, and none in a run nobody
/// sits at.
#[derive(Resource)]
struct Engines {
    petrol: ArcGc<Recorded>,
    diesel: ArcGc<Recorded>,
}

impl Engines {
    fn of(&self, fuel: Fuel) -> &ArcGc<Recorded> {
        match fuel {
            Fuel::Petrol => &self.petrol,
            Fuel::Diesel => &self.diesel,
        }
    }
}

/// `assets/sfx/engines.ron`, in the order of the register's takes.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Facts {
    petrol: Sides,
    diesel: Sides,
}

impl Facts {
    fn shipped() -> Self {
        from_shipped_str(
            "assets/sfx/engines.ron",
            include_str!("../../assets/sfx/engines.ron"),
        )
        .unwrap_or_else(|error| panic!("{error}; fix the engines' facts"))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sides {
    outside: Vec<Cut>,
    inside: Vec<Cut>,
}

/// One loop's facts ([`Loop`]).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cut {
    rpm: f32,
    cycles: u32,
    samples_per_cycle: u32,
    pulse: Vec<f32>,
}

/// Puts the engines' recordings together with their facts, once the last of them has loaded.
fn gather(clips: Res<Clips>, samples: Res<Assets<AudioSample>>, mut commands: Commands) {
    let petrol = [&clips.petrol_outside, &clips.petrol_inside];
    let diesel = [&clips.diesel_outside, &clips.diesel_inside];
    if !(petrol.iter().chain(&diesel))
        .flat_map(|takes| takes.all())
        .all(|clip| samples.contains(clip))
    {
        return;
    }
    let facts = Facts::shipped();
    let loops = |takes: &Takes, cuts: Vec<Cut>| {
        assert_eq!(takes.all().len(), cuts.len(), "{ONE_RUN}");
        (takes.all().iter().zip(cuts))
            .map(|(clip, cut)| Loop {
                rpm: cut.rpm,
                cycles: cut.cycles,
                samples_per_cycle: cut.samples_per_cycle,
                pulse: cut.pulse,
                sound: samples.get(clip).expect("every one has loaded").get(),
            })
            .collect()
    };
    let recorded = |[outside, inside]: [&Takes; 2], sides: Sides| {
        let recorded = Recorded {
            outside: loops(outside, sides.outside),
            inside: loops(inside, sides.inside),
        };
        if let Some(refused) = recorded.refused() {
            panic!("{refused}: {ONE_RUN}");
        }
        ArcGc::new(recorded)
    };
    commands.insert_resource(Engines {
        petrol: recorded(petrol, facts.petrol),
        diesel: recorded(diesel, facts.diesel),
    });
}

const ONE_RUN: &str = "assets/sfx/engines.ron describes other recordings than the pack holds; both \
                       come from one run of the art repository's recipe";

/// The nodes of a tank's engine: what makes its sound, and what places its exhausts in the world.
#[derive(Component)]
struct Fitted {
    engine: Entity,
    place: Entity,
}

/// Gives every tank that has come into the match its engine's nodes.
fn fit(
    engines: Res<Engines>,
    desk: Res<Desk>,
    tanks: Query<(Entity, &Kind, &EngineRun), Without<Fitted>>,
    mut rng: ResMut<ViewRng>,
    mut commands: Commands,
) {
    for (tank, kind, run) in &tanks {
        let spec = &kind.sheet().track.powertrain.transmission.engine;
        let make = Make {
            recorded: engines.of(spec.fuel.0).clone(),
            idle_rpm: spec.idle_rpm.0,
            governed_rpm: spec.governed_rpm.0,
            cylinders: spec.cylinders.0 as usize,
            pipe_hz: spec.exhaust.notes_hz.0,
            bark: spec.exhaust.barks.0,
            spits: spec.fuel.0 == Fuel::Petrol,
            seed: u64::from(rng.next_f32().to_bits()),
        };
        let node = EngineNode {
            make: ArcGc::new(make),
            rpm: run.rpm(),
            burn: run.burn(),
            own: false,
        };
        let [engine, place] = desk.stand(node, &mut commands);
        commands
            .entity(tank)
            .insert(Fitted { engine, place })
            .add_children(&[engine, place]);
    }
}

/// Every engine sounds as its tank runs, the player's own from around them and another's from where
/// it stands.
fn follow(
    ears: Query<&GlobalTransform, With<SpatialListener3D>>,
    tanks: Query<(&EngineRun, &Fitted, &GlobalTransform, Has<Controlled>)>,
    mut engines: Query<&mut EngineNode>,
    mut places: Query<&mut SpatialBasicNode>,
) {
    let stands = "`fit` gave the tank its nodes, and they go with it";
    let ears = (ears.single())
        .expect("the player's camera wears the one pair of ears")
        .translation();
    for (run, fitted, at, own) in &tanks {
        let mut engine = engines.get_mut(fitted.engine).expect(stands);
        engine.rpm = run.rpm();
        engine.burn = run.burn();
        engine.own = own;
        let mut place = places.get_mut(fitted.place).expect(stands);
        place.downmix = !own;
        place.panning_threshold = if own { 0.0 } else { mix().panning.0 };
        let distance_m = at.translation().distance(ears);
        place.muffle_cutoff_hz = (mix().engine.far_dulls_hz_m.0 / distance_m).min(OPEN_HZ);
    }
}

/// The player's own gearbox takes up the load at the end of a change. Of another's they are told
/// nothing but the revs, which fall with no pull behind them.
fn change_gears(
    tank: Query<(Entity, &Kind, &TankTransmission), With<Controlled>>,
    // The tank that was between two gears a frame ago.
    mut changing: Local<Option<Entity>>,
    mut hands: Hands,
) {
    let was = changing.take();
    let Some((tank, kind, gearbox)) = controlled_one(tank.single()) else {
        return; // Between two lives.
    };
    if gearbox.0.shift_ticks > 0 {
        *changing = Some(tank);
    } else if was == Some(tank) {
        let took = SIM_STEP.dt() * f32::from(kind.drivetrain().trans().shift_ticks.get());
        let law = mix().engine.gear_change.0;
        let clunk = hands.voice(Layer::GearChange, |clips| &mut clips.gear_change, law, took);
        hands.play(clunk, sample_effects![around()]);
    }
}

#[cfg(test)]
mod tests {
    use super::super::clips::registered_takes;
    use super::super::studio::{Studio, peak};
    use super::synth::fixture::{RPM, loops};
    use super::*;
    use crate::battle_mode::Lineup;

    /// Seconds for the seat, the limiter and an engine that has stopped to settle.
    const SETTLE: f32 = 1.0;
    const SILENCE: f32 = 1e-4;

    /// A battle whose engines are the fixture's, and a tank of its first kind at `at`.
    fn battle(at: Vec3, own: bool) -> (Studio, Entity) {
        let mut studio = Studio::new(100);
        let recorded = ArcGc::new(Recorded {
            outside: loops(0.2, 0.05),
            inside: loops(0.2, 0.05),
        });
        studio.app.insert_resource(Engines {
            petrol: recorded.clone(),
            diesel: recorded,
        });
        let world = studio.app.world_mut();
        let kind = world.resource::<Lineup>().kinds().next().unwrap().share();
        let tank = (world.spawn((
            kind,
            EngineRun::at_rpm(RPM[1] as u16),
            Transform::from_translation(at),
        )))
        .id();
        if own {
            world.entity_mut(tank).insert(Controlled);
        }
        (studio, tank)
    }

    /// How loud each ear hears it over two seconds.
    fn heard(studio: &mut Studio) -> [f32; 2] {
        studio.roll(SETTLE);
        let sound = studio.roll(2.0);
        [0, 1].map(|ear| {
            let power: f32 = sound.iter().map(|both| both[ear].powi(2)).sum();
            (power / sound.len() as f32).sqrt()
        })
    }

    /// An engine is heard for as long as it turns and its tank stands in the battle, and a stopped
    /// one catches again. Mutants: a node that keeps sounding at rest or without its tank, one that
    /// never wakes.
    #[test]
    fn an_engine_sounds_while_it_turns_and_goes_with_its_tank() {
        let (mut studio, tank) = battle(Vec3::NEG_Z * 20.0, false);
        let turning = |studio: &mut Studio, rpm| {
            let mut tank = studio.app.world_mut().entity_mut(tank);
            *tank.get_mut::<EngineRun>().unwrap() = EngineRun::at_rpm(rpm);
        };
        assert!(heard(&mut studio)[0] > 10.0 * SILENCE);
        turning(&mut studio, 0);
        studio.roll(SETTLE);
        assert!(peak(&studio.roll(0.5)) < SILENCE);
        turning(&mut studio, RPM[0] as u16);
        assert!(heard(&mut studio)[0] > 10.0 * SILENCE);
        studio.app.world_mut().entity_mut(tank).despawn();
        studio.roll(SETTLE);
        assert!(peak(&studio.roll(0.5)) < SILENCE);
    }

    /// The player finds another tank by ear: its engine is at its side of them, and falls with
    /// distance by the mix's law. Their own is around them, wherever they look from. Mutants: the
    /// two forms swapped, a place left at the world's origin, the library's own fall.
    #[test]
    fn anothers_engine_has_a_place_and_the_players_own_has_none() {
        let near = mix().engine.near_m.0;
        let [left, right] = heard(&mut battle(Vec3::X * near, false).0);
        assert!(right > 1.3 * left, "{left} and {right}");

        let [ahead, farther] = [1.0, 4.0].map(|times| {
            let (mut studio, _) = battle(Vec3::NEG_Z * near * times, false);
            heard(&mut studio)[0]
        });
        let falls = 4.0_f32.powf(mix().engine.far_falls.0);
        let fell = ahead / farther;
        assert!((fell / falls - 1.0).abs() < 0.15, "{fell}, not {falls}");

        // Each ear has its own exhaust bank, so the two differ; the place may not move them.
        let [there, opposite] = [near, -near].map(|x| {
            let [left, right] = heard(&mut battle(Vec3::X * x, true).0);
            left / right
        });
        assert!(
            (there / opposite).ln().abs() < 0.05,
            "{there} and {opposite}"
        );
    }

    /// The facts are cut from the same recordings as the register's: another number of them is found
    /// here, before a player's loading screen finds it.
    #[test]
    fn the_shipped_facts_are_of_the_registered_recordings() {
        let facts = Facts::shipped();
        let takes = registered_takes();
        assert_eq!(
            [&facts.petrol, &facts.diesel].map(|sides| (sides.outside.len(), sides.inside.len())),
            [
                (takes.petrol_outside, takes.petrol_inside),
                (takes.diesel_outside, takes.diesel_inside)
            ]
        );
    }

    /// The player learns the gearbox by ear: the clunk comes when the change is over and the engine
    /// pulls again, not before, and a tank that just appeared has changed nothing.
    #[test]
    fn a_gear_change_is_heard_as_it_ends() {
        let mut studio = Studio::sounding(100);
        let world = studio.app.world_mut();
        let kind = world.resource::<Lineup>().kinds().next().unwrap().share();
        let gearbox = TankTransmission::from_spec(kind.drivetrain().trans());
        let tank = world.spawn((kind, gearbox, Controlled)).id();
        let changing = |studio: &mut Studio, ticks| {
            let mut tank = studio.app.world_mut().entity_mut(tank);
            tank.get_mut::<TankTransmission>().unwrap().0.shift_ticks = ticks;
        };
        assert!(peak(&studio.roll(0.5)) < SILENCE, "it changed no gear yet");
        changing(&mut studio, 9);
        assert!(peak(&studio.roll(0.5)) < SILENCE, "it is between two gears");
        changing(&mut studio, 0);
        assert!(peak(&studio.roll(0.5)) > 10.0 * SILENCE);
    }
}
