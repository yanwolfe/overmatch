//! What an engine sounds like. One law makes every engine's sound, its fans and its singing gear
//! ([`Sings`]) included, from how fast it turns, how much it burns ([`EngineRun`]) and how fast its
//! belts run ([`TrackDrive`]), which every client is told of every tank. [`synth`] is the node.
//!
//! A tank brings its engine's node with it and takes it along when it goes, so a stopped engine is a
//! silent node and none is ever started over.

use bevy::prelude::*;
use bevy_seedling::prelude::{AudioSample, SpatialBasicNode};
use firewheel::collector::ArcGc;
use serde::Deserialize;

use super::clips::{CUTS, Clips, Takes};
use super::graph::{Desk, GOES_ALONG, Layer, Stands, stand};
use super::gun::Hands;
use super::mix::mix;
use crate::battle_mode::Lineup;
use crate::kind::Kind;
use crate::sim_tick::SIM_STEP;
use crate::spec::{Fuel, Sings};
use crate::tank::{Controlled, controlled_one};
use crate::track::sim::{EngineRun, TankTransmission, TrackDrive};
use crate::vfx::ViewRng;

pub(super) mod synth;

use synth::{Cut, EngineNode, Fans, Loop, Make, Recorded, Reel, Song, Teeth};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            gather.run_if(resource_exists::<Cuts>),
            (fit, follow).chain().run_if(resource_exists::<Engines>),
        )
            .chain(),
    )
    .add_systems(Update, change_gears);
}

/// The recordings of each kind of engine, and of what goes with any. There are none while they load,
/// and none in a run nobody sits at.
#[derive(Resource)]
struct Engines {
    petrol: ArcGc<Recorded>,
    diesel: ArcGc<Recorded>,
    whine: ArcGc<Song>,
    howl: ArcGc<Song>,
    fans: ArcGc<Fans>,
}

impl Engines {
    fn of(&self, fuel: Fuel) -> &ArcGc<Recorded> {
        match fuel {
            Fuel::Petrol => &self.petrol,
            Fuel::Diesel => &self.diesel,
        }
    }

    fn song(&self, sings: Sings) -> &ArcGc<Song> {
        match sings {
            Sings::WithCrank(_) => &self.whine,
            Sings::WithSprocket(_) => &self.howl,
        }
    }

    fn make(&self, kind: &Kind, seed: u64) -> Make {
        let track = &kind.sheet().track;
        let drive = &track.powertrain.transmission;
        let (spec, sings) = (&drive.engine, drive.sings.0);
        Make {
            recorded: self.of(spec.fuel.0).clone(),
            idle_rpm: spec.idle_rpm.0,
            governed_rpm: spec.governed_rpm.0,
            cylinders: spec.cylinders.0 as usize,
            peak_torque_nm: kind.drivetrain().trans().peak_torque_nm,
            pipe_hz: spec.exhaust.notes_hz.0,
            silenced: spec.exhaust.silenced.0,
            spits: spec.fuel.0 == Fuel::Petrol,
            sings,
            song: self.song(sings).clone(),
            sprocket_m: kind.running_gear().geometry().pitch * track.sprocket.teeth as f32,
            fans: self.fans.clone(),
            seed,
        }
    }
}

/// How the engines' recordings were cut, each kind's in the order of its takes, and what goes with
/// them: `engines.ron` of the sound pack.
#[derive(Resource, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Cuts {
    /// [`Reel::lead`].
    lead: usize,
    petrol_outside: Vec<Cut>,
    petrol_inside: Vec<Cut>,
    diesel_outside: Vec<Cut>,
    diesel_inside: Vec<Cut>,
    whine: Teeth,
    howl: Teeth,
    /// The samples the fans go round in.
    fans: usize,
}

/// Puts the engines' recordings together with their cuts, once the last of them has loaded, and
/// refuses a tank whose wheel outruns its recording.
fn gather(
    cuts: Res<Cuts>,
    clips: Res<Clips>,
    lineup: Res<Lineup>,
    samples: Res<Assets<AudioSample>>,
    mut commands: Commands,
) {
    let petrol = [
        (&clips.petrol_outside, &cuts.petrol_outside),
        (&clips.petrol_inside, &cuts.petrol_inside),
    ];
    let diesel = [
        (&clips.diesel_outside, &cuts.diesel_outside),
        (&clips.diesel_inside, &cuts.diesel_inside),
    ];
    let along = [&clips.gear_whine, &clips.gear_howl, &clips.fans];
    if !(petrol.iter().chain(&diesel))
        .map(|(takes, _)| *takes)
        .chain(along)
        .flat_map(|takes| takes.all())
        .all(|clip| samples.contains(clip))
    {
        return;
    }
    let reel = |clip: &Handle<AudioSample>| Reel {
        lead: cuts.lead,
        sound: samples.get(clip).expect("every one has loaded").get(),
    };
    let loops = |(takes, cut): (&Takes, &Vec<Cut>)| {
        assert_eq!(
            takes.all().len(),
            cut.len(),
            "{CUTS} of the sound pack: a cut for every take"
        );
        (takes.all().iter().zip(cut))
            .map(|(clip, cut)| Loop {
                cut: cut.clone(),
                reel: reel(clip),
            })
            .collect()
    };
    let fits = |refused: Option<String>| {
        if let Some(refused) = refused {
            panic!("{CUTS} of the sound pack: {refused}");
        }
    };
    let recorded = |sides: [(&Takes, &Vec<Cut>); 2]| {
        let [outside, inside] = sides.map(&loops);
        let recorded = Recorded { outside, inside };
        fits(recorded.refused());
        ArcGc::new(recorded)
    };
    let only = |takes: &Takes| {
        let [clip] = takes.all() else {
            panic!(
                "assets/sfx/clips.ron: a gear and the fans have one take each, as {CUTS} has one cut"
            );
        };
        reel(clip)
    };
    let song = |takes: &Takes, cut: Teeth| {
        let song = Song {
            cut,
            reel: only(takes),
        };
        fits(song.refused());
        ArcGc::new(song)
    };
    let fans = Fans {
        samples: cuts.fans,
        reel: only(&clips.fans),
    };
    fits(fans.refused());
    let engines = Engines {
        petrol: recorded(petrol),
        diesel: recorded(diesel),
        whine: song(&clips.gear_whine, cuts.whine),
        howl: song(&clips.gear_howl, cuts.howl),
        fans: ArcGc::new(fans),
    };
    for kind in lineup.kinds() {
        let drive = &kind.sheet().track.powertrain.transmission;
        let (limit, rated) = (drive.engine.crank_limit_rpm.0, drive.engine.rated_rpm.0);
        let top_kmh = drive.gearbox.forward_speeds_kmh.0.last();
        let belt = top_kmh.expect("admission wants a forward gear") / 3.6 * limit / rated;
        let pitch = &mix().engine.pitch.0;
        if let Some(refused) = engines.make(kind, 0).refused(limit, belt, pitch) {
            let file = kind.file();
            panic!("{file}: track.powertrain.transmission.sings: {refused}");
        }
    }
    commands.insert_resource(engines);
    commands.remove_resource::<Cuts>();
}

/// Gives every tank that has come into the match its engine's nodes. One whose place, engine or belts
/// the server has not told yet waits for them.
fn fit(
    engines: Res<Engines>,
    desk: Res<Desk>,
    tanks: Query<
        (Entity, &Kind),
        (
            With<GlobalTransform>,
            With<EngineRun>,
            With<TrackDrive>,
            Without<Stands<EngineNode>>,
        ),
    >,
    mut rng: ResMut<ViewRng>,
    mut commands: Commands,
) {
    for (tank, kind) in &tanks {
        let make = engines.make(kind, u64::from(rng.next_f32().to_bits()));
        // `follow` tells it the rest before it sounds.
        let node = EngineNode {
            make: ArcGc::new(make),
            rpm: 0.0,
            burn: 0.0,
            belt: 0.0,
            own: false,
        };
        let place = SpatialBasicNode {
            // One exhaust takes the bangs of both banks.
            downmix: exhaust_nodes(kind).len() == 1,
            ..mix().engine.placed()
        };
        let place = (place, exhausts(kind));
        stand(node, tank, place, &desk.engines, &mut commands);
    }
}

/// Where a tank's engine is heard from: the middle of the exhausts its sheet names, on the tank.
/// Pipes at both its sides are equally loud, for nothing grows louder within
/// [`super::mix::EngineMix::near_m`].
fn exhausts(kind: &Kind) -> Vec3 {
    let nodes = exhaust_nodes(kind);
    let model = kind.body().geometry();
    // The bake's `L2.SPEC` refuses a name its model lacks.
    let places = (nodes.iter()).map(|name| model.nodes[model.by_name[name]].root_position);
    places.sum::<Vec3>() / nodes.len() as f32
}

fn exhaust_nodes(kind: &Kind) -> &[String] {
    let engine = &kind.sheet().track.powertrain.transmission.engine;
    &engine.exhaust.nodes
}

/// Every engine sounds as its tank runs.
fn follow(
    tanks: Query<(
        &EngineRun,
        &TrackDrive,
        &Stands<EngineNode>,
        Has<Controlled>,
    )>,
    mut engines: Query<&mut EngineNode>,
) {
    for (run, drive, stands, own) in &tanks {
        let mut engine = engines.get_mut(stands.node).expect(GOES_ALONG);
        engine.rpm = run.rpm();
        engine.burn = run.burn();
        let [left, right] = drive.sides.map(|side| side.speed.abs());
        // The faster belt: a turn holds the other back, or drives this one on.
        engine.belt = left.max(right);
        engine.own = own;
    }
}

/// The player's own gearbox takes up the load at the end of a change. Of another's they are told
/// nothing but the revs, which fall with no pull behind them.
fn change_gears(
    tank: Query<(Entity, &Kind, Option<&TankTransmission>), With<Controlled>>,
    // The tank that was between two gears a frame ago.
    mut changing: Local<Option<Entity>>,
    mut hands: Hands,
) {
    let was = changing.take();
    let Some((tank, kind, gearbox)) = controlled_one(tank.single()) else {
        return; // Between two lives.
    };
    let gearbox = gearbox.expect("a tank is claimed once its owner's snapshot has built it whole");
    if gearbox.0.shift_ticks > 0 {
        *changing = Some(tank);
    } else if was == Some(tank) {
        let took = SIM_STEP.dt() * f32::from(kind.drivetrain().trans().shift_ticks.get());
        let law = mix().engine.gear_change.0;
        let clunk = hands.voice(Layer::GearChange, |clips| &mut clips.gear_change, law, took);
        hands.play_aboard(clunk, tank, mix().engine.placed());
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use super::super::output::RATE;
    use super::super::studio::{Studio, peak, peaks};
    use super::synth::fixture::{RPM, fans, loops, song};
    use super::*;
    use crate::sight::SightMode;
    use crate::track::sim::TrackDriveSide;

    /// Seconds for the seat, the limiter and an engine that has stopped to settle.
    const SETTLE: f32 = 1.0;
    const SILENCE: f32 = 1e-4;

    /// A battle whose engines are the fixture's, and a tank of its first kind with its exhausts at
    /// `at`.
    fn battle(at: Vec3, own: bool) -> (Studio, Entity) {
        battle_of(|kind| kind.share(), at, own)
    }

    fn battle_of(kind: fn(&Kind) -> Kind, at: Vec3, own: bool) -> (Studio, Entity) {
        let mut studio = Studio::new(100);
        let recorded = ArcGc::new(Recorded {
            outside: loops(0.2, 0.05),
            inside: loops(0.2, 0.05),
        });
        let silent = ArcGc::new(song(0.0));
        studio.app.insert_resource(Engines {
            petrol: recorded.clone(),
            diesel: recorded,
            whine: silent.clone(),
            howl: silent,
            fans: ArcGc::new(fans(0.0)),
        });
        // The same engine in every battle: no two cylinders bang alike.
        studio.app.insert_resource(ViewRng::seeded(7));
        let world = studio.app.world_mut();
        let kind = kind(world.resource::<Lineup>().kinds().next().unwrap());
        let gearbox = TankTransmission::from_spec(kind.drivetrain().trans());
        let exhausts = exhausts(&kind);
        let tank = (world.spawn((
            kind,
            gearbox,
            EngineRun::at_rpm(RPM[1] as u16),
            TrackDrive::default(),
            Transform::from_translation(at - exhausts),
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
    /// distance by the mix's law. So is their own from outside; while they sit in it, it is around
    /// them. Mutants: the two views swapped, a place left at the world's origin or at the tank's
    /// middle, the library's own fall.
    #[test]
    fn an_engine_has_a_place_but_for_who_sits_in_front_of_it() {
        let near = mix().engine.near_m.0.0;
        // How much more of it the right ear hears, from the player's right and from their left.
        let leans = |own, view| {
            [near, -near].map(|x| {
                let (mut studio, _) = battle(Vec3::X * x, own);
                studio.app.insert_resource(view);
                let [left, right] = heard(&mut studio);
                right / left
            })
        };
        let [right, left] = leans(false, SightMode::ThirdPerson);
        assert!(right > 1.0 && left < 1.0, "{right} and {left}");

        // The player stands at the tank's middle, and its exhausts are to their right.
        let (mut studio, tank) = battle(Vec3::ZERO, false);
        let mut tank = studio.app.world_mut().entity_mut(tank);
        let astern = exhausts(tank.get::<Kind>().unwrap())
            .with_y(0.0)
            .normalize();
        tank.insert(Transform::from_rotation(Quat::from_rotation_arc(
            astern,
            Vec3::X,
        )));
        let [left, right] = heard(&mut studio);
        assert!(right > 1.2 * left, "{right} and {left}");

        let [ahead, farther] = [1.0, 4.0].map(|times| {
            let (mut studio, _) = battle(Vec3::NEG_Z * near * times, false);
            heard(&mut studio)[0]
        });
        let falls = 4.0_f32.powf(mix().engine.far_falls.0.0);
        let fell = ahead / farther;
        assert!((fell / falls - 1.0).abs() < 0.15, "{fell}, not {falls}");

        // Each ear has its own exhaust, so the two differ wherever the tank is.
        let [right, left] = leans(true, SightMode::ThirdPerson);
        assert!(right > 1.2 * left, "{right} and {left}");
        let [right, left] = leans(true, SightMode::Gunner);
        assert!((right / left).ln().abs() < 1e-3, "{right} and {left}");
    }

    /// An author marks each exhaust, and the engine is heard between them. Mutants: one of them left
    /// out, a sum for a middle.
    #[test]
    fn the_exhausts_lie_evenly_about_where_the_engine_is_heard() {
        for kind in Lineup::of_every_shipped_kind().kinds() {
            let model = kind.body().geometry();
            let nodes = exhaust_nodes(kind);
            let off: Vec3 = (nodes.iter())
                .map(|name| model.nodes[model.by_name[name]].root_position - exhausts(kind))
                .sum();
            assert!(off.length() < 1e-4, "{}: {off}", kind.id());
        }
    }

    /// The same tank, but for a wheel of `teeth` that howls by its belts.
    fn howling(kind: &Kind, teeth: u32) -> Kind {
        let mark = |sheet: &mut crate::spec::TankSpec| {
            let wheel = Sings::WithSprocket(NonZeroU32::new(teeth).unwrap());
            sheet.track.powertrain.transmission.sings.0 = wheel;
        };
        kind.retuned(mark)
            .unwrap_or_else(|findings| panic!("{}", crate::bake::render(&findings)))
    }

    /// What a tank's belts do reaches the wheel its sheet names, by its own sprocket, with the engine
    /// at rest. Mutants: belts that are never told, or the slower one, a wheel that goes silent in
    /// reverse, the other wheel's recording, another length of belt to a turn.
    #[test]
    fn a_rolling_tank_howls_by_its_faster_belt() {
        const TEETH: u32 = 400;
        const BELT_MPS: f32 = 3.0;
        for belts in [[1.0, 1.0], [-1.0, -1.0], [1.0, 0.0]] {
            let howls = |kind: &Kind| howling(kind, TEETH);
            let (mut studio, tank) = battle_of(howls, Vec3::NEG_Z * 20.0, false);
            let world = studio.app.world_mut();
            world.resource_mut::<Engines>().howl = ArcGc::new(song(0.2));
            let mut tank = world.entity_mut(tank);
            *tank.get_mut::<EngineRun>().unwrap() = EngineRun::at_rpm(0);
            tank.get_mut::<TrackDrive>().unwrap().sides = belts.map(|share| TrackDriveSide {
                speed: share * BELT_MPS,
                phase: 0.0,
            });
            let kind = tank.get::<Kind>().unwrap();
            let links = kind.sheet().track.sprocket.teeth as f32;
            let turn_m = kind.running_gear().geometry().pitch * links;
            studio.roll(SETTLE);
            let sound = studio.roll(1.0);
            let rises = sound
                .windows(2)
                .filter(|two| two[0][0] < 0.0 && two[1][0] >= 0.0);
            let (heard, meshed) = (rises.count() as f32, TEETH as f32 * BELT_MPS / turn_m);
            assert!(
                (heard / meshed - 1.0).abs() < 0.02,
                "{belts:?}: {heard}, not {meshed}"
            );
        }
    }

    /// A tank with one exhaust sends every bang through it, so both ears hear them all; of two, each
    /// ear has its own. A mutant that always hears two.
    #[test]
    fn one_exhaust_takes_the_bangs_of_both_banks() {
        let differ = |kind: fn(&Kind) -> Kind| {
            let ahead = Vec3::NEG_Z * mix().engine.near_m.0.0;
            let [left, right] = heard(&mut battle_of(kind, ahead, true).0);
            (right / left).ln().abs()
        };
        let two = differ(|kind| kind.share());
        let one = differ(|kind| {
            let mark = |sheet: &mut crate::spec::TankSpec| {
                let engine = &mut sheet.track.powertrain.transmission.engine;
                engine.exhaust.nodes.truncate(1);
            };
            kind.retuned(mark)
                .unwrap_or_else(|findings| panic!("{}", crate::bake::render(&findings)))
        });
        assert!(one < 1e-3 && two > 10.0 * one, "{one} of one, {two} of two");
    }

    /// Each recording reaches the engine it is of, the side it was made from and the revs it was made
    /// at: swapped, a petrol engine sounds like a diesel. The cuts are written as the art
    /// repository's recipe writes them, which no other test reads. Mutants: two of the four sets
    /// swapped, of the recordings or of their cuts, one set used twice, a set in another order, the
    /// whine of a wheel on the crank given to one on the road.
    #[test]
    fn every_recording_comes_to_its_own_engine() {
        let studio = loaded(0, 1);
        let engines = studio.app.world().resource::<Engines>();
        let heard: Vec<f32> = [Fuel::Petrol, Fuel::Diesel]
            .into_iter()
            .flat_map(|fuel| {
                let recorded = engines.of(fuel);
                recorded.outside.iter().chain(&recorded.inside)
            })
            .map(|one| &one.reel.sound)
            .chain([
                &engines.song(Sings::WithCrank(NonZeroU32::MIN)).reel.sound,
                &engines
                    .song(Sings::WithSprocket(NonZeroU32::MIN))
                    .reel
                    .sound,
                &engines.fans.reel.sound,
            ])
            .map(|sound| {
                let mut first = [0.0];
                sound.fill_buffers(&mut [&mut first], 0..1, 0);
                first[0]
            })
            .collect();
        let made: Vec<f32> = (1..=heard.len() as u16).map(f32::from).collect();
        assert_eq!(heard, made);
    }

    /// The pack is made apart from the game: one that does not fit its cuts stops the loading, and
    /// never plays. A mutant that drops what a recording is refused for.
    #[test]
    #[should_panic(expected = "engines.ron of the sound pack: the fans")]
    fn a_recording_that_does_not_fit_its_cut_stops_the_loading() {
        loaded(1, 1);
    }

    /// A tank whose wheel no recording can follow stops the loading, and never holds a wrong note.
    /// Mutants: a tank that is not asked, one asked at its first gear's speed.
    #[test]
    #[should_panic(expected = "track.powertrain.transmission.sings")]
    fn a_wheel_that_outruns_its_recording_stops_the_loading() {
        // Fixture: past the recording at any tank's top speed, and not in its first gear.
        loaded(0, 200);
    }

    /// The engines as the game puts them together from a pack in which each recording is one number
    /// all through: which it is, from 1. The fans' is `short` samples too short, and the battle's one
    /// tank howls by a wheel of `teeth`.
    fn loaded(short: usize, teeth: u32) -> Studio {
        let mut studio = Studio::new(0);
        let world = studio.app.world_mut();
        let first = world.resource::<Lineup>().kinds().next().unwrap();
        let howls = howling(first, teeth);
        world.insert_resource(Lineup::of(&howls));
        let written = "(
            // As make_engines.py writes it.
            lead: 200,
            petrol_outside: [
                (cycles: 3, samples_per_cycle: 9000, pulse: [0.951, 1.049]),
                (cycles: 3, samples_per_cycle: 6000, pulse: [0.951, 1.049]),
            ],
            petrol_inside: [
                (cycles: 4, samples_per_cycle: 9000, pulse: [0.951, 1.049]),
                (cycles: 4, samples_per_cycle: 6000, pulse: [0.951, 1.049]),
            ],
            diesel_outside: [
                (cycles: 5, samples_per_cycle: 9000, pulse: [0.951, 1.049]),
                (cycles: 5, samples_per_cycle: 6000, pulse: [0.951, 1.049]),
            ],
            diesel_inside: [
                (cycles: 6, samples_per_cycle: 9000, pulse: [0.951, 1.049]),
                (cycles: 6, samples_per_cycle: 6000, pulse: [0.951, 1.049]),
            ],
            whine: (teeth: 70, samples_per_tooth: 97),
            howl: (teeth: 80, samples_per_tooth: 200),
            fans: 9000,
        )";
        let cuts: Cuts = ron::de::from_str(written).unwrap();
        let mut samples = world.resource_mut::<Assets<AudioSample>>();
        let mut made = 0.0;
        let mut take = |cut: usize, channels| {
            made += 1.0;
            let sound = vec![vec![made; cut + 2 * cuts.lead]; channels];
            samples.add(AudioSample::new(sound, RATE))
        };
        let mut record = |side: &[Cut]| {
            let lengths = side.iter().map(|cut| cut.cycles * cut.samples_per_cycle);
            Takes::of(lengths.map(|length| take(length as usize, 2)).collect())
        };
        let mut clips = Clips::of(|_| Handle::default());
        clips.petrol_outside = record(&cuts.petrol_outside);
        clips.petrol_inside = record(&cuts.petrol_inside);
        clips.diesel_outside = record(&cuts.diesel_outside);
        clips.diesel_inside = record(&cuts.diesel_inside);
        clips.gear_whine = Takes::of(vec![take(cuts.whine.samples(), 1)]);
        clips.gear_howl = Takes::of(vec![take(cuts.howl.samples(), 1)]);
        clips.fans = Takes::of(vec![take(cuts.fans - short, 2)]);
        world.insert_resource(clips);
        world.insert_resource(cuts);
        studio.app.update();
        studio
    }

    /// What sounds in the player's own tank goes along with it, and is around them once they sit in
    /// it. Mutants: a place that stays where the sound began, a view taken only at its start.
    #[test]
    fn what_sounds_in_a_tank_goes_along_with_it() {
        let mut studio = Studio::sounding(100);
        let world = studio.app.world_mut();
        let kind = world.resource::<Lineup>().kinds().next().unwrap().share();
        let gearbox = TankTransmission::from_spec(kind.drivetrain().trans());
        let at = |x: f32| Transform::from_xyz(x, 0.0, 0.0);
        let tank = world.spawn((kind, gearbox, at(10.0), Controlled)).id();
        for ticks in [9, 0] {
            let mut tank = studio.app.world_mut().entity_mut(tank);
            tank.get_mut::<TankTransmission>().unwrap().0.shift_ticks = ticks;
            studio.roll(0.05);
        }
        // Long enough for the placing node to come to rest, and short of the clunk's own second.
        let mut settled = |change: &dyn Fn(&mut World)| {
            change(studio.app.world_mut());
            studio.roll(0.15);
            peaks(&studio.roll(0.05))
        };
        let [left, right] = settled(&|_| {});
        assert!(right > 1.2 * left, "{left}, {right}");
        let [left, right] = settled(&|world| {
            world.entity_mut(tank).insert(at(-10.0));
        });
        assert!(left > 1.2 * right, "{left}, {right}");
        let [left, right] = settled(&|world| world.insert_resource(SightMode::Gunner));
        assert!(
            left > 0.0 && (left / right - 1.0).abs() < 1e-2,
            "{left}, {right}"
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
        let tank = world
            .spawn((kind, gearbox, GlobalTransform::IDENTITY, Controlled))
            .id();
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
