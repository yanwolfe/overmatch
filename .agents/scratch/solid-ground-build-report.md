# Solid ground: build report

Subject: the game's server physics (loose rubble and hulls on the terrain), game state only.
Builds `.agents/scratch/solid-ground-design-r2-2026-12-01.md` on `lane/solid-ground`, based on
`b257376e`. Code commit `69e64e80`. The shipped step is 64 Hz × 6 (`sim_tick::SIM_STEP`).

## Status

Built and green. The proof run on the code commit:
- `cargo fmt --all --check`: passed.
- CI clippy (`--workspace --all-targets --features dev_ui,bitprobe -D warnings`): passed.
- `check --no-default-features --bin overmatch-server`: passed. Its two dead-field warnings in
  `src/tank/model.rs` were there before this lane.
- Targeted tests (`avian_ext terrain_grid world debris track construction tests::avian_
  tests::parry tests::solid_ground`): 965 passed, 0 failed (MEASURED).
- The drive-bed witness ran.

## Mechanism, step by step

1. **The hook declines a pair without a heightfield.** `solid_ground::contacts` returns `false`, so
   Avian runs its own query.
2. **Surface contacts are parry's.** `parry_contact_manifolds` is the same call Avian makes, split
   out of `contact_query::contact_manifolds`. Test 3 checks the two give the same answer bit for
   bit.
3. **Candidates.** `HeightField::map_elements_in_local_aabb` walks a box from the posed hull's low
   corner to (its high x, the field's top, its high z). This defeats the cell skip for cells wholly
   over the box.
4. **What is skipped.** A triangle is skipped when a parry manifold with points carries its
   field-side sub-shape id. It is also skipped when its highest corner is under the hull's lowest
   point.
5. **The lower envelope.** It is the faces whose posed normal has `y < 0`. The clip of each face's
   plan against the triangle's closed plan is built from its vertices, which come in three kinds:
   - a face vertex inside the triangle, with points on its boundary kept;
   - a hull edge crossing a triangle edge strictly;
   - a triangle vertex under a lower face, lifted onto that face.

   The depth is the signed distance to the triangle's plane. A triangle counts as buried when some
   corner has depth `< 0`. Every corner with depth `≤ reach` becomes a point. A cuboid and a convex
   polyhedron go through one code path, `Hull` (the cuboid only supplies its vertex, edge and face
   tables). Any other shape against the terrain panics, naming its type.
6. **Normal and depth.** The normal is the triangle's face normal. The depth is to that
   triangle's plane.
7. **Anchors.** Each point is built with `TrackedContact::flipped`. On the field side it sits at
   `q − d·n` on the plane; on the body side it is the corner in the body's frame. Avian's
   conversion then runs unchanged (`convert_contact_manifolds`).
8. **Shared edges.** A corner on an edge or node is emitted once when it is held by supplemented
   triangles with bit-equal normals. The lowest-id triangle emits it. On a cell's diagonal that is
   the left triangle, which is the one `HeightGrid::height_at` assigns the edge to. At a crease,
   each triangle emits its own copy. Supplements are never deduplicated against parry's points.
9. **Identities.** Every id sets `SUPPLEMENT = 1 << 29`.
   - Terrain side: `face(T | bit)`.
   - Body side: `vertex(v)` for a hull vertex; `edge(3e + k)` for a crossing; `vertex(N + 3f + w)`
     for a triangle vertex under a face.
   - The id < 2^29 bound is asserted for each triangle.
10. **Combination.** Parry's manifolds come first, unchanged. Supplements follow in triangle-id
    order, merged into one manifold for each bit-equal field-side normal.

**The skirt.** `heightfield_collider(grid, floor_m)` puts one ring of samples at the floor around
the grid and marks those cells `CELL_REMOVED`, with a span of `world/(n−1)·(n+1)`. It asserts
`floor ≤ lowest sample`; the map load gate already refuses such a floor (`map/play_area.rs:106`).
`world.rs` passes `map.play_area.floor_m()`. Test fixtures pass `FIXTURE_FLOOR_M = −100`.

## Fork lines

92 lines added (MEASURED, `diff --minimal -ruN` against the published 0.8.0 crate):
- Hook: 31 (`narrow_phase/mod.rs` 17, `system_param.rs` 14). The design estimated about 40 for
  everything.
- Split: 61 (`contact_query.rs`).

The Avian fork goes from 1117 to 1209 lines.
- `OVERMATCH_PATCH.md` gains two sections:
  - the hook, classed as a game divergence with seam `solid_ground.rs`;
  - the split, classed as an upstream-adoptable API gap.
- New drafts: `upstream/avian-contact-source.md` and `upstream/avian-contact-manifold-split.md`.
- The README table gets a row for the split only, because the table excludes game divergences.
- The census is 23 rows. The bevy_pbr and lightyear_netcode totals are carried over from the last
  census, because their pristine archives were not cached.

The parry fork is unchanged.

## Measurements

### Per-step counts

A temporary probe (uncommitted, now deleted) ran after `NarrowPhase` and before `Solver`. The
drives were the local rehearsals (`drive_price.py local`) at the shipped step. Counts are summed
over pair-steps up to the probe's last report, all MEASURED.

| | junction-and-house-rubble (3072 steps) | house-and-hall (4096 steps) |
|---|---|---|
| terrain pairs | 1,374,915 (447.6 a step, DERIVED; max 753) | 570,524 (139.3; max 507) |
| pairs with supplements | 189 | 19 |
| supplemented triangles | 197 (max 2 a step) | 21 (max 3) |
| supplement manifolds | 195 (max 2 a step) | 21 (max 3) |
| pairs over four manifolds, all | 56,012 (max 43 a step) | 4,787 (max 12) |
| …of them with supplements | 71 | 1 |
| …pushed past four by supplements (parry's own ≤ 4) | 26 | 1 |
| points at contact tolerance, all / pruned | 6,807,359 / 1,250,577 | 1,086,205 / 225,383 |
| supplement points / pruned / kept | 658 / 42 / 615 | 85 / 13 / 71 |
| deepest supplement point | 0.487 m | 0.539 m |
| fastest rise of a body holding a supplement | 1.91 m/s | 0.61 m/s |

The pruning counts recompute the source at `contact_tolerance × length unit`. Avian's own per-pair
reach also adds the speculative margin, so these counts are a DERIVED estimate of what Avian
prunes. Parry's own manifolds push pairs past four manifolds about 2000 times as often as the
supplements do (56,012 against 26, MEASURED).

### Drive-bed digest

`heightfield_drive_bed`, one row per phase:

| phase | before (`b257376e`) | after (`69e64e80`) | ring only (after, hook not installed) |
|---|---|---|---|
| settle after spawn | `5048e909f5b42ee2`, ends (10.505624, 33.68829, 4.923164) | `5da7f2fb74f74ca6`, ends (10.505731, 33.688293, 4.9235334) | `5da7f2fb74f74ca6` |
| settle after the turn | `37109a2ac3ba86df` | `0dcf141560d24c72` | `0dcf141560d24c72` |
| straight drive | `8fab9ffbdaee4b5b`, ends (10.530489, 32.990467, 53.22857) | `5f000a78b020463a`, ends (10.530591, 32.99044, 53.229103) | `5f000a78b020463a` |

All MEASURED. The design expected the digest to stay the same. It changed, and the cause is the
ring, not the law:
- **The law contributes nothing here.** The probe counted no supplement anywhere in the bed. With
  the hook left uninstalled and the ring kept, all three digests match the "after" build bit for
  bit.
- **The ring changes the vertex arithmetic.** Parry places column j at
  `(−0.5 + j/(ncols−1))·scale`, and the ring changes both `ncols` and `scale`. Emulating the
  arithmetic in f32, 496 of the 1025 grid-line coordinates on each axis change in their last bits
  on the shipped 1500 m grid (DERIVED). The surface is the same to within an ulp, about 6e-5 m at
  750 m.
- **The effect on the tank.** The difference grows to sub-millimetre end-pose differences
  (0.1 mm in x, 0.5 mm in z). During the settle the tank touches the ground at 59 points instead
  of 57 (MEASURED).
- **The arithmetic cannot be kept exact without changing parry.** The design rules out a parry
  change, so I kept the ring.

### Retirement warnings at 64 Hz × 6

These count `retiring piece below the play-area floor` in one local drive each.

| drive | before | after |
|---|---|---|
| junction-and-house-rubble | 0 (chunks fallen 497 / 511) | 0 (454 / 424) |
| house-and-hall | 0 (407 / 353) | 0 (407 / 208) |

All MEASURED. The worlds part early from run to run, so the rows compare counts, not pieces. At the
shipped step, losses happen in 0 or 1 of a drive (`lost-pieces-32x6-2026-12-01.md` §5), so one
drive per arm cannot show the fix. What does show it is the probe: 189 and 19 pair-steps in which
parry gave a buried triangle no point and the law answered it.

### Lift of born-embedded chunks (observation)

The probe did not separate born-embedded chunks from pieces pressed under by a belt. Across all
bodies holding a supplement, the fastest upward speed was 1.91 m/s (junction) and 0.61 m/s
(house-and-hall), and the deepest supplement point was 0.49 m and 0.54 m (MEASURED). A 1.91 m/s
rise is what a free fall of 0.19 m gives (DERIVED, v²/2g). No piece was seen thrown.

## Deviations

1. **The drive-bed digest moved.** The cause is the ring's float arithmetic; see Measurements.
2. **Test 2 compares the posed field only for the box on a vertex.** For the level, yawed and
   edge turns, the box has a face that is vertical in the field's frame. Posing the field off the
   origin rounds that face's normal to a tiny negative `y`, which makes it a lower face. Its upper
   edge then adds corners at their own shallower depth: 20 points against 18 (MEASURED).
   - This is the design's sign rule as decided. There is no threshold, and the module doc states
     the behaviour.
   - The extra points carry the same normal and a smaller depth.
   - Test 2 runs the reversed-order, scaled and hull comparisons for every turn.
3. **Test 2 does not use child colliders.** It covers a scaled collider and an offset, turned field
   through direct calls. The narrow phase passes each collider's own world pose, so an offset child
   is a posed collider (DERIVED).
4. **Test 8 asserts unique ids among supplemented points only.** Parry's own heightfield points
   repeat ids across a pair's manifolds; one pair showed (0xC000000B, 0x40000001) twice (MEASURED).
   That behaviour predates this lane, and the matcher's anchor ranking handles it.
5. **Test 11 reads the support from `warm_start_normal_impulse` per substep.**
   - `normal_impulse` adds the accumulated impulse on every solve pass. It reads 8.64 N against a
     4.24 N weight share, 2.04 times (MEASURED), as `contact_transfer.rs` already documents.
   - With `warm_start_normal_impulse`, the 1 % agreement holds on the level and the slope.
6. **Test 13 uses a load of 40,000 box weights.**
   - At 20,000 the box rests 7.7 cm deep and never gets under (MEASURED).
   - At 40,000 it sinks 46.7 m in one second and keeps its contact every step (MEASURED). That is
     the soft contact giving way under the load.
   - At 60,000 and above it tumbles sideways off the 12 m fixture grid (x = 6.76 m against a 6 m
     half-width) and loses its ground over the removed ring, as it would at any map edge
     (MEASURED / DERIVED).
   - The test stops loading once the box is wholly under, then releases it.
7. **Pairing is asserted after the first physics step.** Tests 5 and 10 run two updates, because
   the first update spawns. The slide witness (test 12) requires touching from the first step
   that pairs the box. At tick 0 the box stands 5 mm over the ground, which is the fixture's drop.
8. **I added a fail-fast `floor ≤ lowest sample` assert to `heightfield_collider`.** The design
   does not mention it.

## Tests (design number → test → invariant)

1. `tests::solid_ground::a_buried_box_is_held_at_its_depth_under_each_triangle_along_its_normal`:
   each envelope corner over a triangle is pushed along the triangle's up normal by its depth to
   the plane, for a level, yawed, edge and vertex box on a flat and a sloped field.
2. `…::the_answer_follows_pair_order_pose_scale_and_hull`: the reversed pair gives the normal
   negated and the ids swapped; a scaled cuboid and the hull of its corners give the same points;
   the answer follows the field's pose.
3. `…::a_body_on_or_over_the_ground_gets_avians_own_answer`: a body over, touching or 1 mm into the
   ground gets Avian's manifolds bit for bit, in both orders.
4. `…::only_a_triangle_parry_leaves_unanswered_is_supplemented`: parry's manifolds come first and
   unchanged, and only the triangles parry dropped are supplemented.
5. `…::a_body_under_the_lowest_sample_is_paired_and_comes_out_to_rest`: a body under the lowest
   sample is paired in its first step and rests on the surface.
6. `…::a_body_buried_under_a_ridge_or_a_valley_comes_out`: a body buried at a fold comes out and
   rests.
7. `…::a_beam_over_many_triangles_comes_out_level`: a beam is answered along its whole length.
   Edge and vertex support are covered by test 1's turns.
8. `…::a_supplemented_point_keeps_its_own_warm_start`: supplemented ids are unique in the pair and
   stable, and a matched point carries its impulse forward.
9. `…::a_buried_sleeper_comes_out_when_woken_and_sleeps_again`: a woken buried sleeper is pushed
   out and sleeps on the surface.
10. `track::stop_contacts::tests::a_buried_stop_face_bears_its_supplements_with_the_grounds_grip`:
    in the shipped composition, a buried belt face keeps its supplemented points through the belt
    hook, with the ground's grip.
11. `…::a_resting_box_bears_its_weight_on_the_surface_alone`: a resting box gets no supplement, and
    its contact carries its weight's share across the slope.
12. `terrain_grid::tests::a_frictionless_edge_slides_across_flat_terrain_at_speed`, strengthened:
    the edge touches every step once paired, with a gap of at most 1 cm.
13. `…::a_pressed_body_keeps_its_ground_and_returns_when_released`: a box pressed wholly under keeps
    its contact every step, then comes out once released.

One extra test: `tests::avian_narrow_phase::a_contact_inside_the_speculative_distance_is_found_past_the_bounds`.
The bounds test that the source sits behind reaches as far as the query, speculative term included.
It closes backlog destruction-30.

Test share: 834 test lines against 460 lines of law (MEASURED, numstat). These are the 13 tests
the design lists.

## Backlog

- Closed destruction-12 (the ground has no inside).
- Closed destruction-30 (the speculative reach's witness, `system_param.rs` / `avian_narrow_phase.rs`).
- Left destruction-04 open. It names `construction/breakage/tests.rs`, and this lane's edit there
  is only the mechanical signature migration.
- Main has since added a second row with the id destruction-30 (`src/debris.rs`), which this lane
  does not touch.

## What I could not verify

- **That loose pieces stop being lost at the shipped step.** Losses are too rare in one 64 Hz drive
  (0 before and 0 after). The cure is shown only by the law's tests and the probe's answered
  buried triangles. A 32 Hz drive or repeated drives would show it, which is the orchestrator's
  pricing lane.
- **Cost.** Nothing was timed.
- **Shapes other than a cuboid or a convex polyhedron against the terrain.** These panic by
  design.
  - None was met in the two drives, the drive bed or the 965 targeted tests (MEASURED, 0 panics).
  - The sandbox wall's compound chunks meet no heightfield (DERIVED, grep).
  - A future shape on the terrain must be one of the two kinds.
- **The vertical-face rounding case** from deviation 2. Its effect on a resting or sliding body
  with a vertical face, posed off the field's frame, is not measured.
- **Child colliders offset from their body,** in the ECS.
- **Out of scope per the design:** the burial-release audit, the floor gate and hosted pricing.
