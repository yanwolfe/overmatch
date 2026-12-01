# SCHED_BATCH compute workers and a preloaded jemalloc, priced on the hosted server

This report covers the game server's threads and how the kernel schedules them while scripted tanks
drive through buildings. It touches game state only: the world, its loose pieces and its contacts
are the same in every arm. It answers three questions:

- Does putting the two compute-pool workers under `SCHED_BATCH` shorten the tick?
- What wakes the server's threads, and how often per tick?
- Does a faster general allocator, preloaded, shorten the tick, and at what memory cost?

The two-core host was a c7a.large server and a c7a.large client machine in ap-southeast-1. The
workload was the junction rubble drive, observed for 55 s. Every priced drive is VALID, and the
world repeats tick for tick in all twelve.

## The answer

1. **SCHED_BATCH pays, by 0.8 ms a tick (MEASURED).**
   - Judged first on main's preemptions and its wait for a CPU:
     - Main's involuntary switches fall from 43.5 ± 2.1 to 1.2 ± 0.1 a tick.
     - Its wait for a CPU falls by 0.24 ms a tick (95 % t over four paired rounds: −0.37 to
       −0.11). That is inside the reviewer's ceiling of about 0.3 ms.
   - Then on the tick, over the loaded window:
     - The mean falls by 0.83 ms (−1.56 to −0.09; per round −0.27 to −1.38) and p50 by 0.92 ms.
     - p99 falls by 2.0 ms (−3.6 to −0.5) and late ticks by 4.0 points.
     - At the end of the observation the world is 0.66 s less behind (−1.07 to −0.25 s).
   - The tick gains more than main's wait, which is not the mechanism the reviewer expected.
     Main's on-CPU time rises 0.28 ms and its wait falls 0.24 ms, so it spends about 0.9 ms less a
     tick asleep, waiting on tasks held by the workers (DERIVED: tick = on + wait + asleep, and
     approximate, because the counters also hold main's work between ticks).
   - The likely cause is about 315 fewer context switches a tick (MEASURED counts; the cause is
     DERIVED). The workers' own sleeps fall by 128, their preemptions by 129, main's preemptions
     by 42 and main's sleeps by 16. The workers' CPU time falls by 1.46 ms a tick, so the same
     tasks cost less.
2. **SCHED_BATCH's cost: the workers queue, and nothing gets worse (MEASURED).**
   - The workers' wait for a CPU rises by 1.30 ms a tick (+1.03 to +1.57), from 9.50 to 10.80 ms
     for the pair.
   - p99, late ticks and lag all improve, and resident memory is unchanged.
   - The workers are not starved. They keep nice 0 and their fair share. A worker still preempts
     main 1.1 times a tick (MEASURED, see the wake recording). That is when main's slice runs out,
     because a waking batch task cannot preempt (DERIVED from `fair.c`, item 8).
3. **`chrt` on the live process is a fair stand-in for setting the policy at spawn, for the steady
   state measured here (MEASURED, with one gap).**
   - The policy is per-thread kernel state. In all seven batch drives (four priced, three
     recorded) it read `SCHED_BATCH` at the window's start and at the drive's end, on the same two
     worker tids.
   - No compute worker was created during a drive.
   - The gap: startup and level loading ran at `SCHED_OTHER`.
   - In code, the seam is the compute pool's
     `TaskPoolThreadAssignmentPolicy::on_thread_spawn` (bevy_app 0.20.1,
     `task_pool_plugin.rs:55`). It runs on the new worker and would leave the same kernel state.
   - `chrt` ran as root. Whether the hosted container lets the server set the policy itself is not
     checked here.
4. **A preloaded jemalloc pays more than SCHED_BATCH: 1.06 ms a tick, for about 10 MB (MEASURED).**
   - The package is Ubuntu's `libjemalloc2` 5.3.0-4 from the image's own archive
     (archive.ubuntu.com, resolute/main), preloaded with `LD_PRELOAD`.
   - Over the loaded window:
     - The mean falls by 1.06 ms (−1.68 to −0.43; per round −0.64 to −1.54) and p50 by 1.15 ms.
     - Late ticks fall by 4.4 points and the end lag by 0.79 s.
     - Window p99 does not resolve (−0.61, −2.29 to +1.07). Whole-observation p99 falls by
       2.0 ms (−2.4 to −1.6).
   - Resident memory at the end is 909.4 ± 1.2 MB against 899.5 ± 1.1 MB (+9.9 MB, +1.1 %). The
     high-water mark is 11.8 MB higher.
   - The gain sits on the critical path: main's own CPU time falls by 0.93 ms a tick (−1.54 to
     −0.31). Main's preemptions and wait are unchanged.
   - The two levers act on different costs, so they may add up. The combination was not run.
5. **No effect here can be seen in a single tick (MEASURED).**
   - The paired per-tick difference has a standard deviation of 2.5–2.6 ms for batch and 2.7–3.1 ms
     for jemalloc. Base against base gives 2.8–2.9 ms.
   - Only the distribution moves: 54–77 % of ticks are faster with batch, 67–78 % with jemalloc.
   - Between runs, base's window mean varies with sd 0.46 ms, and base-against-base pair means run
     from −0.84 to +1.07 ms.
   - Batch's 0.83 ms is about one such sd. Its interval clears zero only narrowly. Jemalloc's is
     clearer.
6. **Wake-ups: about 811 a tick in base, and "about 150 scopes" holds for the solver alone
   (MEASURED).**
   - Over the same loaded seconds (about 512 awake pieces), the server's threads are woken 808–815
     times a tick in base (three recordings), and 661–663 times with batch.
   - Top five call sites in base, per tick:
     1. The executor's idle loop: a worker that took a task wakes the next sleeper, 227–232.
     2. Avian's `solve_contacts`, 184–190.
     3. The multi-threaded schedule executor spawning systems as tasks, 171–173.
     4. Avian's `warm_start`, 85–88.
     5. The breakage system's `apply_deposits`, 12–22.
   - Scopes that woke a runner: 213–215 a tick. Of these, 142–149 are the solver's colour scopes:
     `solve_contacts` 93–99 and `warm_start` 49–50. That fits 8 colours above the parallel floor
     × 6 substeps × 3 passes (solve, relax, warm start). This is DERIVED from the counts; colour
     sizes were not recorded. So "about 150 scopes" holds for the solver. All scopes number at
     least 213, and that is a lower bound: a scope that finds every runner awake wakes no one.
7. **Who preempts main: the compute workers, 99 % of the time (MEASURED, `sched_switch`).**
   - Base: 47.2 preemptions a tick. A compute worker takes 46.8. Kernel threads take 0.3
     (`kworker` 0.21, `rcu_sched` 0.06). Other user space takes under 0.1 (the harness agent 0.02,
     the lane sampler 0.01). The server's blocking threads take 0.02 and `perf` about none. The
     async-compute and IO threads never preempt main.
   - Batch: 1.6 a tick, of which the compute workers take 1.1 (at slice end) and kernel threads 0.4.
   - Main's wait, split under the recording:
     - After its own sleeps: 2.26 ms a tick in base and 2.21 ms with batch (9–10 µs per wake-up).
     - After preemption: 1.19 ms a tick in base and 0.61 ms with batch.
   - The reviewer is right that most of main's wait follows its own sleeps, and batch does not
     touch that part. The recording inflates both parts, so read them as ratios: without the
     tool, the counters give 1.55 ms a tick in total.
8. **The kernel already limits wake-up preemption within a slice, and still lets it through here
   (MEASURED facts; reading of the source DERIVED).**
   - The host runs 7.0.0-1018-aws: EEVDF, HZ 1000, lazy preemption (`CONFIG_PREEMPT_LAZY`, no
     `PREEMPT_DYNAMIC`), base slice 1.4 ms, autogroup on.
   - Its scheduler features include `RUN_TO_PARITY`, `PREEMPT_SHORT`, `WAKEUP_PREEMPTION`,
     `PLACE_LAG`, `DELAY_DEQUEUE` and `NO_NEXT_BUDDY`.
   - Upstream v7.0 `kernel/sched/fair.c` (read-only; the AWS build's patches are not seen):
     - `RUN_TO_PARITY` shields the running task until its protected vruntime: `__pick_eevdf`
       returns it while `protect_slice` holds, lines 1037–1038.
     - The shield holds only while that task is eligible (line 1034), and a wakee with a shorter
       slice passes it (`PREEMPT_SHORT`, line 8884). All slices here are the default.
     - Main runs nearly all the time beside two workers that sleep about 270 times a tick each.
       So main is likely often past its fair share, therefore ineligible, when a worker wakes
       (DERIVED; not traced). That matches 42–47 preemptions a tick.
     - `SCHED_BATCH` stops the wakee from preempting at all: "BATCH and IDLE tasks do not preempt
       others", lines 8872–8876. The tick still ends an expired slice (line 1328), which leaves
       the residual 1.1 a tick.

## Method

The method follows the hosted harness and the pricing of `hz32-hosted-reprice-2026-12-01.md`:
`scripts/aws/harness.py`, the workload `scripts/aws/drive/junction-and-house-rubble.json`
(`observe_s` 55), the loaded window of 9 to 30 simulated seconds with an awake piece, the world
check and 95 % t intervals over rounds. The thread counters and the profiled build follow
`hosted-profile-32hz-2026-12-01.md`.

Differences from those reports:

- **Driver.** A process-local wrapper (session scratch, not committed) imported `harness.py`
  unchanged and patched three seams:
  - After the server listens and before the clients start, it read every thread's name and
    policy. In the batch arm it ran `chrt -b -p 0` on exactly the two threads named
    `Compute Task Po`, and refused the drive unless `chrt -p` then read `SCHED_BATCH` on both and
    `SCHED_OTHER` on every other thread. It then started a 2 Hz per-thread sampler.
  - At the server's stop it read the policies again, and `VmRSS`/`VmHWM`.
  - In the jemalloc arm it added `LD_PRELOAD` to the server unit. The drive was refused unless
    the library was mapped in the server and in no other arm.
- **Arms, all on one binary, host pair and session.** The binary is the release build of
  `3d2e8e27`, whose shipped sources equal this branch's `84baf484`. Order rotated by round:
  base, batch, jemalloc; batch, jemalloc, base; jemalloc, base, batch; base, batch, jemalloc.
  That is 12 priced drives, all VALID.
- **Kernel counters.** For every thread, the sampler read `/proc/<pid>/task/<tid>/schedstat`
  (on-CPU, run delay) and `status` (voluntary and involuntary switches) every 0.5 s. The values
  are interpolated at the window's edges, which are mapped to kernel time through the tick
  record's journal stamps.
- **Wake recordings, excluded from pricing.**
  - Each ran on the profiled build of `e086462a` (same shipped sources), with `perf` 7.0.14
    installed after every priced drive had ended.
  - The capture was
    `perf record -a -g -k CLOCK_MONOTONIC -e sched:sched_waking -e sched:sched_switch/call-graph=no/`,
    for 10 s starting 20 s after the clients started. That covers simulated seconds 11.5 to
    21.6, which the counts are taken over.
  - The capture was folded on the server and symbolized with inlined frames
    (`llvm-symbolizer --inlines`).
  - A wake-up's mechanism comes from its chain:
    - *spawned*: `Executor::schedule` or `spawn`;
    - *took a task*: the `runnable` closure of `async_executor`;
    - *finished a task*: `RawTask::run`'s completion closure;
    - *inside a system*: a futex wake whose calling frame the frame-pointer walk lost.
  - Its call site is the first closure owner outside the task carriers (`bevy_tasks`,
    `async_executor`, `avian3d::utils`, `bevy_ecs::query`, std).
  - A scope is counted as a spawn wake-up at a site, more than 10 µs after the same thread's last
    one there. Same-site gaps cluster at 20–50 µs and 2.5 % fall under 10 µs (MEASURED).
- **Three sessions.**
  - Session 1 held the 12 priced drives and two wake recordings.
  - In sessions 1 and 2, perf 7.0 printed `sched_switch` in its own short form
    (`comm:pid [prio] state ==> comm:pid [prio]`), which the folder did not parse. Their
    preemption records were lost, but their wake counts stand.
  - Session 3 repeated the two wake recordings with the parser fixed.
  - Each session ran on its own fresh host pair, one after another.

## Every priced run (MEASURED)

The window is 9 to 30 simulated seconds with an awake piece: 672 ticks, the same ticks in every
run. "Whole" is the full 55 s observation. Tick figures are in ms, and the budget is 31.25 ms.
"CPUs busy" is the recorder's tick CPU time over tick wall time. The kernel columns are per tick
over the window. Worker figures are the sum of both workers.

| run | round | mean | p50 | p99 | late % | CPUs busy | whole mean | whole p50 | whole p99 | whole late % | lag at end, ms | main invol/tick | main wait ms/tick | main on ms/tick | worker vol/tick | worker invol/tick | worker wait ms/tick | worker on ms/tick | VmRSS end MB |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| base-1 | 1 | 26.96 | 27.10 | 39.16 | 19.2 | 1.36 | 24.22 | 27.12 | 42.55 | 25.5 | 1885 | 43.4 | 1.57 | 19.96 | 538 | 155 | 9.38 | 19.12 | 901 |
| batch-1 | 1 | 26.26 | 26.49 | 38.18 | 15.0 | 1.36 | 23.75 | 26.56 | 39.90 | 22.6 | 1268 | 1.3 | 1.41 | 20.33 | 403 | 25 | 10.84 | 17.57 | 900 |
| jemalloc-1 | 1 | 26.10 | 26.42 | 39.27 | 14.7 | 1.36 | 23.53 | 26.33 | 40.69 | 21.2 | 1290 | 42.2 | 1.50 | 19.32 | 551 | 179 | 9.15 | 18.52 | 910 |
| base-2 | 2 | 27.80 | 28.03 | 41.27 | 22.9 | 1.36 | 24.65 | 27.85 | 42.32 | 27.6 | 2379 | 41.8 | 1.54 | 20.75 | 535 | 147 | 9.69 | 19.66 | 898 |
| batch-2 | 2 | 26.42 | 26.59 | 37.95 | 16.4 | 1.37 | 23.84 | 26.62 | 39.52 | 24.0 | 1428 | 1.1 | 1.21 | 20.66 | 413 | 25 | 10.78 | 17.89 | 901 |
| jemalloc-2 | 2 | 26.26 | 26.48 | 39.41 | 16.4 | 1.36 | 23.59 | 26.47 | 40.17 | 21.9 | 1213 | 42.5 | 1.57 | 19.34 | 558 | 190 | 9.23 | 18.57 | 908 |
| base-3 | 3 | 26.74 | 27.09 | 40.20 | 17.3 | 1.36 | 24.10 | 27.10 | 42.19 | 24.0 | 1718 | 46.5 | 1.59 | 19.88 | 543 | 149 | 9.42 | 18.80 | 900 |
| batch-3 | 3 | 26.46 | 26.63 | 38.03 | 16.1 | 1.37 | 23.89 | 26.77 | 40.84 | 24.1 | 1383 | 1.2 | 1.30 | 20.53 | 415 | 25 | 10.83 | 17.87 | 901 |
| jemalloc-3 | 3 | 26.10 | 26.16 | 39.10 | 15.5 | 1.36 | 23.48 | 26.22 | 39.91 | 21.1 | 1201 | 43.8 | 1.56 | 19.29 | 543 | 163 | 8.97 | 18.47 | 910 |
| base-4 | 4 | 27.24 | 27.68 | 39.05 | 19.3 | 1.36 | 24.46 | 27.53 | 42.36 | 26.0 | 2105 | 42.1 | 1.51 | 20.25 | 545 | 165 | 9.49 | 19.27 | 899 |
| batch-4 | 4 | 26.29 | 26.52 | 37.37 | 15.2 | 1.36 | 23.80 | 26.69 | 39.98 | 23.3 | 1376 | 1.1 | 1.33 | 20.46 | 418 | 24 | 10.74 | 17.69 | 900 |
| jemalloc-4 | 4 | 26.05 | 26.25 | 39.45 | 14.7 | 1.36 | 23.52 | 26.33 | 40.66 | 21.4 | 1228 | 53.5 | 1.64 | 19.17 | 564 | 182 | 9.08 | 18.55 | 909 |

Over the whole observation, base main is preempted 32–40 times a tick (990–1240 a second). The
earlier profile's 866 a second, the reviewer's 27 a tick, was taken over an 88–94 s recording of
the profiled build.

**Per arm (MEASURED; mean ± sd over 4 runs):**

| arm | window mean | p50 | p99 | late % | lag at end, ms | main invol/tick | main wait ms/tick | worker wait ms/tick | VmRSS end MB |
|---|---|---|---|---|---|---|---|---|---|
| base | 27.19 ± 0.46 | 27.48 ± 0.46 | 39.92 ± 1.04 | 19.7 ± 2.4 | 2022 ± 286 | 43.5 ± 2.1 | 1.55 ± 0.04 | 9.50 ± 0.14 | 899.5 ± 1.1 |
| batch | 26.36 ± 0.10 | 26.56 ± 0.07 | 37.89 ± 0.35 | 15.7 ± 0.7 | 1364 ± 68 | 1.2 ± 0.1 | 1.31 ± 0.08 | 10.80 ± 0.05 | 900.6 ± 0.6 |
| jemalloc | 26.13 ± 0.09 | 26.33 ± 0.15 | 39.31 ± 0.16 | 15.3 ± 0.8 | 1233 ± 39 | 45.5 ± 5.4 | 1.57 ± 0.06 | 9.11 ± 0.11 | 909.4 ± 1.2 |

**Paired against base by round (MEASURED; mean, 95 % t interval over 4 rounds, [min, max]):**

| quantity | batch − base | jemalloc − base |
|---|---|---|
| window mean, ms | −0.83 (−1.56 to −0.09) [−1.38, −0.27] | −1.06 (−1.68 to −0.43) [−1.54, −0.64] |
| window p50, ms | −0.92 (−1.66 to −0.18) | −1.15 (−1.80 to −0.50) |
| window p99, ms | −2.03 (−3.60 to −0.47) | −0.61 (−2.29 to +1.07) |
| window late, points | −4.0 (−7.5 to −0.5) | −4.4 (−7.5 to −1.2) |
| whole mean, ms | −0.54 (−0.94 to −0.13) | −0.83 (−1.16 to −0.50) |
| whole p99, ms | −2.29 (−3.34 to −1.25) | −2.00 (−2.42 to −1.58) |
| lag at end, ms | −658 (−1066 to −251) | −789 (−1259 to −319) |
| CPUs busy | +0.002 (−0.008 to +0.013) | −0.002 (−0.008 to +0.004) |
| main invol/tick | −42.3 (−45.6 to −39.0) | +2.0 (−8.1 to +12.1) |
| main wait, ms/tick | −0.24 (−0.37 to −0.11) | +0.01 (−0.13 to +0.15) |
| main on-CPU, ms/tick | +0.28 (−0.20 to +0.77) | −0.93 (−1.54 to −0.31) |
| main vol/tick | −15.8 (−20.5 to −11.2) | −3.5 (−7.0 to +0.0) |
| worker vol/tick | −128 (−137 to −120) | +14 (−2 to +30) |
| worker invol/tick | −129 (−143 to −115) | +25 (+4 to +45) |
| worker wait, ms/tick | +1.30 (+1.03 to +1.57) | −0.39 (−0.56 to −0.22) |
| worker on-CPU, ms/tick | −1.46 (−2.04 to −0.87) | −0.69 (−1.19 to −0.18) |
| VmRSS at end, MB | +1.2 (−1.3 to +3.6) | +9.9 (+9.3 to +10.5) |
| VmHWM, MB | +1.2 (−1.3 to +3.6) | +11.8 (+8.4 to +15.3) |

**Tick by tick (MEASURED; per round, arm minus base on the same 672 ticks):**

| round | batch: mean, median, sd, p10 to p90, ticks faster | jemalloc: mean, median, sd, p10 to p90, ticks faster |
|---|---|---|
| 1 | −0.70, −0.55, 2.58, −3.49 to +2.15, 66 % | −0.86, −0.92, 2.72, −3.65 to +1.81, 74 % |
| 2 | −1.38, −1.27, 2.60, −4.17 to +1.32, 77 % | −1.54, −1.42, 2.83, −4.56 to +1.42, 77 % |
| 3 | −0.27, −0.09, 2.64, −3.06 to +2.56, 54 % | −0.64, −0.71, 3.09, −3.30 to +2.27, 67 % |
| 4 | −0.95, −0.78, 2.49, −3.71 to +1.74, 71 % | −1.19, −1.28, 2.87, −3.75 to +1.58, 78 % |

Base against base, the same way (mean, sd): 1−2 −0.84, 2.88; 1−3 +0.23, 2.79; 1−4 −0.28, 2.79;
2−3 +1.07, 2.81; 2−4 +0.57, 2.83; 3−4 −0.50, 2.79.

## Wake-ups (MEASURED; three recordings per arm, profiled build, under the tool)

| | base s1 | base s2 | base s3 | batch s1 | batch s2 | batch s3 |
|---|---|---|---|---|---|---|
| simulated seconds covered | 11.5–20.6 | 12.0–21.1 | 12.2–21.2 | 12.1–21.6 | 12.2–21.5 | 12.1–21.6 |
| ticks | 294 | 292 | 290 | 305 | 299 | 304 |
| awake pieces, mean | 509 | 512 | 512 | 512 | 512 | 512 |
| tick ms under the tool, mean | 31.57 | 31.78 | 32.01 | 30.46 | 31.08 | 30.54 |
| server-thread wake-ups per tick | 808 | 815 | 811 | 663 | 661 | 661 |
| scopes that woke a runner per tick | 214 | 215 | 213 | 170 | 165 | 172 |

The sampler, without the tool, counts 773 voluntary sleeps a tick for all server threads in base-1's
window. That agrees with 808–815 wake-ups.

| waker and mechanism, per tick | base s1 | base s2 | base s3 | batch s1 | batch s2 | batch s3 |
|---|---|---|---|---|---|---|
| main: spawned a task, woke a sleeping runner | 234.8 | 238.6 | 230.5 | 186.7 | 181.2 | 189.4 |
| worker: took a task, woke the next sleeping runner | 226.5 | 231.3 | 228.2 | 198.4 | 199.6 | 196.2 |
| worker: finished a task, woke the runner awaiting it | 199.2 | 204.1 | 207.9 | 196.8 | 197.1 | 194.7 |
| worker: spawned a task, woke a sleeping runner | 78.0 | 73.4 | 78.0 | 54.6 | 55.3 | 54.2 |
| main: futex wake inside a system, caller frame lost | 18.9 | 19.9 | 13.1 | 0.2 | 0.3 | 0.3 |
| worker: futex wake inside a system, caller frame lost | 15.4 | 11.4 | 16.3 | 0.2 | 0.2 | 0.1 |
| other | 3.3 | 3.4 | 3.5 | 1.6 | 1.9 | 1.5 |

Main is woken 233–243 times a tick in base. Of those, 207–216 are task completions and about 26
are spawns from a worker.

| call site, all mechanisms, per tick | base s1 | base s2 | base s3 | batch s1 | batch s2 | batch s3 |
|---|---|---|---|---|---|---|
| the executor's idle loop (the task is not seen) | 226.6 | 231.5 | 228.5 | 198.5 | 199.8 | 196.4 |
| `avian3d::dynamics::solver::plugin::solve_contacts` | 183.8 | 189.9 | 186.2 | 169.1 | 163.7 | 171.4 |
| multi-threaded schedule executor: a system task | 173.4 | 171.1 | 172.8 | 145.3 | 146.2 | 145.4 |
| `avian3d::dynamics::solver::plugin::warm_start` | 84.6 | 87.6 | 87.3 | 72.8 | 72.8 | 71.6 |
| `overmatch::construction::breakage::apply_deposits` | 21.6 | 12.3 | 15.7 | 0.8 | 0.9 | 0.7 |
| a system of Avian's `SubstepSchedule` (caller frame lost) | 16.1 | 16.9 | 10.8 | 0.1 | 0.1 | 0.1 |
| `overmatch::contact_transfer::update_contacts` | 14.5 | 14.7 | 14.3 | 12.8 | 12.7 | 12.6 |
| `overmatch::debris::crumble::crumble_landings` | 8.5 | 9.2 | 15.6 | 1.3 | 1.4 | 1.2 |
| `overmatch::track::sim::prepare_surface_speeds` | 8.6 | 9.3 | 8.8 | 7.9 | 7.9 | 7.5 |
| `avian3d::dynamics::solver::plugin::solve_restitution` | 7.0 | 7.2 | 6.8 | 6.1 | 6.0 | 6.0 |
| `overmatch::track::sim::collect_surface_speeds` | 6.8 | 6.7 | 6.7 | 6.0 | 6.0 | 6.0 |
| `overmatch::net::contact_census::{impl#7}::tick` | 3.1 | 3.1 | 3.1 | 2.8 | 2.7 | 2.5 |
| `overmatch::debris::freeze::freeze` | 1.8 | 1.9 | 2.0 | 2.0 | 2.2 | 2.0 |

| scopes that woke a runner, by site, per tick | base s1 | base s2 | base s3 | batch s1 | batch s2 | batch s3 |
|---|---|---|---|---|---|---|
| `solve_contacts` | 95.4 | 98.6 | 93.2 | 83.7 | 78.3 | 86.8 |
| `warm_start` | 49.0 | 50.1 | 49.0 | 39.5 | 39.1 | 39.2 |
| `apply_deposits` | 10.8 | 6.2 | 7.8 | 0.4 | 0.6 | 0.4 |
| `update_contacts` | 7.2 | 7.3 | 7.1 | 6.5 | 6.4 | 6.5 |
| `prepare_surface_speeds` | 6.2 | 6.2 | 6.0 | 5.5 | 5.5 | 5.4 |
| `collect_surface_speeds` | 6.1 | 6.1 | 6.0 | 5.4 | 5.4 | 5.3 |
| `crumble_landings` | 4.4 | 4.8 | 8.0 | 0.8 | 0.9 | 0.8 |
| `solve_restitution` | 4.0 | 4.3 | 3.9 | 3.1 | 3.1 | 3.1 |
| `contact_census` `tick` | 2.1 | 2.1 | 2.1 | 1.9 | 1.9 | 1.9 |

**Main's preemptors and wait (session 3, MEASURED by `sched_switch`, per tick):**

| | base | batch |
|---|---|---|
| preempted, total | 47.22 | 1.58 |
| by a compute worker | 46.83 | 1.10 |
| by kernel threads (`kworker`, `rcu_sched`, `migration`, `ksoftirqd`, `kcompactd`) | 0.29 | 0.37 |
| by other user space (`multipathd`, `systemd-journal`, harness agent, lane sampler, `chronyd`, …) | 0.08 | 0.09 |
| by the server's blocking threads | 0.02 | 0.02 |
| by `perf` | 0.00 | 0.01 |
| wait after its own sleeps, ms (wake-ups resumed) | 2.26 (243) | 2.21 (225) |
| wait after preemption, ms (preemptions resumed) | 1.19 (47) | 0.61 (1.6) |

## Oddities

- **Base is the noisy arm.** Its window means vary with sd 0.46 ms, against 0.10 ms for batch and
  0.09 ms for jemalloc. With n = 4 this may be chance. Preemption timing is one candidate
  (DERIVED; not tested).
- **Batch removes 18 % of wake-ups without removing work.** The world, the awake pieces and the
  solver's work are the same in both arms. The drop concentrates in two places:
  - wake-ups at scopes opened by systems running as tasks on a worker (`apply_deposits`,
    `crumble_landings`): 21–31 a tick in base, about 2 with batch;
  - futex wakes from inside system bodies: 29–34 a tick, then about 0.5.

  A reading consistent with the counters (DERIVED; this recording does not resolve it): under
  batch, a woken worker queues behind main instead of preempting it. The next spawn then finds it
  already runnable and needs no wake-up, and fewer lock holders are preempted mid-section.
- **The recording inflates waits.** Main's total wait under the tool is 3.45 ms a tick in base,
  against 1.55 ms by the counters of the priced runs. The wait split is given as ratios only.
- **Kernel frames came back under `/proc/kcore`** rather than `[kernel.kallsyms]`. Session 3
  symbolized them from `kallsyms`: every user wake-up is `futex_wake` → `wake_up_q` →
  `try_to_wake_up`.

## Teardown

Every session ran inside the harness's own teardown. Each ended with its 2 machines terminated, its
2 security groups deleted, and the harness's region-wide proof at zero. After the last session, a
standalone run of the harness's read-only region-wide proof (08:28 UTC) read zero in ap-southeast-1:

- instances, volumes, network interfaces, security groups and key pairs tagged for the harness;
- live instances and volumes under any tag.

The sign-in never expired. No IAM entity, key pair, quota or support request was created.
