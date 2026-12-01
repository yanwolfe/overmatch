# Quiet scan: the deposits system reads each owner's row alone

Subject: the game's building-destruction model, game state only. Class: exact, no behaviour change.
Design input: `frozen-piece-cost-design-2026-12-02.md`, the amendment "After the hosted stage rows
and a code reader".

## What changed

`Assessed` holds an owner's assessment beside whether it needs a tick and the spin its laws last
ran at, and `Breakage` holds its `Live` inline. `apply_deposits` therefore picks the owners whose
laws run from each row alone, in one pass that replaces the quiet early-out and the needs loop
after intake. The frame map over every owner is gone.

## Where the fact lives and who writes it

The fact lives in `Assessed`, in `construction::breakage`; its doc names the single writer,
`Assessed::advance`. `Assessment::last_spin` is removed, so the spin has one owner.

`group_spin` derives a moving group's spin in its frame for both the scan and the law run, so the
two stay bit-equal.

The owners' bodies (`Forces` with `RigidBody`) are read and pushed only through the owners' query.
`bodies` is `Without<Breakage>`.

**Row size.**

- MEASURED by a temporary `size_of` test on this Mac's build, since removed: `Breakage` 424 B,
  `Live` 400 B, `Assessed` 24 B.
- DERIVED: the boxed `Breakage` was 424 − 400 + 8 = 32 B, so each owner's row is 392 B larger
  (424 − 32).
- Where the larger row is paid: every archetype move copies it. The row moves on every sleep, wake,
  freeze and thaw, and this is unpriced on the host.
  - A sleep or a wake moves the row twice: once for `Sleeping`, then once for `SolverBodyIndex`,
    which the observers in the vendored `solver_body/plugin.rs` remove or add. Read in source.
  - Freezes and thaws were not counted.

## All-owner passes in `apply_deposits` and their fate

| # | Pass | Ran on | Fate |
|---|---|---|---|
| 1 | Quiet early-out | every tick | Kept; reads inline row data only, and pass 4 is fused into it |
| 2 | Frame map, inside an `Intake` bracket | every tick that is not quiet | Deleted; a frame is built where an owner is read |
| 3 | `owner_geometry`'s `par_iter` | ticks with a ray or blast deposit | Left; unpriced |
| 4 | Needs loop after intake, two gets per piece | every tick that is not quiet | Deleted |

- **Pass 1.** It still visits every owner, because the verdict needs every row.
- **Pass 2.** Frames are now built in `take_lines` (for the owners its lines cross), in
  `owner_geometry` (one per visit), and from the law run's pose for the field blows.
- **Pass 3.** Skipping owners would need a spatial prefilter proved as conservative as `Frame`'s
  ball test. The pass never runs on quiet frozen-rubble ticks.
- **Pass 4.** Folding it into pass 1 is exact because intake writes no owner's assessment,
  rotation or angular velocity: `bodies` excludes owners. The oracle asserted this on every tick.

The other systems in the phase's bracket are untouched.

## Same-world proof

Method:

- Unmodified main (99de116b0) against the lane, all built `dev --features dev_ui,bitprobe`.
- Rows were paired by tick, and every field except timings (`*_us`, `dt_s`, `elapsed_s`,
  `phases_*`, `stages_cpu_us`) was compared.
- Main's rows were taken once and reused for every comparison.

| Drive | Lane commit | main rows | lane rows | compared | rows that differ | the field that differs |
|---|---|---|---|---|---|---|
| `e1-fell-6.json` | 7beca98c0 (tip) | 4,456 | 3,855 | 3,855 | 2,327 | `work.process_cpu_reads`: −2 |
| `house-and-hall.json` | 7beca98c0 (tip), second run | 2,006 | 1,945 | 1,945 | 1,432 | `work.process_cpu_reads`: −2 |
| `e1-fell-6.json` | dbb9756fb | 4,456 | 4,372 | 4,372 | 2,327 | `work.process_cpu_reads`: −2 |
| `house-and-hall.json` | dbb9756fb | 2,006 | 1,973 | 1,973 | 1,460 | `work.process_cpu_reads`: −2 |

All counts are MEASURED. **On every compared row of these four runs, every other non-timing field
is equal.**

- **`process_cpu_reads`** is an instrument count. The differing rows are exactly the ticks that are
  not quiet (2,327 on e1 in the oracle run, MEASURED). On those ticks the deleted frame map's
  `Intake` bracket no longer reads the process clock twice.
- **The tip's first house-and-hall run** compared 1,986 rows, and 1,513 differed.
  - Besides `process_cpu_reads`, 40 rows differed in startup fields (`colliders_added` at tick 1, a
    tank's belt samples at ticks 42 to 51, broad-phase pair counts), all within ticks 1 to 150.
  - The tip's second run differs from its first on exactly those 40 rows, with the same binary.
  - So this is connection-time variance between runs, not the change. Every row after tick 150 was
    equal (MEASURED).
- **End-of-run targets.**
  - On e1 they are equal.
  - On house-and-hall the runs stop at different ticks. For the dbb9756fb run, main's stats line at
    that run's final tick (1,973) reads `house_0046` 45 awake and 258 frozen, the same as the lane's.
  - For the tip run, main has no stats line at tick 1,945, so no comparison is shown.
- **The assert build** against main on e1: 4,456 rows compared, the same single field differing
  (MEASURED).
- **What no drive exercises:** rays or blasts, so `owner_geometry`'s frames and the turning of field
  blows into world terms go unexercised. The one deposit tick on e1 built its 6 frames in
  `take_lines`.
  - Equality there rests on reading: the same expressions over the same pose, which nothing moves
    between the top of the system and the law run.
  - The construction unit tests that deposit rays and blasts pass unchanged.
- **The motion's velocity and centre on the parent commit** (b5cc56021). `evaluate_owner` read only
  `motion.spin`, passing it to `construction_spin`.
  - `ReleasedMotion::velocity` and `ReleasedMotion::centre`, as `owner_motion` built them, were read
    by nothing.
  - `PendingSplit::prepare` does read a `ReleasedMotion`'s velocity and centre, but `split_groups`
    builds that one from the parent body's own components.

### The temporary oracle

The oracle was uncommitted, ran one e1-fell-6 drive, and was then restored away. On every run of the
system it asserted:

- the new set of owners whose laws run equals the old predicate's set, computed verbatim through the
  old gets;
- the quiet verdict is the same;
- the inline need equals `Assessment::needs_tick` for every owner;
- the inline spin equals a temporarily restored `last_spin`, bit for bit, for every owner;
- the old needs loop after intake gives the same set as the new scan.

Result: **5,035 runs, 0 assertions failed** (MEASURED).

## Counts before and after

From the oracle run on e1-fell-6, all MEASURED. "Gets" means entity gets: each piece's body and its
centre of mass.

| Tick | owners (placed + pieces, frozen) | old visits | old gets | old frames | new visits | new gets | new frames |
|---|---|---|---|---|---|---|---|
| quiet, end of the drive | 1,684 (717 + 967, 967) | 1,684 | 1,934 | 0 | 1,684 | 0 | 0 |
| not quiet (tick 2815) | 1,684 (717 + 967, 967) | 1,683 + 1,684 | 1,932 + 1,934 | 1,684 | 1,684 | 0 | 0 |
| the felling deposit (tick 489) | 717 (717 + 0, 0) | 0 + 717 | 0 | 717 | 717 | 0 | 6 |

Totals over the drive:

- **2,708 quiet ticks.** Gets fall from 4,291,546 to 0. Visits are unchanged at 4,087,409.
- **2,327 ticks that are not quiet.** Before: 5,552,866 visits, 4,433,324 gets and 3,881,832
  frames. After: 3,881,832 visits, 0 gets and 6 frames.

The law run's two gets per moving owner are gone too: the centre-of-mass query was read for nothing
and is deleted (DERIVED).

## Mutants

The test is `construction::breakage::tests::the_deposits_scan_runs_exactly_the_laws_an_owner_needs`.
Each mutant was rebuilt and only this test was run; every one turned the test red.

| Mutant | Assertion turned red (got against wanted) |
|---|---|
| the scan drops the need | "a new group's assessment, built once" (0 against 1) |
| `Assessed::new` sets the need false | "a new group's assessment, built once" (0 against 1) |
| the need read for moving groups only | "a standing owner's need" (0 against 1) |
| need not refreshed after a law run | "every owner rests" (1 against 0) |
| need refreshed before the law run | "every owner rests" (1 against 0) |
| spin not stored after a law run | "the spin they last ran at" (1 against 0) |
| the law run takes the world spin | "the spin they ran at, in the group's frame" (1 against 0) |
| `group_spin` returns the world spin (both sites) | "a spin read in the group's frame" (0 against 1) |
| the scan skips frozen groups | "a frozen group's zeroed spin" (0 against 1) |
| the scan skips static bodies | "a frozen group's zeroed spin" (0 against 1) |
| the scan ignores a group's spin | "a spin its laws have not run at" (0 against 1) |

## Readers' tests

Gates:

- `cargo fmt --all --check`, CI clippy (`--workspace --all-targets --features dev_ui,bitprobe
  -D warnings`) and `check --no-default-features --bin overmatch-server` are clean.
- The server check repeats two pre-existing warnings, listed below.

Targeted tests: **407 passed, 1 ignored**, run on each commit. They cover:

- the edited modules: `construction::` and `debris::`;
- the readers of `Breakage`, `Live` or `needs_tick`: `net::construction`, `net::ram`,
  `net::server_stats`, `net::loadtest`, `net::he_stress`, `net::world_reset`, `sandbox::wall`,
  `track::view`, `scatter`, `vfx::scatter_hit`, `dev_capture`, and
  `headless_test::shipped_map_constructions_use_complete_common_spawn_state`;
- `net::protocol`: no replicated type changed;
- the tree guards `tests::doc_citations` and `tests::flow_boundary`.

`tests::ui_ascii` was not run, because no rendered string changed. `headless_test::frozen_rubble`
and the rubble-climb probes are `#[ignore]` beds; they compile under `--all-targets`.

## What the hosted price should read

- **Quiet windows.** `construction_ecs_us` per frozen piece was 0.175 µs (MEASURED,
  `capacity-runs-2026-12-01.md`) and should fall. No number is predicted, because this Mac is not
  the host.
- **Ticks where pieces spawn, sleep, wake, freeze or thaw.** The larger row is paid at each
  archetype move, so read the phase that holds the command flush on those ticks.
- **Ticks that are not quiet.**
  - `intake_us` no longer holds the frame map;
  - `process_cpu_reads` drops by 2.
- **Unchanged.** `assessed_owners` and every count of law work stay the same.

## Pre-existing findings met and left

- **error-handling.** `apply_deposits` reads its tick with `p.clock.as_deref().map_or(0, …)`. A
  missing `ShotClock` becomes tick 0 unseen, and nothing beside it names that absence as a state.
- **parallel-work.** The scan is a serial pass over every owner. Each visit is now a row read, but
  whether a `par_iter` would beat it on the two-core host is unmeasured.
- **parallel-work.** `owner_geometry` visits every owner on each ray or blast deposit (pass 3).
  Unpriced.
- **Server check warnings.** Two dead-code warnings in `tank::model` (`Weapon::report_clips` and
  `EngineSound`'s fields).
- **Stale citation, for the lane that builds that design.**
  `.agents/scratch/structure-beside-step-design-2026-12-02.md` names `owner_motion`, which this lane
  deleted. It does so in three places: its stage table's `LawSet` row, the paragraph on the placed
  owner's row, and its list of what the law run reads. The law run now reads `group_spin`, or a zero
  spin for a placed owner.
- **Backlog rows.** destruction-02, -04, -05, -07, -10, -11, -14, -16, -17, -26, -28, -35, -42, -47
  and -49 name files this lane edits. They are left, because the lane promises no behaviour change.
  destruction-14 still holds for the inline `Live`.

## What could not be determined

- **The hosted effect.** This covers `construction_ecs_us` in quiet windows and the cost of the
  larger row at archetype moves. Wall-clock timings on this Mac are not results.
- **Rays and blasts under a drive.** Neither prescribed drive deposits one.
