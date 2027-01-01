//! What the dedicated server's host gives it: the CPU it may use and the threads it starts.
//!
//! - [`host_task_pools`] sizes Bevy's task pools for this host and sets the scheduling policy of the
//!   compute and async compute workers by the rules below; `server_plugin_floor` mounts it.
//! - [`log_startup`] prints one `server: host` line at startup: `available_parallelism`, each Bevy task
//!   pool's thread count, those workers' policy, and (Linux) the container's cgroup CPU quota and
//!   cpuset. An unreadable value logs as `unknown`.
//! - [`read_throttle`] reads the cgroup's cumulative throttle counters for `server_stats`.
//!
//! The cgroup parsers take the file's text, so they are tested from fixtures. Off Linux the files
//! do not exist and every reading is `None`.
//!
//! # Task-pool sizing
//!
//! [`task_pool_options`]: the compute pool gets every core the process may use; async compute and
//! IO keep one worker each for background work. Async compute's is whether damaged constructions
//! hold (`construction::breakage`): while it worked 5 s on end, a tick on two cores took as long as
//! without it (MEASURED, hosted runner: medians 1.9 to 2.0 ms against 2.0 to 2.2). Bevy 0.20.1's
//! multi-threaded executor calls `scope_with_executor(false, ...)`, so the scheduling thread does
//! not steal compute tasks. Avian's fork shares that compute budget:
//! `collider_tree/optimization.rs::optimize_trees` queues one task for its tree jobs, and the
//! finalization thread can claim pending jobs too.
//!
//! The core count is `std::thread::available_parallelism`. On Linux that is the smaller of the
//! affinity mask (the cpuset) and the cgroup v1/v2 CPU quota rounded down, at least 1 (Rust 1.98
//! std, `sys/thread/unix.rs`). A quota below 1 still runs 1/1/1. On Edgegap a 2.00-cpu quota over
//! cpuset 0-15 reads 2 and a 1.00-cpu quota reads 1 (MEASURED, the startup lines of
//! `.agents/scratch/perf-2026-10-31/`).
//!
//! MEASURED on Avian 0.7, M4, stock split against this sizing: physics p50
//! 939/1062 -> 1129/1139 us and CPU 86/97 -> 119/121 %, while tick p50 improved. That comparison
//! did not isolate the async-pool reduction from E-core scheduling; it does not measure the
//! current fork's compute-queue optimization.
//!
//! Evidence: on 2 vCPU the stock 1/1/1 held the server to ~102 % of one core, and 2/1/1 cut the
//! tick p50 from 17.5 to 10.9 ms (MEASURED, `.agents/scratch/perf-2026-10-31/README.md`, TLDR 3).
//! On a 2 vCPU c7a.large under building-collapse rubble, a late tick cost 68 us per awake body with
//! one compute thread, 54-61 with two and 60-62 with three (MEASURED 2026-11-29,
//! `.agents/scratch/second-core-2026-11-29.md`): fewer threads than cores leaves the narrow phase
//! on one core, more than cores slows the contact passes.
//! Provenance of the retired thread-count lever is in the same folder.
//!
//! # Workers under `SCHED_BATCH` (Linux)
//!
//! Each compute and async compute worker puts itself under Linux's `SCHED_BATCH` as it starts. The physics schedule
//! runs on the main thread, which joins every parallel region it opens; a woken worker of the
//! normal class can preempt it, a batch one never does (kernel `fair.c`: "BATCH and IDLE tasks do
//! not preempt others"). On the two-core host main was preempted 43.5 times a tick, of some 540
//! worker wake-ups, and 1.2 times under batch; its wait for a CPU fell by 0.24 ms and the junction
//! tick by 0.83 ms (95 % -1.56 to -0.09) (MEASURED,
//! `.agents/scratch/sched-batch-measure-2026-12-01.md`, which DERIVES the rest of the gain from
//! fewer context switches).
//!
//! The async compute worker asks whether damaged constructions hold, for up to seconds on end, beside
//! the tick. Five drives through the hall on two cores under each policy, turn about on one machine
//! (MEASURED, hosted runner, kernel 7.0): mean ticks of 3.7 ms under the normal policy, 3.1 under
//! batch and 4.4 under Linux's idle one, 10, 3 and 35 ticks over budget, and an answer 4 ticks late at
//! the median under each.
//!
//! IO and the main thread keep the inherited policy. The policy is a Linux scheduler class: other
//! hosts keep their default.
//!
//! The OS may refuse the call (a container's syscall filter, for one): the worker keeps its
//! inherited policy, the host line names the refusal and a warning says what it costs. A refusal
//! costs the measured gain, never correctness, so the server still starts.

use core::num::NonZero;

use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, ComputeTaskPool, IoTaskPool};

/// The task-pool sizing and the workers' policy (module doc) for a host of `cores` usable cores.
///
/// Each pool's policy pins `min_threads == max_threads`: Bevy clamps its proportional count into
/// that range (`TaskPoolThreadAssignmentPolicy::get_number_of_threads`, bevy_app 0.20.1), so the pin
/// is the count whatever Bevy reads the host as.
fn task_pool_options(cores: NonZero<usize>) -> TaskPoolOptions {
    let mut options = TaskPoolOptions::default();
    for (policy, threads) in [
        (&mut options.compute, cores.get()),
        (&mut options.async_compute, 1),
        (&mut options.io, 1),
    ] {
        policy.min_threads = threads;
        policy.max_threads = threads;
    }
    #[cfg(target_os = "linux")]
    {
        for policy in [&mut options.compute, &mut options.async_compute] {
            policy.on_thread_spawn = Some(bevy::platform::sync::Arc::new(batch::enter));
        }
    }
    options
}

/// The scheduling policy of the compute and async compute workers (module doc), as the host line
/// reports it.
enum ComputePolicy {
    /// Every such worker runs under `SCHED_BATCH`.
    #[cfg(target_os = "linux")]
    Batch,
    /// The OS refused `SCHED_BATCH` on `refused` of the `workers`; `error` is the first refusal's.
    #[cfg(target_os = "linux")]
    Refused {
        refused: usize,
        workers: usize,
        error: std::io::Error,
    },
    #[cfg(not(target_os = "linux"))]
    NotLinux,
}

impl core::fmt::Display for ComputePolicy {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            #[cfg(target_os = "linux")]
            Self::Batch => f.write_str("batch"),
            #[cfg(target_os = "linux")]
            Self::Refused {
                refused,
                workers,
                error,
            } => write!(f, "refused on {refused}/{workers} ({error})"),
            #[cfg(not(target_os = "linux"))]
            Self::NotLinux => f.write_str("not_linux"),
        }
    }
}

/// The workers' `SCHED_BATCH` request and its outcomes (module doc).
#[cfg(target_os = "linux")]
mod batch {
    use std::io;
    use std::sync::{Condvar, Mutex};
    use std::time::Duration;

    use super::ComputePolicy;

    /// One outcome per compute and async compute worker, pushed by [`enter`] as the worker starts.
    static OUTCOMES: (Mutex<Vec<io::Result<()>>>, Condvar) =
        (Mutex::new(Vec::new()), Condvar::new());

    const UNPOISONED: &str = "no holder of the outcome list panics";

    /// Resolution: how long [`outcome`] waits for every worker's report. A worker starts and makes
    /// one syscall in microseconds; the bound only turns a broken invariant into a startup panic
    /// instead of a silent hang before the host line.
    const REPORT_BOUND: Duration = Duration::from_secs(10);

    /// Such a worker's `on_thread_spawn`: puts the calling thread under `SCHED_BATCH`.
    pub(super) fn enter() {
        // A non-real-time policy takes static priority 0.
        let param = libc::sched_param { sched_priority: 0 };
        // SAFETY: `param` is an initialized `sched_param` that outlives the call, and pid 0 names
        // the calling thread, so the kernel reads only memory this frame owns.
        let status = unsafe { libc::sched_setscheduler(0, libc::SCHED_BATCH, &param) };
        let outcome = if status == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        };
        let (outcomes, reported) = &OUTCOMES;
        outcomes.lock().expect(UNPOISONED).push(outcome);
        reported.notify_all();
    }

    /// The workers' policy once all `workers` have reported, within [`REPORT_BOUND`]; the
    /// panic past it names the invariant that makes every one report. Called once.
    pub(super) fn outcome(workers: usize) -> ComputePolicy {
        let (outcomes, reported) = &OUTCOMES;
        let (mut outcomes, wait) = reported
            .wait_timeout_while(
                outcomes.lock().expect(UNPOISONED),
                REPORT_BOUND,
                |outcomes| outcomes.len() < workers,
            )
            .expect(UNPOISONED);
        if wait.timed_out() {
            let count = outcomes.len();
            // Unlocked first, so a late worker's push still finds the list unpoisoned.
            drop(outcomes);
            panic!(
                "{count} of {workers} compute and async compute workers reported their policy within \
                 {REPORT_BOUND:?}: every worker runs `batch::enter` only if `host_task_pools` \
                 built the task pools, before any other, with Bevy's multi_threaded task pool"
            );
        }
        let mut refused = std::mem::take(&mut *outcomes)
            .into_iter()
            .filter_map(Result::err);
        match refused.next() {
            None => ComputePolicy::Batch,
            Some(error) => ComputePolicy::Refused {
                refused: 1 + refused.count(),
                workers,
                error,
            },
        }
    }
}

/// The task pools [`task_pool_options`] gives this host; an unreadable core count refuses startup.
pub(crate) fn host_task_pools() -> TaskPoolPlugin {
    let cores = std::thread::available_parallelism().unwrap_or_else(crate::refuse_start);
    TaskPoolPlugin {
        task_pool_options: task_pool_options(cores),
    }
}

/// A cgroup CPU quota: `quota_us` per `period_us`, `None` quota meaning unlimited.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct CpuMax {
    pub quota_us: Option<u64>,
    pub period_us: u64,
}

impl CpuMax {
    /// cgroup v2 `cpu.max`: `max 100000` or `100000 100000`.
    pub(super) fn parse_v2(text: &str) -> Option<Self> {
        let mut fields = text.split_whitespace();
        let quota = fields.next()?;
        let period_us = fields.next()?.parse().ok()?;
        let quota_us = if quota == "max" {
            None
        } else {
            Some(quota.parse().ok()?)
        };
        Some(Self {
            quota_us,
            period_us,
        })
    }

    /// cgroup v1 `cpu.cfs_quota_us` (`-1` is unlimited) and `cpu.cfs_period_us`.
    pub(super) fn parse_v1(quota: &str, period: &str) -> Option<Self> {
        let quota: i64 = quota.trim().parse().ok()?;
        let period_us = period.trim().parse().ok()?;
        Some(Self {
            quota_us: u64::try_from(quota).ok(),
            period_us,
        })
    }

    fn describe(&self) -> String {
        match self.quota_us {
            None => "unlimited".to_owned(),
            Some(quota) => format!(
                "{:.2} cpus ({quota}/{} us)",
                quota as f64 / self.period_us.max(1) as f64,
                self.period_us
            ),
        }
    }
}

/// The cgroup's cumulative throttle counters.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(super) struct Throttle {
    /// Enforcement periods in which the group was throttled.
    pub nr_throttled: u64,
    /// Total time the group was throttled, microseconds.
    pub throttled_usec: u64,
}

impl Throttle {
    /// `cpu.stat`: v2 carries `throttled_usec`, v1 carries `throttled_time` in nanoseconds.
    pub(super) fn parse(text: &str) -> Option<Self> {
        let field = |name: &str| {
            text.lines().find_map(|line| {
                let mut parts = line.split_whitespace();
                if parts.next()? != name {
                    return None;
                }
                parts.next()?.parse::<u64>().ok()
            })
        };
        let throttled_usec =
            field("throttled_usec").or_else(|| field("throttled_time").map(|ns| ns / 1000))?;
        Some(Self {
            nr_throttled: field("nr_throttled")?,
            throttled_usec,
        })
    }

    /// This reading minus an earlier one; a counter that ran backwards saturates to 0.
    pub(super) fn since(self, earlier: Self) -> Self {
        Self {
            nr_throttled: self.nr_throttled.saturating_sub(earlier.nr_throttled),
            throttled_usec: self.throttled_usec.saturating_sub(earlier.throttled_usec),
        }
    }
}

/// A cgroup file; the paths exist on Linux only, so off Linux every read is `None`.
fn read(path: &str) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// The container's CPU quota, v2 first and v1 as the fallback.
fn cpu_max() -> Option<CpuMax> {
    read("/sys/fs/cgroup/cpu.max")
        .and_then(|text| CpuMax::parse_v2(&text))
        .or_else(|| {
            CpuMax::parse_v1(
                &read("/sys/fs/cgroup/cpu/cpu.cfs_quota_us")?,
                &read("/sys/fs/cgroup/cpu/cpu.cfs_period_us")?,
            )
        })
}

/// A quota fraction has no denominator off Linux, with no readable quota, or without a cap.
#[derive(Debug, serde::Serialize)]
#[serde(tag = "absence", rename_all = "snake_case")]
pub(super) enum QuotaAbsence {
    NotLinux,
    Unavailable,
    Unlimited,
    InvalidQuota,
}

pub(super) fn quota_cpus() -> Result<f64, QuotaAbsence> {
    if !cfg!(target_os = "linux") {
        return Err(QuotaAbsence::NotLinux);
    }
    let max = cpu_max().ok_or(QuotaAbsence::Unavailable)?;
    let quota = max.quota_us.ok_or(QuotaAbsence::Unlimited)?;
    if quota == 0 || max.period_us == 0 {
        return Err(QuotaAbsence::InvalidQuota);
    }
    Ok(quota as f64 / max.period_us as f64)
}

fn cpuset() -> Option<String> {
    read("/sys/fs/cgroup/cpuset.cpus.effective")
        .or_else(|| read("/sys/fs/cgroup/cpuset/cpuset.effective_cpus"))
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}

/// The cgroup's cumulative throttle counters now.
pub(super) fn read_throttle() -> Option<Throttle> {
    read("/sys/fs/cgroup/cpu.stat")
        .and_then(|text| Throttle::parse(&text))
        .or_else(|| Throttle::parse(&read("/sys/fs/cgroup/cpu/cpu.stat")?))
}

/// The one startup line, and a warning when the OS refused the workers' policy. Call after the
/// plugins are built, so the task pools exist; on Linux it waits until every compute and async compute
/// worker has reported its policy.
pub(super) fn log_startup() {
    let threads = |count: Option<usize>| {
        count.expect("log_startup runs after host_task_pools' plugin built the task pools")
    };
    let parallelism = std::thread::available_parallelism()
        .map_or_else(|err| format!("unknown ({err})"), |n| n.to_string());
    let compute = threads(ComputeTaskPool::try_get().map(|p| p.thread_num()));
    let async_compute = threads(AsyncComputeTaskPool::try_get().map(|p| p.thread_num()));
    #[cfg(target_os = "linux")]
    let compute_policy = batch::outcome(compute + async_compute);
    #[cfg(not(target_os = "linux"))]
    let compute_policy = ComputePolicy::NotLinux;
    info!(
        "server: host available_parallelism={parallelism} \
         pools(compute/async_compute/io)={compute}/{async_compute}/{} compute_policy={compute_policy} \
         cpu_quota={} cpuset={}",
        threads(IoTaskPool::try_get().map(|p| p.thread_num())),
        cpu_max().map_or_else(|| "unknown".to_owned(), |q| q.describe()),
        cpuset().as_deref().unwrap_or("unknown"),
    );
    // Not the host line's marker: log readers take exactly one `server: host ` line.
    #[cfg(target_os = "linux")]
    if matches!(compute_policy, ComputePolicy::Refused { .. }) {
        warn!(
            "server: compute workers: SCHED_BATCH {compute_policy}: they may preempt the main \
             thread, losing the tick gain measured in the net::server_host module doc"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The compute pool is exactly the cores the process may use: one fewer leaves a core idle,
    /// one more starts a thread no core can run (module doc, "Task-pool sizing", with its MEASURED
    /// runs). Async compute and IO keep one thread each, the least that runs a spawned task.
    /// `server_plugin_floor` mounts this sizing on the server.
    #[test]
    fn the_compute_pool_gets_every_core_and_no_more() {
        for cores in [1, 2, 4, 10] {
            let options = task_pool_options(NonZero::new(cores).unwrap());
            for (pool, policy, threads) in [
                ("compute", &options.compute, cores),
                ("async_compute", &options.async_compute, 1),
                ("io", &options.io, 1),
            ] {
                assert_eq!(
                    (policy.min_threads, policy.max_threads),
                    (threads, threads),
                    "{pool} on {cores} cores"
                );
            }
        }
    }

    /// The workers that compute beside the main thread ask for `SCHED_BATCH`, and only on Linux: under
    /// the normal policy they hold a core the tick waits for (module doc).
    #[test]
    fn both_compute_pools_ask_for_batch_on_linux() {
        let options = task_pool_options(NonZero::new(2).unwrap());
        for (pool, policy, asks) in [
            ("compute", &options.compute, cfg!(target_os = "linux")),
            (
                "async_compute",
                &options.async_compute,
                cfg!(target_os = "linux"),
            ),
            ("io", &options.io, false),
        ] {
            assert_eq!(policy.on_thread_spawn.is_some(), asks, "{pool}");
        }
    }

    /// The quota decides whether the container is capped; a parser that reads `max` as a number or
    /// `-1` as a quota reports an uncapped host as capped, or the reverse.
    #[test]
    fn cpu_max_parses_v2_and_v1() {
        let unlimited = CpuMax {
            quota_us: None,
            period_us: 100_000,
        };
        let one_cpu = CpuMax {
            quota_us: Some(100_000),
            period_us: 100_000,
        };
        assert_eq!(CpuMax::parse_v2("max 100000\n"), Some(unlimited));
        assert_eq!(CpuMax::parse_v2("100000 100000\n"), Some(one_cpu));
        assert_eq!(CpuMax::parse_v2(""), None);
        assert_eq!(CpuMax::parse_v2("garbage"), None);
        assert_eq!(
            CpuMax::parse_v1("-1\n", "100000\n"),
            Some(CpuMax {
                quota_us: None,
                period_us: 100_000
            })
        );
        assert_eq!(
            CpuMax::parse_v1("200000\n", "100000\n"),
            Some(CpuMax {
                quota_us: Some(200_000),
                period_us: 100_000
            })
        );
        assert_eq!(CpuMax::parse_v1("x", "100000"), None);
        assert_eq!(
            CpuMax::parse_v2("100000 100000").unwrap().describe(),
            "1.00 cpus (100000/100000 us)"
        );
    }

    /// v2 reports microseconds, v1 nanoseconds; mixing them up is a 1000x error in the throttled
    /// time. A file missing a counter reads as unknown, never as zero.
    #[test]
    fn throttle_parses_v2_and_v1_and_deltas_saturate() {
        let v2 = "usage_usec 5\nnr_periods 100\nnr_throttled 7\nthrottled_usec 2500\nnr_bursts 0\n";
        let want = Throttle {
            nr_throttled: 7,
            throttled_usec: 2500,
        };
        assert_eq!(Throttle::parse(v2), Some(want));
        let v1 = "nr_periods 100\nnr_throttled 7\nthrottled_time 2500000\n";
        assert_eq!(Throttle::parse(v1), Some(want));
        assert_eq!(Throttle::parse("usage_usec 5\n"), None);
        assert_eq!(Throttle::parse("nr_throttled 7\n"), None);
        let later = Throttle {
            nr_throttled: 9,
            throttled_usec: 4000,
        };
        assert_eq!(
            later.since(want),
            Throttle {
                nr_throttled: 2,
                throttled_usec: 1500
            }
        );
        assert_eq!(
            want.since(later),
            Throttle {
                nr_throttled: 0,
                throttled_usec: 0
            }
        );
    }
}
