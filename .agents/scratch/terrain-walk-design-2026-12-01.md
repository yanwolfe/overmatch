# Lane D: the terrain walked twice (design, 2026-12-01)

Subject: the game's server physics. Rigid bodies (tank hulls, building blocks, loose pieces)
against the terrain heightfield. Game state only.

Read-only design by a planner. Nothing built, run or edited. Code read at main `1117b79f`.
Roots: `G/` = `src/`, `A/` = `vendor/avian3d-0.8.0-overmatch/src/`,
`P/` = `vendor/parry3d-0.31.1-overmatch/src/`. Census = the never-merged branch's report,
`lane/agent-a42bc16c9e1e9a5f7:.agents/scratch/idle-core-arms-report.md`. Profile =
`.agents/scratch/hosted-profile-32hz-2026-12-01.md`. Verify code claims before relying on them.

## Decision

- **Do not build "one terrain walk".** The second walk is a few percent of the supplement's cost.
  It cannot be merged with parry's and stay bit-identical without copying parry's private range
  arithmetic or adding a divergence patch to the parry fork.
- **Build a smaller lane in its place, D′: pose the hull once per pair.** The supplement's cost is
  its dry corner test, and that test re-poses the same hull vertices and face normals about 200
  times per triangle (DERIVED, section 3). D′ computes each once per pair. It is a pure
  memoisation: same expressions, same operands, same bits. Game side, one file, no fork line.
- Saving (DERIVED): 0.2 to 0.5 ms of the junction's 25.67 ms mean tick, central 0.35 ms. The
  ceiling for any change confined to the supplement is 0.58 to 0.62 ms (MEASURED row, Profile).

## 1. The two walks as they are

### Who calls, per what

- `NarrowPhase::update_contacts` runs once per physics step, before the solver
  (`A/schedule/mod.rs:100-101`). Substeps belong to the solver. One step per 32 Hz tick
  (`G/sim_tick.rs:141-144`).
- It visits every active pair through `par_for_each(.., 64, ..)`
  (`A/collision/narrow_phase/system_param.rs:451`): `len / threads` per chunk, so two chunks on
  the host (`A/utils.rs:154`).
- A pair reaches the contact source unless the stationary-miss cache returns first
  (`system_param.rs:844-846`) or its bounds are out of reach (`:865-870`). The terrain's bounds
  reach the play-area floor (`G/terrain_grid.rs:743-747`), so every collider between the floor and
  the field's top passes.
- The call: `system_param.rs:873-882`. Reach passed: `max_contact_distance`, the collision margins
  plus the speculative distance (`:806`).
- `G/avian_ext/solid_ground.rs:66` `contacts` declines a pair without a heightfield (`:77-81`).
  For a terrain pair it runs parry's query (`:98-101`), then `supplement` (`:106`), then Avian's
  conversion (`:107-108`).
- So both walks run **once per collider pair that holds the heightfield, per tick**. Not per
  substep. Not per manifold.

### Walk 1: parry's

- Below, `HS` = `P/query/contact_manifolds/contact_manifolds_heightfield_shape.rs` and
  `HF` = `P/shape/heightfield3.rs`.
- Chain: `parry_contact_manifolds` (`A/collision/collider/parry/contact_query.rs:243-262`) →
  `DefaultQueryDispatcher::contact_manifolds` (`P/query/default_query_dispatcher.rs:620`, the
  heightfield arms `:648-685`) → `contact_manifolds_heightfield_shape` (`HS:95-188`).
- Box: `shape2.compute_aabb(pos12).loosened(prediction)` (`HS:118`). A cuboid's box comes from the
  absolute rotation of its half extents (`P/bounding_volume/aabb_cuboid.rs:9-14`). A hull's box
  transforms every point (`aabb_convex_polyhedron.rs:8-10`, `aabb_utils.rs:66-86`).
- Walk: `HeightField::map_elements_in_local_aabb` (`HF:689-773`). Cells by column, then row
  (`HF:711-712`). It skips a removed cell (`HF:715`) and a cell wholly over or wholly under the
  box (`HF:730-737`). It builds the cell's four vertices, the far edge as `x0 + cell_width`
  (`HF:719-723`), and hands each triangle to the closure (`HF:751-770`).
- Per triangle: a hash-map entry (`HS:127-151`), a new manifold (`HS:143-147`), the triangle's
  normal cone (`HS:158`, which rebuilds the cell's and three neighbours' triangles through
  `triangles_at`, `HF:414-504`), then the convex query (`HS:162-182`). A cuboid goes to
  cuboid-triangle, a hull to GJK and clipping (`default_query_dispatcher.rs:774-776, :807-814`).
- Allocations per call (DERIVED from the code):
  - One boxed workspace, always, even when no triangle is walked: `&mut None` at
    `contact_query.rs:260`, filled at `HS:78-92`, dropped at return.
  - Its hash table at the first triangle; the manifold vector at the first triangle and again at
    the fifth; one point vector per answered manifold.
  - One wasted pair: `contacts` reserves `raw` for the last step's manifold count
    (`solid_ground.rs:97`) and parry's `mem::take` (`HS:119`) discards that capacity unused.

### Walk 2: the supplement's

- `supplement` (`solid_ground.rs:114-200`).
- Bounds: every hull vertex posed and folded to `low` and `high` (`:122-126`). The posed vertices
  are thrown away.
- Box: the hull's own plan, from its lowest point up to the field's top (`:128`). So the walk
  never skips a cell for lying over the body.
- Walk: the same `map_elements_in_local_aabb` (`:150`). A cursor over parry's manifolds finds each
  triangle's answer (`:151-155`); both walks visit in one order (`HF:130-137, :711-712`).
- Per triangle walked: `triangle_at_id(id)` (`:159-161`), built **before** the answered test.
  Then return if parry answered it or it lies under the body's lowest point (`:162-164`).
- Per triangle that remains: `Facet::new` (node ids and a normal, `:389-399`), then one full pass
  of `corners` that emits nothing unless a corner is under the plane (`:166-175`). A buried
  triangle gets a second pass to emit (`:185-197`).
- `corners` (`:414-478`) recomputes `pose * hull.point(v)` (`:420`) and
  `pose.rotation * face normal` (`:421`) at every use: per ring entry, per `first_face_at`, per
  edge owner, per node scan.
- Allocations: none unless a triangle is buried (one manifold and its points).

### What each visits (MEASURED, Census, local census build, counts only)

| | junction, whole drive | hall, whole drive |
|---|---:|---:|
| terrain pairs through the source | 663,471 | 171,128 |
| triangles in parry's walk | 1,800,434 | 168,784 |
| triangles in the supplement's walk | 1,605,850 | 145,932 |
| of those also in parry's walk | 1,605,850 | 145,932 |
| skipped as answered | 704,338 | 54,670 |
| skipped as under the lowest point (DERIVED, by subtraction) | 3,572 | 1,777 |
| dry corner passes | 897,940 | 89,485 |
| buried triangles / points added | 249 / 899 | 28 / 112 |
| in parry's walk only (DERIVED, by subtraction) | 194,584 | 22,852 |

- Junction, loaded window, per tick (MEASURED): 539 pairs, 2.10 walked and 1.17 tested per pair.
  That is 1,132 triangles and 631 dry passes a tick (DERIVED), and about 0.2 buried.
- One dry pass in 3,606 finds a buried triangle on the junction, one in 3,196 on the hall
  (DERIVED from the table). The headline is confirmed.
- The two sets are not equal. Parry's walk holds 12 % more triangles on the junction (DERIVED):
  its box is loosened by the reach on every side.

### Why the supplement builds its triangles with `triangle_at_id`

- The walk builds a cell's far edge as `x0 + cell_width` (`HF:719-723`). `triangles_at` builds it
  as `-0.5 + cell_width * (j + 1)` (`HF:355-359`), which is the same expression as the next
  cell's near edge. So only `triangle_at_id` (`HF:264-271`) gives a vertex the same bits in every
  cell that holds it. Read in source. That the two differ by an ulp at some columns is DERIVED
  (`.agents/scratch/solid-ground-build-report.md:117-121`), not re-measured here.
- The law needs it in three places:
  - `side` (`solid_ground.rs:331-337`): two triangles that share an edge compute exactly negated
    values, so their closed plans meet with no gap and no overlap. That holds only if the shared
    edge's ends are bit-equal in both.
  - `stands` (`:455-458`) compares a hull vertex's plan to a node's with `==`.
  - A node's corner is placed at the node's own `x` and `z` (`:475`).
- **It still holds.** Nothing in parry changed. Parry itself mixes both: its contact triangle is
  the walk's, its normal cone is `triangles_at`'s (`HF:419`).
- Making the walk build `triangles_at`'s vertices would be a parry fix of the upstream-adoptable
  kind. It moves parry's own contacts by an ulp, so it is not this lane.

## 2. The candidates

### (a) The supplement consumes parry's triangle set

- Seam: game side, `solid_ground.rs`. No fork line.
- It is **not the same law**, for three reasons read in source:
  1. **A body wholly under a cell.** Parry skips a cell wholly over its box (`HF:730`). The
     supplement raises its box to the field's top so it does not (`solid_ground.rs:128`). That
     case is the law's reason to exist, and tests 1, 5 and 13 stand on it: `BURIED_M` puts the
     body's top 0.5 m under the ground, "so parry answers no triangle"
     (`G/tests/solid_ground.rs:39-41`). Parry walks nothing there (DERIVED from the skip, not
     run): every cell under the body is wholly over parry's box. The Census's "0 of 1.75 M" is a
     fact about two drives, not an invariant.
  2. **The plan range.** The supplement's range is half-open at the body's bit-exact plan extreme
     (`HF:703-707`, module doc `solid_ground.rs:28-29`). Parry's loosened box takes the neighbour
     cell too. A body touching a grid line exactly, and buried there, would gain a manifold.
  3. **The vertices.** The walk's triangle is not `triangle_at_id`'s (above).
- Repairing all three needs a second walk for the cells over parry's box, a copy of parry's private
  `quantize_floor` and `quantize_ceil` (`HF:168-178`) to filter the plan range, and
  `triangle_at_id` anyway.
- Proof obligation if built: that the union of parry's set and the residual walk equals today's
  walk in members and order, for every box and field.
- Failure mode: a buried body under a tall cell gets no contact and falls through. Banned outcome.
- Survives another body or map: no. It depends on bodies never going wholly under a cell.
- **Rejected.** Most it could remove: the supplement's cell iteration, 0.02 to 0.05 ms (DERIVED).

### (b) One walk that feeds both

- Two forms.
  - **A parry fork hook**: a per-triangle callback or a widened box in
    `contact_manifolds_heightfield_shape`. No upstream user, so it is a divergence patch needing
    its seam, about 40 lines (DERIVED estimate) on a 239-line fork (MEASURED,
    `vendor/parry3d-0.31.1-overmatch/OVERMATCH_PATCH.md:21`). One walk must cover the union of two
    boxes and reproduce each walk's own membership.
  - **Game side**: `contacts` re-implements parry's heightfield dispatch. That copies parry's range,
    skip and cone logic into the game and must track it. Against "use the library's mechanism".
- Proof obligation: parry's manifolds unchanged (the existing test 3 compares them with Avian's
  bit for bit), plus everything in (a).
- What it removes beyond (a): the workspace churn, and only in the game-side form. A workspace
  kept across calls is not an option: a kept manifold takes parry's cached-update path
  (`P/query/contact_manifolds/contact_manifolds_pfm_pfm.rs:63-67`) and changes contacts.
- **Rejected.** Same 0.02 to 0.05 ms as (a), plus allocation that is Lane E's question.

### (c) Two walks, the hull posed once per pair

- Sharing the bounds **with parry** is out. Parry computes its own box inside the query
  (`HS:118`), so sharing needs a fork patch. A cuboid's box there takes a different float path
  from the supplement's eight posed corners, so the supplement's range would move by ulps.
- Sharing **inside the supplement** is the lane (D′):
  1. Keep the posed vertices the bounds fold already computes (`solid_ground.rs:122-126`) in a
     per-call store. `corners` reads `points[v]` where it calls `pose * hull.point(v)`.
  2. Compute `lower[f] = (pose.rotation * hull.face(f).0).y < 0.0` once per face, on the first
     triangle that reaches the corner test. `corners` reads it where it calls `lower(f)`.
  3. Build `triangle_at_id` after the answered test, not before (`:159` below `:162`).
- Seam: game side, `solid_ground.rs` only. No fork line. No new module.
- Store: a stack `SmallVec` per call, as `contact_reduction` keeps its per-pair scratch
  (`G/avian_ext/contact_reduction.rs:223-263`). The inline size is a `Resolution` number (cost
  only); a larger hull spills to the heap. No cap.
- What must be proven for bit-identical contacts:
  - Each stored value is the value of the expression it replaces, with the same operands. `pose`
    is one binding for the fold and for `corners`. Rust does not contract or reassociate floats,
    so one expression gives one result at every site.
  - Nothing else moves: the walk, its box, the cursor, the answered test, the lowest-point test,
    the order of faces, ring entries, triangle edges and nodes, the feature ids, the manifold
    order, the conversion.
  - `triangle_at_id` is pure, and its `expect` cannot fire for an id the walk produced.
- Failure modes:
  - A "faster" float path (a rotation matrix, a fused multiply-add). It flips a face that is
    vertical to within rounding (module doc `:13-15`) and changes points. The differential in
    section 4 catches it.
  - A store that outlives the call. Unrepresentable if it is a local of `supplement`.
  - A large hull allocates once per pair per tick. A cost, not a wrong contact.
- Survives another body or map: yes. Both hull kinds read the same store. The field is untouched.
- **Recommended.**

### (d) A rejection test before the corner pass

- From parry's result: parry leaves an unanswered triangle an empty manifold. It does not say
  whether the body is over it, beside it or under it. "Parry answered every triangle it walked"
  does not exclude a cell over parry's box. Nothing exact comes from parry's result.
- From geometry: "every posed vertex is over T's plane, so no corner is buried" is exact for a
  hull vertex's own corner (the same expression). It is not exact for an edge crossing or a lifted
  node: their depths are computed from interpolated points and can round the other way. It needs a
  rounding margin.
- A margin inside a contact decision is a threshold. If its bound is wrong, a buried contact is
  dropped unseen: the fifth outcome.
- After D′ a dry pass holds only plan tests, about 110 cross products for a box (DERIVED).
- **Not now.** Worth at most 0.05 to 0.1 ms on top of D′ (DERIVED). Reopen only if D′'s measured
  row shows the plan tests still matter; then it needs a written error bound and a permanent test.

### (e) Leave it

- Keeps 0.58 to 0.62 ms a junction tick in the supplement (MEASURED row) and backlog row
  `destruction-44` open (`.agents/lenses/backlog.md:81`: "a dry `corners` pass every step").

## 3. The saving

### Measured

- Junction rubble, 9 to 30 s, hosted, at `e086462a` (Profile `:101-105`, MEASURED by sampling;
  CPU and wall DERIVED there from sample counts):
  - supplement: 3.1 to 3.3 % of CPU, 1.09 to 1.14 CPU ms, 0.58 to 0.62 wall ms, 0.07 to 0.10 ms
    alone;
  - parry's heightfield query: 5.2 to 5.3 %, 1.83 to 1.86 CPU ms, 1.01 wall ms.
- Hall, awake ticks 9 to 30 s: supplement 1.7 to 1.8 %, 0.17 to 0.18 wall ms.
- Mean tick 25.67 ms (MEASURED, `.agents/scratch/hz32-hosted-reprice-2026-12-01.md:16-17`). That
  figure and the profile predate SCHED_BATCH and jemalloc (`b814fdfb`). Today's mean is UNKNOWN.

### Derived

- Supplement CPU per pair: 2.0 to 2.1 µs (1.09 to 1.14 ms over 539 pairs). Assumes the hosted
  drive had the census's pair count; the two ran on different commits.
- The Profile's "14 µs per terrain pair" divides by 210 touching pairs. The source runs for 539
  pairs a tick, so the whole terrain path is about 5.4 µs a pair.
- One dry pass, counted from `solid_ground.rs:414-478`, for a box at a general pose (6 faces, 3
  lower, 12 ring entries, 9 owned edges): about 200 pose applications and about 110 plan cross
  products. For the mean shipped hull of 7.3 faces (77,960 faces over 10,610 hulls, MEASURED in
  the parry patch notes `:70-80`): about 260 pose applications.
- After D′: no pose application per pass. Per pair: one per vertex (already paid by the bounds
  fold) and one per face.
- Share of the supplement's CPU, by operation count with an assumed 4 to 6 ns per pose application
  (UNKNOWN, not measured):

  | part | share | junction wall ms |
  |---|---:|---:|
  | corner tests: re-posing | 60 to 80 % | 0.35 to 0.50 |
  | corner tests: plan cross products | 10 to 15 % | 0.06 to 0.09 |
  | triangle construction (`triangle_at_id`, `Facet::new`) | 4 to 6 % | 0.02 to 0.04 |
  | the walk (range, cells, cursor) | 3 to 6 % | 0.02 to 0.04 |
  | per pair: pose, bounds fold, hull lookup | 5 to 8 % | 0.03 to 0.05 |
  | allocation | none unless buried | 0 |

  The model's total, 1.7 to 2.6 µs a pair, brackets the measured 2.0 to 2.1. That is a consistency
  check, not a proof.
- Most each candidate could remove from the 25.67 ms tick:

  | candidate | wall ms | share of tick |
  |---|---:|---:|
  | anything confined to the supplement (ceiling) | 0.58 to 0.62 | 2.3 to 2.4 % |
  | (a), (b): the second cell iteration | 0.02 to 0.05 | 0.1 to 0.2 % |
  | (b) game-side form: also the workspace churn | + UNKNOWN | |
  | **(c) D′** | **0.2 to 0.5** | **0.8 to 1.9 %** |
  | (d) on top of D′ | 0.05 to 0.1 | 0.2 to 0.4 % |
  | (e) | 0 | 0 |

  D′'s low end allows the posing share to be half the model's.
- Hall: 0.05 to 0.14 ms (the same shares of 0.17 to 0.18).
- Allocation in the terrain path, per junction tick (DERIVED from the code and the counts): 539
  workspaces; a table and a manifold vector for each pair that walks a triangle (that pair count
  is UNKNOWN, at most 539 each); at least 570 point vectors (1.06 answered triangles a pair);
  up to 210 wasted reserves (the Profile's touching terrain pairs). Roughly 1,500 to 2,400
  allocate-and-free pairs. They sit in parry's row and in `contacts`, not in the supplement.

### What cannot be derived

- **The split inside `supplement`.** Its closures inline into one symbol, so the Profile gives one
  number. The hall cannot cross-check it: the Census window (16 to 40 s) is not the Profile's (awake
  ticks, 9 to 30 s). The measurement that settles it is D′'s own price: the
  `solid-ground supplement` row of a profiled junction drive (`harness.py build --profiled`,
  `drive --perf`, the extended reader), before and after. The lane is as cheap as any count taken
  first, so nothing is measured first.
- **Wall saved at the tick.** The narrow phase runs as two static chunks. CPU saved in the shorter
  chunk frees no wall time. The Profile's wall column apportions; it does not predict. Only the
  tick mean of a paired hosted session says.
- **Hull sizes on the terrain.** Vertex and face counts per terrain pair are UNKNOWN. A tank's
  wheel-like hulls (faces of 31 to 65 corners, MEASURED, parry patch notes) cost far more per dry
  pass than a block. The builder counts them once at boot to choose the inline size.
- **Allocation cost under jemalloc**: UNKNOWN. Lane E's hosted malloc and free share on today's
  tip.

## 4. The proof that no contact changed

A refactor that claims no behaviour change compares before and after once, in its report, and
leaves no test behind (`AGENTS.md`). So:

### Compared once, in the lane's report (temporary code, never merged)

- **Boundary**: `solid_ground::contacts`, the function the fork's `ContactSource` calls. It is a
  pure function of two colliders, two poses and the reach. The old body is kept beside the new one
  in the temporary harness. Both get the same inputs.
- **What is compared**: the two `Vec<ContactManifold>` outputs, and the two parry-form lists at
  `supplement`'s boundary. Exact and ordered: lengths, sub-shape ids, every normal and every
  point field by `to_bits`, both feature ids.
- **Worlds**:
  1. Every terrain pair of every step of the two local rehearsal drives
     (junction-and-house-rubble, house-and-hall), the dual call inside the shipped narrow phase,
     panicking at the first difference. Expected yield, from the Census: about 0.99 M dry passes,
     277 buried triangles, about 1,000 supplement points.
  2. The fixtures of `G/tests/solid_ground.rs` through the same dual call: level, sloped and
     creased fields; the box, the wide box and the hull of the box's corners; four turns; both
     pair orders; the 1 mm sinking sweep.
  3. A seeded sweep for what drives cannot supply: random convex hulls of 4 to 80 vertices (so the
     store spills), at random turns and yaw-only turns (faces vertical to within rounding), from
     5 cm over the ground to wholly under it, on a seeded noise field, both pair orders, at least
     100,000 pairs. The report states the sweep's own yield: pairs with a buried triangle, with an
     edge crossing, with a node under a face, with two or more buried triangles. A kind that never
     occurred was not tested.
- **Mutants**, each applied to the new path and each shown red in the report:
  - the last supplement manifold dropped;
  - two supplement manifolds of one pair exchanged;
  - two points of one manifold exchanged;
  - `lower` taken from a rotation matrix instead of the quaternion product;
  - posed points taken from a matrix;
  - `lower` built for the unposed hull.
- **Why a dropped or reordered buried contact fails**: the comparison is ordered and exact on the
  full list, and worlds 2 and 3 hold pairs with several buried triangles and several points each.
  A drop changes a length. A reorder changes a position.
- **Second line, at the world**: the arms lane's method. Base against lane on both local drives:
  every non-timing field of every loadtest tick row equal.

### Left in the tree

- Nothing new. The existing tests stay unedited and green. A refactor that needs a test edited is
  not one.
- No end pose, digest, chunk count or contact count is pinned.

## 5. Recommendation

**Build D′ (candidate c, inside the supplement). Do not build (a), (b) or (d).**

- Reasons:
  - The duplicated walk is 3 to 6 % of the supplement (DERIVED). The Census's finding does not
    make one walk safe: the law's own case, a body wholly under a cell, lies outside parry's walk.
  - The cost is the dry corner pass, which runs 631 times a tick for 0.2 buried triangles, and
    most of that pass is the same posing repeated.
  - D′ is exact by construction, not by argument about rounding.
  - It answers `destruction-44`'s dry-pass finding, with the Profile's row as the law's hosted
    price and this lane's row as the price after.
- Size: one lane, one bay, one builder. About 50 changed lines in one file (DERIVED estimate). No
  fork line, no `upstream/` draft. One review round expected. Its price rides the next hosted
  session; it needs none of its own.
- Landing: after the differential and the six lenses. The hosted row comes after the merge. If the
  supplement's row falls by less than 0.3 CPU ms a junction tick, revert the commit: a store with
  no measured gain is code with no user.
- Backlog: rows `destruction-43`, `-44` and `-46` name the file
  (`.agents/lenses/backlog.md:80-83`). `-44` is the orchestrator's to close on the two prices.
  `-43` and `-46` are refusals that change what the function does; a no-behaviour-change lane
  logs them and leaves them.
- Optional, same function, worth under 0.01 ms: `Vec::new()` at `solid_ground.rs:97`, since
  parry's `mem::take` discards the reserve. Drop it if any doubt.

### The builder must not

- Skip the supplement's walk, or any triangle, on the strength of "parry walked it too".
- Hand the walk's `&Triangle` to the law. The law reads `triangle_at_id`.
- Change any float expression: no rotation matrix, no `mul_add`, no SIMD rewrite, no reordered sum.
- Reorder faces, ring entries, triangle edges or nodes in `corners`. Point order and feature ids
  are what the warm start and the four-point pruning read.
- Keep anything across calls: no thread-local, no component, no per-pair cache.
- Add a tolerance, a margin or a prefilter. That is candidate (d).
- Touch the parry or Avian fork, the workspace, or parry's box.
- Fix what it meets (the lowest-point test's rounding, the half-open range). Log it.
- Leave the old path, a flag, an env var or the dual-call harness in the tree.
- Standing bans: no rule that makes a contact stop answering; no pieces passing through each other
  or the ground; no number tuned to make an outcome; no size or count limit; no rule by body type;
  no damping, decay, threshold or grace period.

## Claims checked and found wanting

- Census: "One walk could therefore serve both." False in general (candidate a, reason 1).
- Plan (`.agents/scratch/idle-core-design-2026-12-01.md:48-49`): "one terrain walk … 0.25 to
  0.5 ms". The walk is worth 0.02 to 0.05 ms (DERIVED). The 0.25 to 0.5 can only come from the
  corner pass.
- Profile `:533-534`: "about 14 µs per terrain pair". It divides by touching pairs; per pair
  through the source it is about 5.4 µs (DERIVED).
- Profile `:539`: "it clips the body's lower faces twice". True (`solid_ground.rs:173, :185`), and
  it happens 0.2 times a tick.

---

# After the second mind's review (decided; these override the text above)

Verdict: build D′ with changes. Purity holds: `pose * hull.point(v)` is one expression at
`solid_ground.rs:123` and `:420`, `lower` has one definition (`:421`), glam is built `scalar-math`
(`Cargo.toml:49`), the supplement passes no pose into parry or Avian, and a store local to the call
cannot alias across the narrow phase's parallel pairs. The rejections of (a), (b) and (d) hold: the
lowest-point bound already runs (`solid_ground.rs:162`, `heightfield3.rs:731-734`) and removes 3,572
of 901,512 unanswered triangles (MEASURED, Census); a stronger bound is exact only for vertex
corners (counterexample at `:448`: a.y = 1, b.y = −3·2⁻²⁵, s = 1 gives q.y = −2⁻²³, under both
ends).

- **Fill both stores lazily, at the first corner test.** Leave the fold (`:122-126`) alone: it runs
  for all 539 source pairs while 210 touch (MEASURED, Profile), so an eager store would make every
  over-size hull allocate each tick.
- **Two inline sizes, each a labelled `Resolution`,** chosen from corner-tested pairs, not from
  hulls at boot; track faces reach 65 corners (`vendor/parry3d-0.31.1-overmatch/OVERMATCH_PATCH.md`).
  Restate the doc line "Allocates nothing unless a triangle is buried" so it is true of the store.
- **The binding comparison is the raw contact list** the supplement returns, ordered and bit for
  bit: `convert_contact_manifolds` (`contact_query.rs:266-306`) never reads `local_p2` or
  `local_n2`, so a comparison after conversion would miss them.
- **Mutant 4 survives the stated worlds:** under exact yaw a vertical face's posed normal y is ±0
  by quaternion and by matrix. The sweep must include faces within a few ulps of vertical, buried,
  and report how many poses disagree; otherwise the claim at "candidate (c)" is dropped.
- **No permanent test.** Show mutants 5 and 6 and a wrong-index mutant red under the standing tests.
- **Never swap `pose.inverse_transform_point` (`:189`) for the unposed vertex.**
- **The row comparison is rewritten:** `world.py` is in no tree.
- **Saving (DERIVED):** 0.3 to 0.8 CPU ms a junction tick (631 dry passes, 190 to 290 applications
  each, 1.4 to 5.4 ns each on the host's CPU, capped by the 2.9–3.1 % symbol). The design's 4 to 6 ns
  had no source. Tick wall is between 6–9 % of that (the row's share alone on its thread) and all of
  it; 53 % if the two chunks split terrain pairs evenly. That is under the 0.6 ms run-to-run spread
  of the tick, so only the profiled row can show it.
- **Revert rule, replacing "0.3 CPU ms":** profile the parent and the lane in one hosted session,
  two runs each; revert if the supplement's row falls by less than 0.17 CPU ms (three standard
  errors at about 380 samples a run, DERIVED).
