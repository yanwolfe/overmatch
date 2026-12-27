//! What the nodes that make their own sound share: the steps they work in, and a note that rings when
//! it is struck.

use std::f32::consts::{PI, TAU};

use firewheel::node::{ProcBuffers, ProcInfo, ProcessStatus};

use super::output::RATE;
use crate::sim_tick::SIM_STEP;

/// Resolution: how often such a node works out its speeds, its levels and what strikes. At 1.3 ms a
/// step is under any that an ear tells from a glide.
pub(super) const STEP: usize = 64;

/// Resolution: what the game tells a node comes in steps, one a tick or one a picture. Followed over
/// as long as a tick it glides.
pub(super) const TOLD_FOLLOWS_S: f32 = SIM_STEP.timestep.as_secs_f32();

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
