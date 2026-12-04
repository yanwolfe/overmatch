# Track contact build design, the second mind's review (2026-12-04)

**Verdict: Build changed.** The spine holds and both engine facts slice 1 rests on are confirmed in source; slice 1 may be briefed once changes 1 to 11 are in the planner's file, and slices 2, 3 and 5 carry changes 12 to 20.

Subject: the game's track model, how a tank's belts meet ground, standing construction, loose
building pieces and other hulls. Game state only. Read only: nothing built, run or changed.
Reviewed: `.agents/scratch/track-contact-build-design-2026-12-04.md` at `77cb327ca`, against the
code, the vendored fork, Bevy ECS 0.20.1's source, `AGENTS.md`, the six lenses and the
codebase-design skill. Numbers are MEASURED (here, by reading or `grep`), DERIVED or READ.

The owner's decisions are not reopened: C's spine, B's delivery rule as its own slice, one owner
of facts, ground outside the solver, the engine's manifold kept, no per-substep law, no
fixed-first ordering.

## Changes the planner's file must carry

Each is a replacement sentence or signature. The finding that gives the evidence is named.

### Before slice 1 is briefed

1. Section 3, `Traction` (finding 1):
   ```rust
   impl Traction {
       pub fn of(&self, step: Step) -> &BeltLoad;  // an awake tank, this step; a stale step panics
       pub fn at_rest(&self) -> &BeltLoad;         // a sleeping tank: the load of the pass that found it at rest
   }
   ```
   "`at_rest` on a tank that has had no pass is a bug and panics."
2. Section 3.2, last sentence, replace with: "Settle removes no `Sleeping` and holds no
   `Commands`. The engine does not guard this instant: the fork's membership assert covers
   `PreSubstep` to `PostSubstep` only, and a body woken at Settle would enter the solver with a
   default solver body, unseen." (finding 2)
3. Section 6.1, add two outcomes (finding 2): "A tank the step woke that bears on a sleeping
   dynamic support (slices 1 and 2 only): Settle sets the support's opposite force with the
   waking call. Its sleep timer restarts, it wakes at this step's `Sleeping` set and takes the
   force in its first step awake. One step late: a game state, named beside the call, deleted by
   slice 3." And: "A support despawned between Read and Settle: its claim is dropped at Settle, a
   game state named beside the skip."
4. Section 7, add a row (finding 3): "`bounded::bound_contacts` | `.after(BeltStep)` | Both take
   `Owners` mutably and write `Pressed` in the same slot; `bound`'s opening assert expects the
   belts' staged points first, as `bound_belts` leaves them today."
5. Section 3.2, Close row: delete "Replaces the support index." Section 7 stands: the index has
   one writer, Settle's serial commit. A sleeping tank runs no Settle, so its entries stay, which
   is what `Rest::support_changed` reads. (finding 9)
6. Section 3, the generic plugin (engine fact U3):
   ```rust
   pub trait FixedMatter { fn yield_to(&mut self, asks: &[Ask]) -> Vec<Kept>; }
   pub fn plugin<M>(app: &mut App)
   where M: SystemParam + 'static, for<'w, 's> SystemParamItem<'w, 's, M>: FixedMatter;
   // Settle holds `StaticSystemParam<M>`. Game: `impl FixedMatter for BeltYield<'_, '_>`.
   // Sandbox: `impl FixedMatter for ()`, which keeps everything; `Unyielding` goes.
   ```
7. Section 3, `Kept` (finding 8): `pub struct Kept(f32); impl Kept { pub fn new(share: f32) -> Self; }`
   "`new` panics outside 0..=1."
8. Section 6.1, "Results that move", add (finding 10): "Any reader that runs between
   `SimPhase::DrivingForces` and the physics step now reads the previous step's contacts, grip
   and rise; the report lists them. The pass reads the hull's velocity after every `FixedUpdate`
   and `FixedPostUpdate` writer, where it ran before the later ones. `BitprobeCapture`'s contact
   and element capture moves with the pass in this slice."
9. Section 8, "How to measure", replace the first sentence with (finding 10): "Add three
   `cost::stages::Stage` brackets (Read, Settle, Close) beside `Stage::BeltContacts` and
   `Stage::Bound`. `Phase` partitions the tick and `Phase::PhysicsStep` already holds all three.
   `Phase::BoundEcs` goes with `BeltSet`; `boundary(Phase::PhysicsPrepare)` and
   `contact_census::activate` re-anchor on `PhysicsSystems::Prepare`."
10. Sections 1 (D6, D11), 6.1 and 10 (finding 11): "The move commit is a mechanical rename under
    the lens README's exception. It changes module paths in 29 files outside `src/track/`
    (MEASURED, `grep` of importers of the seven moved modules); it logs the rows it meets and
    leaves them." "Slice 1 edits `src/debris.rs` (`Carried`, the support index's registration);
    D6 keeps it out of `debris/freeze.rs` only." "Section 10 is recounted from each slice's file
    list. Rows this review found missing for slice 1: `destruction-04`, `-10`, `-14`
    (`breakage.rs`), `destruction-41` (`debris.rs`), `dev-23`, `sim-step-05`, `sim-step-25`
    (`headless_test.rs`), `driving-19`, `-20`, `-21` (`track_scorecard.rs`, through the rename).
    Slice 1 closes only the `contact_only` site of `sim-step-27` and rewrites the row for the
    rest, or `sim-step-11` and `sim-step-28` come due with `transmission.rs`."
11. Section 6.1, add (finding 9): "`TrackGripElements` requires `Pass`, `Traction` and
    `BeltHold`. None is hashed, replicated or rolled back." Section 2: replace the V11 row and
    the "Not verified" paragraph with this review's table, and add the fact the design does not
    list: "Read and Settle query space inside the fork's tree-optimisation window. They read the
    tree as the broad phase left it, which is sound only while
    `ColliderTreeOptimization::optimize_in_place` is `false`; `contact::plugin` asserts it at
    startup."

### Slice 2

12. Section 3.4, step 2, replace with (finding 5): "Budget: `forces::support_load` once per
    visible region, as `forces::collect_column_contacts` calls it today: the region's own area
    under `x`, its own bearing length, the closing speed against its own surface, the engage ramp
    on its own deepest depth. The Solved region is one more region, with closing speed zero: its
    damper is the solver's."
13. Section 3.4, step 4, first sentence, replace with (finding 5): "Solved share: `S` is the
    Solved region's load, spring term only." D9, add: "The shares by depth are D10's `StandIn`
    seen from the solver: with a footprint per piece they would follow the envelope's partition."
14. Section 3.4, `admit` (finding 6):
    `contact::admit(side: Side, face: Face, point_local: Vec3, penetration: f32) -> Option<f32>`
    "Free travel counts only on a rim face that faces the ground, the sampled support's own test
    in `forces::collect_column_contacts`. On any other face the depth is the true overlap."
15. Section 3.4, step 4, last clause, replace with (finding 6): "`rest` is the side's largest
    free travel `T`, the margin's own value. The hook leaves on each kept point `depth - T`,
    `depth` being `admit`'s result, so `penetration + rest` is that point's own depth from the
    droop envelope and nothing rounds to the manifold's deepest point."
16. Section 6.2, "Adds" (finding 8): "`avian_ext::compliance::Laws::set` panics on a second law
    for one pair and manifold in one step."
17. Section 3.3, "Known differences", add a fourth (finding 7): "A loose piece's pair gives at
    most four points, so one piece loads at most four stations. A piece longer than four stations
    is under-carried by the belt until the stop; the other stations over it read the ground
    beneath it. `StandIn`; #378's contact source removes it." Section 6.2, the shipped-plugin
    test: "a slab one station long and shoe-wide. The law gives the two lifts equal; the
    allowance is the solver's own contact tolerance under the loose slab, read from its owner and
    never from a run (no lift is absurd; twice the lift is absurd)."

### Slice 3

18. Section 3.3 (finding 4): the `None` arm gains "a collider on `Layer::TrackBelt` or
    `Layer::TrackSide`: another belt's run and plates. That belt's stop answers for it." The
    admission sentence is replaced with: "Every collider `delivery` can call Solved accepts
    `Layer::TrackBelt` in its filter. The check reads layers alone, never the body type, at
    insertion and on `Changed<CollisionLayers>`, where `admission::admit_changed` runs today."
19. Section 6.3, "Adds": "`net/contact_census.rs` reads `SoftRun` today; `net/ram.rs` does not.
    The ram reading gains the run-on-hull class because run pairs between hulls are new."

### Slice 5

20. Section 3 (findings 8 and 9): "`read`, `settle` and `close` are private to `track::contact`
    after slice 5; they leave the list of what a caller names, and their tests sit in the
    module." "`trace::state_hash` reads grip state through one `Belts` accessor; the step's
    reading in `Belts` is never hashed." "A replica carries `Belts` with an empty reading; its
    stop and plates read zero rise, as they read a default `TrackRise` today."

## Engine facts

| | Verdict | What the code does |
|---|---|---|
| V1 | CONFIRMED | `schedule/mod.rs::PhysicsSchedulePlugin::build`; `dynamics/solver/schedule.rs::SolverSchedulePlugin::build` |
| V2 | CONFIRMED | same file, the chained step sets |
| V3 | CONFIRMED | same file, the chained solver sets |
| V4 | CONFIRMED | `forces/query_data.rs::apply_force` writes the acceleration at once; `integrator::pre_process_velocity_increments` scales it in `PreSubstep`; `integrate_velocities` adds it each substep; `clear_velocity_increments` clears it in `PostSubstep` |
| V5 | CONFIRMED | `solver/plugin.rs::apply_contact_status_changes` at `First` and in `Solver` before `PrepareSolverBodies`; both queue `WakeIslands` |
| V6 | CONFIRMED, narrower | `bvh_broad_phase.rs::collect_collision_pairs` asks only from a moved proxy's query, only when either collider carries the custom-filter flag, only for a pair not in the graph |
| V7 | CONFIRMED | `narrow_phase/system_param.rs::update_contacts` |
| V8 | CONFIRMED, wider | The margin also grows the collider's bounds (`collider_tree/update.rs`) and enters the stationary-miss key |
| V9 | CONFIRMED | `bvh_broad_phase.rs::query_tree` |
| V10 | CONFIRMED | Also: the waking call's force on a sleeper stays pending, unscaled, and acts in its first step awake (PATCH, "Sleeping bodies' velocity increments") |
| V11 | The assert CONFIRMED; the design's use of it WRONG | `integrator::clear_velocity_increments` compares the count `pre_process_velocity_increments` stored. The guarded window is `PreSubstep` to `PostSubstep`. Settle sits before it. A wake at Settle does not panic: `solver_body/plugin.rs::add_solver_body` pushes a default body |
| V12 | CONFIRMED | Also: `compliance::Laws::set` is a plain insert; a second law overwrites the first, unseen |
| V13 | CONFIRMED | `net::physics::extensions` sets `recycle_distance: 0.0`; `lib.rs::offline_physics` adds `extensions`, so the sandbox has it |
| U1, a body whose type changes re-enters the moved set | CONFIRMED, with a window | `collider_tree/update.rs`, the `Insert<RigidBody>` observer, moves the proxy between trees and marks it moved. The mark is read by the same step's broad phase if the change lands before it, and is cleared by `clear_moved_proxies` at the solver's end. `debris::freeze::thaw` (before `BroadPhase`) and `freeze` (after `Writeback`) both land outside the window. The design's probe 5 is needed only for a change made inside the step; no slice makes one |
| U2, commands queued between broad and narrow phase | CONFIRMED for the sync point | `bevy_ecs` 0.20.1 `AutoInsertApplyDeferredPass::build` puts `ApplyDeferred` on every ordered edge whose source has deferred parameters; the pass is on by default and `PhysicsSchedule` does not turn it off. The wake then runs `sleeping.rs::wake_on_remove_sleeping`, `WakeIslands::apply` and `add_solver_body`. NOT READ: that the hook's own queued command is applied inside the same flush. `sim::wake_driven_tanks` and `stop_contacts::WorldContacts::modify_contacts` already ship on it. The design's probe (30 lines, READ there) decides it and stays as slice 1's tripwire |
| U3, the generic system-parameter bound | CONFIRMED | `bevy_ecs` 0.20.1 `StaticSystemParam<'w, 's, P: SystemParam>` derefs mutably to `SystemParamItem<'w, 's, P>`. The fork's own `BvhBroadPhasePlugin<H>` uses the form in change 6 |
| U4, a spatial query inside the step (design B's open point; this design does not list it) | CONFIRMED, on a setting | `collider_tree/optimization.rs::optimize_trees` clones the tree for its task when `optimize_in_place` is `false` (the default; no game code sets it) and takes only the moved list and workspace. `SpatialQuery::aabb_intersections_with_aabb_callback` reads the tree and its proxies, then each collider's own bounds |

The two facts slice 1 rests on: a force set at Settle acts in that step (V4, CONFIRMED); a wake
raised between the broad and narrow phases lands in that step's solver (U2, CONFIRMED, with the
one unread link above).

## Findings, most severe first

### 1. `Traction::of` cannot serve the resting trial (slice 1; blocks the brief)

`sim::wake_driven_tanks` steps a sleeping tank's drivetrain on `LastPass::loads`, "the ones it
came to rest under". Slice 1 deletes `Loads` and `LastPass::loads` and leaves one reader,
`Traction::of(step)`, which panics on a stale step. A sleeping tank's load is stale by
definition. As written the trial either panics every tick or needs a second store the design
does not name. Change 1.

### 2. Settle has no guard on solver membership, and one path has no outcome (slice 1)

The design says a membership change at Settle "would panic" (V11). It would not; see the table.
The sentence must be the module's own invariant. Change 2.

The path: tank A rests asleep on hull B, also asleep. The sampled support makes no island link
between them. The hook wakes A in the narrow phase. Settle "reads late" for A and finds B asleep
under a station. Slice 1 says Read wakes such a support; Read has passed. The non-waking call
drops the force (V10). A wake at Settle is the unguarded membership change. Design C had a row
for this ("a mover asleep at Settle") and for a claimant despawned between Read and Settle; the
build design carries neither. Change 3 gives each one outcome with no membership change.

### 3. `bound_contacts` shares Settle's slot and its order is not declared (slice 1)

`bounded::plugin` puts `bound_contacts` in `Solver`, after `PrepareSolverBodies`, before
`PrepareContactConstraints`: `BeltStep`'s own anchor. `BeltYield` is `bound_belts` moved there.
Both take `Owners` mutably and write `Pressed`. `bound` opens with an assert that every point
present is `Point::Staged`, which holds because the belts stage first. With ambiguity detection
at error (V1) the schedule will not build without an edge, so the builder will add one; which
way is a design fact. The other way round the assert stays quiet and the belts' points land
after the blocks. Change 4. `bound_belts` reads `Time<Fixed>`; inside the step the adapter reads
the step's `Time`, as `bound_contacts` does.

### 4. The slice 3 admission check refuses every tank, and two collider kinds have no delivery

`world_contact::admission::solid` is "interacts with `Layer::Vehicle`".
`bump_stop::side_plate_layers` gives the plates membership `TrackSide` and a filter of `Default`,
`Vehicle`, `Armor`, `TrackSide`. A plate is solid, sits on a dynamic hull and does not accept
`TrackBelt`. After slice 3 the run's filter holds `Vehicle`, so the run is solid too, and does
not accept `TrackBelt`. The check as written ("a solid collider on a dynamic body must accept
`Layer::TrackBelt`") panics at every tank spawn.

Under it lies a real hole. Today `rubble::RubbleQuery::supports` samples another tank's plates as
support. After slice 3 `delivery` calls them Solved, and no run pair can form with them. Neither
delivery: the stitch's opposite.

The check also reads the body type at insertion, and `debris::freeze` changes the type in place.
A static collider that lacks the permission and later turns dynamic passes unseen: a silent
fifth outcome. Change 18 names the arm and puts the check on layers alone.

### 5. The join's step 2 and step 4 count the damper twice and move fixed-only results (slice 2)

Step 2 takes `support_load` "unchanged": spring, damper and ramp. Step 4 calls the rest `S` and
gives the solver stiffness `S / Σd` and damping `stiffness · c'/k'`. If `S` holds the damper
term, the solver gets it as extra stiffness and then again as damping. `soft_run::shared` today
builds the stiffness from `k'` and length alone.

Step 2 also says "the engage ramp once, on the station's deepest displacement". Today
`forces::collect_column_contacts` calls `support_load` per visible region, with that region's own
deepest depth for the ramp and its closing speed against its own surface. One ramp per station
changes the load wherever a station holds regions of different depth, on fixed matter alone.
Slice 2 says only loose-piece results move. Changes 12 and 13 keep today's regions and make `S`
the spring term.

### 6. `admit` cannot tell which face a point is on, and one `rest` rounds a manifold (slice 2)

`admit(side, point_local, penetration)` returns `penetration + travel_at(side, z)`. The run is a
closed outline (`soft_run::SoftRun::new`), and the margin is the same in every direction (V8).
The top run and a cap at the same `z` would be credited the lower run's free travel, up to
0.1726 m on the fixture (READ, REVIEW-354): a piece lying on the upper run would stand that far
off it. The sampled support gives travel only to segments that face the ground
(`collect_column_contacts`), and DESIGN-354's admission said the same. The signature dropped it.
Change 14.

The engine holds one law per manifold (V12), so one `rest`. The design sets it to the free
travel at the deepest point. Points of the same manifold in the travel profile's taper then bear
deeper than `admit` says, against the slice's own test ("a run point bears exactly where `admit`
says"). The hook already rewrites every kept point, so it can carry the difference. Change 15.

Penetration runs along the manifold's normal and travel along the station's. On a ground-facing
rim face the two agree to the face's tilt. State it beside `admit` as a `Resolution`.

### 7. One loose piece loads at most four stations (slice 2; a count limit with no name)

"A manifold's law is the sum over the stations its points fall in." A pair gives at most four
points (MEASURED, read in `narrow_phase/system_param.rs::update_contacts`), so at most four
stations, about 1.05 m of belt on the fixture (DERIVED, 4 × the 0.263 m station READ in
REVIEW-354). Stations over the same piece with no point read the ground beneath
it. A fixed slab is sampled at every station. So "a loose slab and the same slab fixed lift the
hull alike" holds only for a short slab. The owner kept the engine's manifold, so the limit
stands, but the standing constraints ask that a count limit be named. Felled trunks and long
slabs reach it. Change 17. The shipped-plugin test also compares two emergent lifts for
equality; it needs a believable range, in the same change.

### 8. The interface makes the stitch unlikely, not impossible

Paths to a second spring or budget that change no core signature:

- `compliance::Laws::set` is public and overwrites. Any system ordered after `BeltStep` can
  replace a run manifold's law. Change 16 makes a second law a panic; with the design's own panic
  for a run manifold without a law, each run manifold then has exactly one.
- `settle(&[])` type-checks. The type proves order, not that the claims are all of the step's. A
  second ECS caller can settle with none and write laws itself. Until slice 5 the sandbox's
  calibration calls the core from outside the module, so the core must be visible. After slice 5
  nothing outside needs it. Change 20.
- `Kept(pub f32)` lets an adapter hand back more than the belt pressed with. Change 7.
- Named and accepted: the cap law, outside the budget (`soft_run::Face::Cap`, a `StandIn`); the
  stop at the end of travel, a rigid limit.

No second datum was found: the stop and plates read the rise Read writes, inside the module.

### 9. Smaller gaps in what the design states

- Section 3.2 has Close replace the support index; section 7 has Settle write it. One writer.
  Change 5.
- `Traction`, `BeltHold` and `Pass` must exist from the spawn batch (ADR-0014). Only `Pass` has
  a requirer. Change 11.
- `trace::state_hash` hashes `TrackGrip` and `TrackGripElements`. Slice 5 folds them into
  `Belts` beside the step's reading and never says how the hash reads them. Change 20.
- C left open what a replica's faces read on a client. `stop_contacts` reads `TrackRise`, which
  slice 5 folds into `Belts`, and the hook panics on a face "whose body has no belt state".
  Change 20.

### 10. Slice 1 moves more than it lists, and the cost plan uses the wrong instrument

"None is intended" is honest; the list is short. Not listed: readers between
`SimPhase::DrivingForces` and the step see the previous step's `TrackContacts`,
`TrackGripEffect` and `TrackRise` (shipped files that read them outside the track module, among
them `tank/battle.rs`, `debug.rs`, `trace.rs`, `bitprobe.rs`; MEASURED by `grep`, their place in
the tick not read); the pass now follows every
`FixedUpdate` and `FixedPostUpdate` velocity writer; `sim::apply_track_forces` owns the bitprobe
capture, which slice 1 deletes with it and section 6.1 does not mention. Change 8.

`cost/phases.rs` partitions the fixed tick; `Phase::PhysicsStep` spans the whole physics
schedule. Three more phases inside it break the partition. The leaf instrument is
`cost::stages::Stage`, which `sim::gather_drive_supports` and `bounded::bound` already use.
Deleting `BeltSet` also empties `Phase::BoundEcs` and unanchors two edges. Change 9. A before
and after of phases must sum `Driving`, `BoundEcs` and `PhysicsStep`.

### 11. The queue is larger than section 10 says

Section 10 misses rows on files slice 1 edits by its own lists: `breakage.rs` (`BeltSet` is
defined there), `debris.rs` (`Carried` holds `Res<SampledSupports>` and `debris.rs` registers
it), `headless_test.rs`. D11's "pure `git mv`" changes the module path of seven modules that 29
files outside `src/track/` import (MEASURED): it is a rename with importers, and the ratchet
reads every one of them as edited. Change 10. Against risk 10's count ("five destruction rows
and one driving row"), slice 1 brings due six rows the design lists nowhere and four it lists
for slice 4 (MEASURED, `grep` of `.agents/lenses/backlog.md` by file).

## Checked and found sound

- **D6, Read after the broad phase.** `thaw` lands before it; the query is sound (U4); nothing
  integrates between Read and Settle.
- **The delivery rule is a physical fact.** `RigidBody::Dynamic` is "the force can change its
  motion" for every body found: hulls, a launched turret, loose pieces, a wall section that
  falls. Static, kinematic and bodiless colliders do not answer to force. Frozen pieces are
  Applied by the rule, and in play an awake tank never reaches one: `debris::freeze::Reach` thaws
  inside each mover's bounds grown by its margin, and an island holding a tank never freezes. At
  a type change both readers agree within the step: `modify_contacts` asks every step (V13), and
  the new proxy is found (U1). It decides who integrates, never whether a contact answers, so it
  is not an admission rule by body type, once change 18 closes the hole.
- **The join is a base truth with one named stand-in.** The upper envelope is occlusion: a belt
  rests on the highest thing under it. The whole-station footprint and the depth shares are one
  `StandIn` for a missing fact, the piece's footprint. No threshold, limit or grace period was
  found. A claim at positive depth always bears; beyond the droop envelope is the law's free
  length. The engage ramp is today's law term.
- **Components at the drivetrain seam.** Two records and one set, against a port whose methods
  are the pass's own phases. `FixedMatter` has two adapters and inverts a real dependency.
  `TerrainOracle` stays; one field serves both apps.
- **Kit last is honest order.** Slices 1 to 4 read `TrackGear` and `SupportLaw` as today; that
  is today's state, not new debt. Two pieces are written to be deleted: about 40 lines for
  dynamic supports (READ, the design), forced by the owner's order, and the sandbox's `TrackGear`
  publication. Kit first would not be cheaper: it delays the fix by a slice and writes the kit's
  geometry for readers slices 2 and 3 delete. Condition: each report names the carried piece and
  the slice that deletes it, and slices 3 and 5 are committed, not optional.
- **Tests.** Each names an invariant, a mutant and who relies on it, through the plugin or the
  pure core. The V4 test is a tripwire on an engine contract. Only the slab test pinned an
  emergent result (change 17).
- **Parallel work.** Section 7's serial steps name their data: the yield's atomic visibility,
  two shared maps. The pass leaves the multi-threaded executor for a single-threaded schedule and
  stays parallel by tank inside; the design says so and leaves it unpriced, which slice 1's
  report must fill.
- **Wire and fork.** `PROTOCOL_REV` is 109 and `WIRE_TYPE_DEFS` names `src/track/sim.rs` and
  `transmission.rs`, neither moved (READ, `net/protocol.rs`). No vendor line changes; change 16
  is game-side, in `avian_ext`.

## Not read

Bevy's command queue (the one unread link in U2). ADR-0014 and ADR-0037 in full. TC. Design A
beyond its place in the build design's table. `forces.rs` beyond `collect_column_contacts`,
`support_load` and the travel field.
