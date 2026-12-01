# Seam split: report (game state only)

This lane covers the building model's seam pricing: the gather, the split into (block, push)
units, and a structure-solve counter. It follows the brief `.agents/scratch/seam-cost-build/lane2.md`
and the design `destruction-law-cost-design-2026-12-01.md`, Plan item 2 with the Lane 2 amendments.
One review round followed.

## Status

The work is done on `lane/agent-a0a171d91e3e87b26` and nothing is pushed. It holds:

- `22e31bc6`: the split.
- `8b46613f`: the first report.
- `79e4e4c3`: the review round.
- `2bc30f39`: main merged in, at `14dbbc36` (seam pricing by force first). The merge had no
  conflicts.

Proof on the merged tree, all green:

- `cargo fmt --all --check`;
- CI clippy;
- the targeted tests (`construction`, `debris`, `avian_ext::reaction_bound`, `track`, `cost`,
  `net::ram`, `tests::avian_reaction_bound`): 821 passed, 0 failed, 18 ignored;
- `check --no-default-features --bin overmatch-server`;
- the full lib suite: 2902 passed, 0 failed, 53 ignored.

Before the review round, a one-off comparison ran outside the suite. The stage's writes (`Pressed`,
`Bounds`, `BoundAccount`) were byte-identical to main's over 360 ticks.

## What was built

1. **Gather on touching pairs.** See `bounded.rs::BoundContacts::gather`. Its doc states why the
   touches are the same, bit for bit. Two further sources were checked beyond the narrow phase
   and the contact reduction that doc names:
   - the fork's `ContactGraph::iter_active_touching` (`contact_graph.rs:353`) filters
     `iter_active()` on that same flag;
   - `avian_ext::solid_ground` only clears manifolds.

   This closes the original destruction-07. Its narrowed successor is below.
2. **Pricing split into (block, push) units.** See `bounded.rs::bound` (the split and its
   order), `Prefix` and `Prefix::run` (the per-owner prefix), `claimed` (the cursor, and the
   floor below which units are priced inline), `CLAIM` and `PARALLEL_UNITS` (the two
   `Resolution`s).
   - Deleted: `in_shares`, `SHARE_POINTS`, `SHARES_PER_WORKER`, `PricedBlock`, `Priced` and
     `Pricing` (now the free function `pressing`).
   - A unit cannot read another owner's preload early. Units are built only from the finished
     prefixes, which borrow their owners, so that mutant cannot be written: the borrow checker
     rejects it.
3. **Structure-solve counter.** `factor_ops` counts the operations of factorizations that pass,
   on `FactorPattern::refactor`'s success path. `seam_units` counts a tick's units. The
   orchestrator removed `same_graph_rebuilds` (with its graph comparison), `seam_owners`,
   `seam_owner_units_most` and `Stages::most`. Every hosted server mounts the recorder
   (`backend/src/config.ts:252` sets `OVERMATCH_SERVER_STATS_S`). So a counter's work is paid on
   the players' server, not only on profiled runs. The first report said otherwise, and was
   wrong.

### The floor, `PARALLEL_UNITS = 16`

The arithmetic is checked: 2 × 50 µs / 6.3 µs = 15.9, which rounds up to 16. The inputs:

- **A unit costs 6.3 to 9.7 µs.** DERIVED: the hosted seam pricing takes 2.83 to 2.92 CPU ms a
  tick in the junction rubble (`hosted-profile-32hz-2026-12-01.md`, every tick from 9 to 30 s).
  Spread over the local junction drive's 300 to 450 units a tick (mean to p95), that is
  2.83 / 450 to 2.92 / 300.
- **A wake-up costs 9 to 10 µs.** MEASURED, `sched-batch-measure-2026-12-01.md`: main's wait
  after its own sleeps, 2.26 ms over 243 wake-ups.
- **Scopes at one site recur 20 to 50 µs apart.** MEASURED, same document.

That doc does not measure that a region whose halves are under 50 µs fails to pay. The floor
*takes* each worker's half outlasting 50 µs as the point where a region pays. The comment says so,
and labels the floor DERIVED, hosted not measured.

Below the floor, the same `work` closure runs inline. In the local drives the units per tick ran
from 3 to 707. So both arms run in play.

## Deviations

- **`src/net/ram.rs` is unchanged.** Its rows serialize every counter by name.
- **"Rebuilds whose graph equals the last one" is not built.** The orchestrator removed it (above).
- **Block finding and the gather stay serial.**
  - Block finding is a phase of the owner's prefix. A body's units are its blocks' pushes, so they
    cannot join the one unit list. Splitting it would take a second region per tick, which is not
    trivial.
  - The reason and the bound are at each site: `Prefix::run` and `BoundContacts::gather`.
  - The narrowed row destruction-07 (in `.agents/lenses/backlog.md`, where the original sat)
    tracks the prefix's and the gather's hosted wall time, and `PARALLEL_OWNERS`, which is again
    labelled not measured.

## Tests

Each mutant was flipped locally and seen red, then restored.

| Test | Invariant | Mutant seen red |
|---|---|---|
| `bounded::tests::claimed_units_come_back_in_their_order_on_any_pool` | `claimed` returns results in unit order. The fixture is `(9 * CLAIM).max(PARALLEL_UNITS)` units on pools of 1, 2 and 4. A claim's last unit waits for the next claim's first. | Commit in claim order, with 16 units: `left: [0, 2, 4, …, 14, 1, 3, …, 15]` on 2 threads |
| `bounded::tests::the_seam_writes_the_same_on_any_pool` | `Pressed` and `Bounds` are bit-identical on pools of 1, 2 and 4. Asserted on the fixture: two owners, a body on two blocks, a block giving along two pushes, and at least `PARALLEL_UNITS` units read from `seam_units`. | Commit in claim order |
| `bounded::tests::each_written_block_holds_the_gives_of_its_own_cells` (new) | Each written give equals what its block's own cells give along its push, re-priced through the current `Standing::give_along`. | The unit list walking a body's blocks in reverse. Red on both the pre-merge and the merged tree; the pool test stays green under this mutant. |
| `bounded::tests::the_gather_meets_every_touch_walking_every_active_pair_meets` | `gather` equals `meet` over every active pair. The fixture holds an active pair that does not touch. | Gather `.skip(1)` |
| `parts::tests::factor_counts_include_failure_and_distinguish_reused_ordering` (extended) | `factor_ops` is three passing factorizations' operations; a failing one adds nothing. | Failed operations counted: 632 against 483 |

The `pressed_walls` fixture gained a sixth body so that its units (at least 16) open a region.
`a_split_returns_every_result_in_order` went with `in_shares`.

## Unit counts per tick (two local drives, lane build before the review round)

Both drives were VALID with no panic. The counts come from counters since removed. Their timings
are not read.

| Count | house-and-hall (341 ticks with units of 1902) | junction rubble (1512 of 1771) |
|---|---|---|
| Units: mean / p50 / p95 / max | 242 / 210 / 514 / 707 | 307 / 329 / 444 / 601 |
| Units per owner: mean | 160 | 172 |
| Largest owner's units: mean / max | 220 / 665 | 219 / 514 |
| Largest owner's share of a tick's units: mean | 0.90 | 0.73 |
| Fewest units in a tick with units | 3 | 14 |

## Backlog rows naming files this lane edits, kept

| Row | Why it stays |
|---|---|
| destruction-05, 11, 17, 28, 35 (`bounded.rs`) | Laws or invalid states this lane does not change. |
| destruction-16 (`bounded.rs::release`) | Serial departures in `release`, a different stage. |
| destruction-07 (`bounded.rs::bound`), narrowed | The prefix's and the gather's serial parts, unpriced on the host. |
| destruction-02, 47, 49 (`parts.rs`) | Missing truths in the solve. This lane only counts there. |

## Unverified

- **The floor's premise.** That 50 µs a half is where a region pays is not measured, and neither
  is the host's dispatch cost at the floor.
- **The design's host check.** Seam CPU over wall of 1.75 or more is not measured.
- **The serial parts.** The prefix's and the gather's wall time on the host (destruction-07).
- **Unit counts on the host.** They are local only.
