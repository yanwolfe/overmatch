//! The shipped sound layer with a test for its output, so the test hears what a player would.

use std::time::{Duration, Instant};

use bevy::platform::cell::SyncCell;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_seedling::context::{AudioContext, SampleRate};
use bevy_seedling::platform::initialize_stream;
use bevy_seedling::prelude::{AudioSample, SeedlingStartupSystems};

use super::clips::Clips;
use super::output::{BLOCK, EARS, Engine, RATE};
use super::synth::Clip;
use crate::assets::PresentationLoads;
use crate::battle_mode::Lineup;
use crate::settings::{Settings, VolumePercent};

#[derive(Resource)]
struct Tape(SyncCell<Engine>);

pub(super) struct Studio {
    pub(super) app: App,
}

impl Studio {
    /// The layer as it ships, in a match with every shipped kind on flat ground, at `volume` percent,
    /// heard from the world's origin facing -Z. Nobody sits at a test: its recordings are silence.
    pub(super) fn new(volume: u16) -> Self {
        let mut app = App::new();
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
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            BLOCK as f64 / f64::from(RATE.get()),
        )))
        .init_resource::<crate::command::Bindings>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .add_plugins(super::sounds)
        .add_systems(
            PostStartup,
            (|mut context: ResMut<AudioContext>, mut commands: Commands| {
                commands.insert_resource(Tape(SyncCell::new(Engine::start(&mut context))));
                initialize_stream(SampleRate::new(RATE), commands);
            })
            .in_set(SeedlingStartupSystems::StreamInitialization),
        );
        app.world_mut()
            .spawn((super::listener(), Transform::default()));
        app.finish();
        app.cleanup();
        app.update();
        Self { app }
    }

    /// The same with a tone of a second for each recording.
    pub(super) fn sounding(volume: u16) -> Self {
        let mut studio = Self::new(volume);
        let tone = studio.tone(1.0);
        (studio.app).insert_resource(Clips::of(|_| tone.clone()));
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
            let mut block = [0.0; BLOCK * EARS];
            let mut tape = self.app.world_mut().resource_mut::<Tape>();
            tape.0.get().pull(&mut block);
            heard.extend(block.as_chunks::<EARS>().0);
        }
        heard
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
