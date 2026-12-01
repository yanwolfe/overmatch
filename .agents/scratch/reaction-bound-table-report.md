# Reaction bound by index: lane report (2026-12-01)

Game state only: the building model's bounded contact (`src/avian_ext/reaction_bound.rs`), where
a block of standing cells returns no more than its bonds and gives when the bodies on it have
done its bonds' work. Brief: `.agents/scratch/reaction-bound-table/prompt.md`; design and review:
`.agents/scratch/idle-core-design-2026-12-01.md`, "Lane B".

## What changed

- **Points held by index** (`Located`, `Bounds::members`, `Bounds::budgeted`, `Bounds::places`;
  their docs say how). `account`, `deal`, `read_bounds` and `Bounds::returned` make no map
  lookup; `locate` makes one per prepared constraint once a step, on the pool, as main's did; the
  naming calls and the per-point reader `Bounds::work` make one per point. Same law, same arithmetic, same order of every sum and every `min`.
- **Where the table is built: a decision against the brief's letter.** The brief puts the table in
  `locate`; it is built while naming instead, and `locate` keeps finding each read manifold's
  slot. A point's record is reached through its manifold at use, so no record position is copied:
  a table built in `locate` would copy them, and a later growth of a manifold would leave the
  copies stale with no failure. Naming a budget's point also takes one lookup where main took two.
- **A slot holds through the step** (`PREPARED` says why, with the vendor lines). Checked: every
  writer of the constraints after `locate` edits them in place: the solver's passes, warm start,
  restitution and impulse storage, and the game's `track::stop_contacts::prepare_belt_surfaces`
  (in `SolverSystems::PreSubstep`). `compliance::apply_laws` runs before `locate`, and
  `contact_transfer` only reads. `ConstraintGraph::clear` has no caller in the fork.
- **Two budgets on one body**, and **the serial reasons**: the docs of `locate`, `account` and
  `deal`. A body pressing several blocks holds a budget for each (`breakage::bounded::bound`).

## Fix rounds after the lenses

- The serial reasons are stated per system, in the docs of `account` and `deal`. **`deal` is
  bound by neither of `account`'s**; destruction-13 restored, narrowed to `deal`.
- **Naming after `locate`** panics (`Phase`). Checked: the one shipped namer,
  `breakage::bounded::bound_contacts`, runs before `PrepareContactConstraints` and `locate` after
  it; the guard tests' namer runs before the solver. No legitimate late namer exists.
- **`Phase` against the flags it replaces**, for the same bounds: `(opened, dealt)` read
  `(false, false)` before a step's first `account`, `(true, false)` between it and the first
  `deal`, `(true, true)` after; those are `Naming` or `Located`, then `Opened`, then `Dealt`.
  `(false, true)` is unreachable: `account` precedes `deal` in every substep. `account` and `deal`
  match the phase exhaustively and panic on the orders the schedule never makes. One move: `deal`
  marks the substep dealt before it returns on a step that read nothing, where the flag stayed
  unset; that step has no budget for `account` to count and nothing to deal, so no value changes.
- `Bounds::budget` takes an iterator, and `breakage::bounded::bound` no longer collects a `Vec`:
  `budget`'s loop and its callers' point order are unchanged.
- The token a budget's point carries is checked to fit under `u32::MAX`, which names no limiter.
  The asserts on a point print its contact.
- **`Bounds::impulse` is deleted.** No shipped code reads a point's own impulse: the work account
  (`breakage::bounded::settle`) reads every point on a standing cell through `Bounds::work`, in a
  budget or not, and a block's returned impulse through `Bounds::returned`. The guard test of a
  lone point now witnesses `work` for a point in no budget beside budgeted points of its manifold
  (`a_point_read_in_no_budget_reads_no_work`); the test that read per-point impulses reads each
  point's own group through `Bounds::returned`. Backlog destruction-52 is deleted.
- Editing `breakage/bounded.rs` meets destruction-05, -07, -16, -28 and -35, and editing
  `src/tests/avian_reaction_bound.rs` meets destruction-22 (waits on destruction-21's law) and
  sim-step-04 (a rounding bound or a law). They are left, as a change that promises the same
  bounds.

## Counts (counted, not timed)

A one-off probe (deleted) counted, per call: `HashMap` lookups, heap allocations on the calling
thread (a counting global allocator), and what each call walked. Dev builds, local drives through
`scripts/aws/drive_price.py local`. A step at 32 Hz has 6 calls of `deal`, 7 of `account` and 1 of
`locate`. Junction: main's run 2 against the table's A/B run, the same trajectory (below), 1,536
steps with bounds at the counter's last write. Hall: main's run 1 against the table's run 1, 320
steps with bounds. Mean / max per call.

| per call | junction, main | junction, table | hall, main | hall, table |
|---|---|---|---|---|
| `deal`: lookups | 9,765 / 30,970 | 0 / 0 | 11,943 / 38,696 | 0 / 0 |
| `deal`: allocations | 0.0 / 2 | 0.0 / 2 | 0.0 / 2 | 0.0 / 2 |
| `deal`: groups / members walked | 288 / 4,882 (max 548 / 15,485) | same | 227 / 5,972 (max 618 / 19,348) | same |
| `deal`: constraint points / records walked | 1,358 / 741 (max 2,790 / 1,395) | same | 1,079 / 588 (max 3,384 / 1,692) | same |
| `account`: lookups | 740 / 1,395 | 0 / 0 | 588 / 1,691 | 0 / 0 |
| `account`: allocations | 0.0 / 3 | 0.0 / 3 * | 0.0 / 3 | 0.0 / 3 |
| `account`: budgets / points walked | 67 / 740 (max 164 / 1,395) | same | 54 / 588 (max 168 / 1,691) | same |
| `locate` (a step): lookups on its thread | 740 / 1,395 | 0 / 0 | 588 / 1,691 | 0 / 0 |
| `locate`: constraints scanned, one lookup each on the pool | 1,962 / 2,870 | same | 806 / 1,483 | same |
| `locate`: allocations on its thread | 37.3 / 100 | 37.8 / 98 * | 38.0 / 84 | 37.1 / 84 |

\* From an earlier junction run of the table (960 steps): the A/B run's comparison allocates
inside the calls. What the counts say:

- The per-call cost the table could remove was lookups: two per group member a `deal` (members
  outnumber records about 6.6 to 1 in the junction and 10.2 to 1 in the hall: a point sits in many
  groups) and one per budget point an `account`, about 64,500 a step in the junction and 76,400 in
  the hall (DERIVED from the means). All are gone.
- Allocations were never per call: the substep systems' scratch vectors are `Local`s that grow
  a few times in a run and are reused (max 2 or 3 in a call, mean 0.0). The table changes
  nothing there.
- Points walked do not change. Each `deal` still reads every member's constraint point (its
  impulse and whether the last solve held it at its bound) and walks every read manifold's
  points twice; each `account` reads every budget point's bodies. That walk is what is left.

## Sameness, once

Two proofs, both on the two local drives (`junction-and-house-rubble`, `house-and-hall`), with the
dump and the comparison deleted afterwards.

1. **Main's code and the table's on the same state, every call.** A one-off build carried main's
   module unchanged as plain functions. Before each call of `locate`, `deal`, `account` and
   `read_bounds`, it ran main's function on a copy of main's store mirroring the table's, kept the
   result, restored the constraint graph and the bodies' scratch, ran the table's function, and
   compared bit for bit: every record (bound, returned, work, budgeted), every constraint point's
   normal part (impulse, total, bound, token, limit state, held, effective mass), every body's
   `limit_scratch`, every slot, both flags and every group's `returned` (main's by lookup). The
   writers' calls were replayed on a shadow of main's store and compared with the table's at each
   `locate` (naming). Differences: none. Junction: 8,988 `deal`, 13,139 `account`, 1,498 `locate`,
   1,498 naming and 1,877 `read_bounds` calls compared. Hall: 2,046, 14,238, 341, 341 and 2,034.
2. **Dumps between runs.** Each run dumped, every call, every record's bound, returned and work,
   every read manifold's constraint points, every group's `returned`, and (after `account`) the
   `limit_scratch` of every body the read constraints name, by solver body index, as bytes (whole
   up to 512 MB, and every call as a digest).
   - Junction: main's two runs and the table's A/B run are byte-identical: the 512 MB dumps, and
     all 21,588 call digests over 1,542 steps.
   - Hall: main's two runs are byte-identical, and so are the table's two. Between main and the
     table, 4,165 of the 4,774 calls are byte-identical. In the other 609, all `account` dumps,
     everything before the scratch is identical (every bound, returned, work and constraint point),
     and the scratch holds the same values under other solver body indices: the runs placed the
     bodies differently in Avian's `SolverBodies`. An earlier junction run of the table shows the
     same against main's (12,936 calls identical, 574 the same under other indices, none
     otherwise), while its A/B run placed them as main's did. Nothing in this module assigns solver
     body indices, and comparison (1) checks every body's scratch on the same state.

## Tests

Mutants seen red, each against the test whose doc names it (`avian_ext::reaction_bound::tests`):

- `each_group_and_budget_holds_the_points_its_writer_named`: a group's range counted from after
  its points; a budget's range counted in the members' list; a budget's range counted from the
  start.
- `a_slot_the_graph_no_longer_holds_is_a_bug`: an unresolved slot read as no constraint.
- `a_point_named_after_locate_is_a_bug`: `locate` setting its phase only once it has points.
- `tests::avian_reaction_bound::a_point_read_in_no_budget_reads_no_work`: a point's share of
  its budget's count given to its manifold's first record. `Bounds::read` registering nothing
  survives this fixture: the budget's points grow the manifold over the points read alone.
- A point in two groups taking the lesser bound in either order is already witnessed by
  `tests::avian_reaction_bound::a_point_in_two_groups_returns_the_lesser_deal`. No test is left
  behind for sameness.

Gates of the last commit: the readers' tests (`avian_ext::reaction_bound`,
`tests::avian_reaction_bound`, `construction::breakage`, `track`, `debris`) 610 passed, 16
ignored; CI clippy, `cargo fmt --all --check` and the server's no-default-features check clean.
The whole library suite last ran on the first commit: 2,911 passed, 0 failed, 53 ignored.

## Backlog

- Met and left, as a change that promises the same bounds: destruction-11, -17, -19, -20 and -21
  (each changes what the count or the bounds are), and the rows the fix rounds list above.

## Unverified

- The hosted price. The design expects the table to save 0.2 to 0.7 ms of the junction tick
  (DERIVED, `.agents/scratch/idle-core-design-2026-12-01.md`); no local or hosted time is quoted
  here, and none was taken.
