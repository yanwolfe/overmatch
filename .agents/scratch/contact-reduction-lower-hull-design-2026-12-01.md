# Contact reduction: keep the lower hull of the gaps (design, 2026-12-01)

Read-only design by a planner (Opus) from the 32 Hz switch lane's finding (backlog sim-step-32,
`hz32-switch-report.md` on `lane/agent-aa6ffe1bab82f9db3`). Nothing built or run. Line numbers are
main's. Verify code claims before relying on them.

## Facts
- `reduce_contacts` runs in `NarrowPhaseSystems::Last` (`src/avian_ext/contact_reduction.rs:418-423`)
  on touching, constraint-generating, hook-free pairs whose two bodies are both marked and
  non-static (474-494); groups in parallel from 8 up (543-547).
- Static pairs excluded because reducing piece–terrain contacts doubled awake piece-ticks on twelve
  collapsing houses (MEASURED, commit a52ce7ca, under the first rule; never re-measured).
- Per point: position, penetration, `normal_speed`, warm impulse, feature ids (206-228).
  "Bearing" = `gap_ahead ≤ BEARING_GAP` (2 mm) or carried (286), `gap_ahead = gap − closing·dt`
  (221). "Carried" = `warm_start_normal_impulse > 0` (222).
- Keeps, per 20° normal cluster, the vertices of two projected hulls (bearing, carried), simplified
  to `HULL_TOLERANCE` 1 cm (298-307, 352-358). Group stays whole on a landing (156-162), past
  `MAX_NORMALS`, or when a removed point is > 20 mm deeper than the deepest kept (236-251).
- The failing test (`tests/avian_contact_reduction.rs:792-823`): short legs 1.5 mm short; allowance
  0.75 mm chosen, not derived.
- Saving measured as counts only: disabling reduction raised points 1,680 → 3,383 and manifolds
  588 → 955 in one parked-on-rubble pose (MEASURED, `park-creep-diagnosis-2026-11-18.md:129-132`);
  the pass costs 0.81 % of hosted tick CPU, solver contact stages about 14 % (MEASURED,
  `hosted-profile-2026-11-29.md:95-134`). No hosted on/off comparison.
- Soft-contact resting depth δ = F/(m_eff·ω²), ω² = bias·mass_scale/(impulse_scale·h)
  (`plugin.rs:625-650`, `softness_parameters/mod.rs:64-79`): reproduces the lane's sweep (DERIVED
  0.23 / 0.057 mm on long legs at 32 / 64 Hz against 0.19–0.23 / 0.042–0.057 MEASURED).

## The truth
Along one normal a small rigid motion changes every gap by an affine function of in-plane
position. By Farkas' lemma point j is redundant iff (x_j, g_j) lies on or above the lower convex
hull of the others. Keep every lower-hull vertex and let the solver choose which bear. Closing
speeds from a rigid twist are affine too, so the hull of `gap` equals the hull of `gap_ahead`:
speed does not matter. Clusters reduce independently (conservative). Last tick's impulse belongs in
warm-start continuity and hysteresis only.

## Options
(a) lower hull on gaps: chosen. (b) carried requires contact: fails 5/16 at 32 Hz, 10/16 at 64 Hz
(MEASURED); rejected. (c) wrench-cone extremes ignoring gaps: today's bearing hull; with a deepest
point it flickers (MEASURED, ca42f91b). (d) leave relief clusters whole or drop reduction: 2.0×
points, 1.6× manifolds (MEASURED), about +12–14 % tick CPU in rubble (DERIVED).

## Decision: (a)
- τ_g = |gravity|/ω² from Avian's dynamic coefficients and substep h, computed in
  `reduce_contacts`: the depth at which a soft contact holds a point's own effective weight (0.43 mm
  at 32 Hz, 0.11 mm at 64 Hz, DERIVED). τ_x stays `HULL_TOLERANCE`.
- Per cluster: (1) x = (p·u, p·v), g = −penetration, warm = impulse > 0, g̃ = g − (warm ? τ_g/2 : 0).
  (2) Sort by (x.x, x.y) `total_cmp`, then g̃, then identity; dedupe equal x. (3) Outline by strict
  monotone chain. (4) Douglas–Peucker scoring each vertex max(across/τ_x, (ĝ_ab − g̃)/τ_g), split
  above 1. (5) Fan-triangulate the kept outline; flip edges to the lower hull in (x, g).
  (6) Relief: score every other point s = h(x) − g̃ in its triangle; while max s > τ_g insert the
  top point (ties to lesser identity), flip, rescore.
- Output retains in place; warm matching unchanged.
- Deleted: `BEARING_GAP`, `gap_ahead`, the carried hull, the overlap check,
  `ReductionStep::{delta_secs, overlap_slop}`, `overlap_whole` (→ `relief_kept` in `src/cost.rs`,
  `src/net/ram.rs`).
- Pure per group, committed in pair order.

## Tests
Pure function over leg grids (heights 0, ±τ_g/2, ±2τ_g, any tilt, twist, warm subset, pair order):
every point within τ_x across and τ_g along of the kept hull; kept set independent of tilt, twist
and warm impulses outside the hysteresis band. World: the 16-cell sweep at the owner's step against
an unmarked twin: −δ_full ≤ sink_red − sink_full ≤ τ_g + δ_red with δ read from that run's solved
impulses; then the reduced body sleeps (replaces the test at 792). Existing tests kept; the
interior point 10 mm deeper in the flat-seam test is now relief and kept.

## Cost and expectations
Flat 64-point cluster about 8–10k flops against 3–4k today (DERIVED); pass 0.8 % → 1.5–2.5 % of
hosted tick CPU. All 16 cells rest on the long legs. Host: three arms (main, lower hull, no
reduction), house-and-hall and junction rubble, four rounds; kept points between main's and about
1.3× main's; more than the no-reduction arm, or double the awake piece-ticks, means the law is
wrong.

---

# Amendments after the second mind's review (decided; these override the text above)

1. **Existing tests.** `only_points_that_bear_shape_the_footprint`
   (`src/tests/avian_contact_reduction.rs:271`) and `a_point_closing_within_the_step_bears` (:459)
   assert the old law (an open outside point dropped): under the lower hull it is an outline vertex
   and kept; delete or restate each as the new law's invariant. `an_interior_overlap_past_the_slop_
   keeps_the_group_whole` (:479) tests the deleted rule: delete. `a_loaded_vertex_holds_inside_the_
   tolerance…` (:303) must keep passing: keep today's across-plane hysteresis (the τ_x/2 `bonus`,
   `contact_reduction.rs:352-358`) on the across term.
2. **Degenerate clusters.** A kept outline of two vertices or collinear points has no fan: use the
   1D lower hull along the line. Points Douglas–Peucker dropped lie outside the kept polygon: they
   are already judged, skip them in relief. Never divide by τ_g: compare `ĝ − g > τ_g` (zero
   gravity gives τ_g = 0).
3. **Exact predicates.** Work in a cluster-local origin with quantised integer coordinates and
   i128 determinants for every orientation and below-plane test; the quantum is a `Resolution`
   with its reason (finer than any gap the solver resolves; state the derivation). Ties are then
   exact, coplanar diagonals cannot change a score, the result is order-independent and flips
   terminate.
4. **Hysteresis.** Build the surface on true g. The warm preference lives in the entry bar: a cold
   point enters at s > τ_g, a warm one at s > τ_g/2, ranked by s over its bar. The bound "every
   point within τ_g of the kept hull" is then exact. The half is a `Resolution`: say what it buys
   (among near-coplanar relief points the first pick is decided by micron noise; the warm
   preference makes the choice stick).
5. **τ_g** is a `Resolution` that follows Avian's contact softness, which follows the step: label
   it so, with ω = 2π·1.5·min(1/(2dt), 0.25/h) confirmed in source. Check which coefficients a
   kinematic–dynamic pair solves with (`non_dynamic` would make τ_g a quarter) and use the pair's
   own.
6. **Clusters.** Within a 20° cluster normals differ, so the hull is an approximation there (the
   same one today's rule makes): state it; do not call it conservative.
7. **World test.** Assert the derived form |(sink_red − δ_red) − (sink_full − δ_full)| ≤ τ_g (the
   rigid rest pose with soft compression removed), and that the same legs carry impulse as in the
   unreduced twin. The 16 cells are fixture data.
8. **Cost.** Relief uses per-triangle conflict lists (rescoring every point per insertion is about
   5M flops for a rough 200-point cluster, DERIVED). The "at most 1.3× main's points" expectation
   has no derivation: drop it; report kept points as an observation.
9. **Docs.** Update the module doc and the account in
   `vendor/avian3d-0.8.0-overmatch/OVERMATCH_PATCH.md:766-806`.
10. Soft contacts: fewer kept points sink deeper under load, in a stack by many τ_g; unchanged from
    today's rule and not bounded by this design: state it, do not claim otherwise.
