//! TEMPORARY: the second-core lane's experiment arms, read once from the environment. Their one
//! user is that lane's hosted A/B (`.agents/scratch/second-core-2026-11-29.md`); the lane deletes
//! this file and its call sites when it reports.

use crate::dynamics::solver::{constraint_graph::GraphColor, contact::ContactConstraint};
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::OnceLock;

fn env_usize(name: &str) -> Option<usize> {
    std::env::var(name).ok().map(|text| {
        text.parse()
            .unwrap_or_else(|_| panic!("{name} wants an unsigned integer, got {text:?}"))
    })
}

/// `OM_XP_NP_CHUNKS`: chunks per compute thread the narrow phase hands out (stock: 1).
pub fn narrow_phase_chunks() -> usize {
    static VALUE: OnceLock<usize> = OnceLock::new();
    *VALUE.get_or_init(|| env_usize("OM_XP_NP_CHUNKS").unwrap_or(1).max(1))
}

#[derive(Clone, Copy, Debug)]
enum SolverMode {
    /// Avian's own: a scope per color, a color of 64 or more split per compute thread.
    Stock,
    /// Every color on the calling thread.
    Serial,
    /// One helper per pass beside the calling thread; both claim blocks of this many constraints
    /// from the current color.
    Team(usize),
}

/// `OM_XP_SOLVER`: `stock` (default), `serial`, or `team:<block>`.
fn solver_mode() -> SolverMode {
    static VALUE: OnceLock<SolverMode> = OnceLock::new();
    *VALUE.get_or_init(|| {
        let mode = match std::env::var("OM_XP_SOLVER").ok().as_deref() {
            None | Some("stock") => SolverMode::Stock,
            Some("serial") => SolverMode::Serial,
            Some(text) => match text.strip_prefix("team:").map(str::parse) {
                Some(Ok(block)) if block > 0 => SolverMode::Team(block),
                _ => panic!("OM_XP_SOLVER wants stock, serial or team:<block>, got {text:?}"),
            },
        };
        bevy::log::info!(
            "xp: solver {mode:?}, narrow phase chunks per thread {}",
            narrow_phase_chunks()
        );
        mode
    })
}

struct Slab {
    first: *mut ContactConstraint,
    len: usize,
    blocks: usize,
    claimed: AtomicUsize,
    done: AtomicUsize,
}

// SAFETY: a block is claimed once (`claimed` is only ever incremented), so each constraint is
// reached by one thread; a color's constraints share no solver body.
unsafe impl Sync for Slab {}
// SAFETY: as above.
unsafe impl Send for Slab {}

/// One contact pass over the non-overflow colors, in color order. Returns `false` under the stock
/// mode, leaving the pass to the caller's own loop.
pub fn solver_pass<F>(colors: &mut [GraphColor], visit: F) -> bool
where
    F: Fn(&mut ContactConstraint) + Send + Sync,
{
    let block = match solver_mode() {
        SolverMode::Stock => return false,
        SolverMode::Serial => usize::MAX,
        SolverMode::Team(block) => block,
    };
    let pool = bevy::tasks::ComputeTaskPool::get();
    let total: usize = colors.iter().map(|c| c.contact_constraints.len()).sum();
    if block == usize::MAX || pool.thread_num() == 1 || total < 2 * block {
        for color in colors {
            color.contact_constraints.iter_mut().for_each(&visit);
        }
        return true;
    }
    let slabs: Vec<Slab> = colors
        .iter_mut()
        .filter(|color| !color.contact_constraints.is_empty())
        .map(|color| Slab {
            first: color.contact_constraints.as_mut_ptr(),
            len: color.contact_constraints.len(),
            blocks: color.contact_constraints.len().div_ceil(block),
            claimed: AtomicUsize::new(0),
            done: AtomicUsize::new(0),
        })
        .collect();
    let current = AtomicUsize::new(0);
    let finished = AtomicBool::new(false);
    let (slabs, current, finished, visit) = (&slabs, &current, &finished, &visit);
    let run = move |slab: &Slab, index: usize| {
        let start = index * block;
        for at in start..(start + block).min(slab.len) {
            // SAFETY: `Slab`'s claim rule; `at < len`.
            visit(unsafe { &mut *slab.first.add(at) });
        }
        slab.done.fetch_add(1, Ordering::Release);
    };
    pool.scope(|scope| {
        scope.spawn(async move {
            while !finished.load(Ordering::Acquire) {
                let slab = &slabs[current.load(Ordering::Acquire)];
                if slab.claimed.load(Ordering::Relaxed) < slab.blocks {
                    let index = slab.claimed.fetch_add(1, Ordering::AcqRel);
                    if index < slab.blocks {
                        run(slab, index);
                        continue;
                    }
                }
                core::hint::spin_loop();
            }
        });
        for (at, slab) in slabs.iter().enumerate() {
            current.store(at, Ordering::Release);
            loop {
                let index = slab.claimed.fetch_add(1, Ordering::AcqRel);
                if index >= slab.blocks {
                    break;
                }
                run(slab, index);
            }
            // The helper may hold this color's last block; the next color waits for it.
            let mut spins = 0u32;
            while slab.done.load(Ordering::Acquire) < slab.blocks {
                spins += 1;
                if spins > 4096 {
                    std::thread::yield_now();
                } else {
                    core::hint::spin_loop();
                }
            }
        }
        finished.store(true, Ordering::Release);
    });
    true
}
