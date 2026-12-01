# Contact reduction keeps the lower hull of the gaps: build report (2026-12-01)

Subject: the game's server physics, contacts between bodies; game state only.

Lane `lane/agent-a4d6f477dfa267c66` (bay-3), from main 68fc73ce. Brief: `.agents/scratch/contact-reduction-build/prompt.md`. Design and its ten amendments: `.agents/scratch/contact-reduction-lower-hull-design-2026-12-01.md` (main checkout). Commits:
- 76be8a2b: the law, its tests and counters, and the patch account
- 4dea40a1: the seam fixture made non-round in floating point
- 5d961a3c: this report
- 093e3249: main merged (the 32 Hz step, ec6dceba); see "At 32 Hz"
- 018d22ce: the report's "At 32 Hz"
- ea5680ae: the lens fix round; see "Lens fix round"
- a67efb28: this report's fix-round update
- the commit after it: the twisted tilted arm restored, with its cause; see "The twisted tilted arm"

## Result

`src/avian_ext/contact_reduction.rs` keeps, per normal cluster, the vertices of the lower convex hull of the gaps over position across the normal. Its tolerances are `HULL_TOLERANCE` across and the gap tolerance τ_g along. The old rule is gone with its constants, counter, doc and tests.

At 32 Hz × 6, on the sixteen-cell legged drop matrix, the reduced body rests on the same legs as the whole body in 16 of 16 cells and sleeps. Its rigid rest pose is within 0.077 mm of the whole body's, against τ_g = 0.431 mm (MEASURED). The rigid pose is the sink less the compression the solver's law gives the loaded points from their solved impulses (see "Lens fix round", item 4). Before the change, at 64 Hz, 9 of 16 cells rested on other legs (MEASURED by this lane's probe; the finding counted 7 by its own criterion).

All five named mutants, and two tolerance mutants, were flipped at 32 Hz and seen red (table below).

Proof at the twisted-tilted-arm commit (all MEASURED):
- `cargo fmt --all --check`: clean.
- CI clippy (`--locked --workspace --all-targets --features dev_ui,bitprobe -- -D warnings`): clean.
- Targeted tests (`avian_ext tests::avian_ debris construction track cost net::ram net::contact_census net::server_stats`): 973 passed, 0 failed, 18 ignored.
- `tests::avian_contact_reduction`: 27 passed.
- `check --no-default-features --bin overmatch-server`: finished; its two dead-field warnings are in audio code this lane does not touch.
- Whole library suite (`scripts/serial-cargo test --lib --features dev_ui,bitprobe`): 2897 passed, 0 failed, 53 ignored.

## Built against the design

The module doc owns the law and its pipeline; each function's doc owns its step. This table points there and records only what the code adds.

| Design step | Built |
|---|---|
| τ_g = \|g\|/ω² | `gap_tolerance` (formula) and `reduce_contacts` (which coefficients a pair solves with, and how they follow the step). |
| (1) x, g, warm | `select`. |
| (2) sort, dedupe | `select`: warm sorts before cold at one position, then identity. |
| (3) strict chain | `strict_hull`. |
| (4) Douglas–Peucker | `outline`, `Chord`. Seeds and the split vertex rank in whole quanta (see Deviations). |
| (5) fan, lower flips | `surface`, `Surface::settle`, `Surface::flip`. |
| (6) relief | `surface`, `deepest`, `Surface::insert`: per-triangle candidate lists. |
| Deleted | `BEARING_GAP`, the gap ahead, the carried hull, the 20 mm overlap check, and `ReductionStep::{delta_secs, overlap_slop}`. `overlap_whole` becomes `relief_kept` in `ReductionCounts`, `src/cost.rs` (field, doc, `idle`) and `src/net/ram.rs`. |
| Parallel work | Groups are pure, reduce in parallel from `PARALLEL_GROUPS`, and commit in pair order (`reduce_contacts`). An insertion's two buffers are kept from insertion to insertion. |

Amendments:
1. Existing tests: `only_points_that_bear_shape_the_footprint` is restated as `an_outline_vertex_is_kept_whatever_its_gap`; `a_point_closing_within_the_step_bears` and `an_interior_overlap_past_the_slop_keeps_the_group_whole` are deleted; `a_loaded_vertex_holds…` passes, with an arm added: a warm vertex inside τ_x/2 goes.
2. Degenerate clusters: `line`, and `outline`'s doc. Every comparison is `n > bar·d`, so τ_g = 0 divides nothing.
3. Exact predicates: the module doc, `QUANTUM` (its reason, now a bound with no rate) and `SPAN`.
4. Hysteresis: `Bars` (the warm half, a `Resolution`). Points rank by s − bar: a ratio would divide by τ_g = 0.
5. τ_g: `gap_tolerance` and `reduce_contacts`, whose doc owns ω and cites Avian's sources. Witnessed by `the_gap_tolerance_is_avians_compliance_at_each_pairs_stiffness`.
6. Clusters: the module doc.
7. World test: `a_reduced_body_rests_where_the_whole_one_does_and_sleeps`. The same legs carry impulse; \|(sink − δ)_reduced − (sink − δ)_whole\| ≤ τ_g with δ from that run's solved impulses; the reduced body sleeps.
8. Cost: per-triangle candidate lists. Kept points are an observation, with no 1.3× expectation.
9. Docs: the module doc owns the law; `OVERMATCH_PATCH.md` "Body-pair contact reduction" points at it and names the three engine values it reads.
10. Soft contacts: the module doc.

## Deviations, and why

- **Sliver sites split an arc.** Step 4 scores hull vertices only. A site that is no hull vertex but lies beyond a kept chord can lie deep below it. Unjudged, it would break the bound "every point within τ_g below the kept hull". An arc therefore also splits for it.
- **A redundant warm vertex stays.** A warm point inserted ahead of a deeper cold one can end above the hull the cold one completes. Removing it needs 3-to-1 flips, which the design lacks. More points are kept, never fewer (module doc). With equal bars this cannot happen (DERIVED from convexity).
- **A flip whose quadrilateral is not strictly convex is skipped,** which is conservative in the same way.
- **Seeds and split rank in whole quanta.** The design scored Douglas–Peucker in reals. Exact real comparison of these scores overflows `i128` (a surd against a rational of 2¹²² magnitude, DERIVED), so the code ranks the floor of each exact distance and ratio in quanta, ties to the lesser identity. The ranking only chooses among valid outlines.
- **The test checker reads the reducer's lattice.** Fixtures sit on the quantum lattice, and the checker's hull height is exact: by duality, the highest plane under every kept point, over every slope it can peak at, in integers. A float checker failed by 0.2 τ_g on a twisted grid: facets through three points 10⁻⁸ m off a line have slopes near 10⁴ (failure MEASURED, cause DERIVED). The tilted-normal arm cannot share the reducer's lattice. It reads the height at its least within 8 quanta, which is derived in "The twisted tilted arm".

## Lens fix round

Coordinator message 2, in this bay, commit ea5680ae.

**Testing.**
1. `the_kept_set_ignores_tilt_turn_and_closing_speed`: the fixture is now a 5×5 grid 2 m across with one point on the rock's zero line 2τ deeper. A mutant reading one step of closing speed lowers the surface there by half the closing edge's advance: rock · half width · dt / 2 = 1.56 mm at 32 Hz, against τ_g = 0.431 mm (DERIVED, asserted in the test from `SIM_STEP.dt()`). The old fixture hid 0.67 mm at 32 Hz.
2. `the_gap_tolerance_is_avians_compliance_at_each_pairs_stiffness`: τ by hand from `SolverConfig::contact_frequency_factor` and `SIM_STEP` (g/ω², ω doubled against a kinematic body) equals `gap_tolerance` over Avian's coefficients to 1e-5. A body on a middle leg 3τ/8 longer than its corner legs keeps 5 points on a kinematic base and 4 on a dynamic one, through `reduce_contacts`.
3. `every_point_lies_within_the_tolerances_of_the_kept_hull` gains an arm on a normal about 22° off +Y, read on the unturned lattice. In this round it ran on untwisted grids only, because on a twisted 12×3 grid it failed by 0.647 mm (MEASURED). The cause given here then was a guess, and it was wrong about the mechanism: the two outlines agree. "The twisted tilted arm" has the evidence and the restored arm.

**Base truths.**

4. The world bound reads δ from impulses. Avian's `ConstraintGraph` keeps the step's contact constraints until the next step prepares them, so each loaded point's `normal_part` gives its accumulated impulse λ, effective mass and soft-contact coefficients. A soft contact at rest balances where its bias cancels λ over a substep: δ = λ·impulse_scale/(mass_scale·bias·m_eff), which is F/(m_eff·ω²) with F = λ/h. The earlier rigid figures, 0.001 mm at 64 Hz and 0.006 mm at 32 Hz, subtracted the loaded points' mean overlap from the sink. For a level body on its legs that cancels by construction, so they are withdrawn. The matrix below re-measures at 32 Hz: worst \|Δrigid\| 0.077 mm.
5. `HULL_TOLERANCE` has no recorded reason: it arrived as 10 mm in the 0.7 fork's first reduction (3819b022) with none. It is now labelled `Unknown`, with what is missing and what would settle it, under backlog row destruction-50. The value is unchanged.
6. The module doc says the selection reads no closing speed. The landing gate says at the gate why it keeps a landing whole: the crumble law reads every press of a landing.

**Non-blocking.**
- `QUANTUM` states a bound with no rate: the least bar is at least g·dt²/(18π²), so a quantum is under a tenth of it at any step over 15 ms (DERIVED).
- The warm half is a named `Resolution` at `Bars`.
- **f64 ranking, a real finding, fixed.** The seeds (distance from the centroid plus the warm bonus) and the split vertex (the larger normalised excess) were ranked in f64 over exact integers. f64 was deterministic and symmetric under exact lattice turns and mirrors, so frames and arrival order agreed. But it could change the kept set. Two candidates whose exact scores tie, as in a symmetric shape, can carry different numerators and denominators, which convert to doubles an ulp apart, so the tie fell to rounding and not to the lesser identity. Two scores within f64 resolution, about 10⁻⁷ quanta, could also misorder. Either choice gives a valid outline, but a different one. Both rankings now run in whole quanta: the integer square root of exact squared distances, floors of exact ratios, and the centroid rounded half away from zero. Ties go to the lesser identity. No instance was observed, and all 27 tests pass unchanged.

**Error handling.** `quantise`'s assert says why the bound holds. `rest_speed`, each point's `normal_speed` and its warm impulse are asserted finite where read. The τ assert prints gravity. `ratio_order` asserts positive denominators. `map_or(0, …)` cites Avian's `prepare_solver_bodies` and `SolverBodyInertia::new`.

**Brevity.**
- `Surface::slot` and `Surface::opposite` hold the across-the-edge lookup.
- `deepest` takes the lists and enumerates them.
- The `HULL_TOLERANCE` doc keeps unit and reason. The coefficients fact lives in `reduce_contacts`'s doc, and `gap_tolerance` keeps its formula. `OVERMATCH_PATCH.md` names `Gravity`, `Time<Substeps>` and `ContactSoftnessCoefficients`.
- The `src/cost.rs` parenthetical is cut, the drop-fixture doc has no history, and the loaded-vertex test uses `corners(5.0)`.
- This report's design rows point at the code.

**Parallel work.** An insertion now takes its two buffers and puts them back cleared, so their capacity is kept. Before, `mem::take` dropped a spilled buffer at every insertion. This was the three-line change.

## The twisted tilted arm

Coordinator message 3, in this bay.

The failing case: `Grid { nx: 12, nz: 3, spacing: 0.2, salt: 2, tilt: [0, 0], twist: 0.37, rock: 0 }` at τ_g = 0.4314 mm (452.4 quanta), turned onto (0.309, 0.928, −0.206). A temporary print in `select` and a temporary test reproduced it. Neither was committed.

**Evidence (all MEASURED).**
- **Frame.** The reducer's (u, v) is `any_orthonormal_pair` of the cluster normal. Against the f64 basis of the f64 normal, u·u₆₄ and v·v₆₄ are 1 + 1.5·10⁻⁸. Its origin is the corner point n35: it has the least identity because Bevy orders entities with the index inverted, which makes it the highest collider. Each reducer position lies within 0.64 quanta (u) and 0.53 quanta (v) of the exact f64 projection of the unturned point. The reducer's frame is the checker's, mirrored and translated.
- **Gaps.** The integers are identical in both frames: the gap is the penetration, and no turn touches it.
- **Kept set.** 10 of 36 points: n0, n6, n11, n12, n23, n24, n27, n32, n34, n35. The outline is the same five vertices in both frames: n0, n11, n35, n32, n24.
- **Reducer's own lattice.** Every point lies within τ_g. The worst is n1, 328.4 quanta below, against τ_g = 452.4.
- **Checker's lattice.** One point fails: n28, 678.5 quanta (0.647 mm) below.

**The cause: (b), amplified about 10⁴ times.**
- n28 is the exact midpoint of the kept n24 and n32 on the unturned lattice, because the grid is point-symmetric and its rows snap alike. So it lies exactly on the outline edge n24–n32. The kept n27, at gap −905 quanta, lies 0.143 quanta inside that edge.
- At a point exactly on an outline edge, the lower hull is the hull of the kept points on that edge. Here that is the chord n24–n32, at 452.5 quanta. n28's gap is −226, so it reads 678.5 below.
- In the reducer's frame, n28 lies 0.090 quanta inside the edge and n27 lies 0.112 inside. So n28 falls on n27's side of the segment n27–n32, by 0.0003 quanta. The chord there is −724, and n28 lies 498 quanta above the hull.
- A move of about 0.1 quanta therefore changes the hull's height at n28 by 1176 quanta. The sliver facet n24–n27–n32 rises (565.6 + 905)/0.143 ≈ 1.0·10⁴ quanta of gap per quantum across the edge (DERIVED from the numbers above).
- **(a) is ruled out** by the frame and gap rows: the same normal, the same gaps, positions within a quantum.
- **(c) is ruled out** by the reducer's own lattice, where every point is within τ_g.
- **Derived bounds.** Positions disagree by at most `DRIFT` = 2 quanta: rounding 0.71, plus under one for the f32 turn and frame. MEASURED: 0.64 per axis. Gaps disagree by 0. At one place, no multiple of `QUANTUM` bounds the gap disagreement: it is the gaps' spread over the sliver's width, and rounding can leave a sliver as thin as it likes.
- **Physical meaning.** For a rigid motion to meet n28 before n27, the gap would have to change by 10⁴ per unit across the edge. That is a near-vertical relative tilt, not the small rigid motion the law assumes.

**What changed.**
- **Exact height by duality.** The checker's hull height is the most that a plane under every kept point reaches at the place. That is concave and piecewise linear in the plane's slope, so it peaks at one of three kinds of slope: through three kept points, through two and flat along an axis, or flat. All are enumerated in integers. With no shift this is the old exact hull: on this case it reproduces the old readings to the digit (263.500, 678.500, 96.714 …). The facet list and the edge-by-edge line hull are gone.
- **The tilted arm's shift.** It reads the height at its least within 4·`DRIFT` = 8 quanta (7.6 µm) each way, which is a slope penalty of 8 quanta times the slope's sizes. `assert_within`'s doc derives it: the kept combination the reducer measured a point against moves by DRIFT, the point by DRIFT, and its nearest place in the outline by up to 2·DRIFT more.
- **Bounds on the tilted arm.** Across: τ_x + 1 + 2·DRIFT = τ_x + 5 quanta, as before. Along: τ_g + 1 quantum, down from τ_g + 5, because the gaps do not move and so need no lattice term. The +Y arm reads exactly, as before.
- **Coverage.** n28 now reads 549.8 quanta above. Every grid runs on both arms, twisted ones included.
- **Module doc.** It gains one sentence: the tolerances hold on the quantum lattice. Off it, beside an outline edge straight to within a quantum, a point is within τ_g of the surface's least height a few quanta about it.
- **Mutants.** The five mutants were rerun against the rewritten checker. Each has the same reds as the table below: closing 2, warm 5, drop 8, outline 8, float 1 (MEASURED).

**Last pass (coordinator message 4), comments and one test arm.**
- **One owner for each fact.** The hysteresis reason lives at `Bars`, and the module doc points there. `QUANTUM` cites `reduce_contacts`' doc for ω. The dominance fact and its citations live only in `reduce_contacts`' doc. The module doc states the real-space error once: about two quanta past each tolerance, from rounding positions (0.71), gaps and bars (0.5 each) (DERIVED). The gap bound holds there against the least height within a few quanta.
- **Tests.** The supporting plane is defined only at `LowerHull::height`. `TAU` comes from the import. One fixture, `off_axis`, serves both turned arms.
- **New arm.** `a_vertex_past_a_kept_end_is_measured_to_the_segment` also runs on `off_axis`. It passed first time (MEASURED).
- **Proof.** fmt and CI clippy are clean. The targeted readers: 973 passed, 0 failed, 18 ignored, with the 27 reduction tests among them. The module changed in comments only, so the full suite was not rerun.

## Tests and the mutants that kill them (32 Hz × 6)

All tests are in `src/tests/avian_contact_reduction.rs`, 27 in all. The mutants ran from one local build per set, each gated on an environment variable, then were removed with `git restore` and never committed. Every red below was seen (MEASURED). The unmutated build passed 27 of 27.

| Mutant | Red |
|---|---|
| Reads closing speed (one step's advance, closing only) | `every_point_lies_within_the_tolerances_of_the_kept_hull`, `the_kept_set_ignores_tilt_turn_and_closing_speed` (rocking drops the deep point: 4 holders, not 5) |
| Keeps every warm point | `warmth_moves_only_a_point_inside_the_band`, `a_loaded_vertex_holds…`, `an_unloaded_point_does_not_evict…`, `every_point_lies…`, `a_recycled_pair_is_regenerated_after_reduction` |
| Drops the last relief point | `every_point_lies…`, `the_kept_set_ignores…`, `a_near_coplanar_seam…`, `warmth_moves…`, `a_flat_many_hull_seam…`, `an_unloaded_point…`, `a_reduced_body_rests_where_the_whole_one_does_and_sleeps`, `the_gap_tolerance_is_avians_compliance_at_each_pairs_stiffness` |
| Keeps only the outline | the same eight |
| `orient` in f32 | `a_near_coplanar_seam_selects_alike_in_every_frame` (frame 1 keeps the other dimple) |
| `gap_tolerance` doubled | `the_gap_tolerance_is_avians_compliance…` (0.863 mm against 0.431 mm by hand), `a_reduced_body_rests…` (other legs bear) |
| Every pair at the dynamic coefficients | `the_gap_tolerance_is_avians_compliance…` (the kinematic base keeps 4, not 5) |

At 64 Hz the f32 mutant also tripped `the_constraint_graph_holds_one_constraint_per_kept_manifold`; at 32 Hz it does not. The seam test, which owns that mutant, does.

Each test's doc names the invariant it guards and who relies on it. No test was loosened.

## The 16-cell matrix at 64 Hz × 6 (MEASURED, before and after the change)

The fixture:
- long legs at (±1, ±1), and short legs at (±2, ±2) stopping 1.5 mm short;
- each cell read at the body's last awake step;
- legs = which of the eight legs carried impulse, the first four long;
- whole = the unmarked twin, after the change.

The rigid column here is sink less the loaded points' mean overlap. For a level body that cancels by construction, so read it only where it is large: there it is the 1.5 mm of a short leg. The legs column is the finding. Every body slept, before and after.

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

After the change, the kept 8 are the short legs' four outer corners (outline vertices, open by 1.5 mm) and one relief point per long leg.

## Drives at 64 Hz (MEASURED, observations, not prices)

These ran `scripts/aws/drive_price.py local` on a local dev build of `overmatch-server`, with the harness's two headless loadtest clients. The server ran slower than real time, so each run covered a different number of simulation ticks. The table compares ticks 1 to N, the span both runs reached. The workloads diverge once pieces move differently.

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

Neither pile slept within either observation (more than 23.6 s and 23.0 s before; more than 41.9 s and 26.7 s after, where the after runs went further).

## At 32 Hz

Main's step became 32 Hz × 6 (ec6dceba), merged here as 093e3249. In the merge, the lower-hull law and its world test won: main had restated the `BEARING_GAP` doc and the old sink test, and both are gone. Main's other change to the test file (the island-split fixture's settle time) merged cleanly.

**τ_g.** `owner_tolerance` reads τ_g = 0.4314 mm at 32 Hz × 6 (MEASURED), and the witness test derives the same by hand.

**The 16-cell matrix at 32 Hz × 6 (MEASURED, the fix-round build).** All 16 cells bear on the four long legs (11110000), matching the unmarked twin, and every body sleeps. Rigid = sink − δ, δ the mean over loaded points of the compression from their solved impulses. The worst \|Δrigid\| is 0.077 mm, against τ_g = 0.431 mm.

| offset m | drop m | sink mm, reduced / whole | δ mm, reduced / whole | rigid mm, reduced / whole | Δrigid mm | points, reduced / whole |
|---|---|---|---|---|---|---|
| 0 | 0 | 0.208 / 0.011 | 0.226 / 0.014 | -0.019 / -0.002 | -0.016 | 8 / 128 |
| 0 | 0.002 | 0.217 / 0.000 | 0.224 / 0.017 | -0.007 / -0.017 | +0.010 | 8 / 128 |
| 0 | 0.005 | 0.220 / 0.012 | 0.224 / 0.018 | -0.004 / -0.006 | +0.002 | 8 / 128 |
| 0 | 0.01 | 0.216 / 0.004 | 0.224 / 0.017 | -0.008 / -0.013 | +0.005 | 8 / 128 |
| 0 | 0.02 | 0.212 / 0.007 | 0.222 / 0.020 | -0.011 / -0.013 | +0.003 | 8 / 128 |
| 0 | 0.04 | 0.220 / 0.000 | 0.225 / 0.019 | -0.005 / -0.019 | +0.014 | 8 / 128 |
| 0 | 0.08 | 0.217 / 0.008 | 0.222 / 0.019 | -0.005 / -0.011 | +0.006 | 8 / 128 |
| 0 | 0.16 | 0.475 / 0.340 | 0.227 / 0.015 | +0.249 / +0.325 | -0.077 | 8 / 128 |
| 0.3 | 0 | 0.226 / 0.051 | 0.229 / 0.055 | -0.003 / -0.004 | +0.000 | 8 / 32 |
| 0.3 | 0.002 | 0.227 / 0.053 | 0.229 / 0.055 | -0.002 / -0.002 | -0.000 | 8 / 32 |
| 0.3 | 0.005 | 0.225 / 0.052 | 0.229 / 0.055 | -0.004 / -0.003 | -0.001 | 8 / 32 |
| 0.3 | 0.01 | 0.221 / 0.049 | 0.227 / 0.055 | -0.006 / -0.006 | +0.000 | 8 / 32 |
| 0.3 | 0.02 | 0.209 / 0.056 | 0.221 / 0.055 | -0.012 / +0.001 | -0.013 | 8 / 32 |
| 0.3 | 0.04 | 0.219 / 0.049 | 0.224 / 0.055 | -0.004 / -0.006 | +0.002 | 8 / 32 |
| 0.3 | 0.08 | 0.216 / 0.058 | 0.221 / 0.055 | -0.005 / +0.004 | -0.008 | 8 / 32 |
| 0.3 | 0.16 | 0.583 / 0.367 | 0.224 / 0.055 | +0.359 / +0.313 | +0.046 | 8 / 32 |

Observations:
- The reduced δ, about 0.22 mm (0.52 τ_g), is each long leg's single kept point carrying a quarter of the weight. It matches F/(m_eff·ω²) with m_eff about half the body's mass at a leg 1.4 m off the centre (DERIVED).
- At the 0.16 m drop, both bodies sink 0.25 to 0.36 mm more than their compression explains at the last awake step. That is alike in the reduced and whole bodies, so it is the fixture's settling, not reduction.
- The finding counted 6 of 16 cells failing on the old rule at 32 Hz.

**Drives at 32 Hz (MEASURED, observations).** These compare merged main (ec6dceba, old rule) with this branch (093e3249), on local dev builds over ticks 1 to N, the span both runs reached. The workloads diverge as pieces move differently.

| | house-and-hall, main → branch | junction rubble, main → branch |
|---|---|---|
| ticks compared | 1–1901 (59.4 s sim) | 1–1142 (35.7 s sim) |
| points/tick: mean, p95, max | 722, 3321, 3678 → 823, 3723, 4787 | 4796, 8570, 8863 → 4113, 7181, 7865 |
| manifolds/tick: mean, p95, max | 220, 985, 1097 → 250, 1113, 1439 | 1437, 2558, 2644 → 1268, 2186, 2389 |
| piece–piece points/tick, mean | 307 → 371 | 2077 → 1702 |
| groups offered | 8,683 → 30,308 | 70,295 → 47,317 |
| landing whole | 496 → 393 | 2,434 → 1,634 |
| `relief_kept` (main: `overlap_whole`) | 0 → 286 | 0 → 718 |
| warm points removed | 898 → 3,620 | 7,307 → 9,031 |
| cold points kept | 6,485 → 106,600 | 90,847 → 117,468 |
| awake piece-ticks | 160,034 → 134,482 | 429,397 → 386,136 |
| awake peak | 366 → 311 | 713 → 629 |
| awake at tick N | 65 → 56 | 672 → 537 |

Neither pile sleeps within the observation. The hall settles by about 30 s sim in both runs to a plateau that never sleeps: 64 to 68 awake pieces on main, 56 on the branch, about 450 points in both. The junction rams again and again.

**Surprise:** at 32 Hz the hall keeps more points on the branch than on main: mean +14 %, max +30 %. At 64 Hz the change gave −27 %.
- The excess sits in the collapse transient. At 25 s sim the branch has 3,980 points in 142 groups against main's 2,966 points in 17 groups.
- The branch was offered 3.5× the groups and kept 16× the cold points.
- A likely reading, not verified: the law keeps every outline vertex whatever its gap. The old rule dropped open points beyond 2 mm. At 32 Hz the speculative margin is wider, so more open outline points exist.
- The junction keeps 14 % fewer points on the branch. Awake piece-ticks fall in both scenarios.

The drives predate the fix round. Its changes to the law are the rankings (which valid outline, never whether the bound holds) and the asserts. They were not re-driven.

## Backlog

- **destruction-50** (new): `HULL_TOLERANCE` is an `Unknown` with no recorded reason; settle it by a sweep over the drives' piles.
- **destruction-40** (`src/net/ram.rs`, the `retired` count) stays. This lane's edit to that file is a one-line rename of a forwarded counter. The row asks for a trace of floor-retirement ordering against the solver-time readout, which is untouched here.
- **sim-step-32** arrived with main and is deleted in the merge commit 093e3249. Its fault (reduction reading last step's impulse and an absolute gap as load) is the rule this lane removes. Its witness, the drop sweep, passes at 32 Hz in all 16 cells.

## Not verified

- **Cost:** pass and solver time, local or hosted. The brief says time nothing.
- **The hall's extra points at 32 Hz:** the cause (open outline vertices under the wider speculative margin) is a reading, not measured.
- **The fix round in the drives:** not re-driven (above).
- **Redundant warm vertices:** whether one occurs in play. It is conservative where it does.
- **Hosted counts:** the three-arm hosted comparison in the design (main, lower hull, no reduction) is the orchestrator's.
