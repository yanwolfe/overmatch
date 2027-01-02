//! The shipped sound layer with a test for its output, so the test hears what a player would.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use bevy::platform::cell::SyncCell;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_seedling::context::{AudioContext, SampleRate};
use bevy_seedling::platform::initialize_stream;
use bevy_seedling::prelude::{AudioSample, SeedlingStartupSystems};

use super::clips::{Clips, Takes, Which};
use super::graph::Layer;
use super::output::{BLOCK, EARS, Engine, RATE};
use super::synth::Clip;
use crate::assets::PresentationLoads;
use crate::battle_mode::Lineup;
use crate::kind::Kind;
use crate::settings::{Settings, VolumePercent};
use crate::tank::drawn;

#[derive(Resource)]
struct Tape {
    engine: SyncCell<Engine>,
    /// The next block's end, on the clock that stamps the pictures.
    until: Instant,
}

impl Tape {
    fn pull(&mut self) -> [f32; BLOCK * EARS] {
        let mut block = [0.0; BLOCK * EARS];
        self.engine.get().pull_at(self.until, &mut block);
        self.until += picture();
        block
    }
}

/// A picture lasts one block of sound.
fn picture() -> Duration {
    Duration::from_secs_f64(BLOCK as f64 / f64::from(RATE.get()))
}

/// How many blocks of sound go by under the next picture ([`Studio::hang`]).
#[derive(Resource, Default)]
struct Hangs(usize);

pub(super) struct Studio {
    pub(super) app: App,
    /// The blocks that go by after one picture and the next, in turn: after two for one picture, the
    /// next begins a block later than it is stamped.
    pub(super) blocks: &'static [usize],
    pictures: usize,
}

impl Studio {
    /// The layer as it ships, in a match with every shipped kind on flat ground, at `volume` percent,
    /// heard from the world's origin facing -Z. Nobody sits at a test: its recordings are silence.
    pub(super) fn new(volume: u16) -> Self {
        let mut app = App::new();
        // An hour ahead, both clocks go by blocks and pictures alone: by the wall's, a slow machine
        // would start a sound late.
        let began = Instant::now() + Duration::from_secs(3600);
        app.insert_resource(Time::<Real>::new(began));
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin {
                file_path: crate::assets::asset_root().display().to_string(),
                ..default()
            },
            TransformPlugin,
            bevy::state::app::StatesPlugin,
            crate::flow::in_match_plugin,
        ))
        .insert_resource(crate::unattended::Unattended)
        .insert_state(crate::state::AppState::Playing)
        .init_resource::<crate::sight::SightMode>()
        .init_resource::<crate::WeaponClock>()
        .insert_resource(Lineup::of_every_shipped_kind())
        .insert_resource(super::hill::tests::ground(&[]))
        .insert_resource(Settings {
            volume: VolumePercent(volume),
            ..default()
        })
        .insert_resource(TimeUpdateStrategy::ManualDuration(picture()))
        .init_resource::<crate::command::Bindings>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .add_plugins(super::sounds)
        .init_resource::<Hangs>()
        .add_systems(
            PostUpdate,
            |mut hangs: ResMut<Hangs>, mut tape: ResMut<Tape>| {
                for _ in 0..std::mem::take(&mut hangs.0) {
                    tape.pull();
                }
            },
        )
        .add_systems(
            PostStartup,
            (move |mut context: ResMut<AudioContext>, mut commands: Commands| {
                let mut tape = Tape {
                    engine: SyncCell::new(Engine::start(&mut context)),
                    until: began + picture(),
                };
                // The first picture, stamped one after the beginning, finds a block of its own clock.
                tape.pull();
                commands.insert_resource(tape);
                initialize_stream(SampleRate::new(RATE), commands);
            })
            .in_set(SeedlingStartupSystems::StreamInitialization),
        );
        app.world_mut()
            .spawn((super::listener(), Transform::default()));
        app.finish();
        app.cleanup();
        app.update();
        app.world_mut().resource_mut::<Tape>().pull();
        Self {
            app,
            blocks: &[1],
            pictures: 0,
        }
    }

    /// The same with a tone of a second for each recording.
    pub(super) fn sounding(volume: u16) -> Self {
        let mut studio = Self::new(volume);
        let tone = studio.tone(1.0);
        (studio.app).insert_resource(Clips::of(|_| tone.clone()));
        studio
    }

    /// The same with a tone of `seconds` for the one `kind` of recording, and silence for the others.
    pub(super) fn hearing(kind: Which, seconds: f32) -> Self {
        let mut studio = Self::new(100);
        let tone = studio.tone(seconds);
        let mut clips = (studio.app.world_mut()).resource_mut::<Clips>();
        *kind(&mut clips) = Takes::of(vec![tone]);
        studio
    }

    /// Makes every recording one number all through, which [`numbered`] reads off it: whose it is among
    /// the names this returns.
    pub(super) fn number(&mut self) -> Vec<String> {
        let world = self.app.world_mut();
        let mut samples = world.resource_mut::<Assets<AudioSample>>();
        let mut names = Vec::new();
        let clips = Clips::of(|name| {
            let number = names.len() as f32;
            names.push(name.to_owned());
            samples.add(AudioSample::new(vec![vec![number]], RATE))
        });
        world.insert_resource(clips);
        names
    }

    /// Run game frames and the sound that belongs to them in step; return that sound.
    pub(super) fn roll(&mut self, seconds: f32) -> Vec<[f32; EARS]> {
        let samples = (seconds * RATE.get() as f32) as usize;
        let mut heard = Vec::new();
        while heard.len() < samples {
            self.app.update();
            for _ in 0..self.blocks[self.pictures % self.blocks.len()] {
                let block = self.app.world_mut().resource_mut::<Tape>().pull();
                heard.extend(block.as_chunks::<EARS>().0);
            }
            self.pictures += 1;
        }
        heard
    }

    /// One picture that takes the game so long that `seconds` of sound go by under it.
    pub(super) fn hang(&mut self, seconds: f32) {
        let blocks = (seconds * RATE.get() as f32) as usize / BLOCK;
        self.app.insert_resource(Hangs(blocks));
        self.app.update();
    }

    /// Every layer that has a sound, or one about to start, within `seconds`.
    pub(super) fn layers(&mut self, seconds: f32) -> HashSet<Layer> {
        let mut layers = HashSet::new();
        for _ in 0..(seconds * RATE.get() as f32) as usize / BLOCK {
            self.roll(BLOCK as f32 / RATE.get() as f32);
            let world = self.app.world_mut();
            layers.extend(world.query::<&Layer>().iter(world).copied());
        }
        layers
    }

    /// Run until the game's own loading gate lets it play. The gate panics on a clip that cannot be
    /// read, as the loading screen does.
    pub(super) fn wait(&mut self) {
        // Resolution: a stuck load fails here rather than at the CI timeout.
        let deadline = Instant::now() + Duration::from_secs(30);
        let server = self.app.world().resource::<AssetServer>().clone();
        while !(self.app.world().resource::<PresentationLoads>()).loaded(&server) {
            assert!(Instant::now() < deadline, "the clips never loaded");
            self.app.update();
            std::thread::sleep(Duration::from_millis(1));
        }
        self.app.update();
    }

    /// A clip `seconds` long: a 400 Hz tone at full scale.
    pub(super) fn tone(&mut self, seconds: f32) -> Handle<AudioSample> {
        self.note(400.0, seconds)
    }

    /// The same at `hz`.
    pub(super) fn note(&mut self, hz: f32, seconds: f32) -> Handle<AudioSample> {
        let rate = RATE.get() as f32;
        let wave: Vec<f32> = (0..(seconds * rate) as usize)
            .map(|sample| (sample as f32 / rate * hz * std::f32::consts::TAU).sin())
            .collect();
        self.app
            .world_mut()
            .resource_mut::<Assets<AudioSample>>()
            .add(AudioSample::new(vec![wave], RATE))
    }
}

/// Puts the parts of its kind on a `tank`, at rest, and each goes along with what it is on.
pub(super) fn built(world: &mut World, tank: Entity) {
    let kind = (world.get::<Kind>(tank).expect("a tank is of a kind")).share();
    let (parts, rig) = drawn(world, &kind, Vec3::ZERO);
    let model = kind.body().geometry();
    let stands = |world: &World, part: Entity| *world.get::<GlobalTransform>(part).unwrap();
    for (name, &part) in &parts.0 {
        let on = (model.nodes[model.by_name[name]].parent)
            .and_then(|on| parts.0.get(&model.nodes[on].name));
        let (on, rest) = on.map_or((tank, GlobalTransform::IDENTITY), |&on| {
            (on, stands(world, on))
        });
        let rest = stands(world, part).reparented_to(&rest);
        world.entity_mut(part).insert((rest, ChildOf(on)));
    }
    world.entity_mut(tank).insert((parts, rig));
}

/// See [`Studio::number`].
pub(super) fn numbered(clip: &Clip) -> usize {
    let mut first = [0.0];
    clip.fill_buffers(&mut [&mut first], 0..1, 0);
    first[0] as usize
}

/// The loudest sample in either ear.
pub(super) fn peak(sound: &[[f32; EARS]]) -> f32 {
    let [left, right] = peaks(sound);
    left.max(right)
}

/// The loudest sample in the left ear and in the right.
pub(super) fn peaks(sound: &[[f32; EARS]]) -> [f32; EARS] {
    [0, 1].map(|ear| (sound.iter()).fold(0.0, |peak: f32, sample| peak.max(sample[ear].abs())))
}

/// How much earlier the right ear has a sound than the left, as a share of it: over 0 from the right,
/// under 0 from the left. A head does that to the lowest notes too, which it makes no louder in either.
pub(super) fn leads(sound: &[[f32; EARS]]) -> f32 {
    // Fixture: half a millisecond, within what a head delays.
    let then = &sound[RATE.get() as usize / 2_000..];
    let (mut leads, mut power) = (0.0, f32::MIN_POSITIVE);
    for ([left, right], [left_then, right_then]) in sound.iter().zip(then) {
        leads += right * left_then - left * right_then;
        power += left * left + right * right;
    }
    leads / power
}
