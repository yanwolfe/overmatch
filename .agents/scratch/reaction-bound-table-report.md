# Reaction bound by index: lane report (2026-12-01)

Game state only: the building model's bounded contact (`src/avian_ext/reaction_bound.rs`), where
a block of standing cells returns no more than its bonds and gives when the bodies on it have
done its bonds' work. Brief: `.agents/scratch/reaction-bound-table/prompt.md`; design and review:
`.agents/scratch/idle-core-design-2026-12-01.md`, "Lane B".

## What changed

- **Points held by index.** Each named point is a `Located`: the place of its manifold in a
  dense list of the step's read manifolds, and its point there. Groups and budgets hold
  contiguous ranges into two flat per-step lists (`Bounds::members` with their leans,
  `Bounds::budgeted`), in naming order. One `HashMap` (`places`: contact pair and manifold to
  place) is used only while naming and by the per-point readers (`Bounds::work`, and
  `Bounds::impulse`, now `#[cfg(test)]` because its one shipped reader was `returned`). `locate`,
  `account`, `deal`, `read_bounds` and `Bounds::returned` reach every constraint and record by
  index: no `HashMap` lookup, no entity lookup, no allocation per call. Same law, same arithmetic,
  same order of every sum and every `min`.
- **Where the table is built: a decision against the brief's letter.** The brief puts the table in
  `locate`. It is built while naming instead (`Bounds::group`, `Bounds::budget`), and `locate` keeps
  doing what it did: it finds each read manifold's constraint slot once a step. Why: a manifold's
  place never moves within a step (the list is only appended to until `clear_bounds`), and a
  point's record is read through its manifold at use (`first + point`), so no slot or record
  position is ever copied. A table built in `locate` would copy record positions, and a `read`
  after `locate` that grows a manifold moves its records, leaving the copies stale with no failure.
  Building at naming also halves the naming lookups of a budget's point (two to one).
- **What keeps a slot valid through the step** (`PREPARED`, at `Manifold::constraint`): Avian
  clears and pushes contact constraints only in `prepare_contact_constraints`
  (`vendor/avian3d-0.8.0-overmatch/src/dynamics/solver/plugin.rs:662-750`), before `locate`; every
  later writer in the step edits them in place (the solve and relax passes, warm start,
  restitution and impulse storage; the game's `compliance::apply_laws`, `track::stop_contacts`,
  `contact_transfer`). `ConstraintGraph::clear` has no caller in the fork; manifold handles that
  change in the step (`apply_contact_status_changes`, sleeping) do not touch the constraint
  vectors. A slot that does not resolve panics with that reason where today's indexing panicked.
- **Two budgets on one body.** `locate` appends each budget's cell to its body's `limit_scratch` in
  naming order, so each budget has its own cell; `account` commits only to its own, so two
  budgets of one body commit in either order. Stated at both sites.
- **The serial reason** (doc of `account`, which `deal` points to) is restated from the hosted
  price: the module took 1.16 to 1.31 ms of the junction tick on the two-core host (MEASURED,
  `.agents/scratch/hosted-profile-32hz-2026-12-01.md`), at most about 0.1 ms a call over its 13
  calls a step (DERIVED); the review found regions of that size do not pay for a wake there. The
  stale 0.7 ms figure is gone. No parallel region, no new system, no new number.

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

- `avian_ext::reaction_bound::tests::each_group_and_budget_holds_the_points_its_writer_named`:
  groups and budgets interleaved, a point in two groups, and a growth that moves a manifold's
  records; each record returns a distinct power of two. Mutants seen red: a group's range counted
  from after its points; a budget's range counted in the members' list.
- `avian_ext::reaction_bound::tests::a_slot_the_graph_no_longer_holds_is_a_bug`: a slot the graph
  no longer holds panics with `PREPARED`. Mutant seen red: an unresolved slot read as no
  constraint.
- "A point in two groups takes the lesser bound whatever the order": already witnessed by
  `tests::avian_reaction_bound::a_point_in_two_groups_returns_the_lesser_deal`, whose two arms put
  the smaller group first and second. No test added for it.
- No test left behind for sameness.
- Readers (`avian_ext::reaction_bound`, `tests::avian_reaction_bound`, `construction::breakage`,
  `track`, `debris`): 609 passed, 16 ignored. The whole lib suite: 2,911 passed, 0 failed, 53
  ignored. CI clippy, `cargo fmt --all --check` and the server's no-default-features check are
  clean.

## Backlog

- Closed: destruction-13 (the hosted calls are measured and the serial reason states the wake it
  would have to beat).
- Met and left, as a change that promises the same bounds: destruction-11 (a hull's pose against
  its velocity under standing cells), -17 (friction's work), -19 (restitution's increment), -20 (a
  push through a light piece) and -21 (the floor's grain per substep). Each changes what the
  count or the bounds are, which this lane's bit-identity rules out.

## Unverified

- The hosted price. The design expects the table to save 0.2 to 0.7 ms of the junction tick
  (DERIVED, `.agents/scratch/idle-core-design-2026-12-01.md`); no local or hosted time is quoted
  here, and none was taken.
