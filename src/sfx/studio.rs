//! The shipped sound layer with its output driven by hand, so a test hears what a player would.

use std::num::NonZeroU32;
use std::path::Path;
use std::time::{Duration, Instant};

use bevy::platform::cell::SyncCell;
use bevy::prelude::*;
use bevy_seedling::context::{AudioContext, SampleRate};
use bevy_seedling::platform::initialize_stream;
use bevy_seedling::prelude::{AudioSample, SeedlingStartupSystems};

use super::output::Driven;
use crate::settings::{Settings, VolumePercent};

pub(super) const RATE: NonZeroU32 = NonZeroU32::new(48_000).unwrap();

#[derive(Resource)]
struct Tape {
    driven: SyncCell<Driven>,
    heard: Vec<[f32; 2]>,
}

pub(super) struct Studio {
    pub(super) app: App,
}

impl Studio {
    /// The graph as it ships, at `volume` percent, heard from the world's origin facing -Z.
    pub(super) fn new(volume: u16) -> Self {
        Self::reading(&crate::assets::asset_root(), volume)
    }

    /// The same, with its files under `root`.
    pub(super) fn reading(root: &Path, volume: u16) -> Self {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin {
                file_path: root.display().to_string(),
                ..default()
            },
            TransformPlugin,
            super::graph::plugin,
        ))
        .insert_resource(Settings {
            volume: VolumePercent(volume),
            ..default()
        })
        .add_systems(
            PostStartup,
            (|mut context: ResMut<AudioContext>, mut commands: Commands| {
                commands.insert_resource(Tape {
                    driven: SyncCell::new(Driven::start(&mut context, RATE)),
                    heard: Vec::new(),
                });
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

    /// Run game frames and the sound that belongs to them in step; return that sound.
    pub(super) fn roll(&mut self, seconds: f32) -> Vec<[f32; 2]> {
        let world = self.app.world_mut();
        world.resource_mut::<Tape>().heard.clear();
        let samples = (seconds * RATE.get() as f32) as usize;
        while self.app.world().resource::<Tape>().heard.len() < samples {
            self.app.update();
            let mut tape = self.app.world_mut().resource_mut::<Tape>();
            let block = tape.driven.get().block();
            tape.heard.extend(block.as_chunks::<2>().0);
        }
        self.app.world().resource::<Tape>().heard.clone()
    }

    /// Run until the game's own loading gate would let `clips` into play. It panics on a clip that
    /// cannot be read, as the loading screen does.
    pub(super) fn load(&mut self, clips: &[(String, Handle<AudioSample>)]) {
        // Resolution: a stuck load fails here rather than at the CI timeout.
        let deadline = Instant::now() + Duration::from_secs(30);
        let server = self.app.world().resource::<AssetServer>().clone();
        while !(clips.iter())
            .all(|(path, clip)| crate::assets::required_loaded(&server, path, clip.id()))
        {
            assert!(Instant::now() < deadline, "the clips never loaded");
            self.app.update();
            std::thread::sleep(Duration::from_millis(1));
        }
        self.app.update();
    }

    /// A clip `seconds` long: a 400 Hz tone at full scale.
    pub(super) fn tone(&mut self, seconds: f32) -> Handle<AudioSample> {
        let rate = RATE.get() as f32;
        let wave: Vec<f32> = (0..(seconds * rate) as usize)
            .map(|sample| (sample as f32 / rate * 400.0 * std::f32::consts::TAU).sin())
            .collect();
        self.app
            .world_mut()
            .resource_mut::<Assets<AudioSample>>()
            .add(AudioSample::new(vec![wave], RATE))
    }
}

/// The loudest sample in either ear.
pub(super) fn peak(sound: &[[f32; 2]]) -> f32 {
    (sound.iter().flatten()).fold(0.0, |peak, sample| peak.max(sample.abs()))
}
