//! What the sound engine plays into: the machine's sound device, or a silent clock.
//!
//! One of the two always runs. A sound ends because the engine reaches its last sample, so an
//! engine that nothing drives keeps every player it was ever given. The player is shown nothing
//! when the device goes or comes back: the sound itself tells them, and the log has a line for
//! each.
//!
//! The library's own device part (`CpalPlatformPlugin`) is left out: with no device it ends the
//! game, and one that goes can leave it logging without end
//! (`upstream/bevy-seedling-device-loss.md`).

use std::num::NonZeroU32;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use audioadapter_buffers::direct::InterleavedSlice;
use bevy::platform::cell::SyncCell;
use bevy::prelude::*;
use bevy_seedling::SeedlingSystems;
use bevy_seedling::context::{AudioContext, PreStreamRestartEvent, SampleRate, StreamRestartEvent};
use bevy_seedling::platform::{
    cpal::{CpalConfig, CpalStream},
    initialize_stream,
};
use bevy_seedling::prelude::SeedlingStartupSystems;
use firewheel::backend::BackendProcessInfo;
use firewheel::cpal::cpal::{
    default_host,
    traits::{DeviceTrait, HostTrait},
};
use firewheel::node::StreamStatus;
use firewheel::processor::FirewheelProcessor;
use firewheel::{ActivateInfo, FirewheelContext};

use crate::unattended::Unattended;

/// Resolution: the rate asked of the device, the clips' own, so a device that grants it resamples
/// none of them.
const RATE: NonZeroU32 = NonZeroU32::new(48_000).unwrap();
/// Resolution: samples computed at once. 512 is 10.7 ms at [`RATE`], half the library's own block,
/// so a press is heard a block sooner; a device that cannot is given the nearest it can.
const BLOCK: usize = 512;
/// Resolution: how long between two looks for a device. A person who plugs one in waits this long
/// for the sound.
const SEARCH: Duration = Duration::from_secs(1);
/// Resolution: device messages read in a frame. When a Linux sound server dies the same error comes
/// without a pause, so reading "all that wait" never ends (MEASURED).
const MESSAGES: usize = 4;
/// Resolution: a dropped output gives its processor back within a block; past this it never will.
const RELEASE: Duration = Duration::from_secs(2);

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        PostStartup,
        open.in_set(SeedlingStartupSystems::StreamInitialization),
    )
    .add_systems(Last, follow.in_set(SeedlingSystems::PollStream));
}

/// What runs now, from [`open`] on.
#[derive(Resource)]
enum Output {
    Device(SyncCell<CpalStream>),
    /// Nothing is heard. `search` looks for a device; an unattended run has none, so it never opens
    /// one.
    Silent {
        /// Held only to run: dropping it ends its thread.
        _clock: SilentClock,
        search: Option<Search>,
    },
}

/// Off the main thread: some systems take their time to answer.
struct Search(JoinHandle<bool>);

impl Search {
    fn start() -> Self {
        Self(std::thread::spawn(|| {
            std::thread::sleep(SEARCH);
            default_host()
                .default_output_device()
                .is_some_and(|device| device.default_output_config().is_ok())
        }))
    }
}

fn open(world: &mut World) {
    let rate = choose(world, RATE);
    initialize_stream(SampleRate::new(rate), world.commands());
    world.flush();
}

/// Start the device, or the silent clock at `rate` when none opens or nobody sits at this run.
/// Returns the rate the output runs at.
fn choose(world: &mut World, rate: NonZeroU32) -> NonZeroU32 {
    let unattended = world.contains_resource::<Unattended>();
    let mut context = world.resource_mut::<AudioContext>();
    let device = (!unattended).then(|| context.with(open_device));
    if let Some(Ok(stream)) = device {
        let rate = stream.info().sample_rate;
        world.insert_resource(Output::Device(SyncCell::new(stream)));
        return rate;
    }
    let search = device.and_then(Result::err).map(|error| {
        warn!("sound: {error}; silent until a device can be opened");
        Search::start()
    });
    let _clock = SilentClock::start(Driven::start(&mut context, rate));
    world.insert_resource(Output::Silent { _clock, search });
    rate
}

fn open_device(context: &mut FirewheelContext) -> Result<CpalStream, String> {
    release(context);
    let mut config = CpalConfig::default();
    config.output.desired_sample_rate = Some(RATE.get());
    config.output.desired_block_frames = Some(BLOCK as u32);
    CpalStream::new(context, config).map_err(|error| error.to_string())
}

/// Every output starts from here. The update without an output makes the engine forget the last
/// one's block size: a next one with another size would panic on the sound thread (MEASURED).
fn release(context: &mut FirewheelContext) {
    context
        .deactivate_blocking(RELEASE)
        .expect("the last output is dropped, and its processor with it");
    context
        .update()
        .expect("the graph compiled for the last output, and no output's queue can be full");
}

/// Leave a lost device for whatever can be opened now, and the silent clock for a device found.
fn follow(mut output: ResMut<Output>, mut commands: Commands) {
    match &mut *output {
        Output::Device(stream) => {
            let stream = stream.get();
            for message in stream.poll_status().take(MESSAGES) {
                warn!("sound: {message}");
            }
            // The stream's own word, not its clock: a device with a long buffer stands still for
            // seconds and is well (MEASURED).
            if !stream.output_stream_ok() {
                warn!("sound: the device is gone");
                commands.queue(reopen);
            }
        }
        Output::Silent { search, .. } => {
            if let Some(Search(asked)) = search.take_if(|search| search.0.is_finished()) {
                if asked
                    .join()
                    .expect("asking the system for a device never panics")
                {
                    info!("sound: a device is there");
                    commands.queue(reopen);
                } else {
                    *search = Some(Search::start());
                }
            }
        }
    }
}

/// Change outputs under the sounds that play. The silent clock keeps the lost device's rate, so
/// that only a device with another one makes the clips load again.
fn reopen(world: &mut World) {
    world.trigger(PreStreamRestartEvent);
    let last = world
        .remove_resource::<Output>()
        .expect("`follow` read the output this replaces");
    let mut context = world.resource_mut::<AudioContext>();
    context.with(move |_| {
        // Dropping a stream logs every message still waiting, and a dead sound server goes on
        // sending them meanwhile. Unlogged, reading outruns it (MEASURED).
        tracing::subscriber::with_default(tracing::subscriber::NoSubscriber::default(), || {
            drop(last);
        });
    });
    let previous_rate = world.resource::<SampleRate>().get();
    let current_rate = choose(world, previous_rate);
    world.resource::<SampleRate>().set(current_rate);
    world.trigger(StreamRestartEvent {
        previous_rate,
        current_rate,
    });
}

/// The engine with no device under it, computed a block at a time by its owner.
pub(super) struct Driven {
    processor: FirewheelProcessor,
    rate: NonZeroU32,
    blocks: u64,
}

impl Driven {
    const EARS: usize = 2;

    pub(super) fn start(context: &mut AudioContext, rate: NonZeroU32) -> Self {
        let processor = context.with(move |context| {
            release(context);
            context
                .activate(ActivateInfo {
                    sample_rate: rate,
                    max_block_frames: NonZeroU32::new(BLOCK as u32).expect("a block has samples"),
                    num_stream_in_channels: Self::EARS as u32,
                    num_stream_out_channels: Self::EARS as u32,
                    input_to_output_latency_seconds: 0.0,
                })
                .expect("a released engine starts, and `sfx::graph` has no loop")
        });
        Self {
            processor,
            rate,
            blocks: 0,
        }
    }

    /// The sound's own time, from this start.
    fn elapsed(&self) -> Duration {
        Duration::from_secs_f64(self.blocks as f64 * BLOCK as f64 / f64::from(self.rate.get()))
    }

    /// The next block, left and right in turn.
    pub(super) fn block(&mut self) -> [f32; BLOCK * Self::EARS] {
        let unheard = [0.0; BLOCK * Self::EARS];
        let mut heard = [0.0; BLOCK * Self::EARS];
        let sized = "the buffer holds a block for each ear";
        self.processor.process(
            &InterleavedSlice::new(&unheard, Self::EARS, BLOCK).expect(sized),
            &mut InterleavedSlice::new_mut(&mut heard, Self::EARS, BLOCK).expect(sized),
            BackendProcessInfo {
                frames: BLOCK,
                process_timestamp: Some(Instant::now()),
                duration_since_stream_start: self.elapsed(),
                input_stream_status: StreamStatus::empty(),
                output_stream_status: StreamStatus::empty(),
                dropped_frames: 0,
                process_to_playback_delay: None,
            },
        );
        self.blocks += 1;
        heard
    }
}

/// Drives the engine in step with the wall clock and throws the sound away.
struct SilentClock {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl SilentClock {
    fn start(mut driven: Driven) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let thread = std::thread::spawn(move || {
            let began = Instant::now();
            while !stopped.load(Ordering::Relaxed) {
                driven.block();
                std::thread::sleep(driven.elapsed().saturating_sub(began.elapsed()));
            }
        });
        Self {
            stop,
            thread: Some(thread),
        }
    }
}

/// The processor is given back before the next output asks for it.
impl Drop for SilentClock {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            error!("sound: the silent clock had stopped on a panic of its own");
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy_seedling::prelude::{AudioSample, SamplePlayer};

    use super::super::graph;
    use super::*;

    /// The shipped output in a run nobody sits at.
    fn unattended() -> App {
        let mut app = App::new();
        crate::unattended::mount(&mut app);
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            TransformPlugin,
            graph::plugin,
            plugin,
        ))
        .init_resource::<crate::settings::Settings>();
        app.finish();
        app.cleanup();
        app.update();
        app
    }

    /// Captures and frame-cost runs share a machine its owner is working at: such a run never opens
    /// the sound device, and never looks for one. A mutant that tries first fails here on a machine
    /// without a device too, for it goes on looking.
    #[test]
    fn an_unattended_run_never_asks_for_a_device() {
        let app = unattended();
        assert!(matches!(
            app.world().resource::<Output>(),
            Output::Silent { search: None, .. }
        ));
    }

    /// A player pulls their headphones out in a battle: every sound that was playing still ends and
    /// is cleared away, or the pools fill with sounds nobody hears.
    #[test]
    fn a_sound_outlives_the_output_it_began_on() {
        let mut app = unattended();
        let clip = app
            .world_mut()
            .resource_mut::<Assets<AudioSample>>()
            .add(AudioSample::new(vec![vec![0.0f32; 9_600]], RATE));
        let sound = app
            .world_mut()
            .spawn((graph::Hand, SamplePlayer::new(clip)))
            .id();
        app.update();
        reopen(app.world_mut());
        let deadline = Instant::now() + Duration::from_secs(10);
        while app.world().get_entity(sound).is_ok() {
            assert!(Instant::now() < deadline, "the sound never ended");
            std::thread::sleep(Duration::from_millis(5));
            app.update();
        }
    }
}
