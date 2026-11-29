# The second core under building-collapse rubble, 2026-11-29

Subject: how the game server's tick uses the two cores of its hosted machine while a building's
rubble is loose. Game state only.

**Verdict.** No arm moved the gate figures (mean tick, late share) outside the spread between
runs of the same arm, so no dispatch change landed. One arm (`team:8`, a second thread claiming
blocks of the solver's current colour) cut the contact solver's cost per constraint by 23 % on
rubble in three runs of three; that is a stage gain of about 1.4-2.0 ms per late tick (DERIVED),
too small for these workloads to show at the tick. The pool layout is already right: one compute
thread costs 20 % more per awake body, three cost 8 % more. What the second core can still take
is about a tenth of a late tick (DERIVED below), not the 30 % that "1.4 of 2 CPUs busy" suggests.

Host: one c7a.large server (2 vCPU) and one c7a.large client machine, ap-southeast-1, two
clients, 55 s observed. Builds: `db637051` (arms) and `fb28c7ed` (arms, census, per-thread
counters); tables are of the second. 40 gate-valid drives; 10 more failed at boot ("two boots
without a network") and were torn down by the harness. Every arm has at least two gate-valid runs
per workload. Every number below is MEASURED on that host unless marked DERIVED.

## Map of the stretches where one thread works alone

Where the tick runs: `Main`, `FixedMain` and Avian's `PhysicsSchedule` and `SubstepSchedule` use
single-threaded executors (`vendor/avian3d-0.8.0-overmatch/src/schedule/mod.rs:90`,
`dynamics/solver/schedule.rs:55`), so every system body runs on the main thread and the second
core is reached only through a `ComputeTaskPool` scope opened inside a system. A scope ticks the
pool on the calling thread too, so the main thread takes part in every split.

Pools (`src/net/server_host.rs::task_pool_options`): compute = cores (2), async compute 1, IO 1.
The async and IO threads were at 0.0 % CPU with no switches in every run: they do not compete.
The main thread was on a CPU 52 % of the time and runnable-but-waiting 8 %; each compute worker
31-33 % and 14 %. Two workers plus the main thread are three takers for two cores, and a split
into two chunks wakes both workers for one chunk.

Late-tick shape, base arm, rubble (three runs): tick 25.0-34.1 ms; physics step 15.5-21.2 ms at
1.38-1.41 CPUs; narrow phase 4.9-6.9 ms; contact passes 6.4-8.3 ms.

| stretch | size per late rubble tick | forcing dependency |
|---|---|---|
| Contact passes over the graph colours (warm start, solve, relax, 6 substeps; the game's surface motion and normal limit run inside them) | 6.4-8.3 ms with overflow | **None within a colour**: its constraints share no solver body. Serial in effect by dispatch grain: Avian opens one scope per colour of 64 or more constraints, hundreds per tick, and that split costs as much as it saves (below). Colour order is a dependency and is kept by every arm. |
| Overflow colour | 14-22 % of the contact passes' time for 6 % of the constraints (about 120 of 1500-2200) | **Forced**: overflow constraints share bodies with each other. A larger colour count would shrink it and would change the solve order, so results change: paper only. |
| Narrow phase, pair update | 4.9-6.9 ms, already split in two chunks | None; already parallel. One compute thread costs 1.24-1.27 µs per pair against 0.74-0.78 with two: the second core already takes 1.6x here. |
| Narrow phase, status pass | 0.02 ms | **Forced**: ordered contact-graph mutation and the order of the status-change queue. |
| Reaction bound: deal, account, locate (`src/avian_ext/reaction_bound.rs`) | about 0.7 ms of a 19-24 ms mean tick | None (lens backlog destruction-13). Left serial for its size; the measurement is now beside it. |
| Structure solve (`construction/breakage.rs`) | 1.1-1.6 ms at 1.05-1.14 CPUs | Already split by owner with an ordered commit. The alone time is one heavy owner's sequential solve. |
| Landing crumble | 1.1-1.7 ms at 1.20-1.32 CPUs | Already one task per landing with an ordered commit. |
| Contact law, `bound` stage (`construction/breakage/bounded.rs`, another lane's file) | 2.9-4.2 ms at 1.54-1.58 CPUs | Not examined here; note for its lane: it is the largest game-side stage and already runs at 1.55 CPUs. |
| Integrate velocities and positions | 0.2 ms | None; under Avian's 4096-body floor, and too small to split. |
| ECS phases: construction 0.65 ms, collider poses 0.4-0.6 ms at 1.0 CPU; publication 0.65-1.05 ms at 1.5-1.65 | | Command application is exclusive world access (forced). |

Not a setting: "the main thread takes part" is fixed by Bevy (`TaskPool::scope` ticks on the
caller; the multi-threaded executor calls `scope_with_executor(false, ..)`). A layout of one
worker plus the main thread cannot be had by settings either: Avian's `par_for_each` and Bevy's
`par_iter` both go serial when the pool has one thread, which is what the `c1` arm measures.

## The A/B

Arms: `base` (stock); `c1`, `c3` (compute threads 1 and 3); `np8` (narrow phase split into 8
chunks per thread instead of 1); `serial` (every colour on the calling thread); `team8`,
`team32` (one helper per pass beside the main thread, both claiming blocks of 8 or 32 constraints
from the current colour); `crew8`, `crew32` (the same with one helper kept spinning across a
step's passes). Cells list the runs in order. Solver and narrow-phase costs are over late ticks.

`junction-and-house-rubble`

| arm | runs | mean tick ms | late % | CPUs busy | late tick, µs per awake body | solver, µs per constraint | narrow phase, µs per pair |
|---|---|---|---|---|---|---|---|
| base | 3 | 19.0 / 23.9 / 23.1 | 75 / 69 / 70 | 1.35 / 1.39 / 1.39 | 60 / 54 / 55 | 4.15 / 3.75 / 3.85 | 0.77 / 0.78 / 0.74 |
| c1 | 2 | 22.5 / 25.2 | 71 / 67 | 1.01 / 1.01 | 68 / 68 | 3.58 / 3.46 | 1.24 / 1.27 |
| c3 | 2 | 21.4 / 22.7 | 71 / 70 | 1.33 / 1.35 | 62 / 60 | 4.64 / 4.51 | 0.75 / 0.75 |
| np8 | 2 | 22.5 / 21.2 | 69 / 72 | 1.39 / 1.39 | 57 / 58 | 4.10 / 4.08 | 0.71 / 0.69 |
| serial | 2 | 20.0 / 21.1 | 74 / 72 | 1.30 / 1.31 | 59 / 57 | 3.71 / 3.76 | 0.70 / 0.75 |
| team8 | 3 | 19.9 / 21.2 / 20.7 | 74 / 72 / 72 | 1.41 / 1.41 / 1.40 | 52 / 52 / 56 | 2.94 / 2.95 / 3.19 | 0.80 / 0.80 / 0.79 |
| team32 | 2 | 22.9 / 19.3 | 69 / 74 | 1.43 / 1.39 | 58 / 57 | 3.28 / 3.42 | 0.77 / 0.79 |
| crew8 | 2 | 21.2 / 21.8 | 71 / 71 | 1.48 / 1.48 | 57 / 59 | 2.62 / 2.84 | 0.82 / 0.79 |
| crew32 | 2 | 21.4 / 22.8 | 71 / 69 | 1.49 / 1.48 | 58 / 58 | 2.94 / 2.92 | 0.78 / 0.79 |

`house-and-hall`

| arm | runs | mean tick ms | late % | CPUs busy | late tick, µs per awake body | solver, µs per constraint | narrow phase, µs per pair |
|---|---|---|---|---|---|---|---|
| base | 3 | 9.9 / 11.5 / 9.4 | 29 / 34 / 30 | 1.34 / 1.38 / 1.35 | 72 / 59 / 70 | 3.61 / 3.64 / 3.89 | 0.74 / 0.68 / 0.69 |
| c1 | 2 | 13.1 / 7.7 | 40 / 23 | 1.01 / 1.02 | 77 / 80 | 2.93 / 3.31 | 1.14 / 1.17 |
| c3 | 2 | 6.2 / 13.2 | 14 / 38 | 1.27 / 1.32 | 79 / 68 | 4.83 / 4.52 | 0.76 / 0.81 |
| np8 | 2 | 11.4 / 9.1 | 33 / 18 | 1.36 / 1.36 | 65 / 80 | 4.00 / 4.06 | 0.73 / 0.68 |
| serial | 2 | 7.5 / 10.2 | 20 / 36 | 1.30 / 1.30 | 62 / 59 | 3.29 / 3.13 | 0.72 / 0.72 |
| team8 | 3 | 6.6 / 8.4 / 8.2 | 15 / 22 / 21 | 1.36 / 1.39 / 1.39 | 72 / 67 / 68 | 3.65 / 3.28 / 3.06 | 0.73 / 0.72 / 0.71 |
| team32 | 2 | 10.4 / 7.4 | 36 / 18 | 1.35 / 1.40 | 78 / 75 | 3.46 / 3.32 | 0.82 / 0.74 |
| crew8 | 2 | 7.1 / 5.8 | 18 / 14 | 1.45 / 1.44 | 79 / 72 | 2.78 / 2.66 | 0.81 / 0.75 |
| crew32 | 2 | 15.2 / 7.9 | 59 / 19 | 1.47 / 1.45 | 56 / 74 | 2.60 / 2.85 | 0.76 / 0.82 |

Reading the gate figures: the amount of loose rubble differs from run to run (the hall's mean tick
runs from 5.8 to 15.2 ms across runs, whatever the arm), so mean tick and late share do not
separate any arm from the base. Ticks matched by load do not settle it either: `team8` against
the base is -5.3 % of tick time on rubble when ticks are matched by awake bodies and -1.7 % when
matched by contact pairs; on the hall -4.2 % and +11.8 %. The per-unit stage costs are the
readings that repeat.

### What each arm showed

- **Pool layout.** `c1`: +20 % per awake body on rubble (68 against 54-60), the narrow phase at
  1.6x its two-thread cost. `c3`: the contact passes cost 17-25 % more per constraint (4.5-4.8
  against 3.6-4.2) and nothing gets cheaper. Two compute threads on two cores stays.
- **Narrow-phase chunks.** `np8`: 0.69-0.71 µs per pair on rubble against 0.74-0.78, and
  0.68-0.73 against 0.68-0.74 on the hall; the arms that did not touch the narrow phase range
  from 0.70 to 0.82. Not separable from noise. Rejected.
- **Stock colour split against none.** `serial`: 3.1-3.8 µs per constraint against the base's
  3.6-4.2; `c1` agrees (2.9-3.6). Avian's per-colour split at a floor of 64 buys nothing on this
  host and may cost. Removing it is not a second-core gain (CPUs busy falls to 1.30), so it did
  not land either.
- **Team.** `team8`: 2.94-3.19 µs per constraint on rubble, below every base run, -23 % on the
  mean; on the hall 3.06-3.65, -10 % and overlapping the base. The helper joined 94-96 % of
  passes on rubble and took 44-45 % of the blocks; the leader waited 0.17-0.22 ms per tick for a
  helper's last block. DERIVED gain: 0.9 µs x 1500-2200 constraints = 1.4-2.0 ms of a 25-34 ms
  late rubble tick. `team32` gains half as much (3.28-3.42): larger blocks leave the helper 37-40
  % of the work.
- **Crew.** `crew8`: the lowest solver cost (2.62-2.84 on rubble, 2.66-2.78 on the hall), and
  no tick gain: the structure stage rose from 1.1-1.6 ms to 3.6-3.7 ms at 1.05 CPUs in both rubble
  runs (2.5 ms on the hall). The cause was not found; the arm burns a core between passes by
  design and is rejected with the cause open.

### How much the second core can still take (DERIVED)

Of a 25-34 ms late rubble tick, the contact passes over the colours are 5-6.6 ms on what is in
effect one core; a perfect split would return at most 2.5-3.3 ms and `team8` returns 1.4-2.0.
The narrow phase is already at 1.6x of 2x; the rest of it is under 1 ms. The reaction bound's
serial walk is 0.7 ms. Everything else alone on one thread is forced (overflow, status pass,
command application) or is one owner's own sequential work. So about 2-4 ms, a tenth of a late
tick, is available to more splitting; the larger costs are the work itself.

## What landed

Nothing that changes code behaviour, so results are unchanged: the three edits are comments.

- `src/net/server_host.rs`: the pool rule's evidence gains this host's measurement.
- `src/avian_ext/solver_cost.rs`: beside the mirrored dispatch floor, that no data dependency
  keeps a colour on one thread and what the split measured.
- `src/avian_ext/reaction_bound.rs`: the size of the serial walk beside its "for their size alone".

All arms are deleted (the levers, the fork's experiment module, the census, the harness's lever
and per-thread counters); they remain readable in commits `db637051` and `fb28c7ed`.

## The team arm on paper

For whoever prices it again. Same bits: a colour's constraints share no solver body and each
constraint is visited once, so any division of a colour between threads writes the same values;
colours are still solved in order, overflow first. The 160 Avian-facing tests
(`tests::avian`, `net::ram`, `avian_ext`, `construction::breakage::bounded`) passed locally under
`team:2`, `team:8` and `crew:2`. Landing shape: a fork hook in the style of `SURFACE_FRICTION`
with the dispatch law in a seam under `src/avian_ext/`, the block size a `Resolution` number, the
patch classed a divergence; `solver_cost.rs`, its tripwire and the patch note change with it. It
needs a tick-level gain first, which needs a workload whose rubble repeats between runs.

## Open

- A repeatable rubble workload (or about eight runs per arm) to price `team:8` at the tick.
- The overflow colour: 14-22 % of contact-pass time on one thread. More colours changes results.
- Three takers on two cores: each compute worker waits runnable 14 % of the time. A scope that
  wakes one worker beside the main thread is an engine change, not a setting.
- The `bound` stage (2.9-5.6 ms late, 1.55 CPUs) and the structure stage's heavy owner belong to
  other lanes.
- Harness: 10 of 50 build-two drives failed at boot with no network; each was torn down clean.

## Teardown

After the last run, `harness.py teardown`, region-wide, tagged `Purpose=harness`: instances 0,
volumes 0, network interfaces 0, security groups 0, key pairs 0.
