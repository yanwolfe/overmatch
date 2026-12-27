//! The node that makes one engine's sound from where its crank stands.
//!
//! A recording is a [`Loop`] of an engine that holds its revs, cut on whole engine cycles: two turns
//! of the crank, in which every cylinder fires once. The two loops either side of the revs are read
//! at the one place the crank stands at, so neither starts over and neither beats against the other.
//! Each is split into its notes, which repeat with the cycle, and its breath, which does not: the
//! breath plays at its own speed and only swells with the crank, for breath that rises with the revs
//! sounds like a mouth over a microphone. Under both, every cylinder's bang is made here, harder and
//! sharper the more the engine burns.

use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI, TAU};

use bevy::prelude::{Component, FloatExt};
use firewheel::channel_config::{ChannelConfig, ChannelCount};
use firewheel::collector::ArcGc;
use firewheel::diff::{Diff, Patch};
use firewheel::event::ProcEvents;
use firewheel::node::{
    AudioNode, AudioNodeInfo, AudioNodeProcessor, ConstructProcessorContext, EmptyConfig,
    NodeError, ProcBuffers, ProcExtra, ProcInfo, ProcessStatus,
};
use firewheel::sample_resource::SampleResource;
use serde::Deserialize;

use super::super::mix::{EngineMix, Pitch, mix};
use super::super::output::RATE;
use crate::checked::Positive;
use crate::sim_tick::SIM_STEP;
use crate::vfx::ViewRng;

/// What the node gives, by port: the exhausts in the left ear and in the right, the engine as its
/// crew hears it, and the weight under it. Of a tank that is not the player's own the first two are
/// one sound and the others silent.
const PORTS: usize = 4;
/// Resolution: how often a loop's playing speed, the levels and the bangs' shape are worked out. At
/// 1.3 ms a step is under any that an ear tells from a glide.
const STEP: usize = 64;
/// Resolution: the most a loop is played faster than recorded, a bound on what one step reads.
/// [`Recorded::refused`] holds neighbours to it, and [`Make::sounding`] what lies past the last.
const FASTEST: usize = 2;
/// The samples one step reads: its own at the fastest, the three more that the curve between two
/// needs, and one each for a start between two samples and for rounding.
const READ: usize = FASTEST * STEP + 5;

/// How a recording was cut.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub(in crate::sfx) struct Cut {
    pub cycles: u32,
    pub samples_per_cycle: u32,
    /// How strong the breath is through one cycle, around 1.
    pub pulse: Vec<f32>,
}

/// An engine that holds its revs, as recorded.
pub(in crate::sfx) struct Loop {
    pub cut: Cut,
    /// Samples before its start and after its end, so that a read never has to turn around.
    pub lead: usize,
    /// The notes and the breath, a channel each.
    pub sound: ArcGc<dyn SampleResource + Send + Sync>,
}

impl Loop {
    fn samples(&self) -> usize {
        (self.cut.cycles * self.cut.samples_per_cycle) as usize
    }

    fn rpm(&self) -> f32 {
        120.0 * rate() / self.cut.samples_per_cycle as f32
    }
}

/// One kind of engine at rising revs, heard from outside the tank and from its crew's seats.
pub(in crate::sfx) struct Recorded {
    pub outside: Vec<Loop>,
    pub inside: Vec<Loop>,
}

impl Recorded {
    /// Why the loops cannot be played.
    pub(super) fn refused(&self) -> Option<String> {
        for (side, loops) in [("outside", &self.outside), ("inside", &self.inside)] {
            if loops.len() < 2 {
                return Some(format!("{side}: an engine's revs run between two loops"));
            }
            for (n, one) in (1..).zip(loops) {
                let cut = &one.cut;
                if one.samples() == 0 || cut.pulse.is_empty() {
                    return Some(format!("{side} {n}: it has no cycle, or no pulse"));
                }
                if !(cut.pulse.iter()).all(|swell| swell.is_finite()) {
                    return Some(format!("{side} {n}: its pulse is not all numbers"));
                }
                if one.lead < READ {
                    return Some(format!(
                        "{side} {n}: a `lead` of {} samples, where one reading takes {READ}",
                        one.lead
                    ));
                }
                let (held, needed) = (one.sound.len_frames(), one.samples() + 2 * one.lead);
                if held != needed as u64 || one.sound.num_channels().get() != 2 {
                    return Some(format!(
                        "{side} {n}: {held} samples in {} channels, where its facts want {needed} \
                         in 2",
                        one.sound.num_channels()
                    ));
                }
            }
            if !(loops.windows(2))
                .map(|two| two[1].rpm() / two[0].rpm())
                .all(|climbs| climbs > 1.0 && climbs <= FASTEST as f32)
            {
                return Some(format!(
                    "{side}: the loops' revs must rise, each to at most {FASTEST} times the last"
                ));
            }
        }
        None
    }
}

/// One tank's engine, the same for as long as the tank lives.
pub(in crate::sfx) struct Make {
    pub recorded: ArcGc<Recorded>,
    pub idle_rpm: f32,
    pub governed_rpm: f32,
    pub cylinders: usize,
    pub peak_torque_nm: f32,
    /// What its exhaust pipes ring at.
    pub pipe_hz: [f32; 3],
    pub silenced: bool,
    /// What is left in the pipes when the throttle shuts goes off by itself, as petrol does.
    pub spits: bool,
    pub seed: u64,
}

impl Make {
    /// The revs the recordings are read at, and the bangs come at.
    fn sounding(&self, rpm: f32, pitch: &Pitch) -> f32 {
        let Recorded { outside, inside } = &*self.recorded;
        let [highest, highest_inside] = [outside, inside].map(|side| side[side.len() - 1].rpm());
        let (bend, end) = (pitch.true_to.0 * highest, pitch.reaches.0 * highest);
        let climb = (end - bend) / (self.governed_rpm - bend).max(end - bend);
        (rpm.min(bend) + (rpm - bend).max(0.0) * climb)
            .min(FASTEST as f32 * highest.min(highest_inside))
    }
}

#[derive(Component, Diff, Patch, Clone)]
pub(in crate::sfx) struct EngineNode {
    #[diff(skip)]
    pub make: ArcGc<Make>,
    /// 0 is a crank at rest, which is silent.
    pub rpm: f32,
    /// [`EngineRun::burn`](crate::track::sim::EngineRun::burn).
    pub burn: f32,
    /// The player sits in this tank.
    pub own: bool,
}

impl AudioNode for EngineNode {
    type Configuration = EmptyConfig;

    fn info(&self, _config: &Self::Configuration) -> Result<AudioNodeInfo, NodeError> {
        Ok(AudioNodeInfo::new()
            .debug_name("engine")
            .channel_config(ChannelConfig {
                num_inputs: ChannelCount::ZERO,
                num_outputs: ChannelCount::new(PORTS as u32).expect("four are under the most"),
            }))
    }

    fn construct_processor(
        &self,
        _config: &Self::Configuration,
        _cx: ConstructProcessorContext,
    ) -> Result<impl AudioNodeProcessor, NodeError> {
        Ok(Engine::new(self.clone(), &mix().engine))
    }
}

/// Where the crank has come to, in engine cycles, and how many samples of breath have gone.
#[derive(Clone, Copy)]
struct Place {
    turned: f64,
    breathed: u64,
}

/// One step's way through the loops.
#[derive(Clone, Copy)]
struct Span {
    place: Place,
    /// Engine cycles in a sample.
    turns: f64,
    /// Of a loop's length, how far on from `place` it is read.
    apart: f64,
    /// How deep the breath swells with the crank.
    swells: f32,
    frames: usize,
}

/// A step of the notes and of the breath, as recorded.
type Reading = [[f32; STEP]; 2];

/// The two loops either side of `rpm`, each by its share.
fn read(loops: &[Loop], rpm: f32, span: Span) -> Reading {
    let above = loops[1..loops.len() - 1].partition_point(|one| one.rpm() < rpm) + 1;
    let [low, high] = [&loops[above - 1], &loops[above]];
    let share = ((rpm - low.rpm()) / (high.rpm() - low.rpm())).clamp(0.0, 1.0);
    let (of_high, of_low) = (share * FRAC_PI_2).sin_cos();
    let mut reading = [[0.0; STEP]; 2];
    for (one, share) in [(low, of_low), (high, of_high)] {
        if share > 0.0 {
            one.add(&mut reading, share, span);
        }
    }
    reading
}

impl Loop {
    fn add(&self, [notes, breath]: &mut Reading, share: f32, span: Span) {
        let Span {
            place,
            turns,
            apart,
            swells,
            frames,
        } = span;
        let Cut {
            cycles,
            samples_per_cycle,
            pulse,
        } = &self.cut;
        let (cycles, per_cycle) = (f64::from(*cycles), f64::from(*samples_per_cycle));
        // Whole cycles apart, so that both readings stand at the same place of the crank.
        let cycle = (place.turned + (cycles * apart).floor()) % cycles;
        let from = cycle * per_cycle;
        let speed = turns * per_cycle;
        let first = from as usize;
        let mut around = [0.0; READ];
        let wanted = (from - first as f64 + speed * frames as f64) as usize + 4;
        self.sound.fill_buffers(
            &mut [&mut around],
            0..wanted,
            (self.lead + first - 1) as u64,
        );
        for (n, out) in notes[..frames].iter_mut().enumerate() {
            let at = from - first as f64 + speed * n as f64;
            let near = at as usize;
            *out += share * between(&around[near..near + 4], (at - near as f64) as f32);
        }
        let from =
            (place.breathed as usize + (self.samples() as f64 * apart) as usize) % self.samples();
        let mut both = [[0.0; STEP]; 2];
        let [unheard, air] = &mut both;
        self.sound
            .fill_buffers(&mut [unheard, air], 0..frames, (self.lead + from) as u64);
        for (n, out) in breath[..frames].iter_mut().enumerate() {
            let at = (cycle + turns * n as f64).fract() * pulse.len() as f64;
            let near = (at as usize).min(pulse.len() - 1);
            let swell =
                pulse[near].lerp(pulse[(near + 1) % pulse.len()], (at - near as f64) as f32);
            *out += share * air[n] * 1.0_f32.lerp(swell, swells).max(0.0);
        }
    }
}

/// The curve through four samples, `on` of the way from the second to the third (Catmull-Rom).
fn between(samples: &[f32], on: f32) -> f32 {
    let [a, b, c, d] = samples else {
        unreachable!("the curve is through four samples")
    };
    b + 0.5 * on * (c - a + on * (2.0 * a - 5.0 * b + 4.0 * c - d + on * (3.0 * (b - c) + d - a)))
}

/// One note of a pipe, struck by what goes through it.
#[derive(Clone, Copy)]
struct Note {
    keeps: f32,
    turns: f32,
    level: f32,
    was: [f32; 2],
}

impl Note {
    /// A resonance at `hz` whose Q is `rings`.
    fn new(hz: f32, rings: f32, level: f32) -> Self {
        let keeps = (-PI * hz / rings / rate()).exp();
        Self {
            keeps: keeps * keeps,
            turns: 2.0 * keeps * (TAU * hz / rate()).cos(),
            level: (1.0 - keeps) * level,
            was: [0.0; 2],
        }
    }

    fn struck(&mut self, by: f32) -> f32 {
        let [last, before] = self.was;
        let now = self.turns * last - self.keeps * before + self.level * by;
        self.was = [now, last];
        now
    }
}

/// One exhaust of the two ([`crate::spec::ExhaustSpec`]).
struct Pipe {
    /// A bang is the difference of two falls, a fast one that gives it its edge and a slow one.
    falling: [f32; 2],
    was: [f32; 2],
    notes: [Note; 3],
    /// Two filters, of which the difference is the band of torn air.
    torn: [f32; 2],
}

fn rate() -> f32 {
    RATE.get() as f32
}

/// How much of the way a first-order fall goes in `samples`, one that has done 1 - 1/e of it in
/// `seconds`.
fn goes(samples: usize, seconds: f32) -> f32 {
    1.0 - (-(samples as f32) / rate() / seconds).exp()
}

/// The same for a filter's corner at `hz`, each sample.
fn passes(hz: f32) -> f32 {
    1.0 - (-TAU * hz / rate()).exp()
}

/// Resolution: the revs come in steps, one a tick or one a picture. Followed over as long as a tick
/// they glide.
const REVS_FOLLOW_S: f32 = SIM_STEP.timestep.as_secs_f32();

struct Engine {
    node: EngineNode,
    mix: &'static EngineMix,
    rng: ViewRng,
    rpm: f32,
    burn: f32,
    place: Place,
    /// No two cylinders bang alike.
    strength: Vec<f32>,
    /// Cylinders fired, from the crank's own zero.
    fired: u64,
    pipes: [Pipe; 2],
    /// The low notes of each voice: left, right, from inside.
    lows: [f32; 3],
    /// How much of what the pipes held when the throttle shut has still to go off, from 1 to 0.
    unburnt: f32,
}

impl Engine {
    fn new(node: EngineNode, mix: &'static EngineMix) -> Self {
        let make = &node.make;
        let mut rng = ViewRng::seeded(make.seed);
        let differ = mix.bangs.0.cylinders_differ.0;
        let strength = (0..make.cylinders)
            .map(|_| 1.0 + rng.range(-differ, differ))
            .collect();
        let turned = f64::from(rng.next_f32());
        let notes = std::array::from_fn(|n| {
            let (rings, level) = mix.pipes_ring.0[n];
            Note::new(make.pipe_hz[n], rings.0, level.0)
        });
        Self {
            rpm: node.rpm,
            burn: node.burn,
            strength,
            place: Place {
                turned,
                breathed: rng.range(0.0, rate()) as u64,
            },
            fired: (turned * make.cylinders as f64) as u64,
            pipes: [(); 2].map(|()| Pipe {
                falling: [0.0; 2],
                was: [0.0; 2],
                notes,
                torn: [0.0; 2],
            }),
            lows: [0.0; 3],
            unburnt: 0.0,
            rng,
            mix,
            node,
        }
    }

    /// `frames` samples, at most a [`STEP`], in every port.
    fn step(&mut self, frames: usize) -> [[f32; STEP]; PORTS] {
        let (mix, make) = (self.mix, &*self.node.make);
        self.rpm += (self.node.rpm - self.rpm) * goes(frames, REVS_FOLLOW_S);
        self.burn += (self.node.burn - self.burn) * goes(frames, mix.load_follows_s.0.0);
        let (rpm, burn) = (self.rpm, self.burn);
        let of_burn = |(none, full): (Positive, Positive)| none.0.lerp(full.0, burn);
        let share = |(from, to): (f32, f32), at: f32| ((at - from) / (to - from)).clamp(0.0, 1.0);
        let revs = share((make.idle_rpm, make.governed_rpm), rpm);
        let of_revs = |(idle, governed): (Positive, Positive)| idle.0.lerp(governed.0, revs);
        let size = (make.peak_torque_nm / mix.torque_nm.0.0).powf(mix.size_grows.0.0);
        let (dead, whole) = mix.dies_between.0;
        let alive = share((dead.0, whole.0), rpm / make.idle_rpm) * size;

        let sounding = make.sounding(rpm, &mix.pitch.0);
        // Two turns of the crank to a cycle.
        let turns = f64::from(sounding) / 120.0 / f64::from(RATE.get());
        let (notes, breath) = (&mix.notes.0, &mix.breath.0);
        let (growls, level, bright) = (
            of_burn(notes.growls),
            of_burn(notes.level),
            of_burn(notes.bright),
        );
        let (low, air) = (passes(notes.bright_from_hz.0), of_burn(breath.level));
        let loudness = alive * of_revs(mix.revs_level.0);
        let voice = |lows: &mut f32, loops: &[Loop], apart: f64| {
            let span = Span {
                place: self.place,
                turns,
                apart,
                swells: of_burn(breath.swells),
                frames,
            };
            let [mut sound, breath] = read(loops, sounding, span);
            for (sound, breath) in sound.iter_mut().zip(breath) {
                let note = (*sound * growls).tanh() * level;
                *lows += (note - *lows) * low;
                *sound = (*lows + (note - *lows) * bright + breath * air) * loudness;
            }
            sound
        };
        let [left_low, right_low, inside_low] = &mut self.lows;
        let left = voice(left_low, &make.recorded.outside, 0.0);
        let mut ports = if self.node.own {
            let right = voice(right_low, &make.recorded.outside, 0.5);
            let inside = voice(inside_low, &make.recorded.inside, 0.0);
            [left, right, inside, [0.0; STEP]]
        } else {
            [left, left, [0.0; STEP], [0.0; STEP]]
        };

        let (bangs, torn, spits) = (&mix.bangs.0, &mix.torn.0, &mix.spits.0);
        let grown = |(none, full): (Positive, Positive), power: Positive| {
            none.0.lerp(full.0, burn.powf(power.0))
        };
        let bang = grown(bangs.level, bangs.grows);
        let uneven = of_revs(bangs.uneven) * (1.0 + bangs.pulling_strays.0 * burn);
        let falls = [bangs.fall_s.0, of_burn(bangs.rise_s)].map(|s| (-1.0 / rate() / s).exp());
        let tears =
            grown(torn.level, torn.grows) * if make.silenced { torn.silenced.0 } else { 1.0 };
        let band = [torn.to_hz.0, torn.from_hz.0].map(passes);
        if burn >= spits.under_burn.0 {
            self.unburnt = 1.0;
        } else {
            self.unburnt *= 1.0 - goes(frames, spits.for_s.0);
        }
        let spitting = if make.spits && burn < spits.under_burn.0 {
            spits.chance.0 * self.unburnt
        } else {
            0.0
        };
        let [left, right, _, under] = &mut ports;
        let heard = left.iter_mut().zip(right).zip(under).take(frames);
        for (n, ((left, right), under)) in heard.enumerate() {
            let turned = self.place.turned + turns * n as f64;
            let fired = (turned * make.cylinders as f64) as u64;
            if fired != self.fired {
                self.fired = fired;
                let cylinder = (fired % make.cylinders as u64) as usize;
                let mut strength =
                    bang * self.strength[cylinder] * (1.0 + self.rng.range(-uneven, uneven));
                if self.rng.next_f32() < spitting {
                    strength *= spits.level.0;
                }
                for falling in &mut self.pipes[cylinder % 2].falling {
                    *falling += strength;
                }
            }
            let mut weight = 0.0;
            let out = [0, 1].map(|side| {
                let pipe = &mut self.pipes[side];
                pipe.falling[0] *= falls[0];
                pipe.falling[1] *= falls[1];
                let push = pipe.falling[0] - pipe.falling[1];
                let [last, before] = pipe.was;
                pipe.was = [push, last];
                let [deep, middle, high] =
                    (pipe.notes.each_mut()).map(|note| note.struck(push - before));
                weight += deep;
                let noise = self.rng.range(-1.0, 1.0) * push * push * tears;
                pipe.torn[0] += (noise - pipe.torn[0]) * band[0];
                pipe.torn[1] += (pipe.torn[0] - pipe.torn[1]) * band[1];
                (deep + middle + high + pipe.torn[0] - pipe.torn[1]) * alive
            });
            if self.node.own {
                *left += out[0];
                *right += out[1];
                *under = (weight * mix.weight_drives.0.0).tanh() * alive;
            } else {
                // As loud together as one in each ear.
                let both = (out[0] + out[1]) * FRAC_1_SQRT_2;
                *left += both;
                *right += both;
            }
        }
        self.place.turned += turns * frames as f64;
        self.place.breathed += frames as u64;
        ports
    }

    /// The crank is at rest, and what it did last has rung out.
    fn rests(&self) -> bool {
        self.node.rpm <= 0.0 && self.rpm < self.mix.dies_between.0.0.0 * self.node.make.idle_rpm
    }
}

impl AudioNodeProcessor for Engine {
    fn events(&mut self, _info: &ProcInfo, events: &mut ProcEvents, _extra: &mut ProcExtra) {
        for patch in events.drain_patches::<EngineNode>() {
            self.node.apply(patch);
        }
    }

    fn process(
        &mut self,
        info: &ProcInfo,
        buffers: ProcBuffers,
        _extra: &mut ProcExtra,
    ) -> ProcessStatus {
        if self.rests() {
            return ProcessStatus::ClearAllOutputs;
        }
        for from in (0..info.frames).step_by(STEP) {
            let frames = STEP.min(info.frames - from);
            let ports = self.step(frames);
            for (out, port) in buffers.outputs.iter_mut().zip(ports) {
                out[from..from + frames].copy_from_slice(&port[..frames]);
            }
        }
        ProcessStatus::OutputsModified
    }
}

#[cfg(test)]
pub(super) mod fixture {
    use bevy_seedling::prelude::AudioSample;

    use super::*;

    /// The revs of the loops, the last two as far apart as they may be.
    pub(in super::super) const RPM: [f32; 3] = [600.0, 1000.0, 2000.0];
    const LEAD: usize = 200;

    pub(in super::super) fn loops(tone: f32, breath: f32) -> Vec<Loop> {
        loops_of([tone; 3], breath)
    }

    /// Loops of ten cycles, whose notes are one tone of six periods a cycle, `tones` loud, and
    /// whose breath is a level of `breath`.
    pub(super) fn loops_of(tones: [f32; 3], breath: f32) -> Vec<Loop> {
        let one = |(rpm, tone)| {
            let (cycles, samples_per_cycle) = (10, (rate() * 120.0 / rpm) as u32);
            let samples = (cycles * samples_per_cycle) as usize + 2 * LEAD;
            let turned = |n: usize| (n as f32 - LEAD as f32) / samples_per_cycle as f32;
            let notes = (0..samples).map(|n| tone * (TAU * 6.0 * turned(n).fract()).sin());
            let sound = AudioSample::new(vec![notes.collect(), vec![breath; samples]], RATE);
            Loop {
                cut: Cut {
                    cycles,
                    samples_per_cycle,
                    pulse: vec![1.0; 4],
                },
                lead: LEAD,
                sound: sound.get(),
            }
        };
        RPM.into_iter().zip(tones).map(one).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::fixture::{RPM, loops, loops_of};
    use super::*;
    use crate::sfx::mix::Mix;

    /// An engine of `cylinders` that burns all it can, by the shipped mix but for what `spoil`
    /// changes in it.
    fn engine(tone: f32, cylinders: usize, rpm: f32, spoil: fn(&mut EngineMix)) -> Engine {
        engine_of([tone; 3], cylinders, rpm, spoil)
    }

    fn engine_of(tones: [f32; 3], cylinders: usize, rpm: f32, spoil: fn(&mut EngineMix)) -> Engine {
        let mix = Box::leak(Box::new(Mix::shipped()));
        // True as far as there are recordings, whatever the taste.
        (mix.engine.pitch.0.true_to, mix.engine.pitch.0.reaches) = (Positive(1.0), Positive(1.2));
        spoil(&mut mix.engine);
        let make = Make {
            recorded: ArcGc::new(Recorded {
                outside: loops_of(tones, 0.0),
                inside: loops_of(tones, 0.0),
            }),
            idle_rpm: RPM[0],
            governed_rpm: 1.5 * RPM[2],
            cylinders,
            peak_torque_nm: mix.engine.torque_nm.0.0,
            pipe_hz: [50.0, 100.0, 200.0],
            silenced: false,
            spits: false,
            seed: 7,
        };
        let node = EngineNode {
            make: ArcGc::new(make),
            rpm,
            burn: 1.0,
            own: false,
        };
        Engine::new(node, &mix.engine)
    }

    /// Next to nothing.
    const NONE: Positive = Positive(1e-9);

    fn without_bangs(mix: &mut EngineMix) {
        mix.bangs.0.level = (NONE, NONE);
    }

    fn heard(engine: &mut Engine, seconds: f32) -> Vec<f32> {
        let steps = (seconds * rate()) as usize / STEP;
        (0..steps).flat_map(|_| engine.step(STEP)[0]).collect()
    }

    fn loudest(sound: &[f32]) -> f32 {
        sound
            .iter()
            .fold(0.0, |peak, sample| peak.max(sample.abs()))
    }

    /// A player tells the revs by ear, and other tanks' by nothing else: the recordings' notes and
    /// the bangs both go by the crank, on a recording and between two. Mutants: a cylinder that fires
    /// every turn, two loops each read at its own place, which cancel.
    #[test]
    fn notes_and_bangs_go_by_the_crank() {
        const SECONDS: f32 = 8.0;
        for rpm in [0.8 * RPM[0], RPM[0], 0.5 * (RPM[1] + RPM[2]), RPM[2]] {
            let cycles = SECONDS * rpm / 120.0;
            let sound = heard(&mut engine(0.2, 12, rpm, without_bangs), SECONDS);
            let rises = sound.windows(2).filter(|two| two[0] < 0.0 && two[1] >= 0.0);
            let periods = rises.count() as f32;
            assert!(
                (periods - 6.0 * cycles).abs() < 2.0,
                "{periods} periods in {cycles} cycles at {rpm} rpm"
            );

            let alike: fn(&mut EngineMix) = |mix| mix.bangs.0.uneven = (NONE, NONE);
            let sound = heard(&mut engine(0.0, 1, rpm, alike), SECONDS);
            let loud = 0.5 * loudest(&sound);
            // A bang has died away long before the next, a cycle on.
            let apart = (0.5 * 120.0 / rpm * rate()) as usize;
            let (mut bangs, mut last) = (0.0, None::<usize>);
            for (n, sample) in sound.iter().enumerate() {
                if sample.abs() > loud && last.is_none_or(|last| n - last > apart) {
                    (bangs, last) = (bangs + 1.0, Some(n));
                }
            }
            assert!(
                (bangs - cycles).abs() < 2.0,
                "{bangs} bangs of one cylinder in {cycles} cycles at {rpm} rpm"
            );
        }
    }

    /// An engine that revs up and down through its recordings is one engine: a jump in its sound is
    /// a click in the player's ear, once for every gear. Where it stops, it sounds as one that was
    /// always there. Mutants: a loop that starts over when it comes in, which then works against its
    /// neighbour, one read short of a step at its fastest, one without its lead.
    #[test]
    fn revving_through_the_recordings_never_clicks() {
        let mut engine = engine(0.2, 12, 0.5 * RPM[0], without_bangs);
        let mut sound = Vec::new();
        let (least, most, between) = (0.5 * RPM[0], 2.0 * RPM[2], 0.5 * (RPM[1] + RPM[2]));
        for (from, to) in [(least, most), (most, least), (least, between)] {
            for part in 0..5_000 {
                engine.node.rpm = from.lerp(to, part as f32 / 5_000.0);
                sound.extend(engine.step(STEP)[0]);
            }
        }
        let jumps = sound.windows(2).map(|two| (two[1] - two[0]).abs());
        let (jump, peak) = (jumps.fold(0.0, f32::max), loudest(&sound));
        assert!(peak > 0.1, "{peak}");
        assert!(jump < 0.05 * peak, "a jump of {jump} in a sound of {peak}");

        let settled = |mut engine: Engine| {
            heard(&mut engine, 1.0);
            loudest(&heard(&mut engine, 1.0))
        };
        let (came, always) = (
            settled(engine),
            settled(self::engine(0.2, 12, between, without_bangs)),
        );
        assert!((came / always - 1.0).abs() < 0.02, "{came} and {always}");
    }

    /// A tank that idles sounds of the idling recording, never of a faster one turned slowly.
    /// Mutant: the same two loops at all revs.
    #[test]
    fn each_recording_is_heard_at_its_own_revs() {
        let tones = [0.1, 0.2, 0.4];
        for (rpm, tone) in RPM.into_iter().zip(tones) {
            let [own, alike] = [tones, [tone; 3]].map(|tones| {
                let mut engine = engine_of(tones, 12, rpm, without_bangs);
                heard(&mut engine, 1.0);
                loudest(&heard(&mut engine, 1.0))
            });
            assert!(
                (own / alike - 1.0).abs() < 0.02,
                "{rpm} rpm: {own}, {alike}"
            );
        }
    }

    /// Under load an engine is louder and brighter at the same revs, which is how a tank that climbs
    /// is told from one that coasts. Mutants: a burn that never reaches the bangs or the notes.
    #[test]
    fn an_engine_that_burns_more_is_louder_and_brighter() {
        for spoil in [without_bangs as fn(&mut EngineMix), |_| ()] {
            let [coasts, idles, pulls] = [0.0, 0.15, 1.0].map(|burn| {
                let mut engine = engine(0.2, 12, RPM[1], spoil);
                engine.node.burn = burn;
                heard(&mut engine, 1.0);
                let sound = heard(&mut engine, 2.0);
                let power = |sound: &mut dyn Iterator<Item = f32>| {
                    sound.map(|x| f64::from(x).powi(2)).sum::<f64>()
                };
                let whole = power(&mut sound.iter().copied());
                let edges = power(&mut sound.windows(2).map(|two| two[1] - two[0]));
                (whole, edges / whole)
            });
            assert!(coasts.0 > 0.0);
            assert!(
                coasts.0 < idles.0 && idles.0 < pulls.0,
                "{coasts:?} {idles:?} {pulls:?}"
            );
            assert!(coasts.1 < pulls.1, "{coasts:?} {pulls:?}");
        }
    }

    /// Recordings that do not fit their facts stop the game while it loads: played, they would click
    /// once a cycle, or read past their end.
    #[test]
    fn recordings_that_do_not_fit_their_facts_are_refused() {
        type Spoil = fn(&mut Vec<Loop>);
        let refused = |spoil: Spoil| {
            let mut inside = loops(0.2, 0.1);
            spoil(&mut inside);
            Recorded {
                outside: loops(0.2, 0.1),
                inside,
            }
            .refused()
        };
        assert_eq!(refused(|_| ()), None);
        let spoiled: [(&str, Spoil); 8] = [
            ("`lead`", |loops| loops[0].lead = 10),
            ("between two loops", |loops| loops.truncate(1)),
            ("inside 2: ", |loops| loops[1].cut.samples_per_cycle += 1),
            ("no cycle", |loops| loops[0].cut.cycles = 0),
            ("no pulse", |loops| loops[0].cut.pulse.clear()),
            ("not all numbers", |loops| {
                loops[0].cut.pulse[1] = f32::INFINITY
            }),
            ("must rise", |loops| loops.swap(0, 1)),
            // The same samples as three times the cycles: an engine three times as fast.
            ("must rise", |loops| {
                loops[1].cut.cycles *= 3;
                loops[1].cut.samples_per_cycle /= 3;
            }),
        ];
        for (why, spoil) in spoiled {
            let refused = refused(spoil).unwrap_or_default();
            assert!(refused.contains(why), "{why}: {refused}");
        }
    }
}
