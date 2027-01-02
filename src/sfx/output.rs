//! What pulls the sound engine: the machine's sound device, or a silent clock while there is none.
//!
//! The engine runs at one rate and never restarts; whoever pulls it, the next block follows the
//! last. A sound ends because the engine reaches its last sample, so an engine nothing pulls keeps
//! every player it was ever given: the clock stands in whenever no device does. The main thread
//! never opens a device or waits for one.
//!
//! The library's own device part (`CpalPlatformPlugin`) is left out: with no device it ends the
//! game, one that goes can leave it logging without end (`upstream/bevy-seedling-device-loss.md`),
//! and a new one stops the game while it opens and loads every clip again at its rate.

use std::collections::VecDeque;
use std::fmt;
use std::num::NonZeroU32;
use std::sync::{
    Arc, Mutex, MutexGuard,
    atomic::{AtomicBool, Ordering},
};
use std::thread::{JoinHandle, Thread};
use std::time::{Duration, Instant};

use audioadapter_buffers::direct::InterleavedSlice;
use bevy::prelude::*;
use bevy_seedling::context::{AudioContext, SampleRate};
use bevy_seedling::platform::initialize_stream;
use bevy_seedling::prelude::SeedlingStartupSystems;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    BufferSize, ErrorKind, FromSample, I24, SampleFormat, SizedSample, StreamConfig,
    SupportedBufferSize,
};
use firewheel::ActivateInfo;
use firewheel::backend::BackendProcessInfo;
use firewheel::node::StreamStatus;
use firewheel::processor::FirewheelProcessor;
use fixed_resample::{Interleaved, PacketResampler, ResampleQuality, ResamplerConfig};

use crate::settings::SoundDeviceMissing;
use crate::unattended::Unattended;

/// Resolution: the engine's rate, twice what a person hears and what most devices run at.
pub(super) const RATE: NonZeroU32 = NonZeroU32::new(48_000).unwrap();
pub(super) const EARS: usize = 2;
/// Resolution: samples a device asks for at once, where it lets us choose, and the most the engine
/// computes at once. 512 is 10.7 ms, half the library's own block, so a press is heard sooner.
pub(super) const BLOCK: usize = 512;
/// Resolution: samples converted at once for a device with a rate of its own. Such a device hears
/// everything their length (2.7 ms) and the filter's half (2.7 ms) later.
const CONVERTED: usize = 128;
/// Resolution: how long a device may be late before the clock stands in. Longer than any hiccup a
/// listener forgives, and short beside every sound.
const STALL: Duration = Duration::from_millis(250);
/// Resolution: at most one device is opened in this time. A person who plugs one in waits this long
/// for the sound.
const SEARCH: Duration = Duration::from_secs(1);
/// Resolution: how long an open device may take nothing before it is given up for the next. Some
/// systems say nothing when one stops; a wireless one may take seconds to wake.
const DEAD: Duration = Duration::from_secs(5);

pub(super) fn plugin(app: &mut App) {
    if tape::path().is_some() {
        tape::plugin(app);
    } else {
        mount(app, open_device);
    }
}

pub(crate) mod tape {
    use std::io::Write;
    use std::sync::OnceLock;
    use std::sync::atomic::AtomicU64;

    use bevy::platform::cell::SyncCell;

    use super::*;

    static PULLED: AtomicU64 = AtomicU64::new(0);
    static RUNS: AtomicBool = AtomicBool::new(false);

    pub(crate) fn path() -> Option<std::ffi::OsString> {
        std::env::var_os("OVERMATCH_TAPE")
    }

    fn began() -> Instant {
        static BEGAN: OnceLock<Instant> = OnceLock::new();
        *BEGAN.get_or_init(|| Instant::now() + Duration::from_secs(36_000))
    }

    /// The clock of the pictures starts where the sound's stands.
    pub(crate) fn starts() -> Time<Real> {
        RUNS.store(true, Ordering::Relaxed);
        Time::<Real>::new(began() + length(PULLED.load(Ordering::Relaxed), RATE))
    }

    #[derive(Resource)]
    struct Tape {
        engine: SyncCell<Engine>,
        file: std::fs::File,
    }

    pub(super) fn plugin(app: &mut App) {
        app.insert_resource(Time::<Real>::new(began()))
            .init_resource::<SoundDeviceMissing>()
            .add_systems(
                PostStartup,
                (|mut context: ResMut<AudioContext>, mut commands: Commands| {
                    commands.insert_resource(Tape {
                        engine: SyncCell::new(Engine::start(&mut context)),
                        file: std::fs::File::create(path().unwrap()).unwrap(),
                    });
                    initialize_stream(SampleRate::new(RATE), commands);
                })
                .in_set(SeedlingStartupSystems::StreamInitialization),
            )
            .add_systems(Last, pull);
    }

    /// A picture lasts two blocks (step_s 0.0213333).
    fn pull(mut tape: ResMut<Tape>) {
        for _ in 0..2 {
            let mut block = [0.0_f32; BLOCK * EARS];
            let pulled = PULLED.fetch_add(BLOCK as u64, Ordering::Relaxed) + BLOCK as u64;
            tape.engine.get().pull_at(began() + length(pulled, RATE), &mut block);
            if RUNS.load(Ordering::Relaxed) {
                let bytes: Vec<u8> = block.iter().flat_map(|x| x.to_le_bytes()).collect();
                tape.file.write_all(&bytes).unwrap();
            }
        }
    }
}

/// `open` opens a device on the engine it is given; the device plays until its handle, `S`, is
/// dropped. An unattended run never calls it.
fn mount<S: 'static>(
    app: &mut App,
    open: impl FnMut(Shared, Lost) -> Opened<S> + Clone + Send + Sync + 'static,
) {
    let start = move |mut context: ResMut<AudioContext>,
                      unattended: Option<Res<Unattended>>,
                      mut commands: Commands| {
        let engine = Engine::start(&mut context);
        let open = unattended.is_none().then(|| open.clone());
        commands.insert_resource(Output::start(engine, open));
        initialize_stream(SampleRate::new(RATE), commands);
    };
    app.init_resource::<SoundDeviceMissing>()
        .add_systems(
            PostStartup,
            start.in_set(SeedlingStartupSystems::StreamInitialization),
        )
        .add_systems(Last, watch);
}

/// Neither thread ends before the game does.
fn watch(output: Res<Output>, mut missing: ResMut<SoundDeviceMissing>) {
    assert!(
        !std::iter::once(&output.clock)
            .chain(&output.keeper)
            .any(JoinHandle::is_finished),
        "a thread of the sound output ended on the panic logged above"
    );
    missing.set_if_neq(SoundDeviceMissing(
        output.keeper.is_some() && output.unheard.load(Ordering::Relaxed),
    ));
}

/// The engine, computed by whoever pulls it.
pub(super) struct Engine {
    processor: FirewheelProcessor,
    /// Samples computed since the start.
    computed: u64,
    /// What the device took lasts it until then.
    device_until: Instant,
}

impl Engine {
    pub(super) fn start(context: &mut AudioContext) -> Self {
        let processor = context.with(|context| {
            context
                .activate(ActivateInfo {
                    sample_rate: RATE,
                    max_block_frames: NonZeroU32::new(BLOCK as u32).expect("a block has samples"),
                    num_stream_in_channels: 0,
                    num_stream_out_channels: EARS as u32,
                    input_to_output_latency_seconds: 0.0,
                })
                .expect("the engine is started once, and `sfx::graph` has no loop")
        });
        Self {
            processor,
            computed: 0,
            device_until: Instant::now(),
        }
    }

    /// Fill `heard` with what comes next, left and right in turn.
    pub(super) fn pull(&mut self, heard: &mut [f32]) {
        self.pull_at(Instant::now(), heard);
    }

    /// The same, stamped `now`: from there the library's clock runs on by the wall's.
    pub(super) fn pull_at(&mut self, now: Instant, heard: &mut [f32]) {
        let frames = heard.len() / EARS;
        self.processor.process(
            &InterleavedSlice::new(&[], 0, frames).expect("no channel needs no sample"),
            &mut InterleavedSlice::new_mut(heard, EARS, frames)
                .expect("a frame is a sample for each ear"),
            BackendProcessInfo {
                frames,
                process_timestamp: Some(now),
                duration_since_stream_start: length(self.computed, RATE),
                input_stream_status: StreamStatus::empty(),
                output_stream_status: StreamStatus::empty(),
                dropped_frames: 0,
                process_to_playback_delay: None,
            },
        );
        self.computed += frames as u64;
    }
}

fn length(frames: u64, rate: NonZeroU32) -> Duration {
    Duration::from_secs_f64(frames as f64 / f64::from(rate.get()))
}

/// The engine between its threads. `None` once the game is over: the library waits for its
/// processor before it goes.
#[derive(Clone)]
struct Shared(Arc<Mutex<Option<Engine>>>);

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Option<Engine>> {
        (self.0.lock()).expect("a thread that panics with the engine in hand ends the game")
    }

    fn over(&self) -> bool {
        self.lock().is_none()
    }
}

#[derive(Resource)]
struct Output {
    engine: Shared,
    clock: JoinHandle<()>,
    /// Opens a device, and the next one when it goes. An unattended run has none.
    keeper: Option<JoinHandle<()>>,
    /// The clock stands in.
    unheard: Arc<AtomicBool>,
}

impl Output {
    fn start<S>(
        engine: Engine,
        open: Option<impl FnMut(Shared, Lost) -> Opened<S> + Send + 'static>,
    ) -> Self {
        let engine = Shared(Arc::new(Mutex::new(Some(engine))));
        let unheard = Arc::new(AtomicBool::new(false));
        let keeper = open.map(|open| {
            let engine = engine.clone();
            std::thread::spawn(move || keep_a_device(&engine, open))
        });
        let clock = std::thread::spawn({
            let (engine, unheard) = (engine.clone(), unheard.clone());
            move || stand_in(&engine, &unheard)
        });
        Self {
            engine,
            clock,
            keeper,
            unheard,
        }
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        // A poisoned engine is already ending the game.
        if let Ok(mut engine) = self.engine.0.lock() {
            *engine = None;
        }
        for thread in std::iter::once(&self.clock).chain(&self.keeper) {
            thread.thread().unpark();
        }
    }
}

/// The silent clock: compute, in step with the wall clock, what no device takes, and throw it away.
fn stand_in(engine: &Shared, unheard: &AtomicBool) {
    let mut due = Instant::now();
    loop {
        let now = Instant::now();
        let wait = {
            let mut engine = engine.lock();
            let Some(engine) = engine.as_mut() else {
                return;
            };
            let turn = engine.device_until + STALL;
            unheard.store(now >= turn, Ordering::Relaxed);
            if now < turn {
                turn - now
            } else {
                // The time a device had, or the machine slept, is not made up for.
                if now.saturating_duration_since(due) > STALL {
                    due = now;
                }
                engine.pull(&mut [0.0; BLOCK * EARS]);
                due += length(BLOCK as u64, RATE);
                due.saturating_duration_since(now)
            }
        };
        std::thread::park_timeout(wait);
    }
}

/// A device that plays until it is dropped, and what the log says of it.
type Opened<S> = Result<(S, String), NoDevice>;

/// Why no device plays.
#[derive(Debug)]
enum NoDevice {
    /// This machine runs no sound system.
    NoSystem,
    NotThere,
    Refused(cpal::Error),
}

impl From<cpal::Error> for NoDevice {
    fn from(error: cpal::Error) -> Self {
        Self::Refused(error)
    }
}

impl fmt::Display for NoDevice {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSystem => write!(out, "this machine runs no sound system"),
            Self::NotThere => write!(out, "this machine has no sound device"),
            Self::Refused(error) => write!(out, "the sound device does not open: {error}"),
        }
    }
}

/// How an open device tells the keeper of its trouble.
#[derive(Clone)]
struct Lost {
    told: Arc<Mutex<Option<cpal::Error>>>,
    keeper: Thread,
}

impl Lost {
    /// Called on the device's thread, by a dead sound server without a pause.
    fn tell(&self, error: cpal::Error) {
        // Poisoned only if the keeper panicked, which ends the game.
        if let Ok(mut told) = self.told.lock()
            && (told.is_none() || Self::is_the_end(&error))
        {
            *told = Some(error);
            self.keeper.unpark();
        }
    }

    /// These two say the device plays no more. After any other it may: a late block, or an I/O error
    /// PulseAudio gives now and then while it opens.
    fn is_the_end(error: &cpal::Error) -> bool {
        matches!(
            error.kind(),
            ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated
        )
    }

    /// Wait until the device, open since `opened`, plays no more, and say why. `None` when the game
    /// is over.
    fn wait(&self, engine: &Shared, opened: Instant) -> Option<String> {
        loop {
            let told = (self.told.lock()).expect("telling does not panic").take();
            if let Some(error) = told.as_ref().filter(|error| Self::is_the_end(error)) {
                return Some(error.to_string());
            }
            let patience = if told.is_some() {
                // Long enough to see whether it goes on.
                std::thread::sleep(STALL * 2);
                STALL
            } else {
                DEAD
            };
            let until = engine.lock().as_ref()?.device_until;
            if until.max(opened).elapsed() > patience {
                return Some(
                    told.map_or("it takes no sound".to_owned(), |error| error.to_string()),
                );
            }
            // Last: what was told before this wait is read above, not slept through.
            std::thread::park_timeout(DEAD);
        }
    }
}

/// Keep one device open.
fn keep_a_device<S>(engine: &Shared, mut open: impl FnMut(Shared, Lost) -> Opened<S>) {
    // Said since a device last played: one that fails each time it opens does not fill the log.
    let mut said = Vec::new();
    fn news(said: &mut Vec<String>, line: &str) -> bool {
        let new = !said.iter().any(|old| old == line);
        if new {
            said.push(line.to_owned());
        }
        new
    }
    while !engine.over() {
        let began = Instant::now();
        let lost = Lost {
            told: Arc::default(),
            keeper: std::thread::current(),
        };
        match open(engine.clone(), lost.clone()) {
            Ok((device, plays)) => {
                if news(&mut said, &plays) {
                    info!("sound: {plays}");
                }
                let opened = Instant::now();
                let Some(cause) = lost.wait(engine, opened) else {
                    return;
                };
                let played = (engine.lock().as_ref()).is_some_and(|it| it.device_until > opened);
                if played {
                    said.clear();
                }
                // Before the drop, which a system that hangs may never end.
                if news(&mut said, &cause) {
                    warn!("sound: the device is gone: {cause}");
                }
                drop(device);
            }
            Err(error) => {
                let error = error.to_string();
                if news(&mut said, &error) {
                    warn!("sound: {error}; silent until one opens");
                }
            }
        }
        while began.elapsed() < SEARCH && !engine.over() {
            std::thread::park_timeout(SEARCH.saturating_sub(began.elapsed()));
        }
    }
}

/// Open the system's default device as it is set, for other programs play on it too.
fn open_device(engine: Shared, lost: Lost) -> Opened<cpal::Stream> {
    // `cpal::default_host` panics where this returns the error.
    let system = *(cpal::available_hosts().first()).ok_or(NoDevice::NoSystem)?;
    let device = cpal::host_from_id(system)?
        .default_output_device()
        .ok_or(NoDevice::NotThere)?;
    let set = device.default_output_config()?;
    let play = |buffer_size| {
        let config = StreamConfig {
            buffer_size,
            ..set.config()
        };
        let feed = Feed::new(engine.clone(), config)?;
        match set.sample_format() {
            SampleFormat::F32 => play::<f32>(&device, config, feed, lost.clone()),
            SampleFormat::I32 => play::<i32>(&device, config, feed, lost.clone()),
            SampleFormat::I24 => play::<I24>(&device, config, feed, lost.clone()),
            SampleFormat::I16 => play::<i16>(&device, config, feed, lost.clone()),
            format => Err(cpal::Error::with_message(
                ErrorKind::UnsupportedConfig,
                format!("it takes only {format} samples"),
            )),
        }
    };
    let ours = match *set.buffer_size() {
        // Not `clamp`, which panics on a range a driver got wrong.
        SupportedBufferSize::Range { min, max } => {
            BufferSize::Fixed((BLOCK as u32).min(max).max(min))
        }
        SupportedBufferSize::Unknown => BufferSize::Default,
    };
    let stream = match play(ours) {
        // ALSA names the range before it knows the rate, and may refuse a size out of it.
        Err(error) if error.kind() == ErrorKind::UnsupportedConfig => play(BufferSize::Default),
        played => played,
    }?;
    let (rate, channels) = (set.sample_rate(), set.channels());
    Ok((stream, format!("plays at {rate} Hz on {channels} channels")))
}

fn play<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: StreamConfig,
    mut feed: Feed,
    lost: Lost,
) -> Result<cpal::Stream, cpal::Error> {
    /// Resolution: how often ALSA's thread looks for a loss it was not told of. Windows takes it as
    /// the longest a second opening may last; nothing limits its first.
    const ANSWER: Duration = Duration::from_secs(5);
    let stream = device.build_output_stream(
        config,
        move |out: &mut [T], _: &cpal::OutputCallbackInfo| feed.fill(out),
        move |error| lost.tell(error),
        Some(ANSWER),
    )?;
    stream.play()?;
    Ok(stream)
}

/// A device's end of the engine: at its rate, on its channels.
struct Feed {
    engine: Shared,
    channels: usize,
    rate: NonZeroU32,
    /// `None` at the engine's own rate.
    converter: Option<Converter>,
}

impl Feed {
    fn new(engine: Shared, config: StreamConfig) -> Result<Self, cpal::Error> {
        let rate = NonZeroU32::new(config.sample_rate).ok_or(ErrorKind::UnsupportedConfig)?;
        Ok(Self {
            engine,
            channels: config.channels.into(),
            rate,
            converter: (rate != RATE).then(|| Converter::to(rate)),
        })
    }

    fn fill<T: SizedSample + FromSample<f32>>(&mut self, out: &mut [T]) {
        // On the system's thread, where a panic ends the game with no word: the clock, which finds
        // the same poisoned engine, says it instead.
        let mut engine = self.engine.0.lock().ok();
        let Some(engine) = engine.as_mut().and_then(|engine| engine.as_mut()) else {
            out.fill(T::EQUILIBRIUM);
            return;
        };
        let taken = length((out.len() / self.channels) as u64, self.rate);
        engine.device_until = Instant::now() + taken;
        let mut heard = [0.0; BLOCK * EARS];
        for out in out.chunks_mut(BLOCK * self.channels) {
            let heard = &mut heard[..out.len() / self.channels * EARS];
            match &mut self.converter {
                None => engine.pull(heard),
                Some(converter) => converter.pull(engine, heard),
            }
            let frames = out.chunks_exact_mut(self.channels);
            for (frame, &[left, right]) in frames.zip(heard.as_chunks::<EARS>().0) {
                if let [one] = frame {
                    *one = T::from_sample((left + right) / 2.0);
                } else {
                    // Any device names its front pair first.
                    let front = [left, right].into_iter().chain(std::iter::repeat(0.0));
                    for (out, sample) in frame.iter_mut().zip(front) {
                        *out = T::from_sample(sample);
                    }
                }
            }
        }
    }
}

struct Converter {
    resampler: PacketResampler<f32, Interleaved<f32>>,
    /// Converted and not yet taken.
    ready: VecDeque<f32>,
}

impl Converter {
    fn to(rate: NonZeroU32) -> Self {
        let config = ResamplerConfig {
            quality: ResampleQuality::HighWithLowLatency,
            chunk_size: CONVERTED,
        };
        let resampler = PacketResampler::new(EARS, RATE.get(), rate.get(), config);
        // Room for all it ever holds, so the device's thread never asks for memory.
        let most = (BLOCK + resampler.max_output_block_frames()) * EARS;
        Self {
            resampler,
            ready: VecDeque::with_capacity(most),
        }
    }

    fn pull(&mut self, engine: &mut Engine, heard: &mut [f32]) {
        while self.ready.len() < heard.len() {
            let mut taken = [0.0; CONVERTED * EARS];
            engine.pull(&mut taken);
            self.resampler.process(
                &InterleavedSlice::new(&taken, EARS, CONVERTED)
                    .expect("a frame is a sample for each ear"),
                None,
                None,
                |converted, _| self.ready.extend(converted),
                None,
                // Trimming the filter's first silence panics at some sizes
                // (`upstream/fixed-resample-trim.md`).
                false,
            );
        }
        let converted = self.ready.drain(..heard.len());
        heard
            .iter_mut()
            .zip(converted)
            .for_each(|(heard, sample)| *heard = sample);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, channel};

    use bevy_seedling::prelude::{AudioSample, SamplePlayer};

    use super::super::clips::Clips;
    use super::super::{ear, graph};
    use super::*;

    /// The shipped output on the devices `open` makes.
    fn on<S: 'static>(
        open: impl FnMut(Shared, Lost) -> Opened<S> + Clone + Send + Sync + 'static,
        unattended: bool,
    ) -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            TransformPlugin,
            bevy::state::app::StatesPlugin,
            graph::plugin,
            ear::plugin,
        ))
        .insert_resource(Clips::of(|_| Handle::default()))
        .init_state::<crate::state::AppState>()
        .init_resource::<crate::settings::Settings>()
        .init_resource::<crate::sight::SightMode>();
        if unattended {
            crate::unattended::mount(&mut app);
        }
        mount(&mut app, open);
        app.finish();
        app.cleanup();
        app.update();
        app
    }

    fn none(_: Shared, _: Lost) -> Opened<()> {
        Err(NoDevice::NotThere)
    }

    /// Stereo devices at the engine's rate, each handed to the test as it is opened. None opens once
    /// the test lets go of its end.
    fn devices() -> (
        impl FnMut(Shared, Lost) -> Opened<()> + Clone + Send + Sync + 'static,
        Receiver<(Feed, Lost)>,
    ) {
        let (opened, devices) = channel();
        let open = move |engine, lost| {
            let feed = Feed::new(engine, device(48_000, 2)).unwrap();
            (opened.send((feed, lost))).map_err(|_| NoDevice::NotThere)?;
            Ok(((), String::new()))
        };
        (open, devices)
    }

    /// Resolution: a thread that never answers fails here rather than at the CI timeout.
    const ANSWER: Duration = Duration::from_secs(20);

    fn until(app: &mut App, what: &str, mut done: impl FnMut(&World) -> bool) {
        let deadline = Instant::now() + ANSWER;
        while !done(app.world()) {
            assert!(Instant::now() < deadline, "never: {what}");
            std::thread::sleep(Duration::from_millis(5));
            app.update();
        }
    }

    fn missing(world: &World) -> bool {
        world.resource::<SoundDeviceMissing>().0
    }

    fn gone() -> cpal::Error {
        ErrorKind::DeviceNotAvailable.into()
    }

    fn device(sample_rate: u32, channels: u16) -> StreamConfig {
        StreamConfig {
            channels,
            sample_rate,
            buffer_size: BufferSize::Default,
        }
    }

    /// A fifth of a second of nothing, playing.
    fn sound(app: &mut App) -> Entity {
        let clip = (app.world_mut().resource_mut::<Assets<AudioSample>>())
            .add(AudioSample::new(vec![vec![0.0f32; 9_600]], RATE));
        let sound = (app.world_mut()).spawn((graph::Hand, SamplePlayer::new(clip)));
        let sound = sound.id();
        app.update();
        sound
    }

    /// Captures and frame-cost runs share a machine its owner is working at: such a run never asks
    /// for the sound device.
    #[test]
    fn an_unattended_run_never_asks_for_a_device() {
        let app = on(none, true);
        assert!(app.world().resource::<Output>().keeper.is_none());
    }

    /// A player pulls their headphones out in a battle: every sound that was playing still ends and
    /// is cleared away, or the pools fill with sounds nobody hears.
    #[test]
    fn a_sound_ends_when_its_device_goes() {
        let (open, devices) = devices();
        let mut app = on(open, false);
        let (mut feed, lost) = devices.recv_timeout(ANSWER).unwrap();
        let sound = sound(&mut app);
        feed.fill(&mut [0.0f32; BLOCK * EARS]);
        drop(devices);
        lost.tell(gone());
        until(&mut app, "the sound ends", |world| {
            world.get_entity(sound).is_err()
        });
        until(&mut app, "the page says so", missing);
    }

    /// Some devices open and then take nothing, and no error says so: the sounds still end, and the
    /// device is given up for the next. That one is heard and kept, however long the silence was.
    #[test]
    fn a_device_that_stands_still_is_given_up() {
        let (open, devices) = devices();
        let mut app = on(open, false);
        let _still = devices.recv_timeout(ANSWER).unwrap();
        let sound = sound(&mut app);
        until(&mut app, "the sound ends", |world| {
            world.get_entity(sound).is_err()
        });
        until(&mut app, "the page says so", missing);
        let (mut feed, _lost) = devices.recv_timeout(ANSWER).expect("the next is opened");
        until(&mut app, "it is heard", |world| {
            feed.fill(&mut [0.0f32; 480 * EARS]);
            !missing(world)
        });
        assert!(devices.recv_timeout(SEARCH * 2).is_err(), "it is not kept");
    }

    /// The clock keeps its hands off a device that plays: every block it took would be a gap a
    /// player hears. The device is kept through an error it gets over, and when it stops after one,
    /// the next is opened at once, not when the silence is noticed.
    #[test]
    fn the_clock_leaves_a_playing_device_alone() {
        let (open, devices) = devices();
        let mut app = on(open, false);
        let (mut feed, lost) = devices.recv_timeout(ANSWER).unwrap();
        let engine = app.world().resource::<Output>().engine.clone();
        let computed = || engine.lock().as_ref().unwrap().computed;
        feed.fill(&mut [0.0f32; 480 * EARS]);
        let before = computed();
        lost.tell(ErrorKind::BackendError.into());
        for _ in 0..100 {
            std::thread::sleep(Duration::from_millis(10));
            feed.fill(&mut [0.0f32; 480 * EARS]);
        }
        // Half as much again, for a test machine that stops for longer than the clock waits.
        let took = computed() - before;
        assert!(took < 48_000 * 3 / 2, "{took} computed for 48000 played");
        until(&mut app, "the page is quiet", |world| {
            feed.fill(&mut [0.0f32; 480 * EARS]);
            !missing(world)
        });
        assert!(devices.try_recv().is_err(), "it is not kept");
        lost.tell(ErrorKind::BackendError.into());
        devices.recv_timeout(DEAD / 2).expect("the next is opened");
    }

    /// A player starts with no device, plugs one in, and it fails each time it opens: it is looked
    /// for and tried again, no faster than [`SEARCH`].
    #[test]
    fn a_device_is_looked_for_at_a_measured_pace() {
        let (opened, tries) = channel();
        let mut there = false;
        let open = move |_, lost: Lost| {
            opened.send(Instant::now()).unwrap();
            if !std::mem::replace(&mut there, true) {
                return Err(NoDevice::NotThere);
            }
            lost.tell(gone());
            Ok(((), String::new()))
        };
        let _app = on(open, false);
        let tries: Vec<Instant> = (0..3)
            .map(|_| tries.recv_timeout(ANSWER).unwrap())
            .collect();
        for pair in tries.windows(2) {
            assert!(pair[1] - pair[0] >= SEARCH.mul_f32(0.9));
        }
    }

    /// The sound does not depend on the device a player owns: a tone keeps its pitch, and each ear
    /// its own level, at any rate, on one channel or six, in any form of sample. Mutants: samples
    /// passed on unconverted, ears spread over the wrong channels.
    #[test]
    fn a_tone_is_the_same_on_every_device() {
        let mut app = on(none, true);
        // Fixture: 400 Hz, whole waves to the clip, half as loud in the right ear as in the left.
        let tone = |level: f32| {
            let wave = move |at| (at as f32 / 48_000.0 * 400.0 * std::f32::consts::TAU).sin();
            (0..48_000).map(move |at| level * wave(at)).collect()
        };
        let clip = (app.world_mut().resource_mut::<Assets<AudioSample>>())
            .add(AudioSample::new(vec![tone(0.5), tone(0.25)], RATE));
        app.world_mut()
            .spawn((graph::Hand, SamplePlayer::new(clip).looping()));
        let engine = app.world().resource::<Output>().engine.clone();
        // A second on such a device, channel by channel, without its first tenth: a converter opens
        // with a silence and a ripple of its filter.
        let second = |rate: u32, channels: u16| {
            let mut feed = Feed::new(engine.clone(), device(rate, channels)).unwrap();
            let channels = usize::from(channels);
            let mut out = vec![0.0f32; rate as usize * channels];
            // A device's own buffer, no multiple of ours.
            for out in out.chunks_mut(480 * channels) {
                feed.fill(out);
            }
            (0..channels)
                .map(|channel| {
                    out.iter()
                        .skip(rate as usize / 10 * channels + channel)
                        .step_by(channels)
                        .copied()
                        .collect()
                })
                .collect::<Vec<Vec<f32>>>()
        };
        let peak = |sound: &[f32]| sound.iter().fold(0.0, |peak: f32, at| peak.max(at.abs()));
        until(&mut app, "the tone is heard", |_| {
            peak(&second(48_000, 2)[0]) > 0.0
        });
        let left = peak(&second(48_000, 2)[0]);
        let near = |heard: f32, level: f32| (heard - level).abs() <= 0.05 * level;
        for (rate, levels) in [
            (48_000, &[1.0, 0.5][..]),
            (44_100, &[1.0, 0.5]),
            (96_000, &[1.0, 0.5]),
            (16_000, &[0.75]),
            (48_000, &[1.0, 0.5, 0.0, 0.0, 0.0, 0.0]),
        ] {
            let heard = second(rate, levels.len() as u16);
            for (channel, (sound, level)) in heard.iter().zip(levels).enumerate() {
                let heard = peak(sound);
                assert!(
                    near(heard, level * left),
                    "channel {channel} at {rate} Hz: {heard} against {level} of {left}"
                );
            }
            let waves = (heard[0].windows(2))
                .filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0)
                .count();
            assert!(waves.abs_diff(360) <= 1, "{waves} waves at {rate} Hz");
        }
        let mut whole = [0i16; 960];
        let mut feed = Feed::new(engine.clone(), device(48_000, 2)).unwrap();
        feed.fill(&mut whole);
        let whole = whole.map(|sample| f32::from(sample) / 32_768.0);
        assert!(near(peak(&whole), left), "in whole numbers");
    }
}
