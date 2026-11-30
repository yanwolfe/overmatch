# Solid ground: build report

Subject: the game's server physics (loose rubble and hulls on the terrain), game state only.
Builds `.agents/scratch/solid-ground-design-r2-2026-12-01.md` on `lane/solid-ground`, based on
`b257376e`. Code commit `69e64e80`. The shipped step is 64 Hz × 6 (`sim_tick::SIM_STEP`).

## Status

Built and green after two fix rounds on the six lenses' review. The proof run on the second:
- `cargo fmt --all --check` and CI clippy (`--workspace --all-targets --features dev_ui,bitprobe
  -D warnings`): passed.
- `check --no-default-features --bin overmatch-server`: passed. Its two dead-field warnings in
  `src/tank/model.rs` were there before this lane.
- Targeted tests (`avian_ext terrain_grid world debris track construction tests::avian_
  tests::parry tests::solid_ground`): 964 passed, 0 failed (MEASURED).
- The drive-bed witness ran; its three digests equal the code commit's (`69e64e80`) bit for bit.
- 964, not the code commit's 965: round one deleted the beam, sleeper and pressed-box tests and
  added the sinking-box sweep and the skirt witness; round two added and deleted none.

## Mechanism

The law, its corners and its ids: the module doc of
`src/avian_ext/solid_ground.rs`. The skirt: `terrain_grid::heightfield_collider`'s doc. `world.rs`
passes `map.play_area.floor_m()`; test fixtures pass `FIXTURE_FLOOR_M = −100`.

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

The same probe and drives after fix round two, one manifold per buried triangle (all MEASURED):

| | junction-and-house-rubble (2560 steps) | house-and-hall (3840 steps) |
|---|---|---|
| pairs with supplements | 91 | 35 |
| supplemented triangles, = supplement manifolds | 103 (max 3 a step) | 47 (max 4) |
| pairs over four manifolds, all | 53,482 (max 46 a step) | 17,605 (max 38) |
| …pushed past four by supplements | 3 | 4 |
| supplement points kept | 340 | 159 |
| deepest supplement point / fastest rise | 0.487 m / 1.56 m/s | 0.539 m / 0.53 m/s |
| retirement warnings, panics | 0, 0 | 0, 0 |

Each drive's world parts differently, so the two tables compare one drive each, not the laws. The
grouping can only change a pair holding two buried triangles of one plane; pairs pushed past four
went from 26 and 1 to 3 and 4, inside the drive-to-drive spread.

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
- **The ring was kept, though the arithmetic could be kept exact.** Padding the grid with
  (n−1)/2 removed cells per side, at the floor, doubles the cells per axis and keeps every interior
  vertex bit-identical: 0 of 1025 coordinates differ on the shipped grid (DERIVED, f32 emulation).
  It costs about 12.6 MB (DERIVED: 3,147,776 extra samples at 4 B, before the cells' status
  bytes). The ring stays because the collider and `HeightGrid` never agreed bit for bit (the oracle
  test's 3 mm tolerance), so the old digest was not a fact to keep.
- **Two triangle readings.** Parry's contact walk builds a cell's far vertex as `x0 + cw`;
  `triangle_at_id` builds it as `−0.5 + cw·(j+1)`. With the ring the two can differ by an ulp at a
  shared vertex (DERIVED). The law reads `triangle_at_id`, not the walk's triangle, so a vertex is
  bit-identical in every cell that holds it; its points can sit an ulp off parry's own for the same
  triangle, far under `AGREE_M`.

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
   After both fix rounds its three digests still equal the code commit's (`69e64e80`) bit for bit:
   no body is buried in the bed, so no change to the law can reach it.
2. **No triangle owns a shared corner (fix round two).** Each buried triangle gives its whole
   closed clip in a manifold of its own, so a corner neighbours share is a point of each, as at a
   crease and as parry's per-triangle manifolds are. Both earlier ownership rules are gone. Under
   bit-equal normals, the level field gave one corner, (0, −0.9, −0.62), from two triangles
   (MEASURED, round one), because the rounded normals differ from cell to cell. Under the exact
   sample plane, the structure turned on whether f32 samples were exactly coplanar, and the owner
   changed as the lowest-id buried triangle did.
3. **The sloped fixture is 0.08 m/m again.** Round one's 0.0625 served the exact-plane rule only.
4. **Tests 5, 6 and 8 keep their box awake.** With sleep on, the box under the ridge came out,
   rocked on the ridge and slept mid-rock, 1.7 cm over the facets with ω = 0.32 rad/s (MEASURED).
   Its kinetic speed² was about 0.016 against the rest law's 0.0225 (DERIVED), which ignores the
   potential energy a box on a ridge still has: a finding about `avian_ext::rest_test`, not this law
   (destruction-45).
5. **Test 2 compares the posed answer as holding, not equal.** A face vertical in the field's frame
   rounds into the lower envelope under some poses and adds corners at their own shallower depth: 20
   points against 18 (MEASURED, first build). Every unposed point is in the posed answer for every
   turn. The hull is matched as a set, not by sorted coordinates.
6. **Test 2 does not use child colliders.** The narrow phase passes each collider's own world pose,
   so an offset child is a posed collider (DERIVED).
7. **Test 8 asserts unique ids among supplemented points only.** Parry's own heightfield points
   repeat ids across a pair's manifolds; one pair showed (0xC000000B, 0x40000001) twice (MEASURED).
8. **Pairing is asserted after the first physics step.** The first update spawns.

## Tests (design number → test → invariant)

1. `tests::solid_ground::a_buried_box_is_held_at_its_depth_under_each_triangle_along_its_normal`:
   for a box inside a cell and one wider than a cell, each lower corner, the grid node under the box
   and a bottom edge's crossing of a grid line hold a point at their depth along the triangle's up
   normal; each side of a crease holds its own point; a box corner standing bit-exactly on a grid
   node is one point per triangle; no two of the pair's points share their two feature ids, and no
   two of one triangle's points lie within 0.1 mm. Each body-side id form was flipped locally and
   went red (MEASURED): `e + k` and `3e` for `3e + k` (the narrow box on a vertex, the level narrow
   box), `N + 3f` for `N + 3f + w` (the wide level box), and the node-under-vertex skip removed (the
   corner on a node).
2. `…::the_answer_follows_pair_order_pose_scale_and_hull`: the reversed pair gives the normal
   negated and the ids exchanged; a scaled cuboid gives the same points and ids; the hull of its
   corners the same points; the posed answer holds every unposed point.
3. `…::a_body_on_or_over_the_ground_gets_avians_own_answer`: unchanged.
4. `…::only_a_triangle_parry_leaves_unanswered_is_supplemented`: unchanged.
5. `…::a_body_under_the_lowest_sample_is_paired_and_comes_out_to_rest`: unchanged but awake.
6. `…::a_body_buried_under_a_ridge_or_a_valley_comes_out`: unchanged but awake.
7. Deleted (the beam): test 1's node and crossing cover the corners it witnessed.
8. `…::a_supplemented_point_keeps_its_own_warm_start`: unchanged but awake.
9. Deleted (the sleeper): the source is stateless, so it tested Avian's sleep.
10. `track::stop_contacts::tests::a_buried_stop_face_bears_its_supplements_with_the_grounds_grip`:
    now asserts some point exists.
11. `…::a_resting_box_gets_no_supplement`: the slope only; the force half is deleted (equilibrium
    makes it hold), and the level field's static poses are test 3's.
12. `terrain_grid::tests::a_frictionless_edge_slides_across_flat_terrain_at_speed`: unchanged.
13. Replaced by `…::a_sinking_box_has_points_at_every_depth`: a box swept from resting to wholly
    under, in 1 mm steps, for every turn and both fields, has points at every depth.

Also: `terrain_grid::tests::the_skirt_reaches_the_floor_and_answers_nothing` (the field's bounds
reach the floor; a ray just inside the grid meets it and one just outside meets nothing), and
`tests::avian_narrow_phase::a_contact_inside_the_speculative_distance_is_found_past_the_bounds`
(closes destruction-30).

## Backlog

- Closed destruction-12 (the ground has no inside).
- Closed destruction-30 (the speculative reach's witness, `system_param.rs` / `avian_narrow_phase.rs`).
- Left destruction-04 open. It names `construction/breakage/tests.rs`, and this lane's edit there
  is only the mechanical signature migration.
- Main has since added a second row with the id destruction-30 (`src/debris.rs`), which this lane
  does not touch.
- Added destruction-43 (a spawn-time refusal for any shape but a cuboid or a convex polyhedron on a
  layer that meets the terrain; today a mid-round panic), destruction-44 (the law's host cost is
  unpriced, the dry `corners` pass on a slope included), destruction-45 (the rest law sleeps a box
  rocking on a ridge) and destruction-46 (a non-finite hull extent, scale or reach reads as not
  buried).

## What I could not verify

- **That loose pieces stop being lost at the shipped step.** Losses are too rare in one 64 Hz drive
  (0 before and 0 after). The cure is shown only by the law's tests and the probe's answered
  buried triangles. A 32 Hz drive or repeated drives would show it, which is the orchestrator's
  pricing lane.
- **Cost.** Nothing was timed.
- **Shapes other than a cuboid or a convex polyhedron against the terrain.** These panic by
  design.
  - None was met in the drives, the drive bed or the targeted tests (MEASURED, 0 panics).
  - The sandbox wall's compound chunks meet no heightfield (DERIVED, grep).
  - A future shape on the terrain must be one of the two kinds.
- **The vertical-face rounding case** from deviation 5. Its effect on a resting or sliding body
  with a vertical face, posed off the field's frame, is not measured.
- **Child colliders offset from their body,** in the ECS.
- **Out of scope per the design:** the burial-release audit, the floor gate and hosted pricing.
