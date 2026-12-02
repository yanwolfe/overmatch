# Several chunks per thread in Avian's slice dispatch (2026-12-02)

Subject: the game server's tick on its two-core host, and how Avian shares its contact work (the
narrow phase and the contact solver) between the two cores. Game state only. Avian paths are under
`vendor/avian3d-0.8.0-overmatch/src/`; registry paths are the cargo registry's pinned sources.

## The change

`utils::par_for_each` cut a parallel slice into `len / thread_num` items per chunk: one task per
compute thread, equal by count. It now cuts equal chunks, the same number per thread up to
rounding: one per thread, or as many per thread as keep a chunk at least the caller's `min_len`
items.

```rust
let threads = task_pool_.thread_num();
let per_thread = (slice.len() / (threads * min_len.max(1))).max(1);
let chunk_size_ = slice.len().div_ceil(threads * per_thread).max(1);
```

The serial/parallel rule (`thread_num() == 1 || slice.len() < min_len`) is untouched, so
`avian_ext::solver_cost`'s tripwire and its serial/parallel visit count stand. The patch is tagged
`OVERMATCH PATCH` in `utils.rs` and has its section in `OVERMATCH_PATCH.md` ("Several chunks per
thread"); 14 fork lines (MEASURED, `diff --minimal -ruN` against the registry's 0.8.0 source; the
fork's total moves from 1,209 to 1,223). One game comment changed: `avian_ext::solver_cost`'s
measured bound now names the split it measured ("one chunk per thread").

What a chunk count does on the executor, from the source:

- `ParallelSliceMut::par_chunk_map_mut` (`bevy_tasks-0.20.1/src/slice.rs`) opens one scope and
  spawns one task per `chunks_mut(chunk_size)` chunk; its index argument is the chunk's position,
  so `chunk_index * chunk_size` is the first item's index for any chunk size.
- `Scope::spawn` (`bevy_tasks-0.20.1/src/task_pool.rs`) spawns onto the pool's global
  `async_executor::Executor` and pushes the task onto the scope's `spawned` queue. The caller
  (Avian's physics systems run on the main thread) spawns every task, then ticks the executor
  itself while it awaits the results in order.
- `async-executor` 1.14.0 (`src/lib.rs`): a spawn takes the executor's `active` slab lock, allocates
  the task, pushes it onto the global queue and calls `notify`, a compare-and-swap that wakes a
  sleeping runner only when the `notified` flag is clear. A runner takes from its local queue, then
  from the global queue (moving half of what is left into its local queue), then steals half of
  another runner's local queue (`Runner::runnable`, `steal`). A finished task takes the `active`
  lock again and wakes its awaiter. So once the runners are awake a task costs an allocation, two
  lock pairs, two queue pushes and pops, a failed compare-and-swap and a poll: no system call.
- Bevy's own `Query::par_iter` (`bevy_ecs-0.20.1/src/batching.rs`, `query/state.rs`
  `par_fold_init_unchecked_manual`) sizes batches as the largest matched table over
  `thread_num * batches_per_thread`, and `BatchingStrategy::new()` sets `batches_per_thread` to 1:
  by default one batch per thread for a single table, the split Avian had. The knob exists for
  uneven work ("assumes each entity has roughly the same amount of work to be done, which may not
  hold true in every workload"), and this patch is that knob, with the floor below.

## The chunk floor, and why it is `min_len`

The patch adds no constant: the floor of a chunk is the caller's own `min_len`, a number upstream
already chose for dispatch overhead (64 pairs in the narrow phase, 64 constraints in a contact
pass, 2 colors in constraint preparation, 4,096 bodies in position integration). A slice the
caller finds worth a whole split (a scope, a worker woken, a join) is worth one more task in a
scope already open, which costs less.

Against the narrow phase's per-pair cost:

- **Task overhead.** About a microsecond or less a task (an estimate from the operations above, not
  timed; UNKNOWN on the host, settled by the host's narrow-phase µs a pair in E3's balanced
  stretch, where the patch can only add overhead). The hosted profile
  (`.agents/scratch/hosted-profile-five-questions-2026-12-02.md`, "the report" below) measured 1.0
  to 1.5 µs of wall a pair; its CPU is 1.74 to 1.85 µs a pair (DERIVED: 13.2 and 15.0 ms of
  narrow-phase CPU a tick over 7,588 and 8,092 awake pairs). A 64-pair chunk is 64 to 120 µs of work, so a task's overhead is
  at most about 1.6 % of its chunk.
- **The tail.** With work stealing the last thread to finish runs at most one chunk alone. The
  report's chunk probe gives, for the slow stretch, the halves' times and their counts of full
  queries and touching pairs. Fitting two costs to them (DERIVED, treating pairs that return before
  the query as free: lower half 2,621 non-touching queries and 368 touching in 4.65 ms, upper 1,391
  and 1,714 in 11.54 ms): a touching pair about 6.0 µs, a non-touching query about 0.94 µs. A chunk
  of 64 touching pairs is then about 0.38 ms, the tail's bound when the costly pairs sit together,
  as the report infers they do.
- **The count.** At the slow stretch's 7,943 pairs and two threads: 62 chunks a thread, 124 asked
  and 123 cut, 65 pairs each (DERIVED from the formula). Overhead about 0.12 ms of CPU against the
  phase's 15.0 ms.

A fixed count per thread was the alternative, and loses on both sides: the `np8` arm's eight
chunks a thread (`.agents/scratch/second-core-2026-11-29.md`) leaves chunks of about 500 pairs,
up to about 3 ms of clustered touching pairs as a tail (DERIVED, 500 × 6.0 µs); a count high enough
for the narrow phase (60 or more a thread) would cut every contact color of 128 or more constraints
into chunks of one or two constraints, far below the floor upstream set for that loop.

The solver is where the floor is thinnest. A contact pass costs about 0.2 µs a constraint (DERIVED:
3.6 to 4.2 µs a constraint MEASURED over a step's 19 passes, 3 a substep over 6 substeps plus
restitution), so a 64-constraint chunk is about 13 µs of work for about a microsecond of task.
Only colors of 256 constraints or more get more than two chunks. Whether finer chunks there pay is
open: the `team8` arm (blocks of 8 claimed by an atomic cursor) cut the solver's cost a constraint
by 23 % on rubble, `team32` by half that, which says the colors are uneven too; a task costs more
than a cursor claim.

## Each caller, and why no result depends on the chunking

`par_for_each` has six call sites, all in Avian (`mod utils` is private to the crate; the game does
not call it). None reads the index argument (`_i`, `_index`).

| caller | `min_len` | what the closure writes | combined after | exact because |
|---|---|---|---|---|
| `NarrowPhase::update_contacts` (`collision/narrow_phase/system_param.rs`) | 64 | its own `ContactPair` (flags, manifolds, caches, the stationary-miss key); thread-local `contact_status_bits` and `recycled_count`; the thread-local `MissWork` tallies; deferred commands through `ParallelCommands` (the game's belt hook) | bits OR-ed, counts summed as integers, tallies summed as integers, commands applied thread by thread | per-pair writes; OR and integer sums commute; the contact source (`avian_ext::solid_ground::contacts`) and matcher (`avian_ext::contact_match::match_pair`) are plain functions of their arguments. The commands: below |
| `prepare_contact_constraints` (`dynamics/solver/plugin.rs`) | 2 colors | its own color's `contact_constraints`, pushed in the color's handle order; reads the contact graph, bodies and solver bodies | nothing | per-color writes in a fixed order inside the color |
| `warm_start`, `solve_contacts::<_>` (twice a substep), `solve_restitution` (`dynamics/solver/plugin.rs`) | 64 constraints | its own constraint and its two solver bodies; through the fork's hooks the game's normal limiter (`avian_ext::reaction_bound`, `limit`) writes the pressed body's `limit_scratch`, and finite surfaces (`avian_ext::surface_motion`) the body's `surface_scratch` | nothing | the graph coloring puts each non-static body in at most one constraint of a color, so constraints of one color touch disjoint bodies; a static side is a per-call dummy body. Colors still run in order, overflow first and serially. A body's warm impulses accumulate in color order, one constraint a color, whatever the chunking |
| `integrate_positions` (`dynamics/integrator/mod.rs`) | 4,096 bodies | its own `SolverBody` | nothing | per-body writes; never parallel at the game's populations (awake loose pieces peak at 704 in one tick in this lane's E3 drives, MEASURED, the drives' summaries; plus the tanks) |

**The narrow phase's deferred commands.** `WorldContacts::modify_contacts`
(`src/track/stop_contacts.rs`) queues `remove::<Sleeping>()` on a resting tank's body when a moving
body touches its belt. `ParallelCommands` applies its thread queues one after another
(`bevy_ecs-0.20.1/src/system/commands/parallel_scope.rs`), each in the order its thread ran its
pairs, so the order of two such commands follows which thread ran which pair. That was so before
the patch: the report's probe shows the main thread running the upper half in 1 to 4 % of ticks.
The patch makes the assignment vary every tick. The order matters only when one step wakes two
tanks in two different sleeping islands from pairs run on different threads: the island wakes then
run in either order. Colors are chosen per body, so the two islands' constraints take the same
colors either way, but the overflow color's list (where a tank's belt constraints go) is solved in
order and edited by swap-removal, so a later removal can reorder one island's overflow
constraints. Not built here: the fix is the game's hook recording its wakes and one pass applying
them in a stable order (the parallel-work lens's "effect order left to execution").

## Same world

Local drives (`scripts/aws/drive_price.py local`, the dev build with `dev_ui,bitprobe`), main's tip
01616b131 against main plus this patch, compared by
`.agents/scratch/narrow-phase-chunks/same_world.py`: every recorder row of the server log, tick by
tick over the ticks both runs hold, on all 178 non-timing fields (every count under `avian`,
`work` and `contacts`, the awake count, `contacts.piece_lift.impulse_ns`, `events_fired`, `tanks`,
`dt_s`; out are keys ending `_us`, `elapsed_s` and `process_cpu_reads`). A drive runs a fixed wall
time, so runs hold different tick counts. MEASURED:

| drive | runs compared | common ticks | ticks differing |
|---|---|---:|---:|
| `junction-and-house-rubble` | main 1, main 2 | 1,685 | 18, all in ticks 1–66 |
| | change 1, main 1 | 1,558 | 0 |
| | change 2, main 1 | 1,685 | 0 |
| `e3-300` | main 1, main 2 | 9,713 | 18, all in ticks 1–66 |
| | main 1, main 3 | 5,593 | 18, all in ticks 1–66 |
| | change 1, main 1 | 7,764 | 0 |
| | change 2, main 1 | 9,611 | 0 |

Main steps one world from tick 67 to the end of every run. Its first 66 ticks come in two forms,
the same two in both drives: 22 colliders added at tick 1 or 11, with matching differences in
broad-phase candidates, stationary-miss counts, frame pose writes and belt work at ticks 1–66 (cause
not traced; it is in main's runs alike). Every run of the change matched main's first form, so it
is identical to main run 1 in every field of every common tick: the change moves no recorded result.

Timing is not read. The drives shared the machine with other lanes: a compile ran beside the
change's second junction drive, another lane's test binary was the busiest process in 62 of 64
samples of the change's second E3 drive and in 15 of 62 of main's third, and the change's first E3
drive was not sampled. Main's own E3 tick mean ran 15.8 to 44.0 ms across its three runs.

## Upstream draft

`upstream/avian-par-for-each-chunks.md`: the defect, the evidence in plain numbers, the patch
against the published crate (applies with `patch --dry-run` to the registry's 0.8.0 `utils.rs`,
MEASURED), why no result changes, and the solver's cost. Library compile check against the
published crate not run.

## Test decision

No new test. A mutant of the patch's arithmetic changes only how many chunks are cut: every item
is still visited once at its index (`chunks_mut` covers the slice for any chunk size, and the chunk
index is the chunk's position), and no caller reads the index. The chunk count is a cost choice,
priced on the host after the merge; a test pinning it would pin a `Resolution` choice. The
serial/parallel rule keeps its guard, `avian_ext::solver_cost`'s tripwire.

Found on the way, left as found (no file this lane edits): `src/net/ram/avian_tests.rs`, holding
`contact_visits_cover_each_pass_and_reset_each_step`, has not been compiled since 000c441e3
(2026-11-22) dropped its `mod avian_tests;` from `net/ram.rs`; the file is tracked and dead.

## Lens backlog

No row of `.agents/lenses/backlog.md` names a file this lane edits (`utils.rs`,
`OVERMATCH_PATCH.md`, `avian_ext/solver_cost.rs`, the upstream README). One stale claim met and
fixed: `upstream/README.md` said its merged-tree census reproduces its totals; that census holds
avian3d 875 against the README's 1,209, and the sentence now says its avian3d figure predates
later patches.

## What looked wrong in the report's reading

- "Bevy's own `par_iter` batches the same way": by default it batches as Avian did, one batch a
  thread sized off the largest table; several a thread is its `batches_per_thread` knob, off by
  default.
- "Avian's narrow phase is not a candidate" for the hall's two-world fork: its status bits are
  OR-ed, but its deferred commands apply in thread order (above). It is a candidate whenever a
  resting tank's belt is touched; whether the hall's fork at tick 536 is one is not traced.
- "Exact: each pair's update touches only that pair and thread-local status bits": also two
  integer tallies (recycled pairs, the stationary-miss counts), summed, and the commands above.
- The runners do not only steal from each other: a runner that takes from the global queue moves
  half of what is left into its own queue, so with two tasks the main thread holds the second until
  the worker steals it.

## Unknowns

- A task's cost on the host (estimated at a microsecond or less, not timed).
- Whether finer solver chunks gain or cost on rubble (colors of 256 constraints or more only).
- Whether the costly pairs sit together within the upper half: the tail bound assumes the worst.
- Whether any drive wakes two resting tanks in one step (the commands' order).
- The forecast's 3.3 to 4.5 ms off the slow stretch is the report's; the patch's tail and overhead
  take about 0.1 to 0.5 ms of it back (DERIVED, above). Priced on the host after the merge.
- The patch under main's second start form: all four patched runs took the first form, so its
  ticks 1–66 with 11 colliders added at tick 1 are unobserved.
- The same-world drives ran on a local compute pool of ten threads; the host has two, so the host's
  chunk counts and thread assignments were not exercised.
