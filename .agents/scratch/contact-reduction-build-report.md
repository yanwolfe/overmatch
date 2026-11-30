# Contact reduction keeps the lower hull of the gaps: build report (2026-12-01)

Subject: the game's server physics, contacts between bodies; game state only.

Lane `lane/agent-a4d6f477dfa267c66` (bay-3), from main 68fc73ce. Brief: `.agents/scratch/contact-reduction-build/prompt.md`. Design and its ten amendments: `.agents/scratch/contact-reduction-lower-hull-design-2026-12-01.md` (main checkout). Commits:
- 76be8a2b: the law, its tests and counters, and the patch account
- 4dea40a1: the seam fixture made non-round in floating point
- this report

## Result

`src/avian_ext/contact_reduction.rs` keeps, per normal cluster, the vertices of the lower convex hull of the gaps over position across the normal. Its tolerances are `HULL_TOLERANCE` across and the gap tolerance τ_g along. The old rule is gone with its constants, counter, doc and tests.

On the sixteen-cell legged drop matrix the reduced body now rests on the same legs as the whole body in 16 of 16 cells. Its rigid pose is within 0.001 mm of the whole body's, and it sleeps (MEASURED). Before, 9 of 16 cells rested on other legs, the worst 1.5 mm off (MEASURED by this lane's probe; the finding counted 7 by its own criterion). Each of the five named mutants was flipped locally and seen red.

Proof at each commit:
- `cargo fmt --all --check`: clean.
- CI clippy (`--features dev_ui,bitprobe -D warnings`): clean.
- Targeted tests (`avian_ext tests::avian_ debris construction track cost net::ram net::contact_census net::server_stats`): 971 passed, 0 failed.
- `tests::avian_contact_reduction`: 26 passed.
- `check --no-default-features --bin overmatch-server`: finished. Its two dead-field warnings are in audio code this lane does not touch.

All MEASURED. The first commit's last edit, a doc line and an assert message, came after the full targeted run. The second commit was proven by clippy and the reduction tests.

## Built against the design

| Design step | Built |
|---|---|
| τ_g = \|g\|/ω² | `gap_tolerance(gravity, softness, substep)` = g·impulse_scale·h/(bias·mass_scale), which is g/ω² because ω² = bias·mass_scale/(impulse_scale·h) (`softness_parameters/mod.rs`, `plugin.rs::update_contact_softness`). It is computed in `reduce_contacts` from `Gravity`, `Time<Substeps>` and the coefficients the pair solves with. |
| (1) x, g, warm | x comes from `normal.any_orthonormal_pair()` in f64, measured from a cluster-local origin, then quantised. g = −penetration, quantised. warm = impulse > 0. Amendment 4 replaces g̃. |
| (2) sort, dedupe | Sort by quantised position, then gap, then warm first, then identity. Equal positions dedupe to the lowest gap. |
| (3) strict chain | `strict_hull`: Andrew's monotone chain with exact `orient`. |
| (4) Douglas–Peucker | Two far-apart seeds; ties go to the lesser identity. An arc splits while a vertex is beyond a bar of its chord across or along, or a non-vertex site beyond the chord is below it past its bar (see deviations). It splits at the best-scoring vertex. The score only ranks, and divides nothing by τ_g. |
| (5) fan, lower flips | Fan over the kept outline, then Lawson flips to the lower hull in (x, g). A flip needs a strictly convex quadrilateral. |
| (6) relief | Greedy insertion of the candidate furthest past its bar, ties to the lesser identity, with per-triangle candidate lists. An insertion re-files only the candidates of the triangles it replaced. |
| Deleted | `BEARING_GAP`, the gap ahead, the carried hull, the 20 mm overlap check, and `ReductionStep::{delta_secs, overlap_slop}`. `overlap_whole` becomes `relief_kept` in `ReductionCounts`, `src/cost.rs` (field, doc, `idle`) and `src/net/ram.rs`. |
| Parallel work | Unchanged. Groups are pure, reduce in parallel from `PARALLEL_GROUPS`, and commit in pair order. |

Amendments:
1. Existing tests:
   - `only_points_that_bear_shape_the_footprint` is restated as `an_outline_vertex_is_kept_whatever_its_gap`.
   - `a_point_closing_within_the_step_bears` and `an_interior_overlap_past_the_slop_keeps_the_group_whole` are deleted.
   - `a_loaded_vertex_holds…` passes. Its across hysteresis is the warm half bar (τ_x/2), equal to the old τ_x/2 bonus, and it gained an arm: a warm vertex inside τ_x/2 goes.
2. Degenerate clusters:
   - A two-vertex outline, or collinear sites, reduces along its line with the same relief (`line`).
   - Sites Douglas–Peucker dropped, and sites in a sliver beyond a kept chord, are judged against the chord and never enter relief.
   - Every comparison is `n > bar·d`. At τ_g = 0, every point below the surface is kept.
3. Exact predicates:
   - `QUANTUM` = 2⁻²⁰ m from the least-identity member's position.
   - i128 orientation, below-plane and chord tests, and exact ratio order (`ratio_order`).
   - `SPAN` = 2²⁹ quanta keeps every product under 2¹²² (DERIVED).
   - Reason for the quantum: it is about 1/57 of the warm half of τ_g at 64 Hz × 6 (54 µm, DERIVED), and about an f32 coordinate's resolution 8 m from the origin.
4. Hysteresis:
   - The surface is built on true g.
   - A cold point enters at s > τ_g, a warm one at s > τ_g/2.
   - Points are ranked by s − bar. "s over its bar" is read as the excess, since a ratio would divide by τ_g = 0.
5. τ_g:
   - It is a `Resolution`. ω = 2π·1.5·min(1/(2dt), 0.25/h) is confirmed at `vendor/avian3d-0.8.0-overmatch/src/dynamics/solver/plugin.rs:625-650`.
   - 0.11 mm at 64 Hz × 6 and 0.43 mm at 32 Hz × 6 (DERIVED).
   - A pair whose dominances differ solves with `non_dynamic` (`dynamics/solver/contact/mod.rs:156-182`). A kinematic body counts as 128 against an i8 `Dominance`. That pair's group uses τ_g/4.
6. Clusters: the module doc calls the 20° cluster an approximation wherever its normals differ.
7. World test: `a_reduced_body_rests_where_the_whole_one_does_and_sleeps`, against an unmarked twin in all 16 cells at the owner's step:
   - the same legs carry impulse;
   - \|(sink − δ)_reduced − (sink − δ)_whole\| ≤ τ_g;
   - the reduced body sleeps.

   δ is read as the mean penetration of the points that carried impulse: the compression the soft contacts hold, read directly rather than derived from impulses.
8. Cost: per-triangle candidate lists. Kept points are reported as an observation, with no 1.3× expectation.
9. Docs: the module doc owns the law. `OVERMATCH_PATCH.md` "Body-pair contact reduction" points at it, names the three engine values it reads, and no longer counts tests.
10. Soft contacts: the module doc states that fewer kept points sink deeper, and a stack by many τ_g, and that the law does not bound it.

## Deviations, and why

- **Sliver sites split an arc.** Step 4 scores hull vertices only. A site that is no hull vertex but lies beyond a kept chord can lie deep below it. Unjudged, it would break the bound "every point within τ_g below the kept hull". An arc therefore also splits for it, and the site is redistributed.
- **A redundant warm vertex stays.** A warm point inserted ahead of a deeper cold one can end above the hull the cold one completes. Removing it needs 3-to-1 flips, which the design lacks. It stays a surface vertex, so the surface there lies above the hull: more points are kept, never fewer (module doc). With equal bars this cannot happen: a point inserted at the largest excess is never made redundant later (DERIVED from convexity).
- **A flip whose quadrilateral is not strictly convex is skipped,** which is conservative in the same way. On the outline fan every flip is possible, because four outline vertices are in strictly convex position.
- **The test checker reads the reducer's lattice.** Fixtures sit on the quantum lattice and the checker is an exact brute-force lower hull in integers. A float checker failed by 0.2 τ_g on a twisted grid: facets through three points 10⁻⁸ m off a line have slopes near 10⁴ (failure MEASURED, cause DERIVED). That was the checker's error, not the reducer's.

## Tests and the mutants that kill them

All tests are in `src/tests/avian_contact_reduction.rs`, 26 in all. The mutants ran from one local build, each gated on an environment variable, then were removed with `git restore` and never committed. Every red below was seen (MEASURED).

| Mutant | Red |
|---|---|
| Reads closing speed (the old gap ahead, closing only) | `every_point_lies_within_the_tolerances_of_the_kept_hull`, `the_kept_set_ignores_tilt_turn_and_closing_speed` |
| Reads warm impulse outside the band (keeps every warm point) | `warmth_moves_only_a_point_inside_the_band`, `a_loaded_vertex_holds…`, `an_unloaded_point_does_not_evict…`, `every_point_lies…`, `a_recycled_pair_is_regenerated_after_reduction` |
| Drops a lower-hull vertex (the last relief point) | `every_point_lies…`, `a_reduced_body_rests_where_the_whole_one_does_and_sleeps`, `a_flat_many_hull_seam…`, `an_unloaded_point…`, `the_kept_set_ignores…`, `warmth_moves…`, `a_near_coplanar_seam…` |
| Keeps only the outline (no relief) | the same seven |
| Floating-point predicates (`orient` in f32) | `a_near_coplanar_seam_selects_alike_in_every_frame` (frame 1 keeps the other dimple), and `the_constraint_graph_holds_one_constraint_per_kept_manifold` (an inconsistent containment panics) |

The old rule fails the world test in 9 of 16 cells (MEASURED, matrix below). With grid steps of 0.25 m, a float `orient` was exact and the float mutant passed the seam test (MEASURED). The fixture now steps about 0.3 m.

Each test's doc names the invariant it guards and who relies on it.

New or restated tests:
- `every_point_lies_within_the_tolerances_of_the_kept_hull`: every point lies within τ_x of the kept outline and τ_g below the exact lower hull; at zero gravity, within one quantum.
  - Grids 4×4, 7×7, 12×3 and a straight 12×1 row.
  - Three spreads over {0, ±τ/2, ±2τ}, two tilts, two twists, rocking on and off, and about a third of the points warm.
- `the_kept_set_ignores_tilt_turn_and_closing_speed`: the kept set is invariant under tilt, turn and a rigid rock's closing speeds, with every point at least τ from its bar.
- `a_near_coplanar_seam_selects_alike_in_every_frame`: an exact tie on a coplanar tilted seam keeps the same dimple in eight exact frames.
- `warmth_moves_only_a_point_inside_the_band`: warmth decides only at 0.75 τ, never at 0, 0.25 or 1.5 τ.
- `a_flat_many_hull_seam_keeps_its_corners_and_what_lies_below_them`: 5 kept with the 10 mm deep interior point, 4 with it at τ/2.
- `an_outline_vertex_is_kept_whatever_its_gap`.
- The world matrix test (amendment 7).

Kept tests, which assert what they asserted before:
- the footprint vertices
- distinct normals
- the normal ceiling
- reversed pairs
- a landing left whole
- pair order
- cluster seeds (its 1 mm fixture equals the old 0.5·`BEARING_GAP`)
- the segment measure
- feature-order seeding
- an unloaded point not evicting a loaded vertex (the same 1 mm fixture, its doc restated)
- every world and pass test

No test was loosened.

## The 16-cell matrix (MEASURED, 64 Hz × 6)

The fixture:
- long legs at (±1, ±1), and short legs at (±2, ±2) stopping 1.5 mm short;
- each cell read at the body's last awake step;
- rigid = sink − the mean penetration of the loaded points;
- legs = which of the eight legs carried impulse, the first four long;
- whole = the unmarked twin, after the change.

Every body slept, before and after.

| offset m | drop m | reduced before: legs, rigid mm | reduced after | whole | points: before / after / whole |
|---|---|---|---|---|---|
| 0 | 0 | 00001111, 1.500 | 11110000, 0.000 | 11110000, -0.000 | 4 / 8 / 128 |
| 0 | 0.002 | 11110000, 0.000 | 11110000, 0.000 | 11110000, 0.000 | 8 / 8 / 128 |
| 0 | 0.005 | 00011000, 0.502 | 11110000, 0.000 | 11110000, -0.000 | 5 / 8 / 128 |
| 0 | 0.01 | 11110000, 0.003 | 11110000, 0.000 | 11110000, 0.000 | 9 / 8 / 128 |
| 0 | 0.02 | 11110000, 0.000 | 11110000, 0.000 | 11110000, 0.000 | 8 / 8 / 128 |
| 0 | 0.04 | 00101100, 0.551 | 11110000, -0.001 | 11110000, 0.000 | 5 / 8 / 128 |
| 0 | 0.08 | 11110000, 0.004 | 11110000, 0.000 | 11110000, 0.000 | 10 / 8 / 128 |
| 0 | 0.16 | 11110000, 0.004 | 11110000, -0.000 | 11110000, -0.000 | 10 / 8 / 128 |
| 0.3 | 0 | 00001111, 1.500 | 11110000, 0.000 | 11110000, 0.000 | 4 / 8 / 32 |
| 0.3 | 0.002 | 11110000, 0.000 | 11110000, 0.000 | 11110000, -0.000 | 8 / 8 / 32 |
| 0.3 | 0.005 | 00101100, 0.558 | 11110000, 0.000 | 11110000, 0.000 | 5 / 8 / 32 |
| 0.3 | 0.01 | 11110000, 0.000 | 11110000, 0.000 | 11110000, 0.000 | 8 / 8 / 32 |
| 0.3 | 0.02 | 01101000, 0.052 | 11110000, 0.000 | 11110000, -0.000 | 9 / 10 / 32 |
| 0.3 | 0.04 | 11000011, 0.489 | 11110000, -0.000 | 11110000, 0.000 | 6 / 8 / 32 |
| 0.3 | 0.08 | 10010010, 0.038 | 11110000, 0.000 | 11110000, 0.000 | 8 / 8 / 32 |
| 0.3 | 0.16 | 10000001, 0.468 | 11110000, -0.000 | 11110000, -0.000 | 5 / 8 / 32 |

After the change, the kept 8 are the short legs' four outer corners (outline vertices, open by 1.5 mm) and one relief point per long leg. The reduced sink, 0.037–0.062 mm against 0.000–0.014 mm for the whole body, is soft compression on fewer points (amendment 10).

## Drives (MEASURED, observations, not prices)

These ran `scripts/aws/drive_price.py local` on a local dev build of `overmatch-server`, with the harness's two headless loadtest clients. The server ran slower than real time, so each run covered a different number of simulation ticks. The table compares ticks 1 to N, the span both runs reached. The workloads diverge once pieces move differently: fewer reducible groups were offered after the change.

| | house-and-hall, before → after | junction rubble, before → after |
|---|---|---|
| ticks compared | 1–1510 (23.6 s sim) | 1–1474 (23.0 s sim) |
| points/tick: mean, p95, max | 1697, 6161, 6581 → 1240, 6220, 6637 | 4673, 9174, 9303 → 3950, 7619, 7854 |
| manifolds/tick: mean, p95, max | 504, 1822, 1941 → 376, 1891, 2005 | 1429, 2811, 2840 → 1216, 2351, 2394 |
| piece–piece points/tick, mean | 804 → 569 | 2231 → 1795 |
| groups offered | 52,736 → 33,021 | 78,451 → 45,443 |
| landing whole | 1,785 → 1,235 | 3,265 → 2,973 |
| `relief_kept` (before: `overlap_whole`) | 0 → 617 | 0 → 994 |
| warm points removed | 6,103 → 5,176 | 9,941 → 7,415 |
| cold points kept | 86,320 → 104,282 | 116,349 → 121,830 |
| awake piece-ticks | 205,598 → 172,452 | 617,927 → 538,127 |
| awake peak | 546 → 519 | 809 → 690 |
| awake at tick N | 509 → 506 | 762 → 423 |

Neither pile slept within either observation. The junction scenario rams again and again, so its pile is not expected to settle.

The after runs went further:
- **Hall:** to tick 2681 (41.9 s sim), where 190 pieces were still awake, trending down from about 500 at 22 s.
- **Junction:** to tick 1709 (26.7 s sim), with 392 awake.

So "time until the pile sleeps" is not observed: more than 23.6 s (hall) and 23.0 s (junction) before the change, and more than 41.9 s and 26.7 s after.

## Backlog

- **destruction-40** (`src/net/ram.rs`, the `retired` count) stays. This lane's edit to that file is a one-line rename of a forwarded counter. The row asks for a trace of floor-retirement ordering against the solver-time readout, which is untouched here.
- **sim-step-32** lives only on `lane/agent-aa6ffe1bab82f9db3`, and its fault is the one removed here. Once both have landed, delete it, citing the matrix above. It is not in this bay's backlog.

## Not verified

- **Cost:** pass and solver time, local or hosted. The brief says time nothing.
- **32 Hz:** the matrix was run at 64 Hz only. τ_g follows the step through the engine's resources; 0.43 mm at 32 Hz is DERIVED.
- **The `non_dynamic` tolerance:** it was read from source, but no test drives a reducible pair whose dominances differ. The game's reducible bodies are dynamic today.
- **Redundant warm vertices:** whether one occurs in play. It is conservative where it does.
- **Hosted counts:** the three-arm hosted comparison in the design (main, lower hull, no reduction) is the orchestrator's.
