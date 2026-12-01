# Hosted profile at 32 Hz: where the server's tick goes in the two rubble drives

2026-12-01, main at `e086462a` (32 Hz, six substeps, budget 31.25 ms). The subject is the video
game's server and game state only: the building model's chunks and bonds, loose pieces as rigid
bodies, the contacts between them, and the tick that steps them.

**Finding.** In the junction rubble the tick is spread thin: no stage holds more than a third of
the CPU. The narrow phase (32.5 %), the destruction laws together (20.5 to 20.9 %) and the
solver's substep loop (14.2 to 14.7 %) lead. The server keeps 1.38 CPUs busy of two, and 65 % of the tick's working time runs on one
thread. In house-and-hall the over-budget ticks are one event. As the hall comes down, two laws of
the building model price and solve one standing structure on one core: the seam's pricing and the
structure solve together take 33 ms of a 48 ms tick. In those ticks the seam handles as many
contacts as the ticks around them, but each contact costs 4.7 times as much.

Every number is labelled. MEASURED by sampling means a count of profile samples; MEASURED by the
recorder means the server's own tick rows; MEASURED by the kernel means its per-thread counters;
DERIVED names its inputs.

## Method

The same as `.agents/scratch/hosted-profile-2026-11-29.md` ("What was run"):

- **Build:** `harness.py build --profiled`.
- **Recording:** `drive --perf` records `perf record -a -g -e cpu-clock -F 499` on every CPU of
  the two-core `c7a.large` server, idle included. Clients run on a second `c7a.large` in
  `ap-southeast-1`, one drive at a time.
- **Reading:** `scripts/aws/perf_read.py`, whose behaviour is unchanged since that report's commit
  (one helper was extracted from it).

Differences from that report:

- **The tip.** 11-29 profiled 64 Hz with six substeps (budget 15.625 ms). This tip runs 32 Hz with
  six substeps, so each tick steps twice the simulated time. It also has the lower-hull contact
  reduction and solid ground (`src/avian_ext/solid_ground.rs`, landed 2026-11-30), neither of
  which existed at 11-29. Per-tick milliseconds are therefore not compared across the two
  reports, only shares.
- **The drives.** They follow the same routes at the same 4.17 m/s, but the server now drives the
  tanks (`server_drives: true` in `scripts/aws/drive/*.json`). At 11-29 a client script drove
  them.
- **An extended reader** (session scratch, not committed). It takes `perf_read.py`'s rules and adds
  rows in front of them:
  - The solid-ground supplement.
  - The terrain pairs: parry's heightfield query as the contact source calls it.
  - CCD and sweeps, placed ahead of the solver and narrow-phase rules. Without that, parry's
    time-of-impact queries and the collider tree matched earlier rules: CCD read 0.06 ms against
    the recorder's 0.79 ms. Placed first, it reads 0.77 to 0.81 ms.

  It groups the rows into the stages below and keeps the original's columns:
  - share % is the stage's share of the server's on-CPU samples inside the ticks read;
  - CPU ms is per tick;
  - wall ms splits each instant between the threads working at it;
  - alone ms is the time when no other server thread works.

  The tables comparing against 11-29 use the original reader alone.
- **Windows:**
  - Rubble: every tick from 9 to 30 s, the reprice's loaded window
    (`.agents/scratch/hz32-hosted-reprice-2026-12-01.md`). The comparison with 11-29 uses the late
    ticks over 0 to 60 s.
  - Hall: the ticks from 9 to 30 s with an awake body. The spike: the late ticks between 21.3 and
    21.8 s. Its neighbours: the on-time ticks from 20.8 to 22.4 s. A whole run has only 8 to 11
    late ticks, so 11-29's late-tick collapse window has no counterpart, and the comparison uses
    every tick from 16 to 44 s.
- **Kernel counters.** The harness's `threads` read (`/proc/<pid>/task/*/schedstat` and context
  switches, taken before and after the recording) gives each thread's time on a CPU and its time
  runnable but waiting for one.
- No build flag beyond `--profiled`, no instrumentation patch, no change to shipped source. Raw
  profiles, tick rows and readings stay in the session's scratch directory, scrubbed and
  uncommitted.

### Runs

| run | gate | mean tick ms, window | mean tick ms, observation | p99 ms | over budget | longest late run, ticks |
|---|---|---:|---:|---:|---|---:|
| rubble-1 | valid | 26.22 | 23.84 | 39.61 | 22.7 % | 127 |
| rubble-2 | valid | 25.61 | 23.20 | 38.42 | 19.4 % | 81 |
| hall-1 | valid | 13.69 | 5.53 | 27.52 | 8 ticks | 8 |
| hall-2 | valid | 13.91 | 5.60 | 28.59 | 11 ticks | 8 |

MEASURED by the recorder. The "window" column is 9 to 30 s; for the hall it covers awake ticks
only.

The two hall runs step the same world. Their recorder counts agree to two decimals over the
window: 2454.98 pairs, 168.87 awake bodies and 233 seam pairs a tick. Both bring down 412 / 293
chunks. So their spread is timing alone. The rubble runs differ by 0.1 % in pairs (6850 against
6854).

**Profile cost.** The reprice's unprofiled arm C has the same shipped sources. It read 25.49 to
25.82 ms in the rubble window and 13.65 ms in the hall window. The profiled runs read 25.61 to
26.22 and 13.69 to 13.91. That puts the profile's cost at about 2 % or less (DERIVED).

## 1. The tick by stage

### Junction rubble, every tick 9 to 30 s

rubble-1: 671 ticks, 457 awake bodies, 36.30 CPU ms a tick by the recorder (1.38 CPUs). rubble-2:
673 ticks, 457 awake, 35.45 CPU ms (1.38 CPUs).

| stage | share % 1 | share % 2 | CPU ms 1 | CPU ms 2 | wall ms 1 | wall ms 2 | alone ms 1 | alone ms 2 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| broad phase and collider tree | 1.4 | 1.4 | 0.48 | 0.49 | 0.40 | 0.41 | 0.33 | 0.33 |
| **narrow phase** | 32.5 | 32.5 | 11.55 | 11.31 | 6.82 | 6.71 | 2.08 | 2.10 |
| &nbsp;&nbsp;convex pairs: GJK/EPA, clipping, manifold dispatch and update | 22.5 | 22.0 | 8.00 | 7.67 | 4.81 | 4.62 | 1.61 | 1.56 |
| &nbsp;&nbsp;terrain pairs: parry's heightfield query | 5.2 | 5.3 | 1.83 | 1.86 | 1.01 | 1.01 | 0.19 | 0.17 |
| &nbsp;&nbsp;solid-ground supplement | 3.1 | 3.3 | 1.09 | 1.14 | 0.58 | 0.62 | 0.07 | 0.10 |
| &nbsp;&nbsp;contact reduction, match, compliance | 1.8 | 1.8 | 0.63 | 0.64 | 0.42 | 0.45 | 0.21 | 0.27 |
| constraint preparation | 2.4 | 2.2 | 0.86 | 0.75 | 0.59 | 0.52 | 0.32 | 0.29 |
| **solver substep loop** | 14.2 | 14.7 | 5.06 | 5.13 | 4.16 | 4.21 | 3.26 | 3.29 |
| &nbsp;&nbsp;warm start | 2.1 | 2.1 | 0.74 | 0.73 | 0.61 | 0.58 | 0.48 | 0.43 |
| &nbsp;&nbsp;solve (with bias) | 3.9 | 4.4 | 1.39 | 1.54 | 1.15 | 1.24 | 0.91 | 0.94 |
| &nbsp;&nbsp;relax (no bias) | 7.1 | 7.2 | 2.53 | 2.52 | 2.02 | 2.06 | 1.51 | 1.60 |
| &nbsp;&nbsp;integrate, restitution, store, the rest | 1.1 | 1.0 | 0.41 | 0.35 | 0.38 | 0.33 | 0.36 | 0.32 |
| CCD and sweeps | 2.3 | 2.2 | 0.81 | 0.77 | 0.80 | 0.77 | 0.80 | 0.77 |
| islands and sleep | 0.9 | 0.7 | 0.34 | 0.26 | 0.34 | 0.26 | 0.33 | 0.26 |
| **destruction laws** | 20.5 | 20.9 | 7.29 | 7.28 | 5.61 | 5.50 | 3.92 | 3.72 |
| &nbsp;&nbsp;bounded contact: seam pricing (`breakage::bounded`, `fracture::bound`) | 8.0 | 8.4 | 2.83 | 2.92 | 1.79 | 1.80 | 0.75 | 0.68 |
| &nbsp;&nbsp;bounded contact: reaction bound (`avian_ext::reaction_bound`) | 3.7 | 3.5 | 1.31 | 1.22 | 1.28 | 1.19 | 1.25 | 1.16 |
| &nbsp;&nbsp;structure solve, refit, ledger | 5.6 | 5.6 | 2.01 | 1.94 | 1.66 | 1.59 | 1.31 | 1.24 |
| &nbsp;&nbsp;crumble | 1.7 | 1.8 | 0.61 | 0.64 | 0.53 | 0.54 | 0.45 | 0.43 |
| &nbsp;&nbsp;freeze and thaw | 1.5 | 1.6 | 0.53 | 0.57 | 0.35 | 0.39 | 0.16 | 0.21 |
| tank running gear: belts, track, surface motion | 9.0 | 7.5 | 3.21 | 2.63 | 2.77 | 2.32 | 2.32 | 2.01 |
| replication and serialisation, inside the ticks | 0.0 | 0.3 | 0.01 | 0.09 | 0.01 | 0.07 | 0.01 | 0.04 |
| instrument: tick recorder, contact census, stats | 2.6 | 2.5 | 0.93 | 0.86 | 0.77 | 0.72 | 0.61 | 0.57 |
| waiting and the task pool | 9.2 | 9.5 | 3.28 | 3.33 | 1.82 | 1.84 | 1.44 | 1.44 |
| ECS schedule, commands, queries | 1.9 | 2.5 | 0.67 | 0.86 | 0.60 | 0.75 | 0.52 | 0.63 |
| everything else (other Avian and parry, game, std, kernel) | 3.1 | 3.1 | 1.10 | 1.09 | 0.90 | 0.93 | 0.71 | 0.77 |
| **sum** | 100 | 100 | 35.58 | 34.85 | 25.59 | 24.99 | 16.66 | 16.22 |

Share is MEASURED by sampling; CPU, wall and alone ms are DERIVED.

The recorder's own timers agree with the wall column:
- the seam's `bound_us`, which brackets the pricing in `breakage::bounded`, reads 2.11 to 2.14 ms
  against seam pricing's 1.79 to 1.80 wall ms;
- Avian's CCD timer reads 0.78 to 0.79 ms against 0.77 to 0.80.

Replication, serialisation and send run between the ticks: 0.58 to 0.67 CPU ms per tick
(MEASURED by sampling, outside every tick).

### House-and-hall, awake ticks 9 to 30 s

hall-1: 447 ticks, 169 awake bodies, 17.69 CPU ms a tick by the recorder (1.29 CPUs). hall-2: the
same ticks, 17.88 CPU ms (1.28 CPUs).

| stage | share % 1 | share % 2 | wall ms 1 | wall ms 2 | alone ms 1 | alone ms 2 |
|---|---:|---:|---:|---:|---:|---:|
| broad phase and collider tree | 1.6 | 1.6 | 0.25 | 0.23 | 0.21 | 0.17 |
| **narrow phase** | 22.3 | 23.0 | 2.42 | 2.59 | 0.95 | 1.17 |
| &nbsp;&nbsp;convex pairs | 16.7 | 17.0 | 1.82 | 1.93 | 0.74 | 0.89 |
| &nbsp;&nbsp;terrain pairs: parry's heightfield query | 2.4 | 2.7 | 0.24 | 0.29 | 0.06 | 0.11 |
| &nbsp;&nbsp;solid-ground supplement | 1.8 | 1.7 | 0.18 | 0.17 | 0.05 | 0.04 |
| &nbsp;&nbsp;contact reduction, match, compliance | 1.5 | 1.6 | 0.18 | 0.20 | 0.10 | 0.13 |
| constraint preparation | 1.7 | 1.5 | 0.21 | 0.20 | 0.12 | 0.12 |
| **solver substep loop** | 10.9 | 10.6 | 1.73 | 1.70 | 1.55 | 1.56 |
| &nbsp;&nbsp;warm start | 1.8 | 1.2 | 0.28 | 0.20 | 0.25 | 0.19 |
| &nbsp;&nbsp;solve (with bias) | 2.9 | 3.4 | 0.46 | 0.55 | 0.40 | 0.51 |
| &nbsp;&nbsp;relax (no bias) | 5.3 | 5.2 | 0.85 | 0.81 | 0.78 | 0.73 |
| &nbsp;&nbsp;integrate, restitution, store, the rest | 0.9 | 0.8 | 0.14 | 0.14 | 0.12 | 0.13 |
| CCD and sweeps | 3.0 | 2.8 | 0.53 | 0.48 | 0.53 | 0.48 |
| islands and sleep | 0.4 | 0.4 | 0.07 | 0.07 | 0.07 | 0.07 |
| **destruction laws** | 32.5 | 32.0 | 4.62 | 4.65 | 3.57 | 3.72 |
| &nbsp;&nbsp;bounded contact: seam pricing | 10.3 | 10.3 | 1.28 | 1.28 | 0.76 | 0.76 |
| &nbsp;&nbsp;bounded contact: reaction bound | 3.3 | 4.1 | 0.56 | 0.68 | 0.56 | 0.65 |
| &nbsp;&nbsp;structure solve, refit, ledger | 15.8 | 15.1 | 2.37 | 2.33 | 1.99 | 2.04 |
| &nbsp;&nbsp;crumble | 1.5 | 1.6 | 0.21 | 0.23 | 0.15 | 0.18 |
| &nbsp;&nbsp;freeze and thaw | 1.6 | 1.0 | 0.20 | 0.13 | 0.12 | 0.08 |
| tank running gear: belts, track, surface motion | 9.0 | 9.2 | 1.40 | 1.31 | 1.22 | 1.02 |
| replication and serialisation, inside the ticks | 0.1 | 0.1 | 0.01 | 0.01 | 0.01 | 0.01 |
| instrument | 2.3 | 2.3 | 0.35 | 0.34 | 0.29 | 0.28 |
| waiting and the task pool | 9.3 | 9.1 | 0.80 | 0.87 | 0.58 | 0.65 |
| ECS schedule, commands, queries | 2.9 | 3.1 | 0.43 | 0.46 | 0.35 | 0.38 |
| everything else | 4.0 | 4.1 | 0.56 | 0.61 | 0.44 | 0.49 |
| **sum** (CPU ms 17.44 and 17.42) | 100 | 100 | 13.37 | 13.51 | 9.89 | 10.11 |

Replication and send between the ticks: 0.42 to 0.47 CPU ms per tick.

### The ten most expensive functions, inclusive

Each figure is the share of the server's on-CPU samples whose chain holds the function below its
innermost task or system boundary (MEASURED by sampling). The list is curated:
- the chosen functions are those that lead the self and inclusive tables;
- task closures and dispatch layers are folded into the function they wrap;
- a nested function is counted inside its caller too, so the shares do not add up.

| # | junction rubble, 9 to 30 s | run 1 | run 2 | house-and-hall, awake 9 to 30 s | run 1 | run 2 |
|---|---|---:|---:|---|---:|---:|
| 1 | `NarrowPhase::update_contacts` (avian fork, every pair) | 29.2 | 29.2 | `NarrowPhase::update_contacts` | 19.6 | 19.6 |
| 2 | `contact_manifold_pfm_pfm` (parry fork, convex pair manifold; in 1) | 16.8 | 16.6 | `contact_manifold_pfm_pfm` (in 1) | 11.3 | 12.1 |
| 3 | `contact_support_map_support_map_with_params` (GJK/EPA; in 2) | 11.7 | 11.6 | `bounded::bound_contacts` with its pricing tasks | 10.6 | 10.5 |
| 4 | `solve_contacts::<false>` (relax pass) | 9.5 | 9.3 | `breakage::evaluate_owner` (structure solve, an owner a task) | 8.7 | 8.5 |
| 5 | `bounded::bound_contacts` with its pricing tasks | 8.3 | 8.7 | `FactorPattern::refactor` (in 4) | 8.5 | 8.3 |
| 6 | `solid_ground::contacts` (terrain pairs; in 1) | 8.2 | 8.6 | `Standing::ways` (in 3) | 8.0 | 7.9 |
| 7 | `solve_contacts::<true>` (solve pass) | 6.4 | 7.2 | GJK/EPA (in 2) | 7.7 | 7.8 |
| 8 | `Standing::ways` (fracture bound; in 5) | 5.6 | 6.0 | `solve_contacts::<false>` | 7.5 | 7.3 |
| 9 | `Standing::parting` (in 8) | 5.1 | 5.4 | `Standing::parting` (in 6) | 7.5 | 7.3 |
| 10 | `contact_manifolds_heightfield_shape` (parry fork; in 6) | 4.9 | 5.1 | `solve_contacts::<true>` | 5.1 | 5.4 |

Next in the rubble:
- `surface_motion::solve`, 4.2 %. It is the solver's friction hook (`SURFACE_FRICTION`), called
  from inside the solve passes.
- The reaction bound system, 3.5 to 3.7 %.
- `point_cloud_support_point` (hull support by scanning every point), 3.5 %.
- `solid_ground::supplement`, 2.9 to 3.1 %.

Allocation leaves (malloc and free) are 5.4 to 6.3 % in both drives, spread over the stages.

By self time:
- **Rubble.** The leading leaves are `solve_contacts_internal::<false>` (6.7 to 6.9 %),
  `Standing::parting` (5.0 to 5.1 %) and `solve_contacts_internal::<true>` (3.6 to 4.1 %).
- **Hall.** The leading leaves are `Standing::parting` (7.3 %) and `FactorPattern::refactor`
  (6.0 %).

## 2. Core use

| | rubble-1 | rubble-2 | hall-1 | hall-2 | spike, hall-1 | spike, hall-2 |
|---|---:|---:|---:|---:|---:|---:|
| CPUs busy (recorder: tick CPU over tick wall) | 1.38 | 1.38 | 1.29 | 1.28 | 1.12 | 1.13 |
| instants with no server thread working, % | 6.4 | 6.3 | 5.7 | 6.4 | 1.6 | 3.6 |
| instants with one working, % | 59.9 | 60.0 | 69.4 | 69.7 | 88.0 | 86.0 |
| instants with both working, % | 33.7 | 33.8 | 24.9 | 23.9 | 10.4 | 10.4 |
| alone ms over working wall ms (DERIVED) | 65 % | 65 % | 74 % | 75 % | 89 % | 89 % |

The instant counts are MEASURED by sampling, from samples paired across the two CPUs within one
period; "working" excludes parking, waking and lock waits.

Inside the rubble's ticks, then, both cores work a third of the time, and one thread runs alone
for 16.2 to 16.7 ms of a 25.6 to 26.2 ms tick. In the hall's awake window that is 9.9 to 10.1 ms
of 13.7 to 13.9.

**Largest serial sections, rubble** (alone ms per tick, runs 1 / 2; DERIVED from samples):

| section | alone ms | wall ms | alone over wall |
|---|---|---|---|
| solver: relax | 1.51 / 1.60 | 2.02 / 2.06 | 0.75 / 0.78 |
| surface motion (friction hook inside the solve passes) | 1.47 / 1.42 | 1.55 / 1.49 | 0.95 |
| structure solve, refit, ledger | 1.31 / 1.24 | 1.66 / 1.59 | 0.79 / 0.78 |
| reaction bound | 1.25 / 1.16 | 1.28 / 1.19 | 0.98 |
| narrow phase: manifold dispatch, matching, contact update | 1.06 / 1.02 | 2.32 / 2.19 | 0.46 / 0.47 |
| solver: solve | 0.91 / 0.94 | 1.15 / 1.24 | 0.79 / 0.76 |
| belts: contact transfer and track | 0.85 / 0.59 | 1.22 / 0.83 | 0.70 / 0.71 |
| CCD and sweeps | 0.80 / 0.77 | 0.80 / 0.77 | 1.00 |
| parking and waking (executor futex calls, thread switches) | 0.76 / 0.77 | 0.85 / 0.89 | 0.90 / 0.86 |
| seam pricing | 0.75 / 0.68 | 1.79 / 1.80 | 0.42 / 0.38 |

In the hall's awake window, the order is:

| section | alone ms |
|---|---:|
| structure solve | 1.99 to 2.04 |
| relax | 0.73 to 0.78 |
| seam pricing | 0.76 |
| surface motion | 0.62 to 0.71 |
| reaction bound | 0.56 to 0.65 |
| CCD | 0.48 to 0.53 |

**The solver's serial share (MEASURED by the recorder, `src/avian_ext/solver_cost.rs`).** The
solver colours its constraints and hands each colour to the pool in chunks of 64. It solves the
overflow colour, and any colour under 64 constraints, on one thread.

| window | serial contact visits a tick | parallel | serial share | constraints | colours | overflow |
|---|---:|---:|---:|---:|---:|---:|
| rubble | 10985 | 20840 to 20872 | 34 % | 1675 | 24 | 161 |
| hall | 9557 | 2545 | 79 % | 637 | 23.6 | 127 |

**Stage CPU against stage wall (MEASURED by the recorder's stage brackets).** In the rubble, the
seam's `bound_us` keeps 1.57 to 1.58 CPUs busy and `structure_us` 1.20 to 1.21. In the hall,
`bound_us` keeps 1.40 and `structure_us` 1.13. Avian's step keeps 1.42 CPUs busy in the rubble
(17.4 to 17.7 ms wall).

**Threads over the whole recording (MEASURED by the kernel, 88 to 94 s each):**

| run | thread | on a CPU, % | runnable, waiting for a CPU, % | leaves the CPU by its own wait, per s | preempted, per s |
|---|---|---:|---:|---:|---:|
| rubble-1 | main | 57.3 | 3.9 | 7388 | 866 |
| rubble-1 | each compute worker | 28.6 | 13.0 to 13.1 | 8034 to 8044 | 2194 to 2218 |
| rubble-2 | main | 57.2 | 3.7 | 7426 | 859 |
| rubble-2 | each compute worker | 27.9 to 28.3 | 12.9 to 13.0 | 8000 to 8022 | 2037 to 2097 |
| hall-1 | main | 11.0 | 1.8 | 3206 | 273 |
| hall-1 | each compute worker | 6.8 to 7.0 | 2.5 | 2998 to 3010 | 466 to 489 |

The async-compute and IO threads stay idle. The pool has two compute threads beside the main
thread (`src/net/server_host.rs`), so three runners share two vCPUs. In the rubble, a worker that
has work waits for a CPU for 13 % of the wall time, against 28 to 29 % on a CPU.

## 3. The hall's collapse spike

Both runs have eight consecutive late ticks between 21.4 and 21.8 s. These are the over-budget
ticks of the house-and-hall drive (hall-2 has three more, two of them within 20.8 to 22.4 s). The
"neighbours" are the on-time
ticks around them, from 20.8 to 22.4 s.

| per tick (recorder unless marked) | spike, hall-1 | spike, hall-2 | neighbours, hall-1 | neighbours, hall-2 |
|---|---:|---:|---:|---:|
| ticks | 8 | 8 | 41 | 38 |
| tick ms | 47.96 | 48.14 | 23.59 | 24.07 |
| CPUs busy | 1.12 | 1.13 | 1.26 | 1.24 |
| seam `bound_us`, wall / CPU ms | 16.98 / 19.5 | 17.12 / 19.6 | 3.43 / 5.3 | 3.51 / 5.4 |
| `structure_us`, wall / CPU ms | 16.11 / 16.3 | 15.93 / 16.2 | 6.50 / 6.7 | 6.30 / 6.5 |
| Avian's step ms | 10.59 | 10.72 | 9.73 | 10.24 |
| awake bodies | 207 | 207 | 228 | 227 |
| pairs / touching | 3423 / 730 | 3423 / 730 | 3900 / 857 | 3857 / 842 |
| seam pairs / seam points (contact census) | 370 / 1236 | 370 / 1236 | 388 / 1199 | 380 / 1173 |
| seam ms per seam point (DERIVED) | 0.014 | 0.014 | 0.003 | 0.003 |
| structure solve columns | 6.8 | 6.8 | 4.6 | 4.3 |
| factorization attempts | 36.6 | 36.6 | 30.0 | 30.1 |
| operations in failed factorizations | 1.9 M | 1.9 M | 0.16 M | 0.16 M |
| colliders added | 27.5 | 27.5 | 10.5 | 10.3 |

Inside the spike's ticks (MEASURED by sampling, 212 and 209 samples, one sample being 0.47 %):

| | hall-1 | hall-2 |
|---|---:|---:|
| structure solve, share % (alone ms) | 34.9 (17.0) | 34.0 (16.0) |
| seam pricing, share % (alone ms) | 31.6 (13.8) | 33.0 (14.5) |
| reaction bound, share % | 4.2 | 5.3 |
| narrow phase, share % | 9.4 | 10.5 |
| solver substep loop, share % | 5.7 | 3.3 |
| `bound_contacts`, inclusive % | 32.1 | 33.0 |
| &nbsp;&nbsp;`Standing::parting`, inclusive % | 27.8 | 30.1 |
| &nbsp;&nbsp;&nbsp;&nbsp;`boundary`, inclusive % | 20.8 | 21.1 |
| &nbsp;&nbsp;&nbsp;&nbsp;of which the depth fold over every point of every plug cell (`bound.rs:441-445`) | 4.7 | 5.3 |
| &nbsp;&nbsp;&nbsp;&nbsp;`walk`, inclusive % | 6.1 | 5.3 |
| `breakage::evaluate_owner`, inclusive % | 29.7 | 29.7 |
| &nbsp;&nbsp;`FactorPattern::refactor`, inclusive % | 25.0 | 27.3 |
| &nbsp;&nbsp;&nbsp;&nbsp;assembly by unit-wrench probing (`parts.rs:637-681`) | 8.0 | 7.2 |
| &nbsp;&nbsp;&nbsp;&nbsp;elimination (`parts.rs:685-731`) | 10.4 | 9.1 |
| self: `Standing::parting` / `FactorPattern::refactor` | 26.9 / 18.9 | 26.3 / 20.6 |

What the over-budget ticks hold that ordinary ones do not:

- **More bodies and contacts? No.** The spike has fewer awake bodies and pairs than its
  neighbours, and as many seam contacts (MEASURED by the recorder). Avian's step is 0.5 to 0.9 ms
  dearer. Everything else outside the two stages moves by 0.3 ms or less.
- **The seam's pricing costs 4.7 times as much per seam point** (DERIVED). `bound_us` holds about
  20 ms in each of the six ticks from 21.46 to 21.73 s, then falls to 12.8 and 5.2 ms (hall-1). Its
  CPU over wall falls from 1.56 to 1.15. Nearly all the time is in `parting`: the plug walk and
  its boundary sum. Both cost in proportion to the plug cells behind a pressed block, for the
  shear-out and again for each open side in `shed`
  (`src/construction/fracture/bound.rs:352`, `:395`, `:433`, `:508`). So in these ticks the
  pressed blocks have larger plugs behind them, and a body's blocks are priced as one task
  (`breakage::bounded::in_shares` splits by body). Plug size is not counted. That makes this
  reading DERIVED from where the time goes, not measured.
- **The structure solve runs one standing structure on one core.** `structure_us` reaches 16 ms
  at 1.01 to 1.03 CPUs, since the hall is one owner and a task solves an owner. The spike holds
  more columns (6.8 against 4.6) and more factorization attempts (36.6 against 30.0).
  Operations spent in failed factorizations, which find a mechanism and are then solved again,
  rise twelvefold, to 1.9 M a tick. `refactor` spends its time between assembling the stiffness,
  where each edge end is probed six times with `Edge::resultant`, and eliminating it.
- **Together the two stages take 33 ms of the 48 ms tick, on one core** (MEASURED by the recorder).
  Spread evenly over two cores, they would take their CPU over two, about 18 ms. The tick would
  then be about 33 ms, still just over the 31.25 ms budget (DERIVED, a ceiling).

## 4. What changed since 2026-11-29

Shares are by the original reader, every server thread, inside the ticks read (MEASURED by
sampling). They are shares of a tick that now steps twice the simulated time, so they compare
where the work goes, not how much of it there is.

The rubble windows match: late ticks over the whole drive. The hall's do not. 11-29 read late
ticks from 16 to 44 s (21.6 to 26.6 ms each, 305 to 380 awake bodies). Here every tick from 16 to
44 s is read (8.8 to 8.9 ms, 112 awake bodies), because only 8 to 11 ticks are late.

| group | rubble 11-29 A / B | rubble now 1 / 2 | collapse 11-29 A / B | hall now 1 / 2 |
|---|---|---|---|---|
| narrow phase rows | 25.9 / 26.2 | 22.9 / 22.4 | 22.4 / 22.0 | 18.1 / 18.4 |
| "avian_ext, other" (now the solid-ground terrain path) | 0.7 / 0.5 | 10.9 / 11.5 | 0.6 / 0.4 | 6.3 / 5.8 |
| narrow phase with the terrain path | 26.6 / 26.6 | 33.8 / 33.9 | 23.0 / 22.4 | 24.4 / 24.2 |
| solver, every row | 15.4 / 16.7 | 17.2 / 17.4 | 14.5 / 13.9 | 11.8 / 11.3 |
| seam: breakage bounded (pricing) | 15.1 / 12.8 | 7.3 / 7.4 | 19.1 / 22.4 | 8.0 / 8.1 |
| seam: reaction bound | 2.1 / 2.0 | 2.6 / 2.8 | 2.5 / 2.1 | 2.5 / 3.2 |
| surface motion | 4.4 / 4.1 | 5.8 / 5.4 | 1.9 / 2.1 | 3.7 / 3.6 |
| contact reduction, match, compliance | 1.2 / 1.3 | 1.6 / 1.3 | 1.3 / 1.4 | 1.6 / 1.5 |
| crumble | 3.2 / 3.9 | 1.7 / 1.9 | 2.7 / 2.7 | 1.3 / 1.3 |
| freeze | 5.0 / 6.8 | 1.3 / 1.2 | 5.0 / 5.5 | 1.4 / 0.9 |
| construction, other (structure solve, refit) | 3.9 / 4.2 | 5.9 / 6.1 | 5.8 / 6.2 | 13.9 / 13.1 |
| belts | 2.5 / 3.6 | 4.5 / 3.8 | 3.2 / 2.9 | 5.4 / 5.8 |
| broad phase and tree | 2.7 / 1.5 | 1.8 / 1.6 | 1.8 / 1.8 | 2.5 / 2.8 |
| islands and sleep | 0.7 / 0.7 | 0.9 / 1.0 | 0.5 / 0.3 | 0.3 / 0.3 |
| waiting, task pool and locks | 10.7 / 9.5 | 8.9 / 9.0 | 12.0 / 9.0 | 11.8 / 11.8 |
| schedule and ECS | 2.2 / 1.8 | 1.8 / 2.1 | 2.0 / 2.7 | 3.6 / 4.3 |
| instrument | 2.1 / 2.1 | 2.5 / 2.5 | 2.0 / 1.8 | 2.6 / 2.3 |
| replication outside the ticks, % of in-tick CPU | 1.7 / 1.9 | 4.9 / 5.0 | 2.0 / 2.0 | 2.7 / 2.8 |
| CPUs busy (sampled) | 1.38 / 1.36 | 1.38 / 1.37 | 1.28 / 1.33 | 1.27 / 1.25 |
| instants with both threads working, % | 35.3 / 34.2 | 35.3 / 34.0 | 26.9 / 32.4 | 23.9 / 23.5 |

What moved:

- **Seam pricing halved in the rubble** (12.8–15.1 → 7.3–7.4 %). Its leading leaf moved from
  `plug` and `boundary` (5–6 % each) to `parting` (5 %), which holds the walk and the boundary
  sum. In the collapse it fell from 19–22 % to 8 %, though that window is not like-for-like.
- **The freeze reach is gone as a candidate** (5.0–6.8 → 1.2–1.6 %); 11-29 ranked it second.
  Crumble fell by half (3.2–3.9 → 1.7–1.9 %).
- **The terrain path is new, and large.** Solid ground is a contact source in `src/avian_ext`
  that calls parry's heightfield query, so the original reader files the whole terrain path
  there, at 8.8 to 11.5 %. The narrow phase with it rose from 26.6 % to 33.8 %. At 11-29,
  triangle GJK under the heightfield was filed in the GJK/EPA row, so the old 1.5 % heightfield
  row is not its counterpart. The extended reader splits the path: parry's query is 5.2 to 5.3 %
  and the supplement 3.1 to 3.3 %.
- **Up:**

  | group | 11-29 | now |
  |---|---|---|
  | the structure solve | 3.9–4.2 % | 5.9–6.1 % |
  | surface motion | 4.1–4.4 % | 5.4–5.8 % |
  | belts | 2.5–3.6 % | 3.8–4.5 % |
  | reaction bound | 2.0–2.1 % | 2.6–2.8 % |
  | the solver | 15.4–16.7 % | 17.2–17.4 % |

  Each tick still runs six substeps.
- **Waiting and the task pool fell a little** (9.5–10.7 → 8.9–9.0 %). Main's time runnable but
  waiting for a CPU fell from 8.0 to 3.7–3.9 %. A worker's fell from 15.2 to 13.0 % (the kernel
  counters, against 11-29's rubble-3).
- **Unchanged:** core use (1.36–1.38 CPUs, both threads working a third of the time).
- **Little changed:** the instrument (2.1 → 2.5 %).
- **Replication between the ticks rose** from 1.7–1.9 % to 4.9–5.0 % of the late ticks' CPU. Over
  every tick from 9 to 30 s it reads 1.7 to 1.9 %. The cause was not chased.

## 5. Waste-removal candidates, ranked

**How they are ranked.** Each candidate is ranked by the tick time it could free where the tick
misses its budget. That means the rubble's 449 to 513 late ticks and the hall's 8 to 11. A share
is a ceiling, not a forecast.

**The decision on 1 and 2.** They are close. The structure solve is larger in the hall, but the
seam is larger in the rubble's late ticks (7.3–7.4 % against 5.9–6.1 %), which are fifty times
as many, and the evidence that its time is waste is stronger. So the seam is first.

| # | candidate | rubble share % (wall ms) | hall awake share % | spike share % (wall ms) | whose |
|---|---|---|---|---|---|
| 1 | Seam pricing re-walks each plug, per side, on one task per body | 8.0–8.4 (1.8) | 10.3 | 31.6–33.0 (15.3–15.9) | ours |
| 2 | Structure solve: a large owner's refactor on one task | 5.6 (1.6–1.7) | 15.1–15.8 | 34.0–34.9 (16.9–17.8) | ours |
| 3 | Serial stretches of the substep loop while the other core idles | about 25 of CPU; 7.0 ms alone a tick | about 22 | 10–11 | fork and ours |
| 4 | Task churn: three runners on two cores | 9.2–9.5 (1.8) | 9.1–9.3 | 2.4–3.3 | bevy and async-executor, driven by our pool size and the fork's chunk size |
| 5 | Terrain path: parry's heightfield query plus the solid-ground supplement | 8.2–8.6 (1.6) | 4.2–4.4 | 0.5–1.9 | ours, parry fork |

1. **Seam pricing**
   - Code: `src/construction/breakage/bounded.rs` (`bound_contacts`, `price`, `in_shares`) and
     `src/construction/fracture/bound.rs` (`ways`, `shed`, `parting`, `walk`, `boundary`).
   - **Measured.**
     - In the rubble it holds 8.0–8.4 % (wall 1.8 ms, alone 0.7 ms) and in the hall's awake window
       10.3 %.
     - In the spike it holds 31.6–33.0 %, with 13.8–14.5 ms alone.
     - The seam's contacts in the spike are as many as in its neighbours, but its time per seam
       point is 4.7 times higher, and the stage keeps 1.15 CPUs busy against 1.56.
     - `parting` is the leading leaf of the hall (7.3 % self) and second in the rubble (5.0–5.1 %).
   - **Why it may be waste.**
     - A pricing walks the plug behind the pressed blocks and sums its boundary once for shearing
       out, then again for each open side in `shed`, over the same cells.
     - `boundary` folds every point of every plug cell to find the plug's depth: 4.7–5.3 % of the
       spike alone.
     - The work is split by body, so one body pressing a large plug is one task while the other
       core idles.
     - Prices are computed afresh every tick: `price` builds a `Priced` that the same system
       consumes, and only scratch buffers persist. Yet a price depends only on the pressed cells,
       the push and the owner's state.
   - **To confirm, measure:**
     - plug cells walked and `parting` calls per pricing, per tick;
     - the share of prices identical to the previous tick's (same pressed cells, same push
       direction, owner state unchanged);
     - the time per body task against plug size, to see how much of the stage one body holds.
2. **Structure solve**
   - Code: `src/construction/breakage.rs` (`evaluate_owner`) and
     `src/construction/fracture/parts.rs` (`advance`, `refactor`, `rebuild`).
   - **Measured.**
     - In the rubble it holds 5.6 % (alone 1.2–1.3 ms) and in the hall's awake window 15.1–15.8 %.
     - In the spike it holds 34.0–34.9 %, with 16–17 ms alone at 1.01–1.03 CPUs.
     - `refactor` is 25–27 % inclusive in the spike. Of that, assembly is 7–8 % and elimination
       9–10 %.
     - Failed-factorization operations rise from 0.16 M to 1.9 M a tick in the spike.
   - **Why it may be waste.**
     - The stiffness is assembled by probing each edge end with six unit wrenches. Each probe
       costs one `Edge::resultant`, and a second, frictionless one where the edge has friction.
     - A factorization that finds a mechanism is thrown away, and the next tick solves again.
     - The hall is one owner, so it runs on one task.
     - `advance` skips a solve whose loads stay within tolerance and whose topology is unchanged,
       so part of this time is honest: the collapse changes loads and topology.
   - **To confirm, measure:**
     - per owner per tick, whether a refactor's edges and stiffness differ from the last one's;
     - the time per refactor against the owner's free parts;
     - how much of a failed factorization's work the following solve repeats.
3. **Serial stretches of the substep loop**
   - Code: `vendor/avian3d-0.8.0-overmatch/src/dynamics/solver/plugin.rs` (`par_for_each`, floor
     64), `src/avian_ext/reaction_bound.rs` (`deal`, `account`), `src/avian_ext/surface_motion.rs`
     and Avian's CCD.
   - **Measured** (rubble, alone ms a tick):

     | section | alone ms a tick |
     |---|---|
     | the solver's passes | 3.26–3.29 |
     | surface motion (95 % alone, called from inside those passes) | 1.42–1.47 |
     | the reaction bound (98 % alone) | 1.16–1.25 |
     | CCD (100 % alone) | 0.77–0.80 |
     | islands and sleep | 0.26–0.33 |
     | **sum (DERIVED)** | **about 7.0 ms of a 25.6–26.2 ms tick** |

     The recorder counts 34 % of contact visits as serial in the rubble and 79 % in the hall,
     with 161 and 127 constraints in the overflow colour.
   - **Why it may be waste.** The work is honest; the idle second core is the waste. Spread evenly,
     this stretch would free up to about half its alone time, some 3.5 ms a tick (DERIVED,
     ceiling).
   - **A stale figure in the code.** The reaction bound's doc comment justifies one thread by a
     0.7 ms cost measured at 64 Hz (`reaction_bound.rs:430-435`). It now costs 1.2–1.3 ms a tick.
   - **To confirm, measure:**
     - constraint counts per colour against the 64 floor, and the time per colour;
     - whether the tanks' belt constraints (surface motion's) sit in the overflow colour;
     - the reaction bound's per-substep time against its group and point counts;
     - CCD's body count per tick.
4. **Task churn**
   - **Measured.**
     - Waiting and the task pool hold 9.2–9.5 % in the rubble (wall 1.8 ms, alone 1.44 ms) and
       9.1–9.3 % in the hall.
     - The kernel's counters: each compute worker waits for a CPU 13 % of the wall time while
       having work, leaves the CPU by its own wait about 8000 times a second, and is preempted
       about 2100 times a second.
     - The main thread is on a CPU 57 % of the time.
   - **Why it may be waste.**
     - Three runners (main and two compute workers, `src/net/server_host.rs`) share two vCPUs, so
       parking, waking and preemption cost CPU on both cores.
     - A preempted worker can hold a task the main thread waits on.
     - The solver hands each colour of each pass of each substep to the pool in chunks of 64.
   - **To confirm, measure:**
     - an A/B of one compute worker beside the main thread against two, at the same drive (11-29
       proposed this, and it has not been run);
     - tasks spawned per tick, by system.
5. **Terrain path**
   - Code: `src/avian_ext/solid_ground.rs` (`contacts`, `supplement`) and the parry fork's
     `contact_manifolds_heightfield_shape`.
   - **Measured.**
     - The path holds 8.2–8.6 % inclusive in the rubble (wall 1.6 ms, mostly on both cores) and
       4.2–4.4 % in the hall. Of the rubble's share, parry's query is 4.9–5.1 % and the supplement
       2.9–3.1 %.
     - The census counts 210 piece-ground pairs a tick in the rubble (3 % of 6850 pairs). They
       give 463 manifolds and 1637 of the solver's 5430 points (30 %): 7.8 points a pair against
       2.7 for piece pairs. None of them is contact-reduced.
     - CPU per terrain pair is about 14 µs against at most 6 µs per touching convex pair (DERIVED:
       2.92 ms over 210 pairs; 8.0 ms over 1276 pairs).
   - **Why it may be waste.**
     - The supplement runs for every terrain pair every tick. It walks every triangle under the
       body's box a second time, after parry's own walk, and builds each one with
       `triangle_at_id`, to find the ones parry left without a point.
     - On a buried triangle it clips the body's lower faces twice: once to test, once to emit.
     - Its points only matter where parry answered nothing.
   - **To confirm, measure:**
     - per terrain pair per tick, the triangles walked, built and contributing;
     - the supplement's time on pairs where it adds nothing;
     - whether reduction is meant to skip terrain pairs, and whether their extra points change the
       motion (a behaviour question, judged by eye).

**Also measured, not ranked:**
- **Convex narrow phase.** The narrow phase visits 6850 pairs a tick in the rubble, of which 1486
  touch (MEASURED by the recorder). This profile cannot split the convex narrow phase's 22 %
  between touching and non-touching pairs.
- **Carried from 11-29.** Hull support by scanning every point (`point_cloud_support_point`, 3.5
  %), hull boxes from every point (`point_cloud_aabb_ref`, 1.6 %) and allocation (5.4–6.3 %,
  spread).
- **The instrument** (2.3–2.6 %). The stats recorder runs on a players' server: the hosted
  contract `backend/contract/server-env.json` sets `OVERMATCH_SERVER_STATS_S` to 5. The contact
  census (`ContactCensus::tick`, 1.35 % in the rubble) runs only while the harness's
  `OVERMATCH_RAM` recording or a loadtest records (`src/net/contact_census.rs`, `begin`). So about
  1.2 % of the instrument row is also paid on a players' server, and the census is the harness's
  own cost. This settles 11-29's candidate 4.

## Measured and derived

- **MEASURED by the recorder:** tick ms, tick CPU and CPUs busy, stage wall and CPU (`bound_us`,
  `structure_us` and the rest), Avian's timers, the solver counts (pairs, constraints, colours,
  overflow, serial and parallel visits), the work counters, and the contact census by kind.
- **MEASURED by sampling:** every share %, the instants' thread counts, and the inclusive and self
  shares.
- **MEASURED by the kernel:** each thread's time on a CPU and runnable, and its context switches.
- **DERIVED:**
  - CPU, wall and alone ms per tick (sample counts times the period over ticks, split by the
    threads working);
  - alone over wall;
  - profile cost;
  - seam ms per seam point;
  - CPU per terrain pair;
  - the ceilings in sections 3 and 5.
- **Code facts** (read at `e086462a`):
  - the per-body split in `in_shares`;
  - the per-side plug walk;
  - the unit-wrench assembly;
  - the supplement's second walk;
  - the stats lever in the hosted contract;
  - the census's activation;
  - the reaction bound's stale figure.

## What could not be resolved

- **Plug size.** The seam's pricing is not counted per plug, so the spike's explanation (larger
  plugs, priced per side, one body to a task) is inferred from where the time goes.
- **Refactor inputs.** No counter says whether a refactor's inputs changed since the last one, so
  how much of the structure solve is repeated work is open.
- **Touching and non-touching pairs.** How the narrow phase's cost splits between them is open.
- **The terrain path's growth.** Beyond the new supplement, the old reader's rules filed triangle
  GJK elsewhere, and the 32 Hz step may widen each body's reach. Neither was separated.
- **Thin spike sampling.** 209 to 212 samples per run: a row under about 2 % there is noise. The
  spike's two runs agree within 2 points on every stage over 5 %.
- **Replication between the ticks.** Its rise in the late rubble ticks was not chased.
- **Belt constraints and the overflow colour.** Whether surface motion's constraints sit in the
  overflow colour was not checked.

## Teardown

Every harness command of this lane (the profiled build and the four drives) tore down its own
machines and ended with the harness's region-wide proof. A final read of that proof after the
last drive found, for resources tagged for the harness: instances 0, volumes 0, network interfaces
0, security groups 0 and key pairs 0. It also found live instances of any tag 0 and volumes of
any tag 0. No IAM user, role, policy or key pair was created, and no quota or support request was
made.
