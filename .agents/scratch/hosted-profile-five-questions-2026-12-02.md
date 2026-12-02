# Hosted profile: five questions about the server's two cores (2026-12-02)

Game state only: every figure below is about the game's simulation (its physics, its environment
destruction model and its rubble), measured on the cloud harness's two-core server. The server
steps at 32 Hz: a tick's budget is 31.25 ms and the bar is a mean of 18.75 ms. Paths are repo
paths; Avian paths are under `vendor/avian3d-0.8.0-overmatch/src/`. The reading scripts are in
`.agents/scratch/five-questions-2026-12-02/`.

## The answers

1. **The narrow phase loses parallelism because its two halves stop costing the same.** Avian
   cuts the awake contact pairs into two equal counts, one per compute thread; the main thread
   runs one half and a worker the other. In E3's slow block the worker's half carries five times
   the ground-contact work of the main thread's half, so the main thread finishes in about 4 ms,
   parks, and the worker runs on alone for another 8 ms while the second core idles (MEASURED,
   two profiled drives that agree). The chunk probe pins down which half: the upper half of
   Avian's pair list, which the worker runs, holds 82 % of the pairs left touching and takes
   11.5 ms against the main thread's 4.6 ms (MEASURED, two release drives that agree). Why the
   touching pairs sit there is still INFERRED from the timing: the list keeps pairs in the order
   they entered it, and a large pile's freeze and thaw resets that order. **Feeds:**
   a fork patch upstream would adopt, splitting the pairs into several chunks per thread so
   whichever thread is free takes the next one; exact, as every pair's update is independent.
   Forecast 3.3 to 4.5 ms off the narrow phase in a third of E3's ticks (DERIVED). Do not reorder
   the pairs game-side: Avian's edges index into that list.
2. **During the hall's fall one more thread beside the server gets 13.5 to 14 core-ms a tick,
   but in the fall's eight heaviest ticks none of it is free, whatever its policy.** When a tick leaves a sleep, the
   spinner uses that sleep and the step does not notice. The eight heaviest ticks leave none.
   There the thread takes 9 to 10 of the 10 to 11 core-ms the step leaves idle, and the step with
   the seam's pricing runs 1.5 to 2.3 ms longer (8 to 13 %) under every policy, though the
   server's own CPU in it does not grow: the step waits for a core. Use `SCHED_IDLE`. Over the
   whole fall it takes 13.5 to 13.7 ms a tick for 0.4 to 0.7 ms of step, against 1.3 to 1.4 ms
   under the default or batch policy. On quiet ticks it costs about 0.1 ms, where the others cost
   1.2 to 1.3 ms every tick (MEASURED: six drives of one world; idle two in the fall, default and
   batch one each; every policy two in quiet ticks). **Feeds:** the structure-beside-step design.
   The low end of its forecast, 12.3 core-ms a tick, is reachable; 15.7 was not tested (the quota
   was 14). Charge the check about 0.2 ms of step for each core-ms it takes inside a step with no
   slack. Run it on its own `SCHED_IDLE` thread: that is what was measured, and the pool's workers
   are `SCHED_BATCH`.
3. **Lane A would now save 3.2 to 3.9 ms of the structure solve's 14.5 ms at its 1.3× gate,
   and 4.2 to 5.6 ms at 1.8 to 2.5× (DERIVED).** In the hall's fall the factorization under the
   structure solve is 10.8 to 11.4 ms a tick: the elimination 4.7 ms, the pattern rebuild 2.5 to
   2.75 ms, the scatter of stiffness blocks 2.4 to 2.7 ms, the cache's lookup 0.56 ms, and
   `Edge::resultant` nothing (MEASURED, two drives, 172 and 183 samples). The rebuild is mostly
   allocating per-coordinate lists, a quarter set operations. A reused block costs 0.76 to 0.81 µs,
   four to eight times the design's assumption, nearly all of it the per-value scatter. **Feeds:**
   build lane A, with the 6×6 scatter runs in it; the design's "not worth it if the callee time is
   `Edge::resultant`'s" branch is closed.
4. **A felled house costs every quiet tick 64 to 71 µs of wall and 84 to 87 µs of CPU because
   about a dozen systems read every collider's change ticks every tick, moving or not**
   (MEASURED medians, two drives; slopes DERIVED). Avian's `propagate_collider_transforms` carries
   36 to 37 µs a house alone: it walks every collider hierarchy each tick, where Bevy's own
   transform propagation, of which it is a clone, skips unchanged trees. Avian's collider tree
   update and mass systems add 19 to 20 µs, the game's own pose, wake, admission and probe scans
   22 to 24 µs. None of it is on matter that can move in a quiet window. Counted from the world,
   each felled house leaves about 1,800 more colliders, all children of 14 to 30 new static bodies
   (its frozen pieces), and no dynamic body; in a quiet tick none of them changes (MEASURED,
   census, two drives that agree to the unit). That is 47 to 48 ns of CPU a collider a tick
   (DERIVED). **Feeds:** a fork patch upstream would adopt (Bevy's dirty-tree skip in
   `propagate_collider_transforms`, up to 37 µs a house), and a game-side marker that takes frozen
   pieces' colliders out of the game's scans by archetype (up to 22 to 24 µs).
5. **A freeze tick's 5 to 7 ms is Avian reacting to each piece's body-type switch once per
   collider and once per contact edge, and every felled house freezes about the same colliders
   and edges whatever the piece count** (MEASURED, two drives, 12 large freezes each). Re-inserting
   `ColliderOf` on every collider (our own fork patch forces it; its hook scans the body's
   collider list linearly) takes 2.5 to 2.6 ms, moving each proxy into the static tree 1.5 ms,
   and removing each contact edge (a linked-list walk per edge) 1.1 ms. Every large freeze
   switches 1,836 to 1,880 colliders, whether as 14 pieces of 134 colliders or 216 pieces of 9
   (MEASURED, census, two drives that agree to the unit), and removes 1,400 to 3,100 contact edges.
   Each costs 4.9 to 6.7 ms on the release build (4.7 to 7.4 profiled) whatever its piece count:
   2.7 to 3.6 µs a collider (DERIVED). **Feeds:** the structure-beside-step decision should count
   a freeze as a per-collider event; the cheapest cut is our own re-insert patch (2.5 ms), which
   needs the thaw's attachment signal from elsewhere first.

## 1. The narrow phase's lost parallelism (E3)

**Drives.** Two profiled drives of E3 cut to 300 s (`e3-junction-shuttle.json` with
`observe_s: 300`), on the profiled build of `f82383f6b` (main's tip; the deposits scan merged).
The cut keeps both states: the slow block 170 to 230 s is the first of the re-run's three blocks
(170 to 230, 390 to 450, 490 to 550 s, MEASURED there), and it opens and closes at the same
seconds here in both drives. A 10 s bin is slow when its CPUs busy (tick CPU over tick wall) is
under 1.38, the re-run's split; the first bin is left out. Samples: every CPU at 499 Hz, a sample
2.0 ms of one CPU.

**The two states (MEASURED, `q1.py`; drive 1 / drive 2).**

| | fast bins | slow bins |
|---|---|---|
| ticks | 7,923 / 7,922 | 1,920 / 1,920 |
| tick, mean ms | 25.48 / 25.50 | 31.07 / 30.97 |
| CPUs busy | 1.470 / 1.468 | 1.322 / 1.322 |
| narrow phase, wall ms (recorder) | 7.75 / 7.76 | 12.08 / 12.04 |
| awake pairs | 7,588 | 8,092 |
| µs a pair, wall | 1.022 / 1.022 | 1.493 / 1.488 |
| narrow phase CPU ms a tick, main thread (samples) | 6.81 (26,912) / 6.78 (26,807) | 3.90 (3,740) / 3.91 (3,748) |
| narrow phase CPU ms a tick, the two workers (samples) | 6.38 (25,222) / 6.36 (25,160) | 11.08 (10,622) / 11.05 (10,582) |
| CPU over wall in the narrow phase | 1.70 / 1.69 | 1.24 / 1.24 |
| instants with a CPU in the narrow phase where both are | 72.6 % / 72.5 % | 25.8 % / 25.5 % |
| the other CPU idle at those instants | 23.7 % / 23.9 % (1.8 ms a tick) | 72.4 % / 72.6 % (8.6 ms a tick) |
| the thread in it when only one is: main / a worker | 60 % / 40 % | 9 to 10 % / 90 to 91 % |
| a worker's last narrow-phase sample less main's, median | −0.02 ms | +7.99 ms (4 ms or more in 95 % of ticks) |

Per-pair CPU barely moves (13.2 ms over 7,588 pairs, 1.73 µs; 15.0 ms over 8,092, 1.85 µs): the
slow state is the same work done by one thread at a time, not more work.

**What the other core does.** In the slow state, while one thread is in the narrow phase the
other CPU is idle (no thread on it) 72 % of the time; another stage's work 1.0 to 1.1 %
(0.12 to 0.13 ms a tick); other processes and the kernel under 0.5 %. No server thread is seen
waiting in a futex or a lock inside the narrow phase (at most 6 samples of 14,362). The main
thread does not wait in the narrow phase either: once its half is done it parks in the task
pool's scope, off the CPU, and so does the other worker.

**What each half holds (MEASURED, narrow-phase CPU ms a tick; drive 1 / drive 2).** The ground
contacts are the game's contact source (`avian_ext::solid_ground::contacts`), the rest Avian's
pair checks, parry's manifolds and the contact match.

| | main thread's half: ground | main: the rest | workers' half: ground | workers: the rest |
|---|---|---|---|---|
| fast | 2.67 / 2.63 | 4.14 / 4.15 | 2.53 / 2.50 | 3.85 / 3.87 |
| slow | 1.05 / 1.05 | 2.85 / 2.86 | 5.21 / 5.14 | 5.88 / 5.91 |

The fast state splits both kinds evenly; the slow state puts 83 % of the ground contacts and
two thirds of the rest on the workers' half.

**The split, in the source.** `NarrowPhase::update_contacts`
(`collision/narrow_phase/system_param.rs:451`) calls `crate::utils::par_for_each(
self.contact_graph.active_pairs_mut(), 64, …)`. `utils::par_for_each` (`utils.rs:141`) runs
serially below 64 pairs or with one thread; otherwise `chunk_size = (len / thread_num).max(1)`,
with `ComputeTaskPool::thread_num()` the pool's worker count (`bevy_tasks` `TaskPool::thread_num`,
`self.threads.len()`: 2 on the host, `net::server_host::task_pool_options`), and it calls
`ParallelSliceMut::par_chunk_map_mut`, which spawns one task per `chunks_mut(chunk_size)` chunk:
two tasks, or three when the count is odd (the third holds one pair). The key is the index in
`ContactGraph::active_pairs` (`collision/contact_types/contact_graph.rs:84`), nothing else: equal
counts, whatever each pair costs. The physics schedule runs on the main thread
(`SingleThreadedExecutor`, `schedule/mod.rs:90`), so the main thread is the scope's caller: it
spawns the tasks onto the global queue and, while it waits, runs the executor itself
(`TaskPool::execute_global_external_scope` → `async_executor::Executor::run`), taking the first
task; a woken worker takes the second.

What a pair costs (the closure at `system_param.rs:451` onward): a pair whose enlarged bounds no
longer overlap is flagged and left; a still pair whose inputs are unchanged returns at the
stationary-miss key (`system_param.rs:844`); a pair out of reach clears its manifolds; only the
rest run the contact source (the ground) or parry's manifold query. A pile resting on the ground
is the expensive kind; a pair between still pieces that miss is the cheap kind.

**What moves the expensive pairs into one half (INFERRED).** The order of `active_pairs` is the
order pairs entered it: `add_edge_with` pushes at the end (`contact_graph.rs:570`), a waking
body's pairs move from the sleeping list to the end (`wake_entity_with`, `:758`), and a removal
or a sleep swap-removes, moving the last pair into the gap (`:629`, `:685`, `:825`). New pairs
come from the broad phase (`collision/broad_phase/bvh_broad_phase.rs`,
`collect_collision_pairs`) in the order of `MovedProxies`, which for thawed rubble is the order
the thaw switched the pieces (`src/debris/freeze.rs`, ORDER: by pose bits). Second by second, the
slow block opens on a freeze and thaw of a whole pile: at 161 to 162 s 750 pieces freeze and the
awake pairs fall from 8,642 to about 220; at 167 s 556 pieces thaw (6,198 pairs) and the second
stays fast; at 169 s 304 more thaw (7,255 pairs), their pairs appended behind the rest, and the
slow state begins that second. It closes the same way: at 235 to 236 s 542 pieces freeze and 560
thaw, and from 237 s the seconds are fast again (MEASURED, the tick rows of both drives, which
agree second by second). So which half holds the resting pile is
set by the last large freeze and thaw, and holds until the next.

**The halves, counted (MEASURED, the chunk probe `np_probe` on the session's two `e3-300` drives,
`q1probe.py`; drive 1 / drive 2).** Per tick the probe records each chunk's thread, start, end and
length, and for each half of the pair list (index below or above the chunk size) the pairs that
ran the full contact query and the pairs left touching. The slow class is the block at 170 to
230 s. On this build the 10 to 20 s bin also reads slow, during the first collapse, and is left
out.

| | fast (7,549 / 7,537 ticks) | slow (1,920 / 1,920 ticks) |
|---|---|---|
| scope wall, ms; pairs | 7.97 / 7.98; 7,475 | 12.20 / 12.24; 7,943 |
| lower half: ms; run by main | 7.56 / 7.57; 99 % | 4.65 / 4.64; 99 % |
| upper half: ms; run by main | 6.91 / 6.89; 4 % | 11.54 / 11.55; 1 % |
| longer half over shorter, median | 1.11 / 1.12 | 2.77 / 2.75 |
| full queries, lower / upper | 2,963 / 2,787 | 2,989 / 3,105 |
| pairs left touching, lower / upper | 942 / 911 | 368 / 1,714 |

In both states the halves are equal by count, and they run at the same time in 97 to 100 % of
ticks. In the slow block the upper half, the worker's, holds 82 % of the touching pairs, the
resting contacts that cost the most, though the full queries split about evenly.

**Remedies, by kind (none built).**
- *Configuration:* none in Avian. The chunk count is the compute pool's thread count and the
  threshold (64) is a literal. More compute threads (`task_pool_options`) would cut more chunks,
  but oversubscribe two cores and re-split every other parallel stage: not recommended.
- *Game-side seam (`src/avian_ext/`):* none. `active_pairs_mut()` is public, but each graph edge
  holds its pair's index (`edge.pair_index`, read at `contact_graph.rs:620`), so a reorder from
  outside breaks the graph.
- *Fork patch, a fix upstream would adopt:* cut `par_for_each`'s slice into several chunks per
  thread (Bevy's own `par_iter` batches the same way), so a thread that finishes early takes the
  next chunk: the executor's runners already steal from each other's queues. Exact: each pair's
  update touches only that pair and thread-local status bits that are OR-ed afterwards, so no
  result depends on the chunking. It changes every caller of `par_for_each` (the solver's too),
  which is the point. Saving (DERIVED): balanced, the slow state's 15.0 ms of narrow-phase CPU
  runs at the fast state's 1.70 CPU over wall, 8.8 ms, or at two even halves, 7.5 ms, against
  12.06 ms today: 3.3 to 4.5 ms off a third of E3's ticks.

## 2. A thread beside the server during the hall's fall

**Drives.** One harness session on a release build of `3ac78c576` (main's tip with this lane's
temporary probes), two rounds, each running `house-and-hall.json` four times: `hall-off` with no
spinner, and `hall-other`, `hall-batch` and `hall-idle` with `OVERMATCH_SPIN=<policy>:14`. The
spinner (`src/net/spin_probe.rs`, temporary) is one more thread in the server process. Each tick
it is woken at the end of the structure stage (`LawSet`, after `DepositsSet`) and spins until it
has had 14 ms of its own thread CPU or the next tick's structure stage begins, under the policy
it set on itself with `sched_setscheduler` (every drive's journal says "entered"). At the next
tick it reports: its CPU, its CPU inside the step (after `PhysicsSystems::Prepare` to before
`Writeback`), the wait from its wake to its first run, and whether it finished. Read by `q2.py`
(windows), `q2phases.py` (every phase), `q2diverge.py` and `q2end.py` (which world each drive
stepped).

**The threads it competes with (source).** The main thread keeps the inherited policy (normal) and
runs the schedule, the physics step and the first chunk of the step's parallel regions. Two compute
workers run under `SCHED_BATCH` (`net::server_host::task_pool_options`, `batch::enter`) and take
every other system and the regions' other chunks. The main thread takes no system tasks:
`scope_with_executor(false, ..)` (bevy_ecs 0.20.1, `schedule/executor/multi_threaded.rs:274`). The
spinner is a fourth runnable thread on two cores.

**Which drives step one world.** Eight hall drives record the same contact-graph pairs, touching
pairs, contact points and contact records at every tick, so they compare tick for tick (MEASURED,
`q2diverge.py`): both off drives, both idle drives, round 2's other and batch drives, and question
3's two profiled drives of main's tip. Round 1's other and batch drives depart at tick 536 (991
contact points against 990) and then match each other at every tick to the end. At the end their
hall shows 87 falls and 77 frozen pieces, against 293 and 183 (see What looked wrong). They are
left out of every row below except the shared window, ticks 490 to 535, where all ten agree.

**The fall's eight heaviest ticks, 685 to 692 (MEASURED, `q2.py`; means a tick, 8 ticks each).**
The step's time here is Avian's step phase plus the seam's pricing, the leaf bracket the phase is
debited (`cost::phases`). Every CPU figure but the spinner's is the process clock
(`cost::clock`, `CLOCK_PROCESS_CPUTIME_ID`), so it includes the spinner. The server's own CPU in
the step is that clock less the spinner's in-step CPU (the probe's bracket is a little wider than
the step, so this slightly understates the server's). Idle core-ms beside the step is two cores
times its wall, less the process CPU in it (DERIVED).

| drive | tick, ms | step + seam, ms (step / seam) | server's CPU in it, ms | idle core-ms left beside it | spinner's CPU, ms (in the step) | finished 14 ms | wake to run, ms |
|---|---|---|---|---|---|---|---|
| off, round 1 | 35.89 | 18.00 (9.50 / 8.50) | 26.20 | 9.79 | | | |
| off, round 2 | 37.37 | 18.72 (9.96 / 8.76) | 26.38 | 11.05 | | | |
| idle, round 1 | 37.88 | 19.51 (10.09 / 9.42) | 25.93 | 2.82 | 12.32 (10.27) | 50 % | 0.14 |
| idle, round 2 | 39.96 | 21.06 (10.40 / 10.66) | 26.01 | 5.77 | 12.94 (10.33) | 62 % | 0.19 |
| other, round 2 | 39.16 | 20.24 (10.01 / 10.24) | 25.55 | 6.18 | 14.01 (8.76) | 100 % | 0.13 |
| batch, round 2 | 39.95 | 20.82 (10.11 / 10.71) | 25.64 | 6.89 | 14.01 (9.10) | 100 % | 0.13 |

**The whole fall, ticks 640 to 760 (MEASURED; 121 ticks each).**

| drive | tick, ms (over budget) | step + seam, ms | server's CPU in it, ms | spinner's CPU, ms (in the step) | finished 14 ms |
|---|---|---|---|---|---|
| off, round 1 / 2 | 18.74 (5) / 18.59 (6) | 12.02 / 11.87 | 16.09 / 16.03 | | |
| idle, round 1 / 2 | 19.21 (8) / 19.41 (8) | 12.39 / 12.53 | 15.78 / 15.83 | 13.65 (3.20) / 13.54 (3.31) | 89 % / 86 % |
| other, round 2 | 21.48 (8) | 13.26 | 15.38 | 14.01 (3.46) | 100 % |
| batch, round 2 | 21.60 (8) | 13.13 | 15.38 | 14.01 (3.44) | 100 % |

**Ticks with slack, and quiet ticks (MEASURED).** The shared window's heaviest ticks, 521 to 535
(15 ticks, ticks of 15.5 to 17.2 ms), and the quiet ticks 1,400 to 1,900 (501 ticks, the hall at
rest, the tanks driving on).

| drive | 521 to 535: step + seam, ms; spinner's CPU in the step, ms | quiet tick, ms | quiet `construction_ecs` phase, µs |
|---|---|---|---|
| off, round 1 / 2 | 6.92 / 6.97 | 3.29 / 3.26 | 110 / 108 |
| idle, round 1 / 2 | 6.98 / 6.97; 0.32 / 0.37 | 3.35 / 3.37 | 125 / 123 |
| other, round 1 / 2 | 6.62 / 7.13; 0.00 / 0.09 | 4.57 / 4.53 | 1,158 / 1,272 |
| batch, round 1 / 2 | 7.00 / 6.76; 0.02 / 0.01 | 4.62 / 4.42 | 1,257 / 1,087 |

Every spinner, under every policy, finished its 14 ms in every tick of both windows. It waited
0.03 ms from wake to first run in quiet ticks, and 0.11 to 0.17 ms at 521 to 535.

**Reading.**
- *With slack, a third thread is free under any policy.* A tick that leaves a sleep gives the
  spinner its 14 ms there: under 0.4 ms of it lands in the step, and the step with the seam stays
  at 6.6 to 7.1 ms against 6.9 to 7.0.
- *Without slack, no policy's thread is free.* The fall's eight heaviest ticks run 36 to 40 ms,
  with no sleep. Without a spinner the step leaves 10 to 11 core-ms idle beside it (DERIVED).
  Every policy's spinner takes 9 to 10 of those, and the step with the seam runs 1.5 to 2.3 ms
  longer than in the same round's off drive (8 to 13 %), 0.15 to 0.23 ms per core-ms taken inside
  it (DERIVED). The seam's pricing, the step's most parallel part (14.6 to 14.7 ms of CPU in 8.5
  to 8.8 ms of wall without a spinner), carries 0.9 to 2.0 ms of that; Avian's step 0.05 to 0.6 ms. The
  server's own CPU in the step does not grow (25.6 to 26.0 ms against 26.2 to 26.4): the step
  waits for a core, it does no more work. Why it waits for a core under the idle policy is not
  measured (no scheduler trace was taken).
- *Over the whole fall the idle policy costs least.* It takes 13.5 to 13.7 ms a tick, finishing
  its 14 ms in 86 to 89 % of ticks. It costs the step with the seam 0.4 to 0.7 ms and the tick 0.5
  to 0.8 ms. The default and batch policies take the full 14 ms and cost 1.4 and 1.3 ms of step
  and 2.9 and 3.0 ms of tick, against round 2's off drive (one drive each).
- *In quiet ticks the default and batch policies cost 1.2 to 1.3 ms every tick*, in both rounds and
  so in both worlds. Nearly all of it (1.0 to 1.2 ms) is the `construction_ecs` phase, which holds
  the spinner's wake and the systems after it; the idle policy costs 0.06 to 0.11 ms. The reading (kernel behaviour not
  checked for this report): the systems after the wake run on the batch workers, and a waking
  batch worker never preempts a running thread of the normal or batch class (kernel `fair.c`, as
  `net::server_host`'s module doc quotes it), so it waits for the spinner's time slice to end. An
  idle-policy thread is preempted by any waking thread that is not idle-policy.

## 3. The structure solve's factorization in the hall's fall

**Drives.** Two profiled drives of `house-and-hall.json` on the profiled build of `f82383f6b`,
every CPU sampled at 1,999 Hz (a sample 0.50 ms of one CPU). The window is the eight ticks 685 to
692, the ones the re-run read at 21.38 to 21.59 s (a tick number names the same moment in every
drive of a server-driven workload; the recorder's clock reads them 21.41 to 21.67 s here, the
profiler's cost on the wall clock). The recorder agrees with the re-run's counts exactly
(36.6 factorization attempts, 18.70 M operations, 1.91 M failed, 4,385 blocks reused and 60
computed a tick) and its structure solve is 3 % slower: 14.55 / 14.57 ms wall against 14.15 /
14.04.

**`FactorPattern::refactor`, inclusive, under the structure solve (MEASURED, `q3.py`; ms a tick,
samples; drive 1 / drive 2).** The structure solve (`breakage::evaluate_owner`) is 14.44 / 14.32
ms a tick of samples (231 / 229); refactor is 11.44 / 10.76 of it (183 / 172).

| region (lines of `parts.rs` at the profiled commit) | drive 1 | drive 2 |
|---|---|---|
| elimination (679 to 729) | 4.75 (76) | 4.69 (75) |
| pattern rebuild, `FactorPattern::prepare` (523 to 601) | 2.75 (44) | 2.50 (40) |
| scatter: the assembly loop (641 to 678) | 1.25 (20) | 1.13 (18) |
| scatter: `slot`'s binary search (631 to 640) | 0.88 (14) | 0.75 (12) |
| scatter: the rest of `slot` | 0.56 (9) | 0.50 (8) |
| cache answer: `StiffnessCache::get`, the lookup and bit compare | 0.56 (9) | 0.56 (9) |
| stiffness computed, `EdgeStiffness::of` with `Edge::resultant` | 0 (0) | 0 (0) |
| the rest (zeroing, code with no source line) | 0.69 (11) | 0.63 (10) |

`Edge::resultant` holds none of it: 60 blocks computed a tick against 4,385 reused. The seam's
pricing calls refactor too, for its preload kernels (`kernel::Kernel::of` → `Factor::new`):
1.13 ms a tick in both drives (18 samples), half of it the pattern rebuild.

**Inside the pattern rebuild (MEASURED, `q3prepare.py`; both callers; drive 1 / drive 2: 53 / 48
samples, 3.31 / 3.00 ms a tick).** By the line of `prepare`: the `prior` lists and storing the
new pattern (589 to 601, which drops the previous columns) 1.63 / 1.56 ms; column allocation
(577 to 588) 0.69 / 0.88; the minimum-degree order's set erases and inserts (543 to 562) 0.69 /
0.25; the graph build (524 to 533) 0.31 / 0.19; the clone kept for the next compare 0 / 0.13. By
leaf: the allocator 1.25 / 1.31 ms, B-tree set code 0.75 / 0.44, copies and fills 0.13 / 0.25,
the rest 1.19 / 1.00. The rebuild is mostly allocating and filling per-coordinate lists; the set
operations are a quarter of it. It runs on nearly every factorization: 36.2 ordering builds of
36.6 attempts a tick (MEASURED, recorder).

**The block cache's cost per reused block (MEASURED).** The cache answer and the whole scatter
over the blocks reused: 0.81 / 0.76 µs a block (57 / 53 samples over 4,385 blocks a tick, both
callers). Of it, the lookup and bit compare is 0.13 µs and the scatter 0.6 to 0.7 µs, a third of
that the per-value binary search the second mind named. The design assumed 0.1 to 0.2 µs for all
of it: the lookup is inside that, the scatter is three to seven times it.

**Lane A on the structure solve (DERIVED from the rows above; the design's arithmetic).**

| part | today, ms a tick (samples) | lane A's change | saves, ms |
|---|---|---|---|
| pattern rebuild | 2.50 to 2.75 (40, 44) | stored by node blocks: the column and `prior` lines (70 to 81 % of the rebuild) shrink 6- to 36-fold; the graph build and the order stay | 1.5 to 2.1 |
| elimination | 4.69 to 4.75 (75, 76) | by node blocks, at the gate's 1.3×, or 1.8 to 2.5× | 1.1, or 2.1 to 2.8 |
| scatter's binary search | 0.75 to 0.88 (12, 14) | 6×6 runs (the second mind's condition): one search per row run, not per value | 0.6 to 0.7 |
| **total** | of 14.55 ms wall | | **3.2 to 3.9 at 1.3×; 4.2 to 5.6 at 1.8 to 2.5×** |

The design forecast 2.2 to 3.8 ms at 1.3× from the pattern and the elimination alone; those two
now give 2.6 to 3.2. Its fallback, 1.2 to 1.3 ms "if that callee time is `Edge::resultant`'s",
is closed: the callee time is the rebuild and the scatter. The seam's kernels gain the same
rebuild saving on their 0.5 to 0.56 ms. At ±11 % (75 samples) the elimination row is ±0.5 ms.

## 4. What a felled house costs every later quiet tick

**Drives.** The same two profiled E2 drives as question 5. Quiet windows as the re-run's
`quiet.py`: 13 runs of at least 160 ticks with no awake piece, one before the first felling and
one after each (`q4.py`); a sample's system is named by `q4sys.py`.

**The climb (MEASURED medians; slopes DERIVED by least squares over the 13 windows).**

| | drive 1 | drive 2 |
|---|---|---|
| quiet tick, median: 0 felled → 12 felled | 1.705 → 2.556 ms | 1.761 → 2.532 ms |
| that is, a house | 71 µs | 64 µs |
| tick CPU, median: 0 → 12 felled | 2.19 → 3.29 ms | 2.30 → 3.27 ms |
| server samples a tick: 0 → 12 felled | 1,949 → 3,132 µs (1,247 → 21,326 samples) | 2,009 → 3,115 µs (1,285 → 21,210) |
| every system's slope, summed | 86.9 µs CPU a house | 84.2 µs CPU a house |

**By system (µs of CPU a quiet tick a house, drive 1 / drive 2; the last window's cost a tick and
samples in brackets).** Every row reads change ticks entity by entity: a Bevy `Changed` filter or
`Ref::is_changed` visits every entity its query matches, changed or not.

| system (where it runs) | what it iterates every tick | slope a house | last window |
|---|---|---|---|
| Avian `propagate_collider_transforms` (`collider_transform/plugin.rs`, `PhysicsTransformSystems::Propagate`, physics_prepare) | every hierarchy root carrying `AncestorMarker<ColliderMarker>` and every collider below it: `Ref<Transform>`, `Ref<ChildOf>`, `ColliderTransform` | 37.1 / 36.0 | 542 (3,689) / 534 (3,635) |
| Avian `update_moved_collider_aabbs` (`collider_tree/update.rs`, the step's collider tree update) | every enabled collider, through the OVERMATCH-patched `Or<(Changed<Position>, Changed<Rotation>, Changed<C>, Changed<ColliderTreeProxyKey>)>` filter, four tick reads each | 12.0 / 13.0 | 195 (1,325) / 193 (1,314) |
| Avian mass and scale: `update_collider_scale`, `queue_mass_recomputation_on_collider_mass_change`, `update_body_size_metrics`, `update_collider_mass_properties` (physics_prepare, physics_mass) | every collider or body, through `Changed` filters | 7.3 / 7.1 | 132 (902) / 134 (914) |
| game `ballistics::motion::snapshot`, `seed_births`, `place_children` and `avian_ext::child_poses::place_child_colliders` (`ChildColliderPoses::update`) | every collider and every body, through `Changed` filters on pose, shape, attachment and local pose | 13.4 / 12.9 | 243 (1,652) / 189 (1,287) |
| game `debris::wake_on_static_moved` (physics step) | every collider: `Or<(Changed<Position>, Changed<Rotation>, Changed<Collider>, Changed<CollisionLayers>)>` | 4.0 / 4.1 | 61 (415) / 59 (401) |
| game `track::world_contact::admission::admit_changed` (three runs a tick: `PreUpdate`, `FixedUpdate`, `PhysicsStepSystems::First`) | every collider: `Or<(Changed<Collider>, Changed<CollisionLayers>)>` | 2.2 / 4.2 | 41 (279) / 68 (464) |
| game `net::diagnostics::fixed_nan_probe` (before `PhysicsSystems::Prepare`) | every attached collider: `Or<(Changed<Position>, Changed<Rotation>, Changed<ColliderTransform>)>` | 2.9 / 2.7 | 55 (375) / 45 (307) |
| the narrow phase, the belts' track step | contacts near the tanks, not the felled matter | 5.6 / 2.4 | |

Avian's rows hold 56 µs a house in both drives, the game's 22 to 24 µs. Bevy's own transform
propagation does not climb: `bevy_transform`'s `propagate_parent_transforms` skips a root whose
`TransformTreeChanged` is unchanged (set by `mark_dirty_trees`, under
`StaticTransformOptimizations`). Avian's `propagate_collider_transforms` is, by its own doc, "largely
a clone of `propagate_transforms`" without that skip, so it walks every collider hierarchy every
tick.

**Is it matter that cannot move?** Every row above is per collider or per body, and nothing in a
quiet window moves: no piece is awake, and a frozen piece (`RigidBody::Static` with `Frozen`) or a
standing chunk changes only through a game event, a thaw or a breakage, which the game sees
directly.

**What a felled house leaves in the world (MEASURED, the census of the session's two `e2-census`
drives, `census.py`; the two drives agree to the unit).** The census line at the last quiet tick
before each next felling:

| felled houses | 0 | 1 | 2 | 3 | 4 | 6 | 8 | 10 | 12 |
|---|---|---|---|---|---|---|---|---|---|
| static bodies | 722 | 747 | 764 | 981 | 997 | 1,029 | 1,062 | 1,109 | 1,157 |
| colliders on static bodies | 4,845 | 6,630 | 8,433 | 10,260 | 12,055 | 15,689 | 19,259 | 22,861 | 26,445 |
| dynamic bodies (colliders) | 2 (22) | 2 (22) | 2 (22) | 2 (22) | 2 (22) | 2 (22) | 2 (22) | 2 (22) | 2 (22) |

- Each house adds 1,781 to 1,827 colliders, every one a child collider (`ChildOf`) of a static
  body: 1,800 a house on average. Its debris gets 1,836 to 1,882 newly built colliders and the
  standing house loses 55. Each house adds 14 to 30 static bodies, its frozen pieces. One house,
  whose debris froze as 216 pieces, adds 217.
- The only dynamic bodies at a quiet line are the two tanks and their 22 colliders. No piece
  sleeps: a frozen piece is static, not asleep.
- At every quiet line, no collider of a static body has changed its `GlobalTransform`,
  `Position`, `Rotation`, `ColliderTransform` or collider tree key since the previous tick, and
  no static body has a changed `TransformTreeChanged`.

So a house's 84 to 87 µs of CPU a quiet tick is spent reading the change ticks of about 1,800
colliders that did not change: 47 to 48 ns a collider a tick across those systems, 20 ns of it in
`propagate_collider_transforms` (DERIVED from the slopes above and these counts).

**What would stop paying it, by kind (none built).**
- *Configuration:* none. `StaticTransformOptimizations` covers Bevy's propagation, which does not
  climb, not Avian's clone.
- *Fork patch upstream would adopt:* give `propagate_collider_transforms` Bevy's dirty-tree skip
  (read `Ref<TransformTreeChanged>` at the root and below, as `propagate_parent_transforms` does).
  At most its 36 to 37 µs a house (DERIVED); a tree a body-type switch or a new collider dirties is
  still walked. It needs `mark_dirty_trees` to run first: in `physics_transform/mod.rs` that system
  is chained before `propagate_parent_transforms` inside `PhysicsTransformSystems::Propagate`, and
  `propagate_collider_transforms` sits in the same set unordered against them, so the patch adds
  the order.
- *Game-side:* the game's own scans (22 to 24 µs a house; `place_child_colliders` is the one under
  `src/avian_ext/`) could stop matching matter that cannot move by archetype: a marker on frozen
  pieces' colliders, filtered out, so Bevy skips their tables whole. Valid only where the game
  removes the marker before the matter can change; `wake_on_static_moved` must keep watching the
  standing chunks, since seeing static matter move is its job.
- *Fork patch, a divergence:* the same archetype exclusion in `update_moved_collider_aabbs` (12 to
  13 µs a house) needs Avian to learn that a static collider moves only through a pose write the
  game announces.

## 5. The freeze tick's publication cost

**Drives.** Two profiled drives of `e2-fell-12-every-60s.json` (the whole workload, 780 s) on the
profiled build of `f82383f6b`, the server's threads sampled at 1,999 Hz. Both freeze at the same
17 ticks as the re-run. Read by `q5.py` (excess over the quiet ticks two to six either side),
`q5pairs.py` (per freeze tick, by observer), `q5drill.py` (whole stacks), `q5tree.py` and
`q5rest.py`.

**Per freeze tick (MEASURED; publication_ecs wall from the recorder, drive 1 / drive 2; edges
are the recorder's `avian.pairs`, every contact-graph edge, at the freeze tick's step and the
next).**

| tick | pieces frozen | contact edges, before → after | publication_ecs, ms |
|---|---|---|---|
| 345 | 25 | 1,637 → 10 | 5.69 / 5.60 |
| 2,263 | 17 | 1,867 → 10 | 6.00 / 5.94 |
| 4,365 | 210 | 3,101 → 25 | 6.20 / 6.63 |
| 6,112 | 16 | 1,567 → 10 | 6.10 / 6.11 |
| 8,031 | 14 | 1,409 → 10 | 5.60 / 5.55 |
| 9,945 | 20 | 1,869 → 10 | 6.43 / 6.77 |
| 11,865 | 19 | 1,765 → 10 | 6.31 / 6.32 |
| 13,784 | 15 | 1,750 → 10 | 6.56 / 6.36 |
| 15,706 | 18 | 1,822 → 10 | 6.62 / 6.61 |
| 17,678 | 17 | 1,873 → 25 | 4.72 / 4.86 |
| 19,544 | 17 | 1,548 → 10 | 5.49 / 5.37 |
| 21,537 | 27 | 2,253 → 16 | 7.44 / 7.02 |
| 4,366, 17,679 | 2, 1 | 25 → 10 | 0.14 / 0.14; 1.45 / 1.44 |
| 17,617, 19,540, 21,555 | 1 each | 6, 6, 2 removed | 0.18 to 0.27 |

**Where a large freeze's time goes (MEASURED, the 12 freezes of ten pieces or more; µs of CPU a
freeze, samples; drive 1 / drive 2).** The recorder's publication_ecs is 6.10 / 6.09 ms.

| work, by the frame that names it | drive 1 | drive 2 |
|---|---|---|
| `ColliderOf` re-insert: the insert, its `on_discard` and `on_insert` hooks | 2,626 (63) | 2,460 (59) |
| tree move: the `Insert<RigidBody>` observer in `collider_tree/update.rs` | 1,542 (37) | 1,542 (37) |
| contact removal: `remove_body_on::<Insert<RigidBody>>` | 1,126 (27) | 1,084 (26) |
| islands: `SleepIslands` and `WakeIslands` applied | 459 (11) | 208 (5) |
| the freeze system | 292 (7) | 167 (4) |
| the rest of the body-type insert | 417 (10) | 250 (6) |

**Mechanism (source read at the profiled commit).** `debris::freeze::freeze` runs after
`breakage::SplitSet` and before `SimPhase::Publish`, inside the publication_ecs phase, and queues
one `insert((RigidBody::Static, LinearVelocity::ZERO, AngularVelocity::ZERO, Frozen { .. }))` and
`remove::<Sleeping>()` per piece. Applying it fires three Avian observers on `Insert<RigidBody>`,
and each works per collider of the piece, not per piece:

1. `collider_hierarchy/plugin.rs`, `on_collider_body_changed::<RigidBody, true>` (an OVERMATCH
   PATCH: "a late body must repair attachments skipped before it existed") queues
   `insert(ColliderOf { body })` on the piece and on every descendant collider, unchanged
   attachments included (`BODY_INSERTED`). Each insert runs `ColliderOf::on_discard`
   (`collider_hierarchy/mod.rs`), which removes the collider from the body's
   `RigidBodyColliders`, a `Vec`, by `RelationshipSourceCollection::remove` (`rposition` from the
   back, then `Vec::remove`), then `on_insert`, which recomputes `ColliderTransform` by
   `GlobalTransform::reparented_to` and pushes the collider back at the end. Re-inserting a
   piece's n colliders in order scans about n entries each: n² a piece (DERIVED from the source).
   27 of drive 1's 63 samples are in that scan. The game's own `debris::freeze::collider_left`
   observes the same `Discard<ColliderOf>` and notes each collider for the thaw.
2. `collider_tree/update.rs` (case 6) moves each collider's proxy: `ColliderTree::remove_proxy`
   from the dynamic tree, `ColliderTree::add_proxy` into the static tree, which is
   `obvhs::Bvh2::insert_primitive` (`find_sibling_greedy`, `insert_leaf`,
   `refit_and_rotate_from_tracking_fast`) and a push onto the static tree's moved proxies. 33 of
   drive 1's 41 tree-move samples are in `add_proxy`.
3. `collision/narrow_phase/mod.rs`, `remove_body_on::<Insert<RigidBody>>` (its own comment: "TODO:
   Only remove static-static contacts and unlink from islands") calls `remove_collider` for each
   collider: `ContactGraph::remove_collider_with` → `StableGraph::remove_node_with`, which removes
   each edge by `remove_edge`; its `change_edge_links` walks the other endpoint's edge list to
   unlink it (21 of 27 samples are its `EdgeIndex` compares, `data_structures/graph.rs:36`).

**Why it does not scale with pieces (MEASURED counts, DERIVED reading).** The work is per collider
(1 to 3) and per contact edge (3). A felled house's debris freezes as 14 to 27 pieces carrying one
house's colliders: during the second house's fall the recorder counts 1,858 colliders rehomed
onto pieces (`rehomed_colliders`, ticks 1,900 to 2,263), and the freeze removes 99 % of the
contact graph, 1,400 to 2,250 edges. The 210-piece freeze at tick 4,365 removes 3,076 edges: its
contact removal grows (1.5 to 2.5 ms) and its `ColliderOf` re-insert shrinks (1.0 to 2.0 ms, smaller
pieces, smaller n²), and the total stays 6.2 to 6.6 ms. One-piece freezes cost 0.14 to 0.27 ms,
except tick 17,679: one piece, 15 edges, 1.44 ms, of it the tree move 1.0 to 1.5 ms, as a single
piece of many colliders would. `FREEZE_PIECE_BUDGET` (eight) does not spread it: "an island passes
alone regardless of size", and a house's debris freezes as one island.

**Remedies, by kind (none built).**
- *Configuration:* none; no Avian setting skips these observers.
- *Game-side:* a freeze budget counted in colliders rather than pieces (`src/debris/freeze.rs`)
  would spread a house's 6 ms over several ticks without reducing it, and leaves islands dynamic
  for longer. No `src/avian_ext/` seam can avoid observers Avian fires on `Insert<RigidBody>`.
- *Fork patch, our own:* skipping the unchanged `ColliderOf` re-insert in
  `on_collider_body_changed::<RigidBody, true>` would take the largest share (2.5 to 2.6 ms), but the
  game relies on that re-insert: `collider_left` and the thaw read the `Discard<ColliderOf>` it
  fires at every body-type switch (`freeze.rs`, the assertion in `support`). The signal would need
  another source first.
- *Fork patch, upstream would adopt:* `remove_body_on`'s own TODO (keep the contacts a body-type
  switch does not invalidate) saves little here, as a freeze turns most edges static against static
  (the ground, standing chunks, the island's other pieces). Moving a whole island's proxies into the
  static tree as one batch, rather than one `insert_primitive` per proxy, is the open lever on the
  tree move's 1.5 ms (not measured).

**The colliders each freeze switches (MEASURED, the census, `census.py`).** The census drives
fell the same houses every 20 s, so their freeze ticks are not E2's. Colliders switched is the
count of colliders on dynamic bodies at the census line before the freeze, less the count after
(the tanks' 22 stay). In drive 2 a census line falls between every felling and its freeze. In
drive 1 that happens at four freezes, and those four agree with drive 2 to the unit (in
brackets). publication_ecs is the recorder's, a release build without `perf`.

| freeze ticks (census drives) | pieces | colliders switched | colliders a piece | publication_ecs, ms, drive 2 / drive 1 |
|---|---|---|---|---|
| 345 | 25 | 1,840 | 74 | 4.92 / 4.88 |
| 983 | 17 | 1,858 | 109 | 5.00 / 5.58 |
| 2,087 and 2,088 | 216 | 1,880 (1,880) | 8.7 | 5.83 + 0.24 / 6.23 + 0.24 |
| 2,273 | 16 | 1,850 (1,850) | 116 | 5.79 / 5.88 |
| 2,911 | 14 | 1,874 | 134 | 5.08 / 5.10 |
| 3,544 | 18 | 1,870 | 104 | 5.28 / 6.15 |
| 4,185 | 19 | 1,844 | 97 | 5.37 / 5.92 |
| 4,824 | 14 | 1,836 | 131 | 6.36 / 6.40 |
| 5,466 | 18 | 1,854 | 103 | 6.29 / 6.34 |
| 6,308 and 6,309 | 28 | 1,854 (1,854) | 66 | 5.35 + 0.15 / 5.35 + 0.17 |
| 6,740 and 6,744 | 1 + 17 | 1,842 | 102 | 0.22 + 4.96 / 0.20 + 6.59 |
| 7,465 and 7,466 | 30 | 1,852 (1,852) | 62 | 5.29 + 0.18 / 6.66 + 0.14 |
| 1,773 | 1 | 2 (2) | 2 | 0.24 / 0.23 |

Every large freeze switches 1,836 to 1,880 colliders, whether as 14 pieces of 134 or 216 pieces
of 9, and costs 4.9 to 6.7 ms: 2.7 to 3.6 µs a collider (DERIVED). The `ColliderOf` scan's n²
(item 1) shrinks about thirteenfold from 16 pieces of 116 to 216 of 8.7 (DERIVED: 16 × 116² against
216 × 8.7²). The total does not move with it, so the per-collider and per-edge parts dominate.

## Method (what differs from the earlier profile)

- Profiled drives are of `f82383f6b` (main's tip), built by the harness's `--profiled` build. The
  harness refuses a drive whose archives differ from the checkout's shipped sources, so the
  profiled drives ran from this bay detached at `f82383f6b` with this lane's harness knobs
  (below) restored over it; no shipped file differed.
- TEMPORARY harness knobs, on this lane's branch only and reverted before it ends:
  `OM_PERF_HZ` (the sampling rate) and `OM_PERF_SCOPE=server` (`perf record -p` on the server
  alone) read by `harness.py` and `drive-machine.sh`, and a workload's optional `server_env`
  (`drive_price.py`) for the spinner and the census levers. `perf record -p` records no CPU
  field unless asked, and the harness's text dump prints one, so the server scope also passes
  `--sample-cpu` (the first E2 attempt failed on it; nothing was read from it).
- The samples are parsed once with `scripts/aws/perf_read.py`'s own rules (`perfcache.py`).
- The hall's drives sample every CPU at 1,999 Hz (a sample 0.50 ms of one CPU), four times the
  earlier rate, to put 170 to 190 samples on the factorization in eight ticks. `perf` costs the
  hall's fall about 3 % (structure solve 14.55 ms against the re-run's 14.15).
- Inlined frames carry the inlined function's short name (`prepare`, `of`, `get`) and the caller's
  file; `q3.py` places a sample by the refactor frame's source line and the inlined frames above it.
- Questions 1 (the chunk probe), 2 and the census of 4 and 5 read one harness session on a
  release build of `3ac78c576`, which is main's tip plus the temporary probes: the spinner, the
  census and the narrow phase's chunk probe (`src/net/spin_probe.rs`, `np_probe`). The session ran
  two rounds of six workloads: the four hall drives, `e3-300` and `e2-census`. The workload files
  are in the readers' folder, under `workloads/`. Without a spinner the probe build steps the same
  world as main's tip: its off drives match question 3's profiled drives at every tick.
- The census (`OVERMATCH_CENSUS=1`) logs one journal line every 32nd tick. The probe numbers its
  own `FixedLast` runs from the server's start, and the recorder numbers ticks from its own start,
  so `census_offset.py` pairs each freeze group with the census interval where the static body
  count rises by the same number. Each drive has one constant that fits every pair: census tick =
  recorder tick + 352 to 353 in drive 1, + 333 to 335 in drive 2.
  `e2-census.json` fells the same twelve houses as E2, in the same order, every 20 s instead of
  every 60 s. Its freezes match E2's piece counts (25, 17, then the large freeze, 16, 14, ...).
  Only census lines leave the journal.

## What looked wrong

- The factorization's pattern cache almost never hits in the hall's fall: 36.2 ordering builds of
  36.6 attempts a tick (MEASURED, recorder), so `FactorPattern::prepare` reallocates its columns
  and `prior` lists on nearly every factorization.
- The seam's pricing factors too: its preload kernels (`kernel::Kernel::of` → `Factor::new`) spend
  1.13 ms a tick of the fall in `FactorPattern::refactor`, half of it the pattern rebuild.
- The freeze relies on a side effect of our own fork patch: `debris::freeze::collider_left`
  learns of a body-type switch from the `Discard<ColliderOf>` that
  `on_collider_body_changed::<RigidBody, true>` fires by re-inserting unchanged attachments, the
  most expensive part of a freeze.
- A freeze removes 99 % of the contact graph (1,867 edges to 10 at tick 2,263): before it, the
  settled debris's sleeping pairs are nearly all the graph holds.
- `track::world_contact::admission::admit_changed` runs three times a tick (`PreUpdate`,
  `FixedUpdate`, `PhysicsStepSystems::First`), each a change scan over every collider.
- In every E2 drive the client machine is 100 % busy (each client 99 % of a core, MEASURED by the
  harness's samplers); the server-side figures do not depend on it, but input timing might.
- The server-driven hall workload does not always step one world. Two of ten drives took a second
  outcome: round 1's default-policy and batch spinner drives, the session's second and third. Both
  depart from the other eight at tick 536 with one more contact point (991 against 990), match
  each other at every later tick, and end with the hall at 87 falls and 77 frozen pieces, against
  293 and 183. Round 2's drives under the same two policies stepped the common world. So the fork
  is one discrete choice made one way or the other, not drift, and the spinner's contention may
  make it likelier; two drives cannot say. `Script::server_drives`' doc (`src/net/harness.rs`:
  "Two runs of one script on one build then step one world") holds for eight of these ten.
  Not traced. The first candidate is the multi-threaded executor: between two systems with
  conflicting access and no declared order, whichever becomes ready first runs first
  (`MultiThreadedExecutor::spawn_system_tasks` skips a ready system whose access conflicts with a
  running one), and the server's fixed schedules run no ambiguity check. Avian's narrow phase is
  not a candidate: its thread-local status bits are OR-ed (`system_param.rs:1024`).
- A spinner under the default or batch policy adds 1.2 to 1.3 ms to every quiet tick, in the
  systems that run after its wake. The idle policy adds 0.1 ms (question 2).

## Hosted runs, with teardown proof

| run | what | proof line after it |
|---|---|---|
| build | `f82383f6b`, profiled server, c7a.xlarge builder, 4,017 s | instances 0, volumes 0, network interfaces 0, security groups 0, key pairs 0, live instances, any tag 0, volumes, any tag 0 |
| e3p-1 | E3 cut to 300 s, profiled, 499 Hz every CPU | the same, all 0 |
| e3p-2 | the same again | the same, all 0 |
| hallp-1 | `house-and-hall.json`, profiled, 1,999 Hz every CPU | the same, all 0 |
| hallp-2 | the same again | the same, all 0 |
| e2p-1 (first attempt) | E2, profiled, 1,999 Hz, server threads only; failed at the text dump (no CPU field) | the same, all 0 |
| e2p-1 | the same with `--sample-cpu` | the same, all 0 |
| e2p-2 | the same again | the same, all 0 |
| build-spin | `3ac78c576` with the temporary probes, release server, c7a.xlarge builder, 2,151 s | the same, all 0 |
| session | build-spin's archives, c7a.large server and client, two rounds of six drives: `hall-off`, `hall-other`, `hall-batch`, `hall-idle`, `e3-300`, `e2-census` | the same, all 0 |

## Not verified

- Why the touching pairs collect in the upper half of the narrow phase's list. The probe measures
  which half holds them; that the last thaw's appended pairs are the ones there is inferred from
  the timing of the freezes and thaws.
- Why the step waits for a core under a `SCHED_IDLE` spinner in the fall's heaviest ticks, and why
  the default and batch spinners slow the systems after their wake. No scheduler trace was taken.
  The kernel's preemption rules are as `net::server_host` quotes them, not read from the host's
  kernel source for this report.
- What makes two of the ten hall drives fork at tick 536 (What looked wrong).
- Question 2's default and batch rows in the fall rest on one drive each. The other two
  drives under those policies stepped the other world.
