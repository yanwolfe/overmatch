# Freeze re-wake fix: report, 2026-12-02

Subject: the game's building-destruction model, game state only. This lane built path (b) of
`.agents/scratch/freeze-rewake-fix-design-2026-12-02.md`: the freeze no longer re-wakes a sleeping
pile. The drive recipe and the two row readers (`rows.py`, `compare.py`) are in
`.agents/scratch/freeze-rewake-fix/`.

## The rule and the deletion

Both are as the design's path (b) and its deletion list state them, built whole. No reader of
`freeze_met` remained in `src/`, `scripts/` or `tools/` (grep). The bed's `touched_frozen` now
counts ticks on which a frozen piece touches an awake body that is not static.

## The drive

The order test (`fell-0072-then-0074.json`, copied from `lane/agent-ab0550d2283ed4c27`) through
`scripts/aws/drive_price.py local`, dev-profile binaries built with `--features dev_ui,bitprobe`:
once on the lane's base (`345200156`, the same source as the diagnosis's base `926b42df1`), twice
on the fix. Rows read with `rows.py` and compared with `compare.py` (this lane's folder), which
read the log through `drive_price.stats_rows` and `read_tick_samples` and fingerprint the world by
`drive_price.world`. `rows.py`'s `freeze_met` column reads the base run alone; the fix's rows
print `-`. All three runs were valid by the script's own checks. The recorder ticks at 1/32 s; house_0074 fell at
recorder tick 321 (where `events_fired` turns 2). Seconds after the felling below are DERIVED:
(tick − 321) / 32.

| Rows | Base (MEASURED) | Fix, both runs (MEASURED) | Design's expectation |
|---|---|---|---|
| 3171–3174 | froze 8, 8, 8, 3 | the same | the same |
| 3175–3177 | froze 0, 4 awake | the same | the same |
| 3178–3179 | froze 1, 1 | the same | the same |
| 3180 | froze 2; `freeze_met` 1 | **froze 789**, awake 0 | the pile freezes at this row or the next |
| 3181 | thawed 1; awake 790 | froze 2 | |
| 3182 | thawed 30 (`thaw_reach` 22); awake 820 | nothing | `thawed_pieces` 0 to the end |
| 3348 | thawed 4 by reach | nothing | |
| the pile at rest | asleep at 3171 (awake 802 → 13), 89.06 s; re-woken at 3181; asleep again at 3596 (awake 794 → 4), 102.34 s; last awake body 3611 | asleep at 3171, the same; froze whole at 3180, 89.34 s, never re-woken; last awake body 3179 | |
| whole run | froze 940 over 64 ticks, thawed 85 over 39; 855 frozen at the end | froze 905 over 55, thawed 50 over 36, none after 2731; 855 frozen at the end | `awake` back to its pre-felling 0 and flat |

- **Before matches the diagnosis exactly.** Rows 3171–3182 reproduce section 4's table, and its
  89.1 s and 102.3 s (89.06 s and 102.34 s here).
- **The same rows up to the meeting.** Base against fix: awake bodies, the step's constraints,
  pairs, points, touching pairs and colours, and every work count are identical through tick
  3179. They first differ at 3180 (`froze_pieces`). Five counts differ from ticks 1 and 53
  (`frame_pose_writes`, `colliders_added`, `pose_inserts_other`, `belt_terrain_samples`,
  `belt_near_colliders`). They differ the same way between the two fix runs, so they come from
  client-connect timing, as the diagnosis found for its pre-felling rows.
- **The two fix runs are identical.** All 71 compared fields match in each of the 3970 ticks the
  second run's log holds, the shorter of the two logs, those five connect-timing counts aside.
- **The pile froze at the meeting row itself.** The design expected this row or the next.
- **Where the result differs from the design's derivation.**
  - The 2 satellite pieces the base froze at 3180 froze at 3181. The 789-piece island came first
    in Avian's island order and passed the budget alone (`FREEZE_PIECE_BUDGET`: an island passes
    alone whatever its size).
  - The sleeping pile held 789 pieces, not 790: base's 790 awake at 3181 is those 789 plus the
    thawed frozen piece (DERIVED from 3180's `froze_pieces` 789).
  - So the base's re-woken spell, ticks 3181–3595, does not happen: 12.97 s less awake (DERIVED:
    415 ticks / 32).
- **Final poses.** The recorder carries no poses, so how the pile's final poses moved was not
  observed.
- **Thaws after the meeting.** No thaw happened after tick 2731 in either fix run, so no thaw
  happened with no mover near. The thaws at ticks 490–2731 are the cascade's own reach thaws,
  identical in base and fix.
- **Other processes.** I checked that no game process ran before each drive started. Bay-2's
  server and clients were found running after the second fix run ended; when they started is not
  known. The second run's ticks match the first's in every compared field. Its log holds fewer
  ticks (3970 against 4315), as a shared CPU would cause. No wall-clock number here is a result.

## The bed

`frozen_rubble_meets_a_tank_and_a_charge`, run once, detached (edit profile, `--ignored`), passed
in 171 s. All counts are MEASURED, from the bed's printed lines.

- **The two counts the design asks for are 0 in all ten strikes:** ticks an awake body touched a
  frozen piece, and ticks an island lacked support. Ticks the belt stood on a frozen piece were
  also 0.
- **Every strike rested with 21 frozen pieces.**

| Strike | Froze | Thawed | Islands thawed by reach / load / support | End frozen / sleeping / awake |
|---|---|---|---|---|
| drive −3 m, run-up 2 m | 169 | 92 | 44 / 0 / 0 | 77 / 72 / 751 |
| drive −3 m, 20 m | 152 | 68 | 32 / 0 / 0 | 84 / 84 / 744 |
| drive −3 m, 80 m | 970 | 77 | 36 / 0 / 0 | 893 / 15 / 0 |
| drive 0 m, 2 m | 308 | 214 | 141 / 0 / 0 | 94 / 40 / 786 |
| drive 0 m, 20 m | 223 | 144 | 102 / 0 / 0 | 79 / 55 / 787 |
| drive 0 m, 80 m | 284 | 131 | 54 / 0 / 0 | 153 / 98 / 661 |
| drive 3 m, 2 m | 53 | 38 | 16 / 0 / 0 | 15 / 17 / 878 |
| drive 3 m, 20 m | 189 | 79 | 49 / 0 / 0 | 110 / 82 / 710 |
| drive 3 m, 80 m | 275 | 83 | 41 / 0 / 0 | 192 / 98 / 614 |
| charge | 214 | 103 | 57 / 1 / 0 | 111 / 107 / 638 |

- **No support thaw ran in any strike.** No dependant of a thawing frozen piece needed the
  one-step-later support path, and none was left unsupported for a tick.
- **The end counts are observations.** The bed's settle phase ends while most strikes' rubble is
  still awake.
- **Counting per tick.** `touched_frozen` counted touching pairs in this run and now counts ticks,
  as `belt_on_frozen` does. The bed was not re-run for that change: zero pairs means zero ticks
  (DERIVED).

## Mutants (each run against the finished tests, then reverted from a saved copy)

| Mutant | Red at |
|---|---|
| The old rule: a sleeping island touching a frozen piece queues that island's thaw and waits | `a_sleeping_island_that_meets_a_frozen_one_freezes_on_it`: "update 1: the frozen piece stays frozen" |
| Passing over a meeting island (it waits, nothing thaws) | the same test: "the hovering piece froze on the frozen one" |
| The frozen collider counted for `Held` but left out of `touched` | the same test, `assert_supported`: "it rests on nothing"; with that check removed, "the hovering piece thawed as its support went" |
| `Reach::swept` reads only the body's margin | `a_mover_reaches_by_its_collision_margin`: "the collider's own margin reached the piece" (the only red test of 16) |
| `Reach::swept` reads only the collider's own margin | the same test: "the body's margin reached the piece" (the only red test of 16) |
| `Reach::swept` grows by travel only, dropping the margin | not re-run on the rebuilt fixture. It computes the same zero margin as the body-only mutant in the collider's own case, where the body carries none, so it reds the same assertion (DERIVED). On the earlier fixture it was red at "its own margin reached the piece" |

Unwitnessed:
- Deleting the new body-margin refusal leaves every test green, since no fixture gives a piece a
  body margin.
- Dropping `Allow<Disabled>` from the hierarchy check also stays green, since no fixture disables a
  piece's collider.

Both are bug-outcome asserts on composition that no shipped code builds.

## Backlog rows

Closed and deleted from `.agents/lenses/backlog.md`:

- **destruction-33** (a body margin on a piece). The freeze now refuses it as a bug, in `freeze`'s
  support pass beside the hierarchy check. It refuses only a piece whose body has a
  `CollisionMargin` that one of its colliders lacks, which is exactly the case where Avian's
  contact reach exceeds the kept bounds. The module doc's "no piece carries a body margin" premise
  is replaced by the refusal.
  - The row's other fix (grow the kept bounds by the body margin) was rejected. `Reach::frozen`'s
    one query per body is exact only because Avian's static-tree box contains each kept
    `ColliderAabb`, and that box is grown by the contact tolerance alone. Bounds grown by a body
    margin could meet a swept box that the tree query never reports.
  - The refusal sits where the freeze takes a piece in, not at spawn. A spawn-time refusal would
    need an observer pair in `src/debris.rs`, and the freeze is the first reader that relies on it.
- **destruction-34** (no witness for the mover's margin). Added
  `a_mover_reaches_by_its_collision_margin`. Both of its cases use one body with one child
  collider: the margin on the child, then on the body. Its premise asserts that Avian's contact
  reaches across the margin in that update.
- **destruction-39** (the hierarchy assert). The query now reads with `Allow<Disabled>`, and its
  message names the upholders: `net::debris_stress::release_breaches` (the collider is the piece)
  and `construction::breakage::spawn_prepared` (fresh and rehomed colliders alike take `ChildOf`).
  The margin refusal's message names the same two spawns, neither of which gives a piece a margin.

Left in place, assigned to the next hosted pricing session:

- **destruction-36** (reach dispatch and per-tick index build). The session must read the wall
  time of the freeze's and the thaw's reach on the two-core host, in two arms over the same drive:
  parallel dispatch as shipped, and a serial pass. It must read that time against each tick's
  `reach_movers`, `reach_queries` and the freeze's candidate-island count, to find the input size
  where the serial pass stops winning. It must also read the time of the `Reach::islands` index
  build (`Bvh::from_iter`) per tick against the candidate count. No bracket times these today, so
  that session adds one.
  - The session must also add the counters itself, beside the bracket: candidate islands, rejected
    islands, and pieces per candidate. `freeze_visits` cannot stand in for them, because it sums
    the freeze's sleeping members and movers with the thaw's notes.
- **destruction-38** (support before reach). The session must read the wall time of the `freeze`
  system on the two-core host, as shipped (support, then reach) and with reach first. Each arm
  must include the gather, the dispatches, and the support work spent on islands the reach then
  rejects, read against each tick's candidate and rejected-island counts. Those counters are the
  ones destruction-36's session adds.
  - The session must also read the tick on which a lone large island freezes whole.
    `FREEZE_PIECE_BUDGET` does not bound a single island: this drive switched 789 pieces in one
    tick (MEASURED, tick 3180). That tick is unpriced on the host, and the rule behind it is
    unchanged from main.
  - This lane changed the support pass's work. The `ChildOf` check per collider became a `links`
    read (two `Has`), one more such read was added per piece, and the `Frozen` lookup per touching
    outside pair is gone. That change is unmeasured and falls under this row.

## Readers' tests and gates

- **Targeted tests.** `scripts/serial-cargo test --lib --features dev_ui,bitprobe` with the
  filters `debris cost::stages construction::breakage net::loadtest net::contact_census
  net::debris_stress net::ram tests::doc_citations tests::flow_boundary`: 169 passed, 0 failed, 1
  ignored.
  - `net::ram` is added as a reader of `Frozen` (its query filter).
  - The other readers of `Frozen` are the ignored pricing and scorecard beds in `headless_test`
    and `track_scorecard`. They read only the marker, which is unchanged.
- **Other gates.**
  - `cargo fmt --all --check`: clean.
  - CI clippy (`--workspace --all-targets --features dev_ui,bitprobe -D warnings`): clean.
  - `check --no-default-features --bin overmatch-server`: builds. Its two dead-field warnings
    (`report_clips`; `clip`, `clip_pop_hz`, `cylinders`, `idle_rpm`, `governed_rpm`) are
    pre-existing, in files this lane does not touch.
  - `tests::ui_ascii` was not run: no rendered string changed.
- **Interfaces.** No replicated type and no `WIRE_TYPE_DEFS` change. No file under `vendor/` or
  `upstream/` changed.

## Pre-existing findings met, not fixed

- **`src/headless_test/frozen_rubble.rs::pose_bits`** repeats `debris::freeze::pose_bits` (brevity:
  knowledge stated twice). That item is untouched here.
- **`freeze`'s budget check runs before the `Nothing` arm.** An island with no support that would
  overrun the budget still ends the tick's walk, delaying later islands by a tick. It is not a lens
  finding. Changing it would move freeze timing, which this change's comparison relies on staying
  put.

## Not determined

1. The design's unknowns 1–3 (which step tipped the pair, the size of the child's re-placement, the
   float step's cost per freeze and thaw) are untouched: the fix does not depend on them.
2. How often a sleeping island meets a frozen one in hosted play. After this change the reading is
   `thawed_pieces` with no mover near: zero in both local fix runs after the cascade.
3. The pile's final poses against the base's (not recorded).
4. Any wall-clock cost of the change: none was taken; this Mac is not the host.
