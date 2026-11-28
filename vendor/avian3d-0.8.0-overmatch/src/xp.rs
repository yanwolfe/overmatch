//! TEMPORARY: the second-core lane's experiment arms, read once from the environment. Their one
//! user is that lane's hosted A/B (`.agents/scratch/second-core-2026-11-29.md`); the lane deletes
//! this file and its call sites when it reports.

use crate::dynamics::solver::{constraint_graph::GraphColor, contact::ContactConstraint};
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, AtomicUsize, Ordering};
use std::sync::OnceLock;

/// What the census counts, in order: nanoseconds or counts since the last [`census_take`].
pub const CENSUS_NAMES: [&str; 12] = [
    "narrow_pairs_ns",
    "narrow_status_ns",
    "solver_overflow_ns",
    "solver_colors_ns",
    "team_passes",
    "team_helper_joined",
    "team_leader_blocks",
    "team_helper_blocks",
    "team_leader_wait_ns",
    "game_a_ns",
    "game_b_ns",
    "game_c_ns",
];
pub static CENSUS: [AtomicU64; 12] = [const { AtomicU64::new(0) }; 12];

pub fn census_add(at: usize, value: u64) {
    CENSUS[at].fetch_add(value, Ordering::Relaxed);
}

pub fn census_since(at: usize, start: std::time::Instant) {
    census_add(at, start.elapsed().as_nanos() as u64);
}

pub fn census_take() -> [u64; 12] {
    core::array::from_fn(|at| CENSUS[at].swap(0, Ordering::Relaxed))
}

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
    /// As `Team`, with one helper kept spinning from a step's first pass to its last.
    Crew(usize),
}

/// `OM_XP_SOLVER`: `stock` (default), `serial`, `team:<block>` or `crew:<block>`.
fn solver_mode() -> SolverMode {
    static VALUE: OnceLock<SolverMode> = OnceLock::new();
    *VALUE.get_or_init(|| {
        let text = std::env::var("OM_XP_SOLVER").unwrap_or_else(|_| "stock".to_owned());
        let block = |prefix: &str| {
            text.strip_prefix(prefix)
                .and_then(|block| block.parse().ok())
                .filter(|&block: &usize| block > 0)
        };
        let mode = match text.as_str() {
            "stock" => SolverMode::Stock,
            "serial" => SolverMode::Serial,
            _ => block("team:")
                .map(SolverMode::Team)
                .or_else(|| block("crew:").map(SolverMode::Crew))
                .unwrap_or_else(|| {
                    panic!("OM_XP_SOLVER wants stock, serial, team:<n> or crew:<n>, got {text:?}")
                }),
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

/// One pass's shared state: the leader walks the colors in order, a helper takes blocks of the
/// color the leader is on.
struct Pass<'a> {
    slabs: &'a [Slab],
    current: AtomicUsize,
    finished: AtomicBool,
    block: usize,
    visit: &'a (dyn Fn(&mut ContactConstraint) + Sync),
    helper_blocks: AtomicU64,
}

impl Pass<'_> {
    fn run(&self, slab: &Slab, index: usize) {
        let start = index * self.block;
        for at in start..(start + self.block).min(slab.len) {
            // SAFETY: `Slab`'s claim rule; `at < len`.
            (self.visit)(unsafe { &mut *slab.first.add(at) });
        }
        slab.done.fetch_add(1, Ordering::Release);
    }

    fn help(&self) {
        let mut mine = 0u64;
        while !self.finished.load(Ordering::Acquire) {
            let slab = &self.slabs[self.current.load(Ordering::Acquire)];
            if slab.claimed.load(Ordering::Relaxed) < slab.blocks {
                let index = slab.claimed.fetch_add(1, Ordering::AcqRel);
                if index < slab.blocks {
                    self.run(slab, index);
                    mine += 1;
                    continue;
                }
            }
            core::hint::spin_loop();
        }
        self.helper_blocks.fetch_add(mine, Ordering::Release);
    }

    /// The leader's blocks, and the nanoseconds it waited for a helper's last block of a color.
    fn lead(&self) -> (u64, u64) {
        let (mut blocks, mut wait_ns) = (0u64, 0u64);
        for (at, slab) in self.slabs.iter().enumerate() {
            self.current.store(at, Ordering::Release);
            loop {
                let index = slab.claimed.fetch_add(1, Ordering::AcqRel);
                if index >= slab.blocks {
                    break;
                }
                self.run(slab, index);
                blocks += 1;
            }
            // The helper may hold this color's last block; the next color waits for it.
            if slab.done.load(Ordering::Acquire) < slab.blocks {
                let waiting = std::time::Instant::now();
                wait_until(|| slab.done.load(Ordering::Acquire) >= slab.blocks);
                wait_ns += waiting.elapsed().as_nanos() as u64;
            }
        }
        self.finished.store(true, Ordering::Release);
        (blocks, wait_ns)
    }
}

fn wait_until(done: impl Fn() -> bool) {
    let mut spins = 0u32;
    while !done() {
        spins += 1;
        if spins > 4096 {
            std::thread::yield_now();
        } else {
            core::hint::spin_loop();
        }
    }
}

/// The crew's open pass, or null; and how many helpers are reading it.
static CREW_PASS: AtomicPtr<Pass<'static>> = AtomicPtr::new(core::ptr::null_mut());
static CREW_INSIDE: AtomicUsize = AtomicUsize::new(0);
static CREW_UP: AtomicBool = AtomicBool::new(false);
static CREW_STOP: AtomicBool = AtomicBool::new(false);

fn crew_helper() {
    let mut idle = std::time::Instant::now();
    let mut spins = 0u32;
    while !CREW_STOP.load(Ordering::SeqCst) {
        CREW_INSIDE.fetch_add(1, Ordering::SeqCst);
        let pass = CREW_PASS.load(Ordering::SeqCst);
        if !pass.is_null() {
            // SAFETY: the leader keeps the pass alive until `CREW_INSIDE` reads zero after it
            // cleared `CREW_PASS`; this read of `CREW_PASS` followed this thread's increment.
            unsafe { &*pass }.help();
            idle = std::time::Instant::now();
        }
        CREW_INSIDE.fetch_sub(1, Ordering::SeqCst);
        core::hint::spin_loop();
        spins = spins.wrapping_add(1);
        // A step that ended without its release leaves no helper spinning.
        if spins % 4096 == 0 && idle.elapsed() > core::time::Duration::from_millis(3) {
            break;
        }
    }
    CREW_UP.store(false, Ordering::SeqCst);
}

/// The end of a step's contact passes: the crew's helper leaves.
pub fn crew_release() {
    CREW_STOP.store(true, Ordering::SeqCst);
}

/// One contact pass over the non-overflow colors, in color order. Returns `false` under the stock
/// mode, leaving the pass to the caller's own loop.
pub fn solver_pass<F>(colors: &mut [GraphColor], visit: F) -> bool
where
    F: Fn(&mut ContactConstraint) + Send + Sync,
{
    let (block, crew) = match solver_mode() {
        SolverMode::Stock => return false,
        SolverMode::Serial => (usize::MAX, false),
        SolverMode::Team(block) => (block, false),
        SolverMode::Crew(block) => (block, true),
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
    let pass = Pass {
        slabs: &slabs,
        current: AtomicUsize::new(0),
        finished: AtomicBool::new(false),
        block,
        visit: &visit,
        helper_blocks: AtomicU64::new(0),
    };
    let pass = &pass;
    let (leader_blocks, wait_ns) = if crew {
        CREW_STOP.store(false, Ordering::SeqCst);
        if !CREW_UP.swap(true, Ordering::SeqCst) {
            pool.spawn(async { crew_helper() }).detach();
        }
        CREW_PASS.store(
            core::ptr::from_ref(pass).cast::<Pass<'static>>().cast_mut(),
            Ordering::SeqCst,
        );
        let led = pass.lead();
        CREW_PASS.store(core::ptr::null_mut(), Ordering::SeqCst);
        // A helper that read the pass before it was cleared is counted; it leaves on `finished`.
        wait_until(|| CREW_INSIDE.load(Ordering::SeqCst) == 0);
        led
    } else {
        let mut led = (0, 0);
        pool.scope(|scope| {
            scope.spawn(async move { pass.help() });
            led = pass.lead();
        });
        led
    };
    let helper = pass.helper_blocks.load(Ordering::Acquire);
    census_add(4, 1);
    census_add(5, u64::from(helper > 0));
    census_add(6, leader_blocks);
    census_add(7, helper);
    census_add(8, wait_ns);
    true
}
