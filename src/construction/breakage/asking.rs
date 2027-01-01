//! AUTHORITY: whether the joints of a placed construction can hold it, asked beside the tick (the
//! game's environment destruction model, game state only). The question is [`carry`]'s.
//!
//! An owner is asked when its state has changed, and nothing else asks it: no contact and no timer.
//! It has one asking out at a time, on a copy of its state, on the async compute pool (one thread on
//! the server, `net::server_host`, which the askings that are out share step by step). While it is out
//! the owner stands as last judged. The answer enters in the first tick after it ends, laid on what
//! still stands ([`super::Judge::Answer`]). What it lets go is no change to ask about where the asking
//! ended on a round that holds the rest.
//!
//! Untouched on its own ground it is asked until an answer says that its joints hold it. That hangs on the
//! map alone, so every later Battle starts from it ([`Untouched`]).

use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use bevy::log::{debug, error, warn};
use bevy::math::Vec3;
use bevy::tasks::futures::check_ready;
use bevy::tasks::{AsyncComputeTaskPool, Task};

use super::Live;
use super::fracture::carry::{self, Answer, Forces, Gone};
use crate::construction::ConstructionKind;

/// What the joints of a construction bear untouched on its own ground, once an asking found that they hold
/// it: one for all Battles ([`super::Sited`]).
pub(super) type Untouched = Arc<OnceLock<Arc<Forces>>>;

/// One placed owner's askings.
#[derive(Default)]
pub(super) struct Asking {
    /// The oldest change no asking has read.
    changed: Option<Since>,
    out: Option<Out>,
    /// What its last answer ended with, where the next asking starts; none before the first, which
    /// starts from its kind's.
    last: Option<Arc<Forces>>,
    /// Where the answer about its untouched state goes; on level ground its kind's bake had it.
    untouched: Untouched,
}

/// What an owner is to be asked about.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Since {
    /// Its own ground, on which it spawned and nothing has touched it.
    Spawn,
    /// A change at this tick.
    Tick(u32),
}

/// An asking under way, or ended and not yet entered.
struct Out {
    /// The oldest change it reads.
    changed: Since,
    /// The answer, and how long after it began, what others took of its thread included.
    task: Task<(Answer, Duration)>,
}

impl Asking {
    /// Of an owner untouched on its own ground: its first tick asks, unless an asking already `found`
    /// that its joints hold it.
    pub(super) fn untouched(found: &Untouched) -> Self {
        let last = found.get().cloned();
        Self {
            changed: last.is_none().then_some(Since::Spawn),
            out: None,
            last,
            untouched: found.clone(),
        }
    }

    /// Its owner's state changed at `tick`.
    pub(super) fn change(&mut self, tick: u32) {
        if !matches!(self.changed, Some(Since::Tick(_))) {
            self.changed = Some(Since::Tick(tick));
        }
    }

    /// Whether its owner's laws run for it: an answer ended, or a change waits and none is out.
    pub(super) fn ready(&self) -> bool {
        (self.out.as_ref()).map_or(self.changed.is_some(), |out| out.task.is_finished())
    }

    /// Whether it is to ask now: a change waits and no asking is out.
    pub(super) fn due(&self) -> bool {
        self.changed.is_some() && self.out.is_none()
    }

    /// Asks whether the joints of `live`, of `kind`, hold what stands. Its caller read it due
    /// ([`Self::due`]).
    pub(super) fn ask(&mut self, kind: &Arc<ConstructionKind>, live: &Live) {
        assert!(self.out.is_none(), "an owner has one asking out at a time");
        let changed = (self.changed.take()).expect("an owner is asked about a change");
        let (kind, structure) = (kind.clone(), live.structure.clone());
        let (state, last) = (live.state.clone(), self.last.clone());
        let task = AsyncComputeTaskPool::get().spawn(async move {
            let kept = kind.carry();
            let began = Instant::now();
            let (blocks, last) = (&kind.layout.blocks, last.as_deref().unwrap_or(&kept.rests));
            let answer = carry::ask(&structure, blocks, &kept.plan, &state, Some(last)).await;
            (answer, began.elapsed())
        });
        self.out = Some(Out { changed, task });
    }

    /// What the asking that ended lets go of construction `construction`, of `kind` and `at` its place,
    /// at `tick`; none while it is out, where all holds and where its first round did not end.
    pub(super) fn ended(
        &mut self,
        (construction, kind, at): (u16, &ConstructionKind, Vec3),
        tick: u32,
    ) -> Option<Gone> {
        let out = self.out.as_mut()?;
        let (answer, took) = check_ready(&mut out.task)?;
        let (changed, ms) = (out.changed, took.as_secs_f64() * 1e3);
        self.out = None;
        let (gone, forces) = match answer {
            Answer::Holds(forces) => (None, forces),
            Answer::LetGo {
                gone,
                forces,
                rests,
            } => {
                if !rests {
                    self.change(tick);
                }
                (Some(gone), forces)
            }
            Answer::Open { blocks, forces } => {
                warn!(
                    "construction {construction}: whether its joints hold {blocks} blocks stayed \
                     open over {forces} forces in {ms:.1} ms (since {changed:?}, answered at tick {tick}): \
                     all of it stands until it changes again"
                );
                return None;
            }
        };
        let count = gone.as_ref().map_or(0, |gone| gone.blocks.len());
        if changed == Since::Spawn && count > 0 {
            error!(
                "construction {construction} ({}) at {at}: untouched on its own ground its joints \
                 cannot hold {count} of its blocks, which fall: the map is to place it on ground it \
                 stands on",
                kind.asset.id
            );
        }
        debug!(
            "construction {construction}: {count} blocks let go in {ms:.1} ms (since {changed:?}, answered \
             at tick {tick})"
        );
        let forces = Arc::new(forces);
        if changed == Since::Spawn && gone.is_none() {
            self.untouched.get_or_init(|| forces.clone());
        }
        self.last = Some(forces);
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

    /// Holds back the answer of the asking that is out until told.
    #[cfg(test)]
    pub(super) fn held(&mut self) -> async_channel::Sender<()> {
        let Out { changed, task } = self.out.take().expect("an asking is out");
        let (tell, told) = async_channel::bounded(1);
        let task = AsyncComputeTaskPool::get().spawn(async move {
            let answer = task.await;
            // Awaited: on few cores this is the one thread other tests' answers come from, and the test
            // that tells it may have to run a system of theirs that waits for one.
            (told.recv().await).expect("the test tells it");
            answer
        });
        self.out = Some(Out { changed, task });
        tell
    }

    /// Whether it neither waits nor is out.
    #[cfg(test)]
    pub(super) fn idle(&self) -> bool {
        self.changed.is_none() && self.out.is_none()
    }
}

#[cfg(test)]
mod tests;
