//! AUTHORITY: whether the joints of a placed construction can hold it, asked beside the tick (the
//! game's environment destruction model, game state only). The question is [`carry`]'s.
//!
//! An owner is asked when its state has changed, and nothing else asks it: no contact and no timer.
//! It has one asking out at a time, on a copy of its state, on the async compute pool (one thread on
//! the server: `net::server_host`). While it is out the owner stands as last judged. The answer
//! enters in the first tick after it ends, laid on what still stands ([`super::Judge::Answer`]). What
//! it lets go is no change to ask about: the asking ended on a round that holds the rest.

use std::sync::Arc;
use std::time::{Duration, Instant};

use bevy::log::{debug, warn};
use bevy::tasks::futures::check_ready;
use bevy::tasks::{AsyncComputeTaskPool, Task};

use super::Live;
use super::fracture::carry::{self, Answer, Forces, Gone};
use crate::construction::ConstructionKind;

/// One placed owner's askings.
pub(super) struct Asking {
    /// The tick of the oldest change no asking has read.
    changed: Option<u32>,
    out: Option<Out>,
    /// What its last answer ended with, or its kind's, where the next asking starts.
    last: Arc<Forces>,
}

/// An asking under way, or ended and not yet entered.
struct Out {
    /// The tick of the oldest change it reads.
    changed: u32,
    /// The answer, and how long it took.
    task: Task<(Answer, Duration)>,
}

impl Asking {
    /// Of an owner on the ground its kind was asked on, where `rests` held it.
    pub(super) fn answered(rests: Arc<Forces>) -> Self {
        Self {
            changed: None,
            out: None,
            last: rests,
        }
    }

    /// Of an owner on its own ground, which no asking has read, and whose kind stood by `rests`: its
    /// first tick asks, before any change to another.
    pub(super) fn unasked(rests: Arc<Forces>) -> Self {
        Self {
            changed: Some(0),
            ..Self::answered(rests)
        }
    }

    /// Its owner's state changed at `tick`.
    pub(super) fn change(&mut self, tick: u32) {
        self.changed.get_or_insert(tick);
    }

    /// Whether its owner's laws run for it: an answer ended, or a change waits and none is out.
    pub(super) fn ready(&self) -> bool {
        match &self.out {
            Some(out) => out.task.is_finished(),
            None => self.changed.is_some(),
        }
    }

    /// The tick of the change to ask about now; none while an asking is out.
    pub(super) fn due(&self) -> Option<u32> {
        self.changed.filter(|_| self.out.is_none())
    }

    /// Asks whether the joints of `live`, of `kind`, hold what stands. Its caller read it due
    /// ([`Self::due`]).
    pub(super) fn ask(&mut self, kind: &Arc<ConstructionKind>, live: &Live) {
        let changed = self.due().expect("an owner is asked about a change");
        self.changed = None;
        let (kind, structure) = (kind.clone(), live.structure.clone());
        let (state, last) = (live.state.clone(), self.last.clone());
        let task = AsyncComputeTaskPool::get().spawn(async move {
            let began = Instant::now();
            let (blocks, plan) = (&kind.layout.blocks, &kind.carry.plan);
            let answer = carry::ask(&structure, blocks, plan, &state, Some(&last));
            (answer, began.elapsed())
        });
        self.out = Some(Out { changed, task });
    }

    /// What the asking that ended lets go of construction `construction` at `tick`; none while it is
    /// out, where all holds and where the solve did not end.
    pub(super) fn ended(&mut self, construction: u16, tick: u32) -> Option<Gone> {
        let out = self.out.as_mut()?;
        let (answer, took) = check_ready(&mut out.task)?;
        let (changed, ms) = (out.changed, took.as_secs_f64() * 1e3);
        self.out = None;
        let (gone, forces) = match answer {
            Answer::Holds(forces) => (None, forces),
            Answer::LetGo(gone, forces) => (Some(gone), forces),
            Answer::Open { blocks, forces } => {
                warn!(
                    "construction {construction}: whether its joints hold {blocks} blocks stayed \
                     open over {forces} forces in {ms:.1} ms (changed at tick {changed}, answered \
                     at {tick}): all of it stands until it changes again"
                );
                return None;
            }
        };
        debug!(
            "construction {construction}: {} blocks let go in {ms:.1} ms (changed at tick {changed}, \
             answered at {tick})",
            gone.as_ref().map_or(0, |gone| gone.blocks.len())
        );
        self.last = Arc::new(forces);
        gone
    }

    /// Waits for the asking that is out: a test's ticks outrun the shipped clock, so its answers enter
    /// in the tick after they are asked, on any machine.
    #[cfg(test)]
    pub(super) fn wait(&self) {
        while (self.out.as_ref()).is_some_and(|out| !out.task.is_finished()) {
            std::thread::yield_now();
        }
    }

    /// Whether it neither waits nor is out.
    #[cfg(test)]
    pub(super) fn idle(&self) -> bool {
        self.changed.is_none() && self.out.is_none()
    }
}

#[cfg(test)]
mod tests;
