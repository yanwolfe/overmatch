//! What the nodes that make their own sound share: the steps they work in, a recording that goes
//! round, and a note that rings when it is struck.

use std::f32::consts::{PI, TAU};

use bevy::prelude::FloatExt;
use firewheel::channel_config::{ChannelConfig, ChannelCount};
use firewheel::collector::ArcGc;
use firewheel::node::{AudioNodeInfo, ProcBuffers, ProcInfo, ProcessStatus};
use firewheel::sample_resource::SampleResource;

use super::output::RATE;
use crate::sim_tick::SIM_STEP;

/// Resolution: how often such a node works out its speeds, its levels and what strikes. At 1.3 ms a
/// step is under any that an ear tells from a glide.
pub(super) const STEP: usize = 64;

/// Resolution: what the game tells a node comes in steps, one a tick or one a picture. Followed over
/// as long as a tick it glides.
pub(super) const TOLD_FOLLOWS_S: f32 = SIM_STEP.timestep.as_secs_f32();

/// Resolution: the most a piece is played faster than recorded, a bound on what one step reads.
pub(super) const FASTEST: usize = 2;
/// The samples one step reads: its own at the fastest, one for a start between two samples and one
/// for the far end of the last.
pub(super) const READ: usize = FASTEST * STEP + 2;

pub(super) type Clip = ArcGc<dyn SampleResource + Send + Sync>;

#[cfg(test)]
pub(super) fn clip(samples: Vec<f32>) -> Clip {
    bevy_seedling::prelude::AudioSample::new(vec![samples], RATE).get()
}

/// A sound made in steps, each of which gives every port its samples.
pub(super) trait InSteps<const PORTS: usize> {
    /// Nothing sounds, and nothing will until the game tells it something new.
    fn rests(&self) -> bool;

    /// `frames` samples, at most a [`STEP`], in every port.
    fn step(&mut self, frames: usize) -> [[f32; STEP]; PORTS];

    fn block(&mut self, info: &ProcInfo, buffers: ProcBuffers) -> ProcessStatus {
        if self.rests() {
            return ProcessStatus::ClearAllOutputs;
        }
        for from in (0..info.frames).step_by(STEP) {
            let frames = STEP.min(info.frames - from);
            let ports = self.step(frames);
            for (out, port) in buffers.outputs.iter_mut().zip(&ports) {
                out[from..from + frames].copy_from_slice(&port[..frames]);
            }
        }
        ProcessStatus::OutputsModified
    }
}

/// What the library asks of such a node.
pub(super) fn gives<const PORTS: usize>(name: &'static str) -> AudioNodeInfo {
    AudioNodeInfo::new()
        .debug_name(name)
        .channel_config(ChannelConfig {
            num_inputs: ChannelCount::ZERO,
            num_outputs: ChannelCount::new(PORTS as u32)
                .expect("a node of ours has a handful of ports"),
        })
}

pub(super) fn rate() -> f32 {
    RATE.get() as f32
}

/// How much of the way a first-order fall goes in `samples`, one that has done 1 - 1/e of it in
/// `seconds`.
pub(super) fn goes(samples: usize, seconds: f32) -> f32 {
    1.0 - (-(samples as f32) / rate() / seconds).exp()
}

/// The same for a filter's corner at `hz`, each sample.
pub(super) fn passes(hz: f32) -> f32 {
    1.0 - (-TAU * hz / rate()).exp()
}

/// Adds the samples `around` to `out`, on straight lines between them, from `begins` on at `speed`, as
/// the level goes from one of `levels` to the other. Its place is a whole number of 1/65,536 of a
/// sample: kept as a float, and turned into a place each time, it took twice as long (MEASURED on
/// hosted Linux and Windows).
pub(super) fn play(
    around: &[f32; READ],
    begins: f32,
    speed: f32,
    levels: [f32; 2],
    out: &mut [f32],
) {
    const SAMPLE: f32 = 65_536.0;
    let (mut at, on) = ((begins * SAMPLE) as u32, (speed * SAMPLE) as u32);
    let [mut level, to] = levels;
    let grows = (to - level) / out.len() as f32;
    for out in out {
        let (near, past) = ((at >> 16) as usize, (at & 0xffff) as f32 / SAMPLE);
        *out += level * around[near].lerp(around[near + 1], past);
        at += on;
        level += grows;
    }
}

/// A recording whose end meets its start, and how loud it was a step ago.
#[derive(Default)]
pub(super) struct Loop {
    at: f64,
    level: f32,
}

impl Loop {
    /// From `share` of the way round `clip` on.
    pub(super) fn from(clip: &Clip, share: f64) -> Self {
        Self {
            at: share * clip.len_frames() as f64,
            level: 0.0,
        }
    }

    /// Adds `clip` to `out`, on its way to `level`.
    pub(super) fn add(&mut self, clip: &Clip, speed: f32, level: f32, out: &mut [f32]) {
        let was = std::mem::replace(&mut self.level, level);
        if was <= 0.0 && level <= 0.0 {
            return;
        }
        let (frames, length) = (out.len(), clip.len_frames() as usize);
        let first = self.at as usize;
        let mut around = [0.0; READ];
        let mut filled = 0;
        while filled < READ {
            let from = (first + filled) % length;
            let until = READ.min(filled + length - from);
            clip.fill_buffers(&mut [&mut around], filled..until, from as u64);
            filled = until;
        }
        let begins = (self.at - first as f64) as f32;
        play(&around, begins, speed, [was, level], out);
        self.at = (self.at + f64::from(speed) * frames as f64) % length as f64;
    }
}

/// One note of a thing that is struck: an exhaust pipe's, a hull's.
#[derive(Clone, Copy)]
pub(super) struct Note {
    keeps: f32,
    turns: f32,
    level: f32,
    was: [f32; 2],
}

impl Note {
    /// A resonance at `hz` whose Q is `rings`.
    pub(super) fn new(hz: f32, rings: f32, level: f32) -> Self {
        let keeps = (-PI * hz / rings / rate()).exp();
        Self {
            keeps: keeps * keeps,
            turns: 2.0 * keeps * (TAU * hz / rate()).cos(),
            level: (1.0 - keeps) * level,
            was: [0.0; 2],
        }
    }

    pub(super) fn struck(&mut self, by: f32) -> f32 {
        let [last, before] = self.was;
        let now = self.turns * last - self.keeps * before + self.level * by;
        self.was = [now, last];
        now
    }

    /// It has rung out, 120 dB under full scale.
    pub(super) fn rests(&self) -> bool {
        self.was.iter().all(|was| was.abs() < 1e-6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A loop goes round without a seam, whatever its length and speed. Mutants: one that starts over
    /// at its first sample, or reads silence past its end.
    #[test]
    fn a_loop_has_no_seam() {
        let turns = |n: f32| (TAU * n / 100.0).sin();
        for length in [100_u16, 1000] {
            let wave = clip((0..length).map(|n| turns(f32::from(n))).collect());
            let speed = 1.3;
            let mut bed = Loop {
                at: 0.0,
                level: 1.0,
            };
            for step in 0..40 {
                let mut out = [0.0; STEP];
                bed.add(&wave, speed, 1.0, &mut out);
                for (n, heard) in out.into_iter().enumerate() {
                    let ought = turns(speed * (step * STEP + n) as f32);
                    assert!(
                        (heard - ought).abs() < 0.01,
                        "{step}, {n}: {heard}, {ought}"
                    );
                }
            }
        }
    }
}
