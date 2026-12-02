# `par_for_each` gives each thread one chunk, so uneven items leave a core idle

Found in a game using avian3d. Local draft; not filed.

**Crate:** avian3d 0.8.0 (crates.io). **Status:** not sent.

## Defect

`utils::par_for_each` (`src/utils.rs`) cuts a parallel slice into `len / thread_num` items per
chunk, one chunk per compute thread, and spawns one task per chunk. The split is equal by count.
Its callers' items are not equal in cost. In `NarrowPhase::update_contacts`, a pair whose enlarged
bounds stopped overlapping is flagged and left, while a touching pair runs the full contact query,
pruning and matching. When the costly pairs gather in one part of `ContactGraph::active_pairs`,
the thread holding that chunk runs on alone and the others park. The pair order is not the
application's to change: each graph edge holds its pair's index into that list. `active_pairs`
keeps pairs in the order they entered it, so a large group of bodies that wakes together appends
its resting pairs as one run (INFERRED from the timing below, not traced pair by pair).

The executor already balances finer work: `async-executor`'s runners take tasks from a shared
queue and steal half of another runner's queue when their own runs dry. With one task per thread
there is nothing to steal.

## Evidence

A server on two vCPUs (two compute threads), 300 s of two vehicles driving through a few thousand
loose rigid bodies. The pair counts and the halves' times are from two runs with a timer around
each of `par_for_each`'s chunks; the narrow phase's wall, CPU and idle-core rows from two runs
sampled with `perf`. Every figure MEASURED, each pair of runs agreeing:

| | balanced stretch | uneven stretch (a fifth of the run: 1,920 of about 9,840 steps) |
|---|---|---|
| awake contact pairs | 7,475 | 7,943 |
| lower half of `active_pairs`: time | 7.6 ms | 4.6 ms |
| upper half: time | 6.9 ms | 11.5 ms |
| touching pairs, lower / upper half | 942 / 911 | 368 / 1,714 |
| full contact queries, lower / upper half | 2,963 / 2,787 | 2,989 / 3,105 |
| narrow phase, wall | 7.8 ms | 12.1 ms |
| narrow phase, CPU | 13.2 ms | 15.0 ms |
| a core idle while the other is in the narrow phase | 1.8 ms a step | 8.6 ms a step |

The work per pair barely moves (1.74 against 1.85 µs of CPU a pair, DERIVED: the CPU row's 13.2
and 15.0 ms over 7,588 and 8,092 awake pairs, the sampled runs' own counts): the uneven stretch is
the same work done by one thread at a time. Fitting two pair costs to the halves (DERIVED): a touching
pair costs about 6 µs, a non-touching full query about 0.9 µs. Balanced, the uneven stretch would
take 7.5 to 8.8 ms of wall (DERIVED: 15.0 ms of CPU at two equal halves, or at the balanced
stretch's 1.70 CPU over wall).

## Fix

Cut the slice into several equal chunks per thread, the same number for each thread up to
rounding, so a runner that finishes early takes the next chunk and the tail is one chunk. The
caller's `min_len` already states the least slice worth a parallel split; a chunk that size is
worth a task, so it bounds a chunk from below. Short slices keep one chunk per thread as today;
the serial/parallel rule is unchanged.

Against the pristine crate (`a/` and `b/` are the crate root):

```diff
--- a/src/utils.rs
+++ b/src/utils.rs
@@ -124,6 +124,9 @@
 ///
 /// The `ComputeTaskPool` is used if parallelism is enabled.
 ///
+/// A parallel slice is cut into equal chunks, the same number for each compute thread up to
+/// rounding: one, or as many as keep a chunk at least `min_len` items.
+///
 /// # Example
 ///
 /// ```ignore
@@ -151,7 +154,16 @@
         });
     } else {
         // TODO: Is there a better approach than `par_chunk_map_mut`?
-        let chunk_size_ = (slice.len() / task_pool_.thread_num()).max(1);
+        // Items differ in cost, so with one chunk per thread one thread could run on alone. The
+        // pool's runners take tasks from a shared queue and steal from each other: with several
+        // chunks per thread an idle runner takes the next, and the tail is one chunk. Equal
+        // counts per thread keep uniform work even. A slice the caller finds worth a split is
+        // worth a task, so from `threads * min_len` items a chunk holds at least `min_len`; a
+        // shorter slice keeps one chunk per thread, up to rounding.
+        let threads = task_pool_.thread_num();
+        let per_thread = (slice.len() / (threads * min_len.max(1))).max(1);
+        // Nonzero for an empty slice, which reaches here only with a `min_len` of zero.
+        let chunk_size_ = slice.len().div_ceil(threads * per_thread).max(1);
         bevy::tasks::ParallelSliceMut::par_chunk_map_mut(
             &mut slice,
             task_pool_,
```

On the pair counts above, two threads and the narrow phase's `min_len` of 64, the slice becomes
115 to 123 chunks of 65 pairs. A task costs the executor one allocation, two locks of its task
set, a push and a pop on each of two queues and one poll, and no wake once the runners are awake:
about a microsecond or less, one non-touching pair's cost (an estimate from the source, not
timed). Against 65 pairs that is under 2 %, and a tail of 65 touching pairs is about 0.4 ms
(DERIVED).

## Why no result changes

Every caller writes only its own item: the narrow phase a contact pair, with its status bits in
thread-local bit sets combined by OR and its counts by integer sums; constraint preparation a
graph color's own constraint list; position integration a body; the contact passes a constraint,
whose bodies the graph coloring keeps disjoint within a color. None reads the index. Which thread
runs an item can change, as it could before; what each item computes cannot. One thing that
already followed the thread does so more often: the narrow phase's `ParallelCommands` apply thread
by thread, so commands a contact hook queues from pairs on different threads may apply in either
order. A hook whose commands do not commute should not rely on the order today either.

MEASURED on a ten-core machine: two recorded drives (two vehicles beside two collapsing buildings,
55 s; the 300 s rubble drive above) logged the same per-step counts with and without the fix
(contact pairs, touching pairs, points, constraints, colors, awake bodies, a summed contact impulse
and the application's own tallies, 178 fields a step) on every step both runs held, 1,558 to 9,611
steps a run, two runs each.

## Cost in other callers

The solver's contact passes split a color from 64 constraints. Under the fix a color of fewer than
256 constraints on two threads keeps two chunks; larger colors get one chunk per 64 constraints
or more. Those passes cost about 0.2 µs a constraint a pass (DERIVED from 3.6 to 4.2 µs a
constraint over a step's 19 passes, MEASURED), so a 64-constraint chunk is about 13 µs of work for
about a microsecond of task.
