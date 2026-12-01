# Seam split: report (game state only)

This lane covers the building model's seam pricing: the gather, the split into (block, push)
units, and two structure-solve counters. It follows the brief `.agents/scratch/seam-cost-build/lane2.md`
and the design `destruction-law-cost-design-2026-12-01.md`, Plan item 2 with the Lane 2 amendments.

## Status

The work is done on `lane/agent-a0a171d91e3e87b26` and nothing is pushed. All proof steps are
green: fmt, CI clippy, the targeted tests (808 passed, 0 failed, 18 ignored), the server check
(`--no-default-features --bin overmatch-server`) and the full lib suite (2900 passed, 0 failed,
53 ignored).
One comparison against main was run outside the test suite. The writes of the stage
(`Pressed`, `Bounds`, `BoundAccount`) were byte-identical to main's over 360 ticks.

## What was built

### 1. Gather on touching pairs (`bounded.rs::BoundContacts::gather`)

The gather walks `ContactGraph::iter_active_touching()`. This is an iterator the fork has
(`vendor/avian3d-0.8.0-overmatch/src/collision/contact_types/contact_graph.rs:353`). It filters
`iter_active()` on `ContactPairFlags::TOUCHING`. Three sources were checked, and none can leave a
manifold on a pair that does not touch:

- **The narrow phase** sets `TOUCHING` to `!manifolds.is_empty()`. When a hook refuses a pair, it
  clears the manifold list first (`narrow_phase/system_param.rs:957-970`).
- **The game's contact reduction** (`avian_ext::contact_reduction`) rewrites manifolds of touching
  pairs only.
- **`solid_ground`** only clears manifolds.

So the touches are the same, bit for bit. The per-pair logic (`meet`) is unchanged and has moved
out of the loop.

This closes backlog row destruction-07, and the row is deleted.

### 2. Pricing split into (block, push) units (`bounded.rs::bound`)

- **Prefix.** Each owner runs one prefix, under `&mut` and with the existing `per_owner`
  batching. The prefix calls `standing(owner)`, which fills the gravity preload. It then builds
  the owner's bodies' `Pressing`s: points, connected blocks, each block's pushes and the work
  already taken. The prefix holds its owner as `Option`, and hands back the `Standing` that every
  unit of that owner reads.
- **Units.** The prefixes produce one global list of `(Standing, &Unpriced, Push)`, in owner,
  body, block and push order.
- **Claiming.** `claimed` spawns up to `thread_num` workers in one `pool.scope`. The pool is
  `ComputeTaskPool`, the one the stage already used. Each worker claims `CLAIM` units at a time
  from one `AtomicUsize`, through `fetch_add` with `Relaxed` ordering. Each result is kept with
  its index.
- **Commit.** Results are placed by index (each slot asserted to be filled once), then committed
  in unit order. The commit order is unchanged from main: per body, its read points, then per
  block a group per give and then the budget.
- **Scratch.** A worker opens `Parallel<Scratch>::scope` inside its own task, and closes it
  before the task ends. Pricing dispatches nothing (`fracture/bound.rs:156-158`), so no scratch
  is held across a scope.
- **Deleted.** `in_shares`, `SHARE_POINTS`, `SHARES_PER_WORKER`, `PricedBlock`, `Priced` and
  `Pricing::price` are deleted.
- **`CLAIM = 1`, a `Resolution`.** A unit's cost follows the plug behind its cells, and no count
  taken before pricing shows that. So the finest claim balances best. A claim costs one atomic
  increment beside at least one plug walk. This is DERIVED from the code, not timed.

A unit cannot read another owner's preload before that owner's prefix has finished. Units are
built only from `ready`, which exists only after `per_owner` has returned for every owner, and
`Standing` borrows the owner. That mutant can therefore not be written: the borrow checker rejects
it, so it was not flipped.

### 3. Structure-solve counters (`cost/stages.rs`, `fracture/parts.rs`)

The new `Work` fields are appended to the end of the list:

| Field | What it counts | Recorded where |
|---|---|---|
| `factor_ops` | The operations of factorizations that pass | `FactorPattern::refactor`'s success path, beside `factor_failed_ops` |
| `same_graph_rebuilds` | Rebuilds whose part graph equals the graph the factor was last built on | `Assessment::rebuild` |
| `seam_units`, `seam_owners`, `seam_owner_units_most` | The per-tick unit counts this report needs | `bound` |

`same_graph_rebuilds` compares graphs only after the assessment is initialized. `seam_owner_units_most`
is kept by a new `Stages::most` (`fetch_max`).

Nothing the solve computes changes. The graph comparison runs only inside a recorder, through
`count_factor_when`.

## Deviations

- **`src/net/ram.rs` is unchanged.** Its rows serialize every `Work` counter by name, and the new
  counters appear in the drives' `server_stats` rows with no edit there.
- **Three seam counters were added beyond the brief's two solve counters.** The brief asks for
  unit counts per tick, and no row had them.
- **"Rebuilds whose graph equals the last one"** is read as the graph the factor was last built on
  (`self.graph`, once initialized). That is the condition a same-graph skip would need.
- **`claimed` runs inline below two workers**, that is, under two units or one thread. On two or
  more units it opens one scope. In both drives every tick with units had at least 3 units, so
  every such tick dispatched.

## Tests

Each mutant was flipped locally and seen red, then restored.

| Test | Invariant, and who relies on it | Mutant seen red |
|---|---|---|
| `bounded::tests::claimed_units_come_back_in_their_order_on_any_pool` | `claimed` returns results in unit order whichever worker priced which. The commit's order relies on it. Nine units on pools of 1, 2 and 4: each unit waits until the next has started, so consecutive units land on different workers. | Commit in claim order: `left: [0, 2, 4, 6, 8, 1, 3, 5, 7]` on 2 threads |
| `bounded::tests::the_seam_writes_the_same_on_any_pool` | `Pressed` and `Bounds`, compared as Debug strings (shortest round-trip float form, so bit-exact), are equal on pools of 1, 2 and 4. The fixture is two walls (two owners), five bodies, and an owner with two or more bodies, a body with two or more blocks and a block with two or more gives (all asserted). ADR-0037 relies on it: no derived state may depend on worker order. `BoundAccount` is a function of these two (`release`). | Commit in claim order |
| `bounded::tests::the_gather_meets_every_touch_walking_every_active_pair_meets` | `gather` equals `meet` over every active pair. The fixture holds an active pair that does not touch (a sphere 46 mm clear of a corner, asserted) and touches on both owners. | Gather `.skip(1)` |
| `parts::tests::factor_counts_include_failure_and_distinguish_reused_ordering` (extended) | `factor_ops` is three times the operations of one passing factorization, out of three that pass and one that fails. | Failed factorizations' operations counted: 632 against 483 |
| `parts::tests::same_graph_rebuilds_count_only_an_unchanged_graph` | `at_rest` counts 0, an unchanged advance counts 1, and a cracked joint counts 0. | Every rebuild counted: `at_rest` counts 1. The graph compared once replaced: the cracked rebuild counts 1. Dropping only the `initialized` check was not flipped, and this fixture would not kill it (reasoned): `at_rest` compares against an empty default graph. The check guards a first build whose graph would equal the default, so the test does not name that mutant. |

Removed: `a_split_returns_every_result_in_order`, whose subject (`in_shares`) is gone.

### Before/after comparison

A temporary test, never committed, ran four scenes:

- a fast, a slow and a turned heavy box into a wall;
- two walls pressed by six bodies under gravity.

It dumped the Debug form of `Pressed`, `Bounds` and `BoundAccount` every tick, around `release`.
The test ran on main (84baf484) and on the lane. The files were identical: 1084 lines, sha1
`6a17e527`, with 130 ticks of bounded groups and two owners pressed in one tick.

## Unit counts per tick (two local drives, lane binary)

The drives are `scripts/aws/drive_price.py local`. Both were VALID with no panic in the server or
either client. The drives were run on the lane only, because main has no unit counter. Their
timings are not read.

| Count | house-and-hall (341 ticks with units of 1902) | junction-and-house-rubble (1512 of 1771) |
|---|---|---|
| Units: mean / p50 / p95 / max | 242 / 210 / 514 / 707 | 307 / 329 / 444 / 601 |
| Units per owner: mean / p50 / p95 / max | 160 / 106 / 497 / 503 | 172 / 169 / 266 / 301 |
| Largest owner's units: mean / p50 / p95 / max | 220 / 183 / 503 / 665 | 219 / 247 / 288 / 514 |
| Largest owner's share of a tick's units: mean | 0.90 | 0.73 |
| Owners per tick: mean (max) | 1.6 (2) | 1.8 (2) |
| Fewest units in a tick with units | 3 | 14 |

With `CLAIM = 1` and two workers, a tick of a few hundred units costs a few hundred atomic
increments. This is DERIVED, not timed.

On per-owner tasks, one owner would carry 0.73 to 0.90 of the work. A per-owner split could not
have balanced it.

Solve counters over the same drives, as observations:

| Counter | house-and-hall | junction rubble |
|---|---|---|
| `factor_ops`, sum | 677,010,347, over 238 ticks | 517,626,439, over 1115 ticks |
| `same_graph_rebuilds` | 5 | 16 |
| `factor_attempts` | 12,199 | 50,853 |
| `factor_new_calls` | 989 | 3,777 |

## Backlog rows naming files this lane edits, kept

The lane changes no law. Each row below names a law or an owner choice, not the split.

| Row | Why it stays |
|---|---|
| destruction-05 (`bounded.rs::Owners`) | A base-truths question about placed owners. |
| destruction-11 (`bounded.rs::settle`) | Standing cells return work. Its cause has not been found. |
| destruction-16 (`bounded.rs::release`) | Serial departures in `release`, a different stage. |
| destruction-17 (`bounded.rs::Point`) | Friction's work has no owner. This is a missing law. |
| destruction-28 (`bounded.rs::pushes`) | Pricing along travel whatever the speed. An observation of the law. |
| destruction-35 (`bounded.rs::cut`) | An invalid state that can be represented, in `cut`, which is untouched. |
| destruction-02, 47, 49 (`parts.rs`) | Missing truths in the solve. This lane only counts there. |
| destruction-40 (`ram.rs`) | `ram.rs` is unedited. |

## Unverified

- **The hosted price.** The design's check of seam CPU over wall at 1.75 or more is not measured,
  and the overhead of a dispatch on a tick of few units is not timed. Both are the orchestrator's
  to price on the host.
- **The cost of the graph comparison on recorded runs.** `same_graph_rebuilds` costs one `Graph`
  equality per rebuild, but only while a recorder is mounted (the loadtest and the hosted profile
  are recorded). Its size is not timed.
- **Unit counts on the host.** They are read from local drives only. The host's pressing should
  match, since the same scripted drives run there, but that is not checked.
