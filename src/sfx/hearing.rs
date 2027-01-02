//! What arrives at the player's two ears, and from which side: a [`PlacedNode`] for each sound that
//! has a place in the world, and a [`TankNode`] for all that one tank makes as long as it lives.
//! [`Ears`] says where the ears are. The design is `.agents/docs/design/sound.md`, "The place
//! around you".

use std::f32::consts::FRAC_1_SQRT_2;
use std::marker::PhantomData;
use std::ops::Range;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy_seedling::SeedlingSystems;
use bevy_seedling::prelude::{Connect, EffectOf, SpatialListener3D};
use firewheel::channel_config::{ChannelConfig, ChannelCount};
use firewheel::collector::ArcGc;
use firewheel::diff::{Diff, Patch};
use firewheel::dsp::filter::svf::{SvfCoeff, SvfCoeffSimd, SvfStateSimd};
use firewheel::dsp::volume::db_to_amp;
use firewheel::event::ProcEvents;
use firewheel::node::{
    AudioNode, AudioNodeInfo, AudioNodeProcessor, ConstructProcessorContext, EmptyConfig,
    NodeError, ProcBuffers, ProcExtra, ProcInfo, ProcessStatus,
};

use super::engine::{self, synth::EngineNode};
use super::graph::{Desk, OPEN_HZ};
use super::head::{self, Bench};
use super::mix::mix;
use super::output::{EARS, OneChannel};
use super::places::{self, Heard, Source};
use super::synth::{goes, passes, rate};
use super::tracks::{self, synth::TracksNode};
use super::turret::{self, synth::TurretNode};
use crate::kind::Kind;
use crate::settings::{AudioOutput, Settings};
use crate::sight::SightMode;
use crate::tank::{Controlled, Rig, SimParts, controlled_one};

/// Resolution: how fast what an ear gets of a sound follows what it is told, s: a picture's step
/// taken at once would click.
const GLIDES_S: f32 = 0.015;
/// Resolution: under this, 120 dB below full scale, what a filter still gives is silence.
pub(super) const SILENT: f32 = 1e-6;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<OneChannel>()
        .add_systems(Update, fit)
        // Between the library's own two steps, as it places its own nodes: a sound has its place in
        // the picture it starts in.
        .add_systems(
            Last,
            (place_sounds, place_tanks)
                .after(SeedlingSystems::Pool)
                .before(SeedlingSystems::Queue),
        );
}

/// Where the player hears from: at the camera, and in the sight from the head of whoever is at it,
/// which faces as the sight does.
#[derive(SystemParam)]
pub(super) struct Ears<'w, 's> {
    camera: Query<'w, 's, &'static GlobalTransform, With<SpatialListener3D>>,
    view: Res<'w, SightMode>,
    own: Query<'w, 's, &'static Aboard, With<Controlled>>,
    parts: Query<'w, 's, &'static GlobalTransform>,
}

impl Ears<'_, '_> {
    fn stand(&self) -> (Vec3, Quat) {
        let camera =
            (self.camera.single()).expect("the player's camera wears the one pair of ears");
        let (_, faces, at) = camera.to_scale_rotation_translation();
        let head = match *self.view {
            SightMode::ThirdPerson => None,
            // Between two lives nobody is at it.
            SightMode::Gunner => controlled_one(self.own.single()).and_then(|aboard| aboard.head),
        };
        // A turret that came off its tank has them in it for as long as it is there.
        let head = head.and_then(|(seat, at)| Some((self.parts.get(seat).ok()?, at)));
        (
            head.map_or(at, |(seat, at)| seat.transform_point(at)),
            faces,
        )
    }

    pub(super) fn at(&self) -> Vec3 {
        self.stand().0
    }
}

/// What the player hears the game through.
#[derive(SystemParam)]
struct Outlet<'w> {
    settings: Res<'w, Settings>,
    device: Res<'w, OneChannel>,
}

impl Outlet<'_> {
    /// Places are told by level alone, past the head: for two speakers that both ears hear, and for
    /// a device with one channel.
    fn speakers(&self) -> bool {
        self.settings.audio_output == AudioOutput::Speakers || self.device.0
    }
}

/// Follows what it is told from block to block, and begins with the first it is told.
#[derive(Default, Clone, Copy)]
struct Glides(Option<f32>);

impl Glides {
    /// Where it was before these `frames`, and where it is after them.
    fn to(&mut self, told: f32, frames: usize) -> [f32; 2] {
        let was = self.0.unwrap_or(told);
        let now = was.lerp(told, goes(frames, GLIDES_S));
        self.0 = Some(now);
        [was, now]
    }
}

/// Each of `samples` with what a level that goes from one of `levels` to the other is there.
pub(super) fn along(
    samples: impl ExactSizeIterator<Item = f32>,
    [from, to]: [f32; 2],
) -> impl Iterator<Item = (f32, f32)> {
    let grows = (to - from) / samples.len() as f32;
    (samples.enumerate()).map(move |(n, sample)| (sample, from + grows * n as f32))
}

/// The way a sound comes `from`. One at the very ears is taken for ahead.
fn toward(from: Vec3) -> Vec3 {
    from.normalize_or(Vec3::NEG_Z)
}

/// How loud a sound is `from_m` away that grows no louder within `near_m` and falls as distance to
/// the power `falls`.
fn fallen(from_m: f32, near_m: f32, falls: f32) -> f32 {
    (from_m / near_m).max(1.0).powf(-falls)
}

/// One sound in the world, heard from its place. The place is that of its own entity, or of the
/// sound it is an effect of.
#[derive(Component, Diff, Patch, Clone, Copy, Debug, PartialEq)]
pub(super) struct PlacedNode {
    /// From the ears to it, in their frame, m.
    from: Vec3,
    pub level_db: f32,
    /// What lies over this note is taken from it.
    pub highest_hz: f32,
    near_m: f32,
    falls: f32,
    /// It has no place: both channels of its recording as they were made, one for each ear.
    around: bool,
    /// See [`Outlet`].
    speakers: bool,
}

impl PlacedNode {
    /// The same, `db` softer and with nothing over `highest_hz`.
    pub(super) fn losing(self, db: f32, highest_hz: f32) -> Self {
        Self {
            level_db: self.level_db - db,
            highest_hz: self.highest_hz.min(highest_hz),
            ..self
        }
    }
}

/// Around the player, wherever they are and face.
pub(super) fn around() -> PlacedNode {
    PlacedNode {
        from: Vec3::ZERO,
        level_db: 0.0,
        highest_hz: OPEN_HZ,
        near_m: 1.0,
        falls: 0.0,
        around: true,
        speakers: false,
    }
}

/// From a place in the world, falling as distance to the power `falls` from `near_m` on. A
/// recording in two channels is heard by its first alone: one place has one sound, and the sum of
/// two that were made apart is thinner than either.
pub(super) fn placed(near_m: f32, falls: f32) -> PlacedNode {
    PlacedNode {
        near_m,
        falls,
        around: false,
        ..around()
    }
}

/// What a pool gives a sound that brings none of its own.
impl Default for PlacedNode {
    fn default() -> Self {
        around()
    }
}

fn place_sounds(
    ears: Ears,
    outlet: Outlet,
    mut sounds: Query<(&mut PlacedNode, AnyOf<(&GlobalTransform, &EffectOf)>)>,
    places: Query<&GlobalTransform>,
) {
    let (ears, faces) = ears.stand();
    for (mut sound, (own, of)) in &mut sounds {
        if sound.around {
            continue;
        }
        let at = own.or_else(|| places.get(of?.0).ok());
        let at = at
            .expect("a sound that is placed stands somewhere")
            .translation();
        sound.from = faces.inverse() * (at - ears);
        sound.speakers = outlet.speakers();
    }
}

fn hears(name: &'static str, inputs: u32, outputs: u32) -> AudioNodeInfo {
    let channels = |many| ChannelCount::new(many).expect("no more than the library's 64");
    AudioNodeInfo::new()
        .debug_name(name)
        .channel_config(ChannelConfig {
            num_inputs: channels(inputs),
            num_outputs: channels(outputs),
        })
}

impl AudioNode for PlacedNode {
    type Configuration = EmptyConfig;

    fn info(&self, _config: &Self::Configuration) -> Result<AudioNodeInfo, NodeError> {
        Ok(hears("placed", EARS as u32, EARS as u32))
    }

    fn construct_processor(
        &self,
        _config: &Self::Configuration,
        cx: ConstructProcessorContext,
    ) -> Result<impl AudioNodeProcessor, NodeError> {
        let most = cx.stream_info.max_block_frames.get() as usize;
        Ok(Placed {
            node: *self,
            voice: None,
            alone: vec![0.0; most],
            bench: Bench::new(most),
        })
    }
}

/// What a sound has of its own from block to block. The next one that is heard through the same
/// node has nothing of it.
#[derive(Default)]
struct Voice {
    level: Glides,
    highest: Glides,
    lows: [f32; EARS],
    /// None of one that is around the player.
    head: Option<head::Heard>,
}

struct Placed {
    node: PlacedNode,
    /// None while nothing sounds.
    voice: Option<Voice>,
    alone: Vec<f32>,
    bench: Bench,
}

/// A one-pole filter at `hz` over `samples`, whose last it gave was `low`.
fn lows_of(samples: &mut [f32], low: &mut f32, hz: f32) {
    if hz >= OPEN_HZ {
        *low = samples.last().copied().unwrap_or_default();
        return;
    }
    let through = passes(hz);
    for sample in samples {
        *low += through * (*sample - *low);
        *sample = *low;
    }
}

impl AudioNodeProcessor for Placed {
    fn events(&mut self, _info: &ProcInfo, events: &mut ProcEvents, _extra: &mut ProcExtra) {
        for patch in events.drain_patches::<PlacedNode>() {
            self.node.apply(patch);
        }
    }

    fn process(
        &mut self,
        info: &ProcInfo,
        buffers: ProcBuffers,
        _extra: &mut ProcExtra,
    ) -> ProcessStatus {
        let (node, frames) = (self.node, info.frames);
        let sounds = (buffers.inputs.iter()).any(|channel| channel.iter().any(|x| *x != 0.0));
        if !sounds && self.voice.is_none() {
            return ProcessStatus::ClearAllOutputs;
        }
        let voice = self.voice.get_or_insert_default();
        let fallen = if node.around {
            1.0
        } else {
            fallen(node.from.length(), node.near_m, node.falls)
        };
        let levels = (voice.level).to(db_to_amp(node.level_db) * fallen, frames);
        let [_, highest] = voice.highest.to(node.highest_hz.ln(), frames);
        let highest_hz = highest.exp();
        let [left, right] = buffers.outputs else {
            unreachable!("`info` says two outputs");
        };
        let mut ears = [&mut left[..], &mut right[..]];
        if node.around {
            for ((channel, ear), low) in buffers.inputs.iter().zip(ears).zip(&mut voice.lows) {
                ear.copy_from_slice(channel);
                lows_of(ear, low, highest_hz);
                let [from, to] = levels;
                let grows = (to - from) / frames as f32;
                for (n, sample) in ear.iter_mut().enumerate() {
                    *sample *= (from + grows * n as f32) * FRAC_1_SQRT_2;
                }
            }
        } else {
            let alone = &mut self.alone[..frames];
            let sound = along(buffers.inputs[0].iter().copied(), levels);
            for (out, (sample, level)) in alone.iter_mut().zip(sound) {
                *out = sample * level;
            }
            lows_of(alone, &mut voice.lows[0], highest_hz);
            ears.iter_mut().for_each(|ear| ear.fill(0.0));
            let toward = toward(node.from);
            (voice.head.get_or_insert_with(|| head::Heard::new(toward))).hear(
                alone,
                toward,
                node.speakers,
                &mut self.bench,
                &mut ears,
            );
        }
        let rests = voice.head.as_ref().is_none_or(head::Heard::rests);
        if !sounds && rests && voice.lows.iter().all(|low| low.abs() < SILENT) {
            self.voice = None;
        }
        ProcessStatus::OutputsModified
    }
}

/// What makes some of the sounds of a tank for as long as it lives, each at a port.
pub(super) trait Makes: Component {
    /// The inputs of its tank's [`TankNode`] that its ports go to.
    const INPUTS: Range<usize>;
}

impl Makes for EngineNode {
    const INPUTS: Range<usize> = 0..engine::synth::PORTS;
}

impl Makes for TracksNode {
    const INPUTS: Range<usize> = after(EngineNode::INPUTS, tracks::synth::PORTS);
}

impl Makes for TurretNode {
    const INPUTS: Range<usize> = after(TracksNode::INPUTS, turret::synth::PORTS);
}

const fn after(others: Range<usize>, ports: usize) -> Range<usize> {
    others.end..others.end + ports
}

const PARTS: usize = TurretNode::INPUTS.end;

/// On a tank: how what sounds in it is heard.
#[derive(Component)]
pub(super) struct Aboard {
    node: Entity,
    /// The seat of who is at its sight, and the place between their ears in its frame.
    head: Option<(Entity, Vec3)>,
    /// In the turret's frame.
    traverse_gear: Vec3,
}

/// On a tank: an `N`, which makes some of its sounds.
#[derive(Component)]
pub(super) struct Stands<N: Makes> {
    pub node: Entity,
    of: PhantomData<fn(N)>,
}

pub(super) const GOES_ALONG: &str = "what makes or hears a tank's sounds goes when it goes";

/// Gives every tank that has come into the match what hears it. One whose place the server has not
/// told yet waits for it.
pub(super) fn fit(
    desk: Res<Desk>,
    tanks: Query<(Entity, &Kind, &SimParts), (With<GlobalTransform>, Without<Aboard>)>,
    mut commands: Commands,
) {
    for (tank, kind, parts) in &tanks {
        let node = commands.spawn(TankNode::of(kind)).id();
        (commands.entity(node))
            .connect_with(desk.world, &[(0, 0), (1, 1)])
            .connect_with(desk.room, &[(2, 0), (2, 1)]);
        let aboard = Aboard {
            node,
            head: places::head(kind).map(|(seat, at)| (parts.0[seat], at)),
            traverse_gear: places::traverse_gear(kind),
        };
        commands.entity(tank).insert(aboard).add_child(node);
    }
}

/// Puts `node` on `tank`, whose sounds `aboard` hears.
pub(super) fn stand<N: Makes>(node: N, (tank, aboard): (Entity, &Aboard), commands: &mut Commands) {
    let ways: Vec<_> = (0..).zip(N::INPUTS.map(|input| input as u32)).collect();
    let node = commands.spawn(node).id();
    commands.entity(node).connect_with(aboard.node, &ways);
    let of = PhantomData;
    (commands.entity(tank))
        .insert(Stands::<N> { node, of })
        .add_child(node);
}

fn place_tanks(
    ears: Ears,
    outlet: Outlet,
    view: Res<SightMode>,
    tanks: Query<(&GlobalTransform, &Aboard, &Rig, Has<Controlled>)>,
    parts: Query<&GlobalTransform>,
    mut nodes: Query<&mut TankNode>,
) {
    let (ears, faces) = ears.stand();
    let hears = |at: Vec3| faces.inverse() * (at - ears);
    for (hull, aboard, rig, own) in &tanks {
        let mut node = nodes.get_mut(aboard.node).expect(GOES_ALONG);
        let (_, turned, at) = hull.to_scale_rotation_translation();
        let turned = faces.inverse() * turned;
        (node.at, node.right, node.up) = (hears(at), turned * Vec3::X, turned * Vec3::Y);
        (node.own, node.inside) = (own, *view == SightMode::Gunner);
        node.speakers = outlet.speakers();
        // Wherever the turret is, on its tank or off it.
        let turret = (parts.get(rig.turret)).expect("a launched turret goes when its tank goes");
        node.traverse_gear = hears(turret.transform_point(aboard.traverse_gear));
    }
}

/// All the sounds that a tank makes as long as it lives, each from its own place on it.
#[derive(Component, Diff, Patch, Clone)]
pub(super) struct TankNode {
    /// Of each input.
    #[diff(skip)]
    parts: ArcGc<Vec<Heard>>,
    /// The hull's origin in the ears' frame, m, and where its right and its top are.
    at: Vec3,
    right: Vec3,
    up: Vec3,
    /// In the ears' frame, m.
    traverse_gear: Vec3,
    /// The player sits in this tank.
    own: bool,
    /// The player sits in a tank.
    inside: bool,
    /// See [`Outlet`].
    speakers: bool,
}

impl TankNode {
    /// At the ears, until [`place_tanks`] tells it better in the same picture.
    fn of(kind: &Kind) -> Self {
        let parts = (engine::heard(kind).into_iter())
            .chain(tracks::heard(kind))
            .chain(turret::heard());
        Self {
            parts: ArcGc::new(parts.collect()),
            at: Vec3::ZERO,
            right: Vec3::X,
            up: Vec3::Y,
            traverse_gear: Vec3::ZERO,
            own: false,
            inside: false,
            speakers: false,
        }
    }

    /// From the ears to it, in their frame, m. `None` of what comes from nowhere.
    fn place(&self, from: Source) -> Option<Vec3> {
        match from {
            Source::Hull(at) => {
                let back = self.right.cross(self.up);
                Some(self.at + self.right * at.x + self.up * at.y + back * at.z)
            }
            Source::TraverseGear => Some(self.traverse_gear),
            Source::AllRound => None,
        }
    }
}

impl AudioNode for TankNode {
    type Configuration = EmptyConfig;

    fn info(&self, _config: &Self::Configuration) -> Result<AudioNodeInfo, NodeError> {
        // Either ear, and what the hull answers.
        Ok(hears("tank", PARTS as u32, EARS as u32 + 1))
    }

    fn construct_processor(
        &self,
        _config: &Self::Configuration,
        cx: ConstructProcessorContext,
    ) -> Result<impl AudioNodeProcessor, NodeError> {
        let most = cx.stream_info.max_block_frames.get() as usize;
        Ok(Tank::new(self.clone(), most))
    }
}

/// Resolution: parts nearer to each other than the first of these, as the ear sees them, go through
/// the head as one sound, and part again past the second, as cosines. The sharpest ears tell two
/// places straight ahead apart from about 1 degree on, and at the side far less (A. W. Mills, "On
/// the minimum audible angle", 1958, https://doi.org/10.1121/1.1909553). A way through the head
/// costs more than all else that is done to a part. Between 1 and 2 degrees what has joined stays,
/// or a tank that trembles on its springs would part and join all the time.
const JOINS: f32 = 0.999_847_7;
const PARTS_AGAIN: f32 = 0.999_390_8;

/// A part that sounds, from block to block.
#[derive(Default)]
struct Sounding {
    level: Glides,
    highest: Glides,
    /// The note that its seat's filter was made for, Hz.
    lets_hz: f32,
    /// Where it is from the ears. None of one that comes from nowhere.
    toward: Option<Vec3>,
    /// The part whose way through the head it takes, its own or another's. None before its first.
    way: Option<usize>,
}

/// Resolution: how many parts are filtered side by side. One by one, each waiting for its own last
/// sample, those of a battle cost twice what all its ways through the head do (MEASURED on a hosted
/// machine).
const LANES: usize = 8;

/// The filters of so many parts, which a silent one leaves at rest.
struct Bank {
    seat: SvfStateSimd<LANES>,
    lets: SvfCoeffSimd<LANES>,
    air: [f32; LANES],
    /// Each part's sound as it comes to the ears.
    come: Vec<[f32; LANES]>,
}

impl Bank {
    fn rests(&self, lane: usize) -> bool {
        [self.seat.ic1eq, self.seat.ic2eq, self.air]
            .iter()
            .all(|held| held[lane].abs() < SILENT)
    }
}

fn lets(hz: f32) -> SvfCoeff {
    SvfCoeff::lowpass_ord2(hz, mix().filters_ring.0.0, rate().recip())
}

struct Tank {
    node: TankNode,
    /// None of one that is silent.
    parts: [Option<Sounding>; PARTS],
    /// The ways through the head, by the part that leads each. None where nothing is left to hear.
    ways: [Option<head::Heard>; PARTS],
    banks: [Bank; PARTS.div_ceil(LANES)],
    silence: Vec<f32>,
    sum: Vec<f32>,
    bench: Bench,
}

impl Tank {
    fn new(node: TankNode, most_frames: usize) -> Self {
        Self {
            node,
            parts: [(); PARTS].map(|()| None),
            ways: [(); PARTS].map(|()| None),
            banks: std::array::from_fn(|_| Bank {
                seat: SvfStateSimd::default(),
                lets: SvfCoeffSimd::default(),
                air: [0.0; LANES],
                come: vec![[0.0; LANES]; most_frames],
            }),
            silence: vec![0.0; most_frames],
            sum: vec![0.0; most_frames],
            bench: Bench::new(most_frames),
        }
    }

    /// Adds every part to what the `ears` have and to what the hull answers. Whether any sounded.
    fn hear(&mut self, inputs: &[&[f32]], ears: &mut [&mut [f32]; EARS], room: &mut [f32]) -> bool {
        let frames = room.len();
        self.come(inputs, room);
        // Of each part its way until now and its way from now on.
        let mut ways = [(None, None); PARTS];
        for (n, way) in ways.iter_mut().enumerate() {
            let Some(part) = &self.parts[n] else {
                continue;
            };
            let now = part.toward.map(|toward| self.way(n, toward));
            *way = (part.way, now);
            self.parts[n].as_mut().expect("it sounds").way = now;
        }
        let come =
            |n: usize| (self.banks[n / LANES].come[..frames].iter()).map(move |of| of[n % LANES]);
        let mut any = false;
        for (n, part) in self.parts.iter().enumerate() {
            // Whole in both ears.
            if part.as_ref().is_some_and(|part| part.toward.is_none()) {
                any = true;
                for ear in ears.iter_mut() {
                    (ear.iter_mut().zip(come(n))).for_each(|(out, sample)| *out += sample);
                }
            }
        }
        for (lead, way) in self.ways.iter_mut().enumerate() {
            let sum = &mut self.sum[..frames];
            sum.fill(0.0);
            let mut takes = false;
            for (n, (was, now)) in ways.iter().enumerate() {
                let share = |way: &Option<usize>| f32::from(*way == Some(lead));
                // It goes over from one way to the other within the block.
                let shares = [share(&was.or(*now)), share(now)];
                if shares == [0.0; 2] {
                    continue;
                }
                takes = true;
                for (sum, (sample, share)) in sum.iter_mut().zip(along(come(n), shares)) {
                    *sum += sample * share;
                }
            }
            if !takes && way.is_none() {
                continue;
            }
            any = true;
            let leads = self.parts[lead].as_ref().and_then(|part| part.toward);
            let head = way.get_or_insert_with(|| {
                head::Heard::new(leads.expect("a part that leads a way is somewhere"))
            });
            // What is left of a way whose part has fallen silent ends where that was.
            let toward = leads.unwrap_or_else(|| head.toward());
            head.hear(sum, toward, self.node.speakers, &mut self.bench, ears);
            if !takes && head.rests() {
                *way = None;
            }
        }
        any
    }

    /// The way through the head of the `n`th part, `toward` which it is: its own, or that of one
    /// before it that is as good as there.
    fn way(&self, n: usize, toward: Vec3) -> usize {
        let apart = |lead: usize| {
            let part = self.parts[lead].as_ref()?;
            (part.way == Some(lead)).then(|| part.toward.expect("it has a way").dot(toward))
        };
        let was = self.parts[n].as_ref().and_then(|part| part.way);
        (was.filter(|&was| was < n && apart(was).is_some_and(|near| near > PARTS_AGAIN)))
            .or_else(|| (0..n).find(|&lead| apart(lead).is_some_and(|near| near > JOINS)))
            .unwrap_or(n)
    }

    /// Takes each part's sound as far as the ears, and adds to what the hull answers.
    fn come(&mut self, inputs: &[&[f32]], room: &mut [f32]) {
        let (law, air_dulls) = (&mix().engine, mix().air_dulls_hz_m.0.0);
        let frames = room.len();
        let parts = self
            .parts
            .chunks_mut(LANES)
            .zip(self.node.parts.chunks(LANES));
        for ((bank, (parts, heard)), inputs) in
            self.banks.iter_mut().zip(parts).zip(inputs.chunks(LANES))
        {
            let inputs: [&[f32]; LANES] = std::array::from_fn(|lane| {
                &inputs.get(lane).copied().unwrap_or(&self.silence)[..frames]
            });
            let sounds = inputs.map(|sound| sound.iter().any(|sample| *sample != 0.0));
            // Of a silent part nothing comes.
            let [mut levels, mut grows, mut answered, mut air_lets] = [[0.0; LANES]; 4];
            for (lane, (part, heard)) in parts.iter_mut().zip(heard).enumerate() {
                if !sounds[lane] && part.is_none() {
                    continue;
                }
                let from = self.node.place(heard.from);
                let part = part.get_or_insert_default();
                part.toward = from.map(toward);
                let (db, hz) = heard.let_through(self.node.own, self.node.inside);
                let from_m = from.map_or(0.0, Vec3::length);
                let level = db_to_amp(db) * fallen(from_m, law.near_m.0.0, law.far_falls.0.0);
                let [was, now] = part.level.to(level, frames);
                (levels[lane], grows[lane]) = (was, (now - was) / frames as f32);
                let [_, highest] = part.highest.to(hz.ln(), frames);
                // Settled, it is as good as where it goes.
                if (highest - part.lets_hz.ln()).abs() > 1e-3 {
                    part.lets_hz = highest.exp();
                    bank.lets.set_lane(lane, lets(part.lets_hz));
                }
                // The hull that answers is the one the player sits in.
                let answers = heard.in_the_room && self.node.own;
                answered[lane] = f32::from(answers) * FRAC_1_SQRT_2;
                air_lets[lane] = passes(air_dulls / from_m.max(1.0));
            }
            if parts.iter().all(Option::is_none) {
                continue;
            }
            for (n, (come, room)) in bank.come.iter_mut().zip(&mut *room).enumerate() {
                let told = std::array::from_fn(|lane| {
                    inputs[lane][n] * (levels[lane] + grows[lane] * n as f32)
                });
                *room += told
                    .iter()
                    .zip(&answered)
                    .map(|(told, share)| told * share)
                    .sum::<f32>();
                let seated = bank.seat.process(told, &bank.lets);
                for ((air, seated), lets) in bank.air.iter_mut().zip(seated).zip(air_lets) {
                    *air += lets * (seated - *air);
                }
                *come = bank.air;
            }
            for (lane, part) in parts.iter_mut().enumerate() {
                if !sounds[lane] && bank.rests(lane) {
                    bank.seat.reset_lane(lane);
                    bank.air[lane] = 0.0;
                    *part = None;
                }
            }
        }
    }
}

impl AudioNodeProcessor for Tank {
    fn events(&mut self, _info: &ProcInfo, events: &mut ProcEvents, _extra: &mut ProcExtra) {
        for patch in events.drain_patches::<TankNode>() {
            self.node.apply(patch);
        }
    }

    fn process(
        &mut self,
        _info: &ProcInfo,
        buffers: ProcBuffers,
        _extra: &mut ProcExtra,
    ) -> ProcessStatus {
        let [left, right, room] = buffers.outputs else {
            unreachable!("`info` says three outputs");
        };
        for out in [&mut *left, &mut *right, &mut *room] {
            out.fill(0.0);
        }
        let mut ears = [&mut left[..], &mut right[..]];
        if self.hear(buffers.inputs, &mut ears, room) {
            ProcessStatus::OutputsModified
        } else {
            ProcessStatus::ClearAllOutputs
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use bevy_seedling::prelude::{AudioSample, SamplePlayer, sample_effects};

    use super::super::graph::Layer;
    use super::super::output::{BLOCK, RATE};
    use super::super::studio::{Studio, built, leads, peak, peaks};
    use super::*;
    use crate::damage::FunctionRole;
    use crate::kind::shipped_kinds;
    use crate::track::side::Side;
    use crate::track::sim::TankTransmission;

    const ENGINE: usize = EngineNode::INPUTS.start;
    const TRACKS: usize = TracksNode::INPUTS.start;
    const TURRET: usize = TurretNode::INPUTS.start;

    /// Fixture: a note that a head is in the way of.
    fn tone() -> Vec<f32> {
        (0..BLOCK * 20)
            .map(|n| (n as f32 * 1_500.0 * TAU / rate()).sin())
            .collect()
    }

    /// How loud each ear has a tone that `hears` gives them block by block, once it has settled.
    fn loud(mut hears: impl FnMut(&[f32], &mut [&mut [f32]; EARS])) -> [f32; EARS] {
        let mut power = [0.0; EARS];
        for (n, block) in tone().chunks(BLOCK).enumerate() {
            let [mut left, mut right] = [[0.0; BLOCK]; EARS];
            hears(block, &mut [&mut left, &mut right]);
            if n >= 5 {
                for (power, ear) in power.iter_mut().zip([left, right]) {
                    *power += ear.iter().map(|x| x * x).sum::<f32>();
                }
            }
        }
        power.map(f32::sqrt)
    }

    /// The same of a tone at `input` alone, of a tank whose ears have it as `node` says.
    fn heard(node: TankNode, input: usize) -> [f32; EARS] {
        let mut tank = Tank::new(node, BLOCK);
        loud(|block, ears| {
            let silence = [0.0; BLOCK];
            let mut inputs = [&silence[..]; PARTS];
            inputs[input] = block;
            tank.hear(&inputs, ears, &mut [0.0; BLOCK]);
        })
    }

    /// Where the parts of a tank that make a sound stand on it, by input: read from its sheet and
    /// its model.
    fn due(kind: &Kind) -> Vec<(usize, Vec3)> {
        let (sheet, model) = (kind.sheet(), kind.body().geometry());
        let node = |name: &str| &model.nodes[model.by_name[name]];
        let at = |name: &str| node(name).root_position;
        let middle = |role| {
            let part = node(sheet.of_function(role).next().unwrap());
            part.root_position + part.root_rotation * part.middle()
        };
        let sides = |names: &[String]| {
            let mut sides: Vec<Vec3> = names.iter().map(|name| at(name)).collect();
            sides.sort_by(|one, other| one.x.total_cmp(&other.x));
            sides
        };
        let drive = &sheet.track.powertrain.transmission;
        let sprockets = &sheet.track.sprocket.nodes;
        let sprockets = [at(&sprockets.left), at(&sprockets.right)];
        let mut due = vec![(ENGINE + engine::synth::ITSELF, middle(FunctionRole::Engine))];
        for (ports, names) in [
            (engine::synth::EXHAUSTS, &drive.engine.exhaust.nodes),
            (engine::synth::FANS, &drive.engine.fans),
        ] {
            due.extend((ports.map(|port| ENGINE + port).into_iter()).zip(sides(names)));
        }
        let songs = match drive.sings.0 {
            crate::spec::Sings::WithCrank(_) => [middle(FunctionRole::Transmission); 2],
            crate::spec::Sings::WithSprocket(_) => sprockets,
        };
        let rig = kind.running_gear().geometry();
        for side in Side::ALL {
            let n = side.index();
            due.push((ENGINE + engine::synth::SONGS[n], songs[n]));
            due.push((TRACKS + tracks::synth::SQUEAKS[n], sprockets[n]));
            let x = *rig.pin_planes.get(side);
            assert_eq!(x < 0.0, n == 0, "the left track is on the left");
            let wheels = rig.stations.get(side).iter().map(|wheel| wheel.centre.z);
            let (front, rear) = (
                wheels.clone().fold(f32::INFINITY, f32::min),
                wheels.fold(f32::NEG_INFINITY, f32::max),
            );
            let on_the_ground = |z| Vec3::new(x, -rig.hull_rest_y, z);
            for (end, z) in [front, rear].into_iter().enumerate() {
                due.push((TRACKS + tracks::synth::LINKS[n][end], on_the_ground(z)));
                due.push((TRACKS + tracks::synth::BUMPS[n][end], on_the_ground(z)));
            }
            let middle = on_the_ground(0.5 * (front + rear));
            due.push((TRACKS + tracks::synth::GROUND[n], middle));
        }
        due
    }

    /// EVERY SOUND THAT A TANK MAKES IS HEARD FROM THE PART THAT MAKES IT, from wherever the player
    /// listens and whichever way the tank faces: the left bank from the left pipe, a squeak from
    /// its own sprocket. What comes from nowhere is alike in both ears. Mutants: left and right
    /// swapped for any of them, all of them in the tank's middle, a tank that does not turn.
    #[test]
    fn each_sound_of_a_tank_is_heard_from_its_own_part() {
        // Fixture: about the tank and in it, and no two in line with any part.
        let ears = [
            Vec3::new(3.1, 1.0, -4.3),
            Vec3::new(-2.6, 2.0, 0.7),
            Vec3::new(0.2, 1.5, -0.4),
        ];
        for kind in shipped_kinds() {
            let due = due(kind);
            for (at, turn) in ears.into_iter().zip([0.0, 0.8, -2.0]) {
                let turned = Quat::from_rotation_y(turn);
                let node = TankNode {
                    at: turned * -at,
                    right: turned * Vec3::X,
                    up: turned * Vec3::Y,
                    own: true,
                    ..TankNode::of(kind)
                };
                for &(input, place) in &due {
                    let [left, right] = heard(node.clone(), input);
                    let (toward, mut bench) = (toward(turned * (place - at)), Bench::new(BLOCK));
                    let mut head = head::Heard::new(toward);
                    let due = loud(|block, ears| head.hear(block, toward, false, &mut bench, ears));
                    let (leans, ought) = (right / left, due[1] / due[0]);
                    assert!(
                        (leans / ought - 1.0).abs() < 0.01,
                        "{}: input {input} from {at}: {leans}, not {ought}",
                        kind.id()
                    );
                }
                for input in [
                    ENGINE + engine::synth::WEIGHT,
                    TRACKS + tracks::synth::SHAKE,
                    TURRET + 1,
                ] {
                    let [left, right] = heard(node.clone(), input);
                    assert!(left == right && left > 0.0, "{input}: {left}, {right}");
                }
            }
        }
    }

    /// A TANK IS WHERE IT STANDS, FROM WHERE THE PLAYER STANDS AND FACES, and what turns its turret
    /// is where the turret is, aside or off its tank. In the sight the player's ears are in the
    /// head of whoever is at it, and face as the camera does. Mutants: a tank told upside down or
    /// by the world's own directions, a turret's drive that stays with the hull, ears that stay at
    /// the camera.
    #[test]
    fn a_tank_is_heard_from_where_it_stands() {
        for kind in shipped_kinds() {
            let mut studio = Studio::new(0);
            let world = studio.app.world_mut();
            let stands = Transform::from_xyz(30.0, 4.0, -12.0).with_rotation(Quat::from_euler(
                EulerRot::YXZ,
                1.1,
                0.2,
                -0.1,
            ));
            let gearbox = TankTransmission::from_spec(kind.drivetrain().trans());
            let tank = (world.spawn((kind.share(), gearbox, stands, Controlled))).id();
            built(world, tank);
            let turret = world.get::<Rig>(tank).unwrap().turret;
            (world.get_mut::<Transform>(turret).unwrap()).rotate_y(0.7);
            let camera =
                Transform::from_xyz(20.0, 9.0, -3.0).looking_at(stands.translation, Dir3::Y);
            let mut wearer = world.query_filtered::<&mut Transform, With<SpatialListener3D>>();
            *wearer.single_mut(world).unwrap() = camera;
            for view in [SightMode::ThirdPerson, SightMode::Gunner] {
                studio.app.insert_resource(view);
                studio.app.update();
                let world = studio.app.world();
                let ears = match view {
                    SightMode::ThirdPerson => camera.translation,
                    SightMode::Gunner => {
                        let (seat, ears) = places::head(kind).unwrap();
                        let seat = world.get::<SimParts>(tank).unwrap().0[seat];
                        (world.get::<GlobalTransform>(seat).unwrap()).transform_point(ears)
                    }
                };
                let from = |at: Vec3| camera.rotation.inverse() * (at - ears);
                let node = world.get::<Aboard>(tank).unwrap().node;
                let node = world.get::<TankNode>(node).unwrap();
                let on_it = Vec3::new(1.0, 2.0, 3.0);
                let heard = node.place(Source::Hull(on_it)).unwrap();
                let ought = from(stands.transform_point(on_it));
                assert!(heard.distance(ought) < 1e-3, "{heard}, not {ought}");
                let gear = kind.sheet().turret.traverse_gear.beside_node();
                let turret = world.get::<GlobalTransform>(turret).unwrap();
                let ought = from(turret.transform_point(gear));
                let heard = node.place(Source::TraverseGear).unwrap();
                assert!(heard.distance(ought) < 1e-3, "{heard}, not {ought}");
            }
        }
    }

    /// WHAT LIES TOGETHER TO THE EAR IS HEARD AS ONE SOUND, AND NOBODY HEARS IT JOIN OR PART: a
    /// tank far off costs one way through the head, a near one many, and a tank that comes nearer
    /// makes no step in the sound. Mutants: parts that join at once, or jump from way to way; one
    /// that joins what has joined another; a tank whose parts never join.
    #[test]
    fn what_lies_together_is_heard_as_one() {
        let kind = shipped_kinds().next().unwrap();
        let of = |far_m: f32| TankNode {
            at: Vec3::new(0.3, -0.05, -1.0) * far_m,
            own: true,
            ..TankNode::of(kind)
        };
        let ways = |tank: &Tank| tank.ways.iter().flatten().count();
        let places = due(kind);
        let tone: Vec<f32> = (0..BLOCK * 400)
            .map(|n| (n as f32 * 300.0 * TAU / rate()).sin())
            .collect();
        let (mut tank, silence) = (Tank::new(of(8.0), BLOCK), [0.0; BLOCK]);
        let (mut counts, mut last, mut roughest) = (Vec::new(), [[0.0; 2]; EARS], 0.0_f32);
        // Fixture: out to 400 m and back, past every angle at which two parts join or part.
        for (n, block) in tone.chunks(BLOCK).enumerate() {
            let there = 1.0 - (n as f32 / 200.0 - 1.0).abs();
            tank.node = of(8.0 * 50.0_f32.powf(there));
            let mut inputs = [&silence[..]; PARTS];
            for (input, _) in &places {
                inputs[*input] = block;
            }
            let [mut left, mut right] = [[0.0; BLOCK]; EARS];
            tank.hear(&inputs, &mut [&mut left, &mut right], &mut [0.0; BLOCK]);
            counts.push(ways(&tank));
            for (last, ear) in last.iter_mut().zip([left, right]) {
                let run: Vec<f32> = last.iter().chain(&ear).copied().collect();
                let loud = ear.iter().fold(1e-9, |loud: f32, x| loud.max(x.abs()));
                if n > 1 {
                    let bends = run.windows(3).map(|x| (x[2] - 2.0 * x[1] + x[0]).abs());
                    roughest = roughest.max(bends.fold(0.0, f32::max) / loud);
                }
                *last = [ear[BLOCK - 2], ear[BLOCK - 1]];
            }
        }
        let (near, far) = (counts[2], counts[200]);
        assert!(near > 6 && far == 1, "{near} near, {far} far");
        // The tone's own bend.
        let bend = (300.0 * TAU / rate()).powi(2);
        assert!(
            roughest < 1.5 * bend,
            "{roughest}, and the tone bends by {bend}"
        );
    }

    /// ONLY THE HULL AROUND THE PLAYER ANSWERS what its tracks run over: another's far off would be
    /// heard as a knock on their own. Mutant: a hull that answers for every tank.
    #[test]
    fn only_the_players_own_hull_answers() {
        let kind = shipped_kinds().next().unwrap();
        let answers = |own: bool, input: usize| {
            let node = TankNode {
                own,
                ..TankNode::of(kind)
            };
            let (mut tank, silence) = (Tank::new(node, BLOCK), [0.0; BLOCK]);
            let (mut inputs, mut room) = ([&silence[..]; PARTS], [0.0; BLOCK]);
            let tone = tone();
            inputs[input] = &tone[..BLOCK];
            let [mut left, mut right] = [[0.0; BLOCK]; EARS];
            assert!(tank.hear(&inputs, &mut [&mut left, &mut right], &mut room));
            room.iter().any(|x| *x != 0.0)
        };
        for bump in tracks::synth::BUMPS.into_iter().flatten() {
            assert!(answers(true, TRACKS + bump) && !answers(false, TRACKS + bump));
        }
    }

    /// A DEVICE WITH ONE CHANNEL HAS NO HEAD BETWEEN ITS EARS: the sum of two that have a sound one
    /// after the other is a comb, which moves as the camera turns. Mutant: the head kept there, for
    /// what a tank makes as long as it lives or for any other sound.
    #[test]
    fn one_channel_is_heard_past_the_head() {
        for one in [false, true] {
            let mut studio = Studio::new(100);
            studio.app.insert_resource(OneChannel(one));
            let clip = studio.tone(1.0);
            let kind = shipped_kinds().next().unwrap();
            let world = studio.app.world_mut();
            world.spawn((
                Layer::Breech,
                SamplePlayer::new(clip),
                Transform::from_xyz(5.0, 0.0, 0.0),
                sample_effects![placed(1.0, 0.0)],
            ));
            let gearbox = TankTransmission::from_spec(kind.drivetrain().trans());
            let tank = (world.spawn((kind.share(), gearbox, Transform::IDENTITY))).id();
            built(world, tank);
            let right = leads(&studio.roll(0.3));
            assert!(
                if one {
                    right.abs() < 1e-4
                } else {
                    right > 1e-2
                },
                "{right}"
            );
            let world = studio.app.world();
            let node = world.get::<Aboard>(tank).unwrap().node;
            assert_eq!(world.get::<TankNode>(node).unwrap().speakers, one);
        }
    }

    /// A part that has fallen silent costs nothing, and the tank's node sleeps with the last of
    /// them. A mutant that keeps a part whose filters have run out.
    #[test]
    fn a_silent_part_is_forgotten() {
        let kind = shipped_kinds().next().unwrap();
        let mut tank = Tank::new(TankNode::of(kind), BLOCK);
        let (tone, silence) = (tone(), [0.0; BLOCK]);
        let mut sounds = |sound: &[f32]| {
            let mut inputs = [&silence[..]; PARTS];
            inputs[0] = sound;
            let [mut left, mut right, mut room] = [[0.0; BLOCK]; 3];
            tank.hear(&inputs, &mut [&mut left, &mut right], &mut room)
        };
        assert!(!sounds(&silence) && sounds(&tone[..BLOCK]));
        // Fixture: a tenth of a second, in which the lowest seat's filter has long rung out.
        let blocks = RATE.get() as usize / 10 / BLOCK;
        assert!((0..blocks).any(|_| !sounds(&silence)));
    }

    /// A RECORDING IN TWO CHANNELS IS ONE SOUND AT ITS PLACE, its first, and whole around the
    /// player. Mutants: the sum of two channels, which is thinner than either.
    #[test]
    fn a_place_has_one_channel() {
        let mut studio = Studio::new(100);
        let rate = RATE.get() as usize;
        let second = vec![
            vec![0.0; rate],
            tone().into_iter().cycle().take(rate).collect(),
        ];
        let clip = (studio.app.world_mut().resource_mut::<Assets<AudioSample>>())
            .add(AudioSample::new(second, RATE));
        let mut heard = |place: PlacedNode| {
            let sound = (
                Layer::Breech,
                SamplePlayer::new(clip.clone()),
                Transform::from_xyz(1.0, 0.0, 0.0),
                sample_effects![place],
            );
            let sound = studio.app.world_mut().spawn(sound).id();
            let heard = peaks(&studio.roll(0.3));
            studio.app.world_mut().despawn(sound);
            studio.roll(0.5);
            heard
        };
        assert!(peak(&[heard(placed(1.0, 1.0))]) < 1e-4);
        let [left, right] = heard(around());
        assert!(left < 1e-4 && right > 0.01, "{left}, {right}");
    }
}
