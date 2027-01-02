//! The node that makes one engine's sound from where its crank stands.
//!
//! A recording is a [`Loop`] of an engine that holds its revs, cut on whole engine cycles: two turns
//! of the crank, in which every cylinder fires once. The two loops either side of the revs are read
//! at the one place the crank stands at, so neither starts over and neither beats against the other.
//! Each is split into its notes, which repeat with the cycle, and its breath, which does not: the
//! breath plays at its own speed and only swells with the crank, for breath that rises with the revs
//! sounds like a mouth over a microphone. Under both, every cylinder's bang is made here. Beside
//! them one wheel of the drive sings by its teeth, and the cooling fans blow by the revs.
//!
//! How bright and sharp they are goes by what the engine burns. How loud goes by that only at low
//! revs: one that turns fast is nearly as loud with its throttle shut as pulling.

use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2};

use bevy::prelude::{Component, FloatExt};
use firewheel::collector::ArcGc;
use firewheel::diff::{Diff, Patch};
use firewheel::event::ProcEvents;
use firewheel::node::{
    AudioNode, AudioNodeInfo, AudioNodeProcessor, ConstructProcessorContext, EmptyConfig,
    NodeError, ProcBuffers, ProcExtra, ProcInfo, ProcessStatus,
};
use serde::Deserialize;

use super::super::mix::{EngineMix, Pitch, mix};
use super::super::synth::{Clip, InSteps, Note, STEP, TOLD_FOLLOWS_S, gives, goes, passes, rate};
use super::super::tracks::synth::STILL;
use crate::checked::{Amount, Finite};
use crate::spec::Sings;
use crate::vfx::ViewRng;

/// What the node gives, by port, each heard from a place of its own ([`super::super::hearing`]): the
/// exhausts, the engine itself as its crew hears it, the weight under it, the fans' outlets, and the
/// wheel that sings. Of a pair the first is the left one, and alone where the tank has one. Of a tank
/// that is not the player's own, itself and its weight are silent.
pub(in crate::sfx) const PORTS: usize = 8;
pub(in crate::sfx) const EXHAUSTS: [usize; 2] = [0, 1];
pub(in crate::sfx) const ITSELF: usize = 2;
pub(in crate::sfx) const WEIGHT: usize = 3;
pub(in crate::sfx) const FANS: [usize; 2] = [4, 5];
pub(in crate::sfx) const SONGS: [usize; 2] = [6, 7];
/// Resolution: the most a loop is played faster than recorded, a bound on what one step reads.
/// [`Recorded::refused`] holds neighbours to it, [`Make::sounding`] what lies past the last, and
/// [`Make::refused`] a [`Song`], which stays at that pitch where a belt overruns its tank's top
/// speed.
const FASTEST: usize = 2;
/// The samples one step reads: its own at the fastest, the three more that the curve between two
/// needs, and one each for a start between two samples and for rounding.
const READ: usize = FASTEST * STEP + 5;

/// A recording that goes round.
pub(in crate::sfx) struct Reel {
    /// Samples before its start and after its end, so that a read never has to turn around.
    pub lead: usize,
    pub sound: Clip,
}

impl Reel {
    /// Why it cannot go round in `samples`.
    fn misfit(&self, samples: usize, channels: usize) -> Option<String> {
        if samples == 0 {
            return Some("it has no length".into());
        }
        if self.lead < READ {
            return Some(format!(
                "a `lead` of {} samples, where one reading takes {READ}",
                self.lead
            ));
        }
        let (held, held_in) = (self.sound.len_frames(), self.sound.num_channels());
        let needed = samples + 2 * self.lead;
        (held != needed as u64 || held_in.get() != channels).then(|| {
            format!(
                "{held} samples in {held_in} channels, where its cut wants {needed} in {channels}"
            )
        })
    }

    /// Adds the first channel to `out`, from `from` samples after its start on, `speed` times as fast
    /// as recorded and `loud` times as loud.
    fn glide(&self, from: f64, speed: f64, loud: f32, out: &mut [f32]) {
        let first = from as usize;
        let mut around = [0.0; READ];
        let wanted = (from - first as f64 + speed * out.len() as f64) as usize + 4;
        let start = (self.lead + first - 1) as u64;
        (self.sound).fill_buffers(&mut [&mut around], 0..wanted, start);
        for (n, out) in out.iter_mut().enumerate() {
            let at = from - first as f64 + speed * n as f64;
            let near = at as usize;
            *out += loud * between(&around[near..near + 4], (at - near as f64) as f32);
        }
    }

    /// Both channels as recorded, from `from` samples after its start on.
    fn both(&self, from: usize, frames: usize) -> [[f32; STEP]; 2] {
        let mut channels = [[0.0; STEP]; 2];
        let [left, right] = &mut channels;
        let start = (self.lead + from) as u64;
        (self.sound).fill_buffers(&mut [left, right], 0..frames, start);
        channels
    }
}

/// How a recording was cut.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub(in crate::sfx) struct Cut {
    pub cycles: u32,
    pub samples_per_cycle: u32,
    /// How strong the breath is through one cycle, around 1.
    pub pulse: Vec<Finite>,
}

/// An engine that holds its revs, as recorded.
pub(in crate::sfx) struct Loop {
    pub cut: Cut,
    /// The notes and the breath, a channel each.
    pub reel: Reel,
}

impl Loop {
    fn samples(&self) -> usize {
        (self.cut.cycles * self.cut.samples_per_cycle) as usize
    }

    fn rpm(&self) -> f32 {
        120.0 * rate() / self.cut.samples_per_cycle as f32
    }
}

/// How a singing wheel's recording was cut.
#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub(in crate::sfx) struct Teeth {
    pub teeth: u32,
    pub samples_per_tooth: u32,
}

impl Teeth {
    pub(super) fn samples(self) -> usize {
        (self.teeth * self.samples_per_tooth) as usize
    }

    /// The most teeth a second it can be read at.
    fn fastest(self) -> f32 {
        FASTEST as f32 * rate() / self.samples_per_tooth as f32
    }
}

/// One wheel whose teeth sing as they mesh, in one channel.
pub(in crate::sfx) struct Song {
    pub cut: Teeth,
    pub reel: Reel,
}

impl Song {
    /// Why it cannot be played.
    pub(super) fn refused(&self) -> Option<String> {
        let why = self.reel.misfit(self.cut.samples(), 1);
        why.map(|why| format!("a gear that sings: {why}"))
    }
}

/// Cooling fans at a steady speed: their deep half and their high one, a channel each.
pub(in crate::sfx) struct Fans {
    pub samples: usize,
    pub reel: Reel,
}

impl Fans {
    /// Why they cannot be played.
    pub(super) fn refused(&self) -> Option<String> {
        let why = self.reel.misfit(self.samples, 2);
        why.map(|why| format!("the fans: {why}"))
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
                if one.cut.pulse.is_empty() {
                    return Some(format!("{side} {n}: it has no pulse"));
                }
                if let Some(why) = one.reel.misfit(one.samples(), 2) {
                    return Some(format!("{side} {n}: {why}"));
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
    /// One takes the bangs of both banks, of two each has its own.
    pub exhausts: usize,
    /// What its exhaust pipes ring at.
    pub pipe_hz: [f32; 3],
    pub silenced: bool,
    /// What is left in the pipes when the throttle shuts goes off by itself, as petrol does.
    pub spits: bool,
    pub sings: Sings,
    pub song: ArcGc<Song>,
    /// The belt that one turn of the sprocket moves.
    pub sprocket_m: f32,
    pub fans: ArcGc<Fans>,
    /// The outlets they are heard from, one or two.
    pub outlets: usize,
    pub seed: u64,
}

impl Make {
    /// The revs the recordings are read at, and the bangs and a wheel on the crank go by.
    fn sounding(&self, rpm: f32, pitch: &Pitch) -> f32 {
        let Recorded { outside, inside } = &*self.recorded;
        let [highest, highest_inside] = [outside, inside].map(|side| side[side.len() - 1].rpm());
        let (bend, end) = (pitch.true_to.0 * highest, pitch.reaches.0 * highest);
        let climb = (end - bend) / (self.governed_rpm - bend).max(end - bend);
        (rpm.min(bend) + (rpm - bend).max(0.0) * climb)
            .min(FASTEST as f32 * highest.min(highest_inside))
    }

    /// Teeth of the singing wheel that mesh in a second while the crank sounds at `sounding` revs and
    /// the belts run at `belt` m/s.
    fn meshing(&self, sounding: f32, belt: f32) -> f32 {
        match self.sings {
            Sings::WithCrank(teeth) => teeth.get() as f32 * sounding / 60.0,
            Sings::WithSprocket(teeth) => teeth.get() as f32 * belt / self.sprocket_m,
        }
    }

    /// Why a tank whose crank turns at up to `rpm` and whose belts then run at `belt` m/s cannot sound
    /// like this.
    pub(super) fn refused(&self, rpm: f32, belt: f32, pitch: &Pitch) -> Option<String> {
        let (meshing, most) = (
            self.meshing(self.sounding(rpm, pitch), belt),
            self.song.cut.fastest(),
        );
        (meshing > most).then(|| {
            format!(
                "{meshing:.0} of its teeth mesh in a second at the crank's limit in top gear, and \
                 its recording can follow {most:.0}: name a wheel of fewer teeth, or cut the \
                 recording for more"
            )
        })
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
    /// How fast each of its belts runs, left and right, m/s, either way.
    pub belts: [f32; 2],
    /// The player sits in this tank.
    pub own: bool,
}

impl AudioNode for EngineNode {
    type Configuration = EmptyConfig;

    fn info(&self, _config: &Self::Configuration) -> Result<AudioNodeInfo, NodeError> {
        Ok(gives::<PORTS>("engine"))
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

impl Place {
    /// Where a recording `samples` long that plays at its own speed, breath or fans, is read `apart`
    /// of its length on.
    fn breathed_round(self, samples: usize, apart: f64) -> usize {
        (self.breathed as usize + (samples as f64 * apart) as usize) % samples
    }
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
        let out = &mut notes[..frames];
        (self.reel).glide(cycle * per_cycle, turns * per_cycle, share, out);
        let from = place.breathed_round(self.samples(), apart);
        let [_, air] = self.reel.both(from, frames);
        for (n, out) in breath[..frames].iter_mut().enumerate() {
            let at = (cycle + turns * n as f64).fract() * pulse.len() as f64;
            let near = (at as usize).min(pulse.len() - 1);
            let swell =
                (pulse[near].0).lerp(pulse[(near + 1) % pulse.len()].0, (at - near as f64) as f32);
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

/// One exhaust of the two ([`crate::spec::ExhaustSpec`]).
struct Pipe {
    /// A bang is the difference of two falls, a fast one that gives it its edge and a slow one.
    falling: [f32; 2],
    was: [f32; 2],
    notes: [Note; 3],
    /// Two filters, of which the difference is the band of torn air.
    torn: [f32; 2],
}

struct Engine {
    node: EngineNode,
    mix: &'static EngineMix,
    rng: ViewRng,
    rpm: f32,
    burn: f32,
    belts: [f32; 2],
    place: Place,
    /// Teeth of each singing wheel that have meshed, round its recording.
    meshed: [f64; 2],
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
        let teeth = f64::from(make.song.cut.teeth);
        let meshed = [(); 2].map(|()| f64::from(rng.next_f32()) * teeth);
        let notes = std::array::from_fn(|n| {
            let (rings, level) = mix.pipes_ring.0[n];
            Note::new(make.pipe_hz[n], rings.0, level.0)
        });
        Self {
            rpm: node.rpm,
            burn: node.burn,
            belts: node.belts,
            meshed,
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

    /// The next step of what sings: one wheel on the crank, or one behind each belt, as loud together
    /// as one.
    fn sing(&mut self, frames: usize, sounding: f32, size: f32, ports: &mut [[f32; STEP]; PORTS]) {
        let (law, make) = (&self.mix.sings.0, &*self.node.make);
        let (gear, wheels) = match make.sings {
            Sings::WithCrank(_) => (&law.with_crank, 1),
            Sings::WithSprocket(_) => (&law.with_sprocket, 2),
        };
        let Song { cut, reel } = &*make.song;
        let per_tooth = f64::from(cut.samples_per_tooth);
        for wheel in 0..wheels {
            let meshing = (make.meshing(sounding, self.belts[wheel])).min(cut.fastest());
            let speed = f64::from(meshing / rate()) * per_tooth;
            let loud = (meshing / gear.whole_hz.0).min(1.0).powf(law.grows.0)
                * gear.unloaded.0.lerp(1.0, self.burn)
                * gear.level.0
                * size
                * of_each(wheels);
            let (meshed, out) = (&mut self.meshed[wheel], &mut ports[SONGS[wheel]][..frames]);
            reel.glide(*meshed * per_tooth, speed, loud, out);
            *meshed = (*meshed + speed * frames as f64 / per_tooth) % f64::from(cut.teeth);
        }
    }
}

/// How loud each of so many is, that share one sound.
fn of_each(many: usize) -> f32 {
    (many as f32).sqrt().recip()
}

impl InSteps<PORTS> for Engine {
    /// The crank is at rest and what it did last has rung out, and no wheel sings with the belts.
    fn rests(&self) -> bool {
        let fastest = (self.node.belts.iter().chain(&self.belts)).fold(0.0, |a: f32, b| a.max(*b));
        let howls = matches!(self.node.make.sings, Sings::WithSprocket(_)) && fastest >= STILL;
        self.node.rpm <= 0.0
            && self.rpm < self.mix.dies_between.0.0.0 * self.node.make.idle_rpm
            && !howls
    }

    fn step(&mut self, frames: usize) -> [[f32; STEP]; PORTS] {
        self.rpm += (self.node.rpm - self.rpm) * goes(frames, TOLD_FOLLOWS_S);
        for (belt, told) in self.belts.iter_mut().zip(self.node.belts) {
            *belt += (told - *belt) * goes(frames, TOLD_FOLLOWS_S);
        }
        self.burn += (self.node.burn - self.burn) * goes(frames, self.mix.load_follows_s.0.0);
        let (rpm, burn) = (self.rpm, self.burn);
        let sounding = self.node.make.sounding(rpm, &self.mix.pitch.0);
        let mut ports = [[0.0; STEP]; PORTS];
        let size =
            (self.node.make.peak_torque_nm / self.mix.torque_nm.0.0).powf(self.mix.size_grows.0.0);
        self.sing(frames, sounding, size, &mut ports);
        let (mix, make) = (self.mix, &*self.node.make);
        let share = |(from, to): (f32, f32), at: f32| ((at - from) / (to - from)).clamp(0.0, 1.0);
        let revs = share((make.idle_rpm, make.governed_rpm), rpm);
        // What the engine moves: at its idling revs what it burns, at high ones all it can.
        let moves = burn.lerp(1.0, share((0.0, mix.moves_by.0.0), revs));
        let of_moves = |(none, full): (Amount, Amount)| none.0.lerp(full.0, moves);
        let of_revs = |(idle, governed): (Amount, Amount)| idle.0.lerp(governed.0, revs);
        let (dead, whole) = mix.dies_between.0;
        let alive = share((dead.0, whole.0), rpm / make.idle_rpm) * size;

        // Two turns of the crank to a cycle.
        let turns = f64::from(sounding) / 120.0 / f64::from(rate());
        let (notes, breath) = (&mix.notes.0, &mix.breath.0);
        let (growls, level, bright) = (
            of_moves(notes.growls),
            of_moves(notes.level),
            notes.bright.0.0.lerp(notes.bright.1.0, burn),
        );
        let (low, air) = (passes(notes.bright_from_hz.0), of_moves(breath.level));
        let loudness = alive * of_revs(mix.revs_level.0);
        let (fans, fast) = (&mix.fans.0, rpm / make.governed_rpm);
        let blows = fans.level.0 * size * of_each(make.outlets);
        let (rush, hiss) = (
            blows * fast.powf(fans.grows.0.0),
            blows * fans.high.0 * fast.powf(fans.grows.1.0),
        );
        // Two readings of one recording half of its length apart are two sounds to the ear.
        let apart = [0.0, 0.5];
        for (&port, apart) in FANS[..make.outlets].iter().zip(apart) {
            let from = self.place.breathed_round(make.fans.samples, apart);
            let [deep, high] = make.fans.reel.both(from, frames);
            for (n, out) in ports[port].iter_mut().enumerate() {
                *out = deep[n] * rush + high[n] * hiss;
            }
        }
        let voice = |lows: &mut f32, loops: &[Loop], apart: f64, loudness: f32| {
            let span = Span {
                place: self.place,
                turns,
                apart,
                swells: of_moves(breath.swells),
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
        let [of_exhausts @ .., of_itself] = &mut self.lows;
        let exhausts = &EXHAUSTS[..make.exhausts];
        for ((&port, lows), apart) in exhausts.iter().zip(of_exhausts).zip(apart) {
            let loudness = loudness * of_each(make.exhausts);
            ports[port] = voice(lows, &make.recorded.outside, apart, loudness);
        }
        if self.node.own {
            ports[ITSELF] = voice(of_itself, &make.recorded.inside, 0.0, loudness);
        }
        let was = self.place.turned;
        self.place.turned += turns * frames as f64;
        self.place.breathed += frames as u64;
        if alive == 0.0 {
            // Its pipes would ring on unheard, in numbers so small that they slow a processor down.
            return ports;
        }

        let (bangs, torn, spits) = (&mix.bangs.0, &mix.torn.0, &mix.spits.0);
        let bang = (bangs.level.0.0).lerp(bangs.level.1.0, moves.powf(bangs.grows.0));
        let uneven = of_revs(bangs.uneven) * (1.0 + bangs.pulling_strays.0 * burn);
        let rise_s = bangs.rise_s.0.0.lerp(bangs.rise_s.1.0, burn);
        let falls = [bangs.fall_s.0, rise_s].map(|s| (-1.0 / rate() / s).exp());
        let tears = (torn.level.0.0).lerp(torn.level.1.0, burn.powf(torn.grows.0))
            * if make.silenced { torn.silenced.0 } else { 1.0 };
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
        #[expect(
            clippy::needless_range_loop,
            reason = "a sample is added to several ports, by their numbers"
        )]
        for n in 0..frames {
            let turned = was + turns * n as f64;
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
            // Both banks together are as loud as one exhaust: of two each has its own half.
            for (bank, bangs) in out.into_iter().enumerate() {
                ports[exhausts[bank % exhausts.len()]][n] += bangs * FRAC_1_SQRT_2;
            }
            if self.node.own {
                ports[WEIGHT][n] = (weight * mix.weight_drives.0.0).tanh() * alive;
            }
        }
        ports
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
        self.block(info, buffers)
    }
}

#[cfg(test)]
pub(super) mod fixture {
    use std::f32::consts::TAU;

    use bevy_seedling::prelude::AudioSample;

    use super::*;
    use crate::checked;
    use crate::sfx::output::RATE;

    /// The revs of the loops, the last two as far apart as they may be.
    pub(in super::super) const RPM: [f32; 3] = [600.0, 1000.0, 2000.0];
    const LEAD: usize = 200;

    fn reel(sound: AudioSample) -> Reel {
        Reel {
            lead: LEAD,
            sound: sound.get(),
        }
    }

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
                    pulse: vec![checked::of(1.0); 4],
                },
                reel: reel(sound),
            }
        };
        RPM.into_iter().zip(tones).map(one).collect()
    }

    /// One period of a tone a tooth, `tone` loud.
    pub(in super::super) fn song(tone: f32) -> Song {
        let cut = Teeth {
            teeth: 40,
            samples_per_tooth: 100,
        };
        let samples = cut.samples() + 2 * LEAD;
        let turned = |n: usize| (n as f32 - LEAD as f32) / cut.samples_per_tooth as f32;
        let sings = (0..samples).map(|n| tone * (TAU * turned(n).fract()).sin());
        Song {
            cut,
            reel: reel(AudioSample::new(vec![sings.collect()], RATE)),
        }
    }

    /// A level of `air` in both halves.
    pub(in super::super) fn fans(air: f32) -> Fans {
        let samples = 4_000;
        let blows = vec![vec![air; samples + 2 * LEAD]; 2];
        Fans {
            samples,
            reel: reel(AudioSample::new(blows, RATE)),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use super::fixture::{RPM, fans, loops, loops_of, song};
    use super::*;
    use crate::checked;
    use crate::sfx::mix::Mix;

    /// An engine of `cylinders` that burns all it can, by the shipped mix but for what `spoil`
    /// changes in it.
    fn engine(tone: f32, cylinders: usize, rpm: f32, spoil: fn(&mut EngineMix)) -> Engine {
        engine_of([tone; 3], cylinders, rpm, spoil)
    }

    fn engine_of(tones: [f32; 3], cylinders: usize, rpm: f32, spoil: fn(&mut EngineMix)) -> Engine {
        let mix = Box::leak(Box::new(Mix::shipped()));
        // True as far as there are recordings, whatever the taste.
        (mix.engine.pitch.0.true_to, mix.engine.pitch.0.reaches) =
            (checked::of(1.0), checked::of(1.2));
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
            exhausts: 1,
            pipe_hz: [50.0, 100.0, 200.0],
            silenced: false,
            spits: false,
            sings: Sings::WithCrank(NonZeroU32::MIN),
            song: ArcGc::new(song(0.0)),
            sprocket_m: 2.0,
            fans: ArcGc::new(fans(0.0)),
            outlets: 1,
            seed: 7,
        };
        let node = EngineNode {
            make: ArcGc::new(make),
            rpm,
            burn: 1.0,
            belts: [0.0; 2],
            own: false,
        };
        Engine::new(node, &mix.engine)
    }

    fn without_bangs(mix: &mut EngineMix) {
        mix.bangs.0.level = (checked::of(0.0), checked::of(0.0));
    }

    /// What its one exhaust gives.
    fn heard(engine: &mut Engine, seconds: f32) -> Vec<f32> {
        heard_of(engine, EXHAUSTS[0], seconds)
    }

    fn heard_of(engine: &mut Engine, port: usize, seconds: f32) -> Vec<f32> {
        let steps = (seconds * rate()) as usize / STEP;
        (0..steps).flat_map(|_| engine.step(STEP)[port]).collect()
    }

    fn rises(sound: &[f32]) -> f32 {
        let two = sound.windows(2);
        two.filter(|two| two[0] < 0.0 && two[1] >= 0.0).count() as f32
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
            let periods = rises(&heard(&mut engine(0.2, 12, rpm, without_bangs), SECONDS));
            assert!(
                (periods - 6.0 * cycles).abs() < 2.0,
                "{periods} periods in {cycles} cycles at {rpm} rpm"
            );

            let alike: fn(&mut EngineMix) =
                |mix| mix.bangs.0.uneven = (checked::of(0.0), checked::of(0.0));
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

    /// An engine without a sound of its own, on a tank whose left sprocket turns twice a second and the
    /// right one once. Its wheels sing `tone` loud, and its fans blow `air` loud.
    fn rolling(rpm: f32, sings: Sings, tone: f32, air: f32) -> Engine {
        let quiet = engine(0.0, 12, rpm, without_bangs);
        let make = Make {
            sings,
            song: ArcGc::new(song(tone)),
            recorded: quiet.node.make.recorded.clone(),
            fans: ArcGc::new(fans(air)),
            ..*quiet.node.make
        };
        let node = EngineNode {
            belts: [2.0, 1.0].map(|turns| turns * make.sprocket_m),
            make: ArcGc::new(make),
            ..quiet.node
        };
        Engine::new(node, quiet.mix)
    }

    /// A gear on the road's side holds its note while the engine drops through a change, and howls on
    /// when the engine has stopped and the tank still rolls; one on the crank's side goes with the
    /// engine. Behind the gears each belt has its own. No wheel is read faster than a step can read.
    /// Mutants: the two swapped, a song at its recorded speed, one without its bound, a node that rests
    /// while its tank rolls, both wheels by one belt.
    #[test]
    fn a_gear_sings_by_what_turns_it() {
        const SECONDS: f32 = 4.0;
        let teeth = |teeth| NonZeroU32::new(teeth).unwrap();
        let fastest = song(0.0).cut.fastest();
        for rpm in [0.0, RPM[0], RPM[1]] {
            for (sings, teeth_a_second) in [
                (Sings::WithCrank(teeth(20)), [20.0 * rpm / 60.0, 0.0]),
                (Sings::WithSprocket(teeth(20)), [20.0 * 2.0, 20.0]),
                (Sings::WithSprocket(teeth(fastest as u32)), [fastest; 2]),
            ] {
                for (port, teeth_a_second) in SONGS.into_iter().zip(teeth_a_second) {
                    let mut singing = rolling(rpm, sings, 0.2, 0.0);
                    assert!(teeth_a_second == 0.0 || !singing.rests());
                    let sung = rises(&heard_of(&mut singing, port, SECONDS)) / SECONDS;
                    assert!(
                        (sung - teeth_a_second).abs() < 1.0,
                        "{sings:?} at {rpm} rpm: {sung} a second, not {teeth_a_second}"
                    );
                }
            }
        }
    }

    /// Of two exhausts each has the bangs of its own bank, the left one's first; one has them all, as
    /// loud as the two together, and so with what the engine's recordings and its fans give. What only
    /// its crew hear comes with its crew. Mutants: both banks in each, the banks swapped, a pair twice as
    /// loud as one, another tank's weight.
    #[test]
    fn each_exhaust_has_its_own_bank() {
        let made = |exhausts, own, change: fn(&mut EngineMix)| {
            let engine = engine(0.2, 2, RPM[0], change);
            let make = Make {
                exhausts,
                outlets: exhausts,
                recorded: engine.node.make.recorded.clone(),
                song: engine.node.make.song.clone(),
                fans: ArcGc::new(fans(0.1)),
                ..*engine.node.make
            };
            let make = ArcGc::new(make);
            let mut engine = Engine::new(
                EngineNode {
                    make,
                    own,
                    ..engine.node
                },
                engine.mix,
            );
            let mut ports = [(); PORTS].map(|()| Vec::new());
            for _ in 0..(4.0 * rate()) as usize / STEP {
                for (port, step) in ports.iter_mut().zip(engine.step(STEP)) {
                    port.extend(step);
                }
            }
            ports
        };
        let power = |sound: &Vec<f32>| sound.iter().map(|x| x * x).sum::<f32>();
        // Two cylinders, so that each bank bangs once a cycle and in turn.
        let of_two = made(2, false, |mix| {
            mix.notes.0.level = (checked::of(0.0), checked::of(0.0))
        });
        let begins = |port: usize| {
            let loud = 0.5 * loudest(&of_two[port]);
            (of_two[port].iter().position(|x| x.abs() > loud)).expect("it bangs") as f32
        };
        let cycle = 120.0 / RPM[0] * rate();
        let [left, right] = EXHAUSTS.map(begins);
        let apart = (left - right).rem_euclid(cycle) / cycle;
        assert!((apart - 0.5).abs() < 0.05, "{left} and {right}");

        for change in [without_bangs, |_: &mut EngineMix| ()] {
            let (one, two) = (made(1, true, change), made(2, true, change));
            for pair in [EXHAUSTS, FANS] {
                assert_eq!(power(&one[pair[1]]), 0.0);
                let [left, right] = pair.map(|port| power(&two[port]));
                let alike = (left + right) / power(&one[pair[0]]);
                assert!(
                    left > 0.0 && right > 0.0 && (alike - 1.0).abs() < 0.2,
                    "{alike}"
                );
            }
            assert!(power(&one[ITSELF]) > 0.0);
        }
        let other = made(2, false, |_| ());
        assert_eq!([ITSELF, WEIGHT].map(|port| power(&other[port])), [0.0; 2]);
    }

    /// The fans blow by the crank, so a stopped engine's are still while its tank rolls on. Mutants:
    /// fans left out, or as loud at any revs.
    #[test]
    fn the_fans_blow_by_the_revs() {
        let [stopped, idling, governed] = [0.0, RPM[0], 1.5 * RPM[2]].map(|rpm| {
            let sings = Sings::WithCrank(NonZeroU32::MIN);
            loudest(&heard_of(&mut rolling(rpm, sings, 0.0, 0.1), FANS[0], 0.1))
        });
        assert_eq!(stopped, 0.0);
        assert!(governed > idling && idling > 0.0, "{idling}, {governed}");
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
    /// is told from one that coasts. At high revs a shut throttle takes far less of it, or every
    /// change of gear is a hole in the sound. Mutants: a burn that never reaches the bangs or the
    /// notes; bangs or notes whose loudness goes by it alone.
    #[test]
    fn the_throttle_is_heard_most_at_low_revs() {
        let loud_and_bright = |engine: fn(f32) -> Engine, rpm, burn| {
            let mut engine = engine(rpm);
            engine.node.burn = burn;
            heard(&mut engine, 1.0);
            let sound = heard(&mut engine, 2.0);
            let power = |sound: &mut dyn Iterator<Item = f32>| {
                sound.map(|x| f64::from(x).powi(2)).sum::<f64>()
            };
            let whole = power(&mut sound.iter().copied());
            let edges = power(&mut sound.windows(2).map(|two| two[1] - two[0]));
            (10.0 * whole.log10(), edges / whole)
        };
        let notes = |rpm| engine(0.2, 12, rpm, without_bangs);
        let bangs = |rpm| engine(0.0, 12, rpm, |_| ());
        for engine in [notes as fn(f32) -> Engine, bangs] {
            let [slow, fast] = [RPM[0], 1.4 * RPM[2]].map(|rpm| {
                let [shut, idles, pulls] =
                    [0.0, 0.15, 1.0].map(|burn| loud_and_bright(engine, rpm, burn));
                assert!(
                    shut.0 < idles.0 && idles.0 < pulls.0,
                    "at {rpm} rpm: {shut:?} {idles:?} {pulls:?}"
                );
                assert!(shut.1 < pulls.1, "at {rpm} rpm: {shut:?} {pulls:?}");
                pulls.0 - shut.0
            });
            assert!(fast < 0.7 * slow, "{fast} dB, and {slow} dB at idling revs");
        }
    }

    /// Recordings that do not fit their cuts stop the game while it loads: played, they would click
    /// once a cycle, or read past their end.
    #[test]
    fn recordings_that_do_not_fit_their_cuts_are_refused() {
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
        let spoiled: [(&str, Spoil); 7] = [
            ("`lead`", |loops| loops[0].reel.lead = 10),
            ("between two loops", |loops| loops.truncate(1)),
            ("inside 2: ", |loops| loops[1].cut.samples_per_cycle += 1),
            ("no length", |loops| loops[0].cut.cycles = 0),
            ("no pulse", |loops| loops[0].cut.pulse.clear()),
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

        let (mut song, mut fans) = (song(0.2), fans(0.1));
        assert_eq!(song.refused().or(fans.refused()), None);
        song.cut.teeth += 1;
        fans.samples -= 1;
        for (refused, of) in [(song.refused(), "gear"), (fans.refused(), "fans")] {
            assert!(refused.unwrap_or_default().contains(of), "{of}");
        }

        // Fixture: a recording that can follow 960 teeth a second, and wheels that turn five and forty
        // times in one.
        let wheels: [(fn(NonZeroU32) -> Sings, u32); 2] =
            [(Sings::WithSprocket, 180), (Sings::WithCrank, 18)];
        for (sings, fits) in wheels {
            let refused = |teeth| {
                let sings = sings(NonZeroU32::new(teeth).unwrap());
                let engine = rolling(RPM[0], sings, 0.2, 0.0);
                let pitch = &engine.mix.pitch.0;
                (engine.node.make).refused(1.5 * RPM[2], 10.0, pitch)
            };
            assert_eq!(refused(fits), None);
            assert!(refused(2 * fits).unwrap_or_default().contains("teeth"));
        }
    }
}
