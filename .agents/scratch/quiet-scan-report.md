# Quiet scan: the deposits system reads each owner's row alone

Subject: the game's building-destruction model, game state only. Class: exact, no behaviour change.
Lane commit: "Deposits: the every-tick scan reads each owner's need and last spin inline, and a busy
tick builds no frame map". Design input: `frozen-piece-cost-design-2026-12-02.md`, the amendment
"After the hosted stage rows and a code reader".

## What changed

An owner's assessment now travels in `Assessed`, which holds the assessment together with whether
it needs a tick and the spin its laws last ran at. `Breakage` holds its `Live` inline instead of
boxed, so `apply_deposits` picks the owners whose laws run from each row (that flag, the row's
`Rotation`, the row's `AngularVelocity`) with no pointer chase and no entity get. The quiet early-out
and the needs loop after intake are now one pass, the frame map over every owner is gone, and a
moving group's body is read and pushed through the owners' own query.

## Where the fact lives and who writes it

- **`Assessed`** (private module `assessed` in `construction::breakage`) is the type of
  `Live::assessment`. Its fields `needs: bool` and `spin: Vec3` are private.
  - `Assessed::new` sets `needs` from the assessment it wraps, and `spin` to zero.
  - `Assessed::advance` is the only path that changes the wrapped assessment: `Arc::make_mut` is
    inside it, and `Deref` hands everyone else a read-only `&Assessment`. It writes both fields from
    the result.
  - So the copy cannot go stale outside that module. `Clone` copies all three fields together, and
    a `Live` that is replaced whole (`group`, `from_shared`) carries a fresh `Assessed`.
- **The spin has one owner.** `Assessment::last_spin` and `Assessment::spin_changed` are removed from
  `fracture::parts`, so the spin now lives only in `Assessed`.
- **Where the row lives.** `Live` sits inline in `Breakage`, the owner's component in table storage.
- **What the scan reads besides the memo:**
  - the world spin, from the owner row's own `Forces`;
  - the rotation, from the row's own `Rotation`.

  The old scan fetched the same two values through `bodies.get(root)`. `bodies` is now
  `Without<Breakage>`, so the two queries are disjoint by type, and `moving_near` no longer needs its
  `!constructions.contains` check.
- **Row size** (MEASURED with `size_of`, using a temporary test that has been removed):
  `Breakage` is 424 B, `Live` 400 B, `Assessed` 24 B and `Assessment` 680 B.
  - DERIVED: the old boxed `Breakage` was 424 − 400 + 8 = 32 B.
  - A spawn or an archetype move (for example the insert of `Frozen`) now copies 392 B more per owner.
    This is paid per event, not per tick.

## All-owner passes in `apply_deposits` and their fate

1. **The early-out scan** runs every tick over every owner. It stays one pass over every owner,
   because the verdict needs every row, but it now reads inline row data only. Pass 4 is fused into
   it.
2. **The frame map** was built on every tick that is not quiet, over every owner, inside an `Intake`
   bracket. It is deleted. Frames are now built only where an owner is read:
   - `take_lines` builds them for the owners its lines cross;
   - `owner_geometry` builds one per visit;
   - a moving group's surviving field blows are turned into world terms in `evaluate_owner`, from the
     pose its laws ran in. That pose is bit-equal to the map's, because nothing moves an owner between
     the top of the system and its law run.
3. **`owner_geometry`'s `par_iter`** runs over every owner, on ticks that carry a ray or blast
   deposit. **Left.** It tests each ray against every owner's bounds.
   - Skipping owners would need a spatial prefilter proved at least as conservative as `Frame`'s
     ball test. This lane did not build one.
   - The pass runs only on ticks with such a deposit, never on quiet frozen-rubble ticks.
   - It is unpriced. On those ticks it now builds the same N frames the map built.
4. **The needs loop after intake** ran on every tick that is not quiet, over every owner, with two
   gets per piece. It is deleted and fused into pass 1.
   - This is exact because intake writes no owner's assessment, rotation or angular velocity:
     `moving_near` admits no owner, and that is now enforced by the query's type.
   - So the set read before intake is the set read after it. The oracle below asserted this on every
     tick.

The rest of the system visits only the owners in that set (the law run, `par_iter_many_unique_mut`)
or this tick's effects (the commit loop).

The other systems in the phase's bracket, listed by the design amendment, are untouched. Among them
are the run condition `any_match_filter::<Changed<Breakage>>` (one tick read per owner) and
`debris::retire_below_floor`.

Change detection is unchanged: `Breakage` is mutably dereferenced at the same sites as before, the
scan and intake use read-only access, and the commit loop takes only the body from `get_mut`.

## Same-world proof

Method: unmodified main (99de116b0) and the lane, built with the same command (`dev`,
`--features dev_ui,bitprobe`), driven locally by `drive_price.py local`. Rows were paired by tick,
and every field except timings (`*_us`, `dt_s`, `elapsed_s`, `phases_*`, `stages_cpu_us`) was
compared.

| Drive | main rows | lane rows | compared | rows that differ | the field that differs |
|---|---|---|---|---|---|
| `e1-fell-6.json` | 4,456 | 4,372 | 4,372 | 2,327 | `work.process_cpu_reads`: −2 |
| `house-and-hall.json` | 2,006 | 1,973 | 1,973 | 1,460 | `work.process_cpu_reads`: −2 |

All counts are MEASURED. **Every other non-timing field is equal on every compared row.**

- **Why `process_cpu_reads` moves.** It is an instrument count. Each differing row is a tick that is
  not quiet: the oracle run counted 2,327 such ticks on e1 (MEASURED). On those ticks the deleted
  frame map's `Intake` bracket no longer opens and closes, and each of those two steps read the
  process clock.
- **End-of-run targets.**
  - On e1 the end-of-run targets are equal.
  - On house-and-hall, each run's final target line falls at a different tick (main recorded 33
    more rows), so `house_0046` reads 43 awake and 260 frozen on main against 45 and 258 on the lane.
  - The drives' own summaries match on both runs: peak 311 awake, 494 live and frozen, 53 live and
    441 frozen at the end, and 412 and 293 chunks fallen (MEASURED).
- **The assert build** (below) against main on e1: 4,456 rows compared, with the same single field
  differing on 2,327 rows (MEASURED).
- **Not exercised by either drive:** the ray and blast branch (pass 3). The one deposit tick on e1
  built 6 frames, all of them in `take_lines`. That branch is covered by the unchanged construction
  unit tests that deposit rays and blasts.

### The temporary oracle

The oracle was built uncommitted, ran one e1-fell-6 drive, and was then removed with
`git restore`. It temporarily restored `Assessment::last_spin`, computed the old predicate verbatim
through the old entity gets, and asserted the following on every run of the system:

- the set of owners whose laws run equals the old predicate's set;
- the quiet verdict is the same;
- `Assessed::needs_tick` equals `Assessment::needs_tick` for every owner;
- `Assessed`'s spin equals the old `last_spin`, bit for bit, for every owner;
- the old needs loop after intake, recomputed with `Frame::new`, gives the same set as the new scan.

Result: **5,035 system runs, 0 assertions failed** (MEASURED). The run count exceeds the row count
because the system also runs before recording starts.

## Counts before and after

All counts come from the oracle run on e1-fell-6 and are MEASURED. "Gets" means entity `get` calls,
which are the body and the computed centre of mass of each piece. "Old" counts what main's code does
on the same tick.

| Tick | owners (placed + pieces, frozen) | old visits | old gets | old frames | new visits | new gets | new frames |
|---|---|---|---|---|---|---|---|
| quiet, end of the drive | 1,684 (717 + 967, 967 frozen) | 1,684 | 1,934 | 0 | 1,684 | 0 | 0 |
| not quiet (tick 2815, 2 owners need laws) | 1,684 (717 + 967, 967 frozen) | 1,683 + 1,684 | 1,932 + 1,934 | 1,684 | 1,684 | 0 | 0 |
| the felling deposit (tick 489) | 717 (717 + 0) | 0 + 717 | 0 | 717 | 717 | 0 | 6 |

Totals over the drive:

- **2,708 quiet ticks.** Visits are 4,087,409 both before and after. Gets fall from 4,291,546 to 0.
- **2,327 ticks that are not quiet.**
  - Before: the old code visited 1,671,034 owners in its short-circuiting early-out and 3,881,832 in
    its needs loop, made 4,433,324 gets, and built 3,881,832 map frames.
  - After: 3,881,832 visits, 0 gets and 6 frames.
- **What the visit counts leave out.** A quiet tick's visit count is unchanged, because the verdict
  needs every row. What each visit costs changes:
  - before: two dependent heap reads (the boxed `Live`, then the shared `Assessment`), plus two gets
    for each piece;
  - after: one read of a 24 B field inside the row, plus the row's `Rotation` and `AngularVelocity`
    for a piece.

  This is DERIVED from the code.

On the law path, a moving owner whose laws run now makes one get (its centre of mass) instead of
two. This is DERIVED.

## Mutants

The test is `construction::breakage::tests::the_deposits_scan_runs_exactly_the_laws_an_owner_needs`.

- **Invariant:** an owner whose laws need a tick, or a moving group whose spin in its own frame
  differs from the spin its laws last ran at, is never skipped, frozen groups included; a group at
  rest at its last spin is skipped.
- **Who relies on it:** the structure check, because a turning group's loads follow its spin, and
  settled rubble's tick.
- **Fixture:** the column construction with one free chunk spawned as a piece. The spin of 2 rad/s
  about Z and the turn of π/2 about X are fixture data.

Each mutant was rebuilt and only this test was run. Every one turned the test red:

| Mutant | Assertion turned red |
|---|---|
| `needs` not refreshed after a law run | "every owner rests" (1 against 0) |
| `needs` refreshed before the law run | "every owner rests" (1 against 0) |
| `spin` not stored after a law run | "the spin they last ran at" (1 against 0) |
| spin compared in the world frame (`construction_spin` dropped) | "a spin read in the group's frame" (0 against 1) |
| frozen groups skipped by the scan | "a frozen group's zeroed spin" (0 against 1) |
| a group's spin ignored (`piece.is_some() && false`) | "a spin its laws have not run at" (0 against 1) |

## Readers' tests

Gates:

- `cargo fmt --all --check`: clean.
- CI clippy (`--workspace --all-targets --features dev_ui,bitprobe -D warnings`): clean.
- `check --no-default-features --bin overmatch-server`: clean, apart from two pre-existing
  warnings listed below.

Targeted tests: **407 passed, 1 ignored** (a measurement bed). They cover:

- the edited modules: `construction::` (breakage 77, fracture 88, view 27, attachments 8, the
  module's own 10, hulls 1) and `debris::` (freeze 15, crumble 8, the module's own 8);
- the readers of `Breakage`, `Live` or `needs_tick`: `net::construction` (16), `net::ram` (9),
  `net::server_stats` (15), `net::loadtest` (5), `net::he_stress` (3), `net::world_reset` (3),
  `sandbox::wall` (17), `track::view` (17), `scatter` (11), `vfx::scatter_hit` (2), `dev_capture`
  (44), and `headless_test::shipped_map_constructions_use_complete_common_spawn_state`;
- `net::protocol` (17): no replicated type changed, and `WIRE_TYPE_DEFS` is untouched;
- the tree guards `tests::doc_citations` (3) and `tests::flow_boundary` (2).

`tests::ui_ascii` was not run, because no rendered string changed.

`headless_test::frozen_rubble` and the rubble-climb probes read `Breakage` but are `#[ignore]` beds.
They compile under clippy's `--all-targets`.

## What the hosted price should read

What to read in the capacity rows' quiet windows:

- **`construction_ecs_us` per frozen piece.** It was 0.175 µs before (MEASURED,
  `capacity-runs-2026-12-01.md`) and should fall. This lane predicts no number: this Mac is not the
  host.
- **`assessed_owners` and every count of law work.** These should not move.
- **On ticks that are not quiet:**
  - `intake_us` no longer contains the frame map;
  - `process_cpu_reads` drops by 2 per tick.

The other stages of the growth (`physics_prepare_us`, `physics_step_us`, and the rest) are out of
this lane's reach.

## Pre-existing findings met and left

- **error-handling.** `apply_deposits` reads its tick with
  `p.clock.as_deref().map_or(0, |clock| clock.0.raw())`. A missing `ShotClock` becomes tick 0
  unseen, unless that absence is a named state (a sandbox without a clock), and nothing beside it
  names one.
- **parallel-work.** The scan is a serial pass over every owner. Each visit is now a row read, but
  whether a `par_iter` would beat it on the two-core host is unmeasured.
- **parallel-work, efficiency.** `owner_geometry` visits every owner on each ray or blast deposit
  (pass 3 above). Unpriced.
- **brevity.** `owner_motion` takes `root` only for the centre-of-mass get. It runs once per moving
  owner whose laws run.
- **Server check warnings.** The `--no-default-features` server check warns twice about dead code in
  `tank::model` (`Weapon::report_clips` and `EngineSound`'s fields). Unrelated to this lane.
- **Backlog rows that name files this lane edits.** destruction-02, -04, -05, -07, -10, -11, -14,
  -16, -17, -26, -28, -35, -42, -47 and -49 are left open, because this lane promises no behaviour
  change. destruction-14 still holds: a piece's `Live`, now inline, still carries the owner-only
  work vector.

## What could not be determined

- **The hosted effect on `construction_ecs_us`.** Wall-clock timings on this Mac are not results.
- **The cache trade.** A 24 B read at a 424 B stride, against a 32 B row followed by two dependent
  heap reads, is DERIVED to be cheaper, but this is unmeasured on the host.
- **The cost of the larger row on spawns and archetype moves.** Per event, unmeasured. e1-fell-6
  froze 967 pieces over its whole run (MEASURED), against 1,934 gets per quiet tick before.
- **The ray and blast branch under a drive.** Neither prescribed drive deposits a ray or a blast.
