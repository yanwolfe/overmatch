# Track contact, the build design: one module, five slices (2026-12-04)

Subject: the game's track model, how a tank's belts meet ground, standing construction, loose
building pieces and other hulls. Game state only. Paper design; nothing built or run.

The shape is the owner's and is not reopened here: design C's spine, design B's delivery rule, and
one spawn-built owner of the track's facts. This file settles what those three left open and gives
the slices. A builder works from it slice by slice. Slice 1's section ends with its brief.

Short names. The map = `track-world-interface-map-2026-12-04.md`. A, B, C =
`track-world-interface-design-{a,b,c}-2026-12-04.md`. DESIGN-354 and REVIEW-354 =
`belt-one-displacement-{design-2026-12-03,review-2026-12-04}.md`. E3 =
`e3-held-or-working-2026-12-04.md`. REVIEW = `track-contact-build-design-review-2026-12-04.md`.
All in `.agents/scratch/`. TC = `.agents/docs/design/track-model/track-contact.md`. PATCH =
`vendor/avian3d-0.8.0-overmatch/OVERMATCH_PATCH.md`.

Words. **Station**: the glossary's contact station, one displacement and one budget (the brief's
"link"). **Shoe pitch**: one material link. **Claim**: what a thing under a station asserts, its
depth from the droop envelope over the footprint it covers. **Delivery**: how a claim's force
reaches the bodies. **Applied**: a force set on the hull for the step. **Solved**: a compliant
contact in the solver. Numbers are labelled MEASURED (with where), DERIVED (with from what) or
READ (taken from a named document, not rechecked).

## 1. Decisions taken where the sources disagree

| # | Question | Decision | Why |
|---|---|---|---|
| D1 | Drivetrain seam: components (C) or a port of five or six methods (A, B) | Components: `Traction` out, `BeltHold` in, one ordering point `BeltStep` | Section 4 |
| D2 | Slice order: kit last (C) or facts owner first (A, B) | Pass moves, then #354, then B's rule, then one account, then the kit | Section 5 |
| D3 | C's `World` port: ground and fixed matter in one trait | Split. Ground stays the existing `track::oracle::TerrainOracle`. Fixed matter is a one-method trait, `FixedMatter` | Game and sandbox read the same `terrain::TrackField`, so `World::ground` had one adapter: a hypothetical seam. `yield_to` has two (the game's `bounded`, the sandbox's keep-all). A trait named `World` also shadows Bevy's `World` |
| D4 | C's "the layer decides" and its refusal of a mover too light for a held spring, against B's rule | From slice 3 one predicate decides, `contact::delivery`: Solved if the collider's body is `RigidBody::Dynamic`, else Applied. C's mass refusal is not built | Section 3.3. No spring is held on a mover any more, so no mass bound exists to refuse |
| D5 | DESIGN-354's "fixed supports draw first" (REVIEW-354 kept it as a stand-in ordering) against C's join | The join is the upper envelope over a station's footprint. No ordering exists | REVIEW-354 kept the ordering only because the sampled force "cannot be taken back inside the solve". C's Settle runs after the narrow phase, so the force is not set until the loose claims are known. REVIEW-354's cases (b) and (d) come out right: the slab owns the footprint and passes its load down through its own contacts |
| D6 | Where Read is anchored. C: after `PhysicsStepSystems::First`, before `BroadPhase` | After `BroadPhase`, before `NarrowPhase` | `debris::freeze::thaw` changes body types before `BroadPhase`. Delivery reads the body type from slice 3. This anchor orders Read after the thaw through Avian's own chain. Slice 1 edits `src/debris.rs` (`Carried`, the support index's registration); D6 keeps it out of `debris/freeze.rs` only |
| D7 | The 48-start probe of DESIGN-354 | Does not come first and gates nothing | Section 12 |
| D8 | ADR-0041: amend or supersede | A three-line dated amendment at slice 2. Superseded by one new ADR once the owner has driven slice 3 | Section 11 |
| D9 | How shares are split between several Solved claims on one station | By depth, as `soft_run::shared` does today | A solved claim has no footprint (D10). "Deepest takes all" would move a station's whole load between two pieces when their depths cross. Depth shares are continuous and sum to the budget. The shares by depth are D10's `StandIn` seen from the solver: with a footprint per piece they would follow the envelope's partition |
| D10 | A Solved claim's footprint | The whole station, a named `StandIn` | A manifold gives up to four points, not a footprint. REVIEW-354 case (f) stands: a piece under one shoe edge carries the whole station. Issue #378's radial contact source removes it |
| D11 | File layout | `src/track/contact.rs` plus files under `src/track/contact/`. Slice 1 moves seven modules there in one commit | The module is real from slice 1; each later slice shrinks its inside. The move commit is a mechanical rename under the lens README's exception. It changes module paths in 29 files outside `src/track/` (MEASURED, `grep` of importers of the seven moved modules) and in twelve inside it that do not move, `transmission.rs`, its tests and `driver.rs` among them (MEASURED likewise); it logs the rows it meets and leaves them |

Not taken, as the owner ruled: B's replacement of the engine's manifold for band pairs; the
per-substep belt law.

## 2. Engine facts

Read in `vendor/avian3d-0.8.0-overmatch/src/` and in Bevy ECS 0.20.1's source, by this design and
again by REVIEW. Two points were decided by running, not reading: U2's last sentence and V3a
(`.agents/scratch/track-contact-tripwires-2026-12-04.md`).

| | Fact | Where |
|---|---|---|
| V1 | `PhysicsSchedule` and `SubstepSchedule` run on `SingleThreadedExecutor`, ambiguity detection set to error | `schedule/mod.rs::PhysicsSchedulePlugin::build`; `dynamics/solver/schedule.rs::SolverSchedulePlugin::build` |
| V2 | Step sets, chained: `First`, `BroadPhase`, `NarrowPhase`, `Solver`, `Sleeping`, `Finalize`, `Last` | `schedule/mod.rs` |
| V3 | Solver sets, chained inside `Solver`: `PrepareSolverBodies`, `PrepareJoints`, `PrepareContactConstraints`, `PreSubstep`, `Substep`, `PostSubstep`, `Restitution`, `ContinuousCollision`, `Finalize`, `StoreContactImpulses` | `dynamics/solver/schedule.rs` |
| V3a | `PrepareJoints` lies between `PrepareSolverBodies` and `PrepareContactConstraints` and reads body velocities. A system that sets forces through `Forces` writes them, so it must be ordered against `PrepareJoints` or the schedule refuses to build (V1). Ordered after it, a force changes the body's velocity by `F·dt/m` in that step and by nothing in the next (MEASURED, tripwire) | `dynamics/solver/schedule.rs`; `.agents/scratch/track-contact-tripwires-2026-12-04.md` |
| V4 | A force set before `PreSubstep` acts in every substep of that step. `apply_force` writes the acceleration at once; `pre_process_velocity_increments` scales it in `PreSubstep`; `integrate_velocities` adds it each substep; `clear_velocity_increments` clears it in `PostSubstep` | `dynamics/rigid_body/forces/query_data.rs`; `dynamics/integrator/mod.rs` |
| V5 | Contact status changes drain at `First` and again in `Solver` before `PrepareSolverBodies`; both queue `WakeIslands` | `dynamics/solver/plugin.rs::apply_contact_status_changes` |
| V6 | `CollisionHooks::filter_pairs(&self, collider1: Entity, collider2: Entity, commands: &mut Commands) -> bool`. Narrow reading: it is asked only from a moved proxy's query, only when either collider carries the custom-filter flag, only for a pair not in the graph | `collision/hooks.rs`; `collision/broad_phase/bvh_broad_phase.rs::collect_collision_pairs` |
| V7 | `CollisionHooks::modify_contacts(&self, contacts: &mut ContactPair, commands: &mut Commands) -> bool`. Called in the narrow phase after point pruning, only when the pair has manifolds. `false` clears them and the pair is not touching | `collision/narrow_phase/system_param.rs::update_contacts` |
| V8 | A collider's `CollisionMargin` (its own, else its body's) widens the contact distance and is added to every kept point's `penetration` before the hook runs. Wide reading: it also grows the collider's bounds and enters the stationary-miss key | `collision/narrow_phase/system_param.rs`; `collider_tree/update.rs` |
| V9 | Colliders of one body never pair | `collision/broad_phase/bvh_broad_phase.rs::query_tree` |
| V10 | The non-waking force call drops a force on a sleeping body. The waking call restarts the sleep timer and does not remove `Sleeping`; its force on a sleeper stays pending, unscaled, and acts in the body's first step awake. A changed `SleepTimer` on a sleeper wakes its island | `dynamics/rigid_body/forces/query_data.rs::try_wake_up`; `dynamics/solver/islands/sleeping.rs::wake_on_changed`; PATCH, "Sleeping bodies' velocity increments" |
| V11 | The fork's membership assert covers `PreSubstep` to `PostSubstep` only: `clear_velocity_increments` compares the count `pre_process_velocity_increments` stored. Settle sits before that window. A body woken at Settle does not panic: `add_solver_body` pushes a default solver body | `dynamics/integrator/mod.rs`; `dynamics/solver/solver_body/plugin.rs::add_solver_body` |
| V12 | `avian_ext::compliance`: `Laws` is cleared at `First`; `apply_laws` runs after `PrepareContactConstraints`; one law per pair and manifold index; `ContactCompliance::rest` moves the spring's zero across a gap. `Laws::set` is a plain insert: a second law overwrites the first, unseen | `src/avian_ext/compliance.rs` |
| V13 | Contact recycling is off in every composition, so the hook runs every step for every candidate pair that has manifolds. `net::physics::extensions` sets `recycle_distance: 0.0`; `lib.rs::offline_physics` adds `extensions`, so the sandbox has it | `src/net/physics.rs`; `src/lib.rs` |
| U1 | A collider whose body changes type re-enters the broad phase's moved set, within a window. The `Insert<RigidBody>` observer moves the proxy between trees and marks it moved. The mark is read by the same step's broad phase if the change lands before it, and is cleared at the solver's end. `debris::freeze::thaw` (before `BroadPhase`) and `freeze` (after `Writeback`) both land outside the window. No slice changes a body's type inside the step | `collider_tree/update.rs` |
| U2 | Commands queued between the broad and narrow phases are applied before the narrow phase reads. `AutoInsertApplyDeferredPass::build` puts `ApplyDeferred` on every ordered edge whose source has deferred parameters; the pass is on by default and `PhysicsSchedule` does not turn it off. The wake then runs `wake_on_remove_sleeping`, `WakeIslands::apply` and `add_solver_body`. The hook's own queued command lands before `PrepareSolverBodies` of its own step (MEASURED by the tripwire `a_wake_the_collision_hook_queues_lands_in_that_steps_solver`, `src/tests/avian_step_instants.rs` on the tripwire commit; a hook that keeps nothing and queues nothing leaves the body asleep). `sim::wake_driven_tanks` and `stop_contacts::WorldContacts::modify_contacts` ship on it | `bevy_ecs` 0.20.1; `dynamics/solver/islands/sleeping.rs` |
| U3 | A generic system parameter: `StaticSystemParam<'w, 's, P: SystemParam>` derefs mutably to `SystemParamItem<'w, 's, P>`. The fork's own `BvhBroadPhasePlugin<H>` uses the form in section 3 | `bevy_ecs` 0.20.1; `collision/broad_phase/` |
| U4 | Read and Settle query space inside the fork's tree-optimisation window. They read the tree as the broad phase left it, which is sound only while `ColliderTreeOptimization::optimize_in_place` is `false` (the default; no game code sets it); `contact::plugin` asserts it at startup | `collider_tree/optimization.rs::optimize_trees` |

The two facts slice 1 rests on: a force set at Settle acts in that step (V4); a wake raised
between the broad and narrow phases lands in that step's solver (U2). Both hold as tripwires.

## 3. The interface

Everything a caller names, as it stands after slice 5. Each item says the slice it arrives in.
Sketches of signatures; the builder checks every engine name against the pinned sources.

```rust
// src/track/contact.rs
pub trait FixedMatter { fn yield_to(&mut self, asks: &[Ask]) -> Vec<Kept>; }       // slice 1
pub fn plugin<M>(app: &mut App)                                                    // slice 1
where M: SystemParam + 'static, for<'w, 's> SystemParamItem<'w, 's, M>: FixedMatter;
// Settle holds `StaticSystemParam<M>`. Game: `impl FixedMatter for BeltYield<'_, '_>`.
// Sandbox: `impl FixedMatter for ()`, which keeps everything.
pub type Hook<'w, 's> = /* the one collision hook set */;           // slice 1 (today stop_contacts::WorldContacts)
#[derive(SystemSet)] pub struct BeltStep;                           // slice 1: the Settle instant
#[derive(Resource)]  pub struct Step(u64);                          // slice 1: counts physics steps, advanced at Read

pub struct Ask { pub structure: Entity, pub collider: Entity, pub body: Entity,
                 pub motion: HullMotion, pub point: Vec3, pub force: Vec3 }
pub struct Kept(f32);
impl Kept { pub fn new(share: f32) -> Self; }                       // panics outside 0..=1

#[derive(SystemParam)] pub struct Rest { /* private */ }            // slice 1: the only waker of a tank
impl Rest { pub fn demand(&mut self, tank: Entity);
            pub fn support_changed(&mut self, collider: Entity); }

#[derive(Component)] pub struct Traction { /* step, load: private */ }   // slice 1, written in BeltStep
impl Traction {
    pub fn of(&self, step: Step) -> &BeltLoad;  // an awake tank, this step; a stale step panics
    pub fn at_rest(&self) -> &BeltLoad;         // a sleeping tank: the load of the pass that found it at rest
}
pub struct BeltLoad { pub speed: [f32; 2], pub reaction: [f32; 2], pub slope: [f32; 2],
                      pub pull: [Vec3; 2], pub grip_budget: f32, pub rolling: Vec3, pub rolling_budget: Vec3 }
#[derive(Component)] pub struct BeltHold { /* step, held: private */ }   // slice 1, written by the drivetrain
impl BeltHold { pub fn write(&mut self, step: Step, held: bool); }

#[derive(Component)] pub struct BeltReport { pub step: Step, pub sides: [SideAccount; 2], pub at_rest: bool }  // slice 4

pub struct BeltKit { /* private */ }                                // slice 5
impl BeltKit {
    pub fn build(geom: &RigGeom, track: &TrackSpec, weight_n: f32) -> Result<Arc<Self>, Refused>;
    pub fn spawn(self: &Arc<Self>, commands: &mut Commands, body: Entity, role: Role);
    pub fn outline(&self, side: Side, datum: Datum) -> &[Vec2];
    pub fn travel_at(&self, side: Side, z: f32) -> f32;
    pub fn bump_travel(&self) -> f32;
    pub fn station_len(&self, side: Side) -> f32;
    pub fn shoe_pitch(&self) -> f32;
    pub fn contact_radius(&self) -> f32;
}
pub enum Role { Authority, Replica }
pub enum Datum { Droop, Rest, Compression }
#[derive(Component)] pub struct Belts { /* kit, grip state, the step's reading: private */ }   // slice 5

// The pure core. No ECS. Visible in the crate through slice 4; private from slice 5.
fn read(facts, pose: Pose, phase: [f64; 2], ground: &impl TerrainOracle, solids: &Solids) -> Reading;
impl Reading { fn settle(self, solved: &[SolvedClaim], hull: HullMotion, belts: [f32; 2],
                         grip: &mut GripElements, dt: f32) -> Settled; }
impl Settled { fn close(self, kept: &[Kept], faces: &[FaceImpulse], held: bool) -> BeltReport; }
```

`facts` is `(&TrackGear, &SupportLaw)` in slices 1 to 4, exactly what `sim::belt_tick` takes
today. In slice 5 the three functions become `BeltKit` methods. `read`, `settle` and `close` are
private to `track::contact` after slice 5; they leave the list of what a caller names, and their
tests sit in the module. Until then the sandbox's calibration reaches them from outside.

### 3.1 Each item

| Item | Invariant | Ordering | Failure outcome | What a caller must know |
|---|---|---|---|---|
| `plugin::<M>` | Mounts Read, Settle, Close and the faces' binding once. One composition per app | Added after `PhysicsPlugins` and `avian_ext::plugin` | Added twice, without `Hook` handed to `PhysicsPlugins`, or with `ColliderTreeOptimization::optimize_in_place` set: refused at startup, a panic naming the fix | The game passes `construction::breakage::bounded::BeltYield`. The sandbox passes `()`. Nothing else is mounted for belts |
| `Hook` | A run point is kept only if a station can bear on it. Its margin is taken back before anything reads it. A resting tank is woken only by a kept point on a moving body | Handed to `PhysicsPlugins::with_collision_hooks` at composition | A belt face whose body has no belt state: a bug, panic naming the collider | One hook set per app. `lib.rs::offline_physics` and the network composition name it |
| `BeltStep` | Every applied force, every law and every `Traction` of the step is set inside it | In `PhysicsStepSystems::Solver`, after `SolverSystems::PrepareJoints`, before `PrepareContactConstraints` (V3a) | None | The one set to order against. The drivetrain opens `.after(BeltStep)`; so does `bounded::bound_contacts` (section 7) |
| `Step` | One value per physics step. Advanced by Read | Read-only outside the module | None | Use it to ask `Traction::of` and to stamp `BeltHold::write` |
| `FixedMatter::yield_to` | Called once a step with every tank's asks together. Returns one `Kept` per `Ask`, in order. The hull keeps `force × Kept`; the structure is charged the same | Called inside `BeltStep`, before any hull force is set | A returned length that differs from the asks': a bug, panic. An ask naming a collider the adapter does not own: a bug, panic in the adapter (today's `expect` in `bound_belts`) | The adapter prices owners in parallel itself and reads the step's `Time`. It writes no force; the module does |
| `Kept::new` | A share of the force the belt pressed with | None | Outside 0..=1: a bug, panic. An adapter cannot hand back more than was pressed | The field is private |
| `Rest::demand` | Wakes a sleeping tank whose drive would move it | Callable in `FixedUpdate` before the step | A tank without belts: a bug, panic. An awake tank: a game state, no effect, named beside the skip | The drivetrain adapter's resting trial calls it. Nothing else removes `Sleeping` from a tank |
| `Rest::support_changed` | Wakes every sleeping tank whose applied support stood on `collider` | Callable from observers | A collider no tank stands on: a game state, no effect | `debris` calls it where it calls `Carried::wake_sampled` today. The index has one writer, Settle's serial commit. A sleeping tank runs no Settle, so its entries stay, which is what this reads |
| `Traction::of(step)` | An authority tank in the solver has this step's load once `BeltStep` has run | Read after `BeltStep` | A stale step: a bug, panic naming the tank (invariant "one pass") | `reaction` is what each belt meets at `speed`; `slope` is how it moves with belt speed |
| `Traction::at_rest()` | A sleeping tank's load is the load of the pass that found it at rest | Read by the resting trial in `FixedUpdate` | `at_rest` on a tank that has had no pass is a bug and panics | The same store as `of`; a second accessor, not a second copy |
| `BeltHold::write` | The drivetrain's verdict for the step: no drive demand, both belts held, brakes not sliding | Written at the drivetrain's commit in `SolverSystems::PostSubstep`, read at Close | Not written for a tank that ran the step: a bug, panic at Close | One bool. The module does not look inside the drivetrain |
| `BeltReport` | One closed step: load by claimant kind, traction by delivery, budgets, the rest verdict | Written at Close: after `PhysicsStepSystems::Solver`, before `Sleeping` | An awake authority tank without this step's report: a bug | Authority only. The view never reads it (ADR-0014, ADR-0037) |
| `BeltKit::build` | The only reader of `SuspensionSpec`. k' and c' come from running `read` and `settle` on flat ground at the rest pose | At template build, before play | `Refused`: no droop travel on a side, or a flat-ground calibration with no area. Refused before play, naming the tank file and the field | No floor value exists (`envelope::MIN_ENVELOPE_TRAVEL` goes). Per-side travel is used on both sides of the calibration |
| `BeltKit::spawn` | Belt state and child colliders exist from the spawn command batch (ADR-0014) | In the tank's spawn batch | A body spawned without it and with `TrackDrive`: unrepresentable for the authority; `Tank` requires `Belts` | `Role::Replica` gets stop and plates only: no run, no pass, no report. A replica carries `Belts` with an empty reading; its stop and plates read zero rise, as they read a default `TrackRise` today |
| `Belts` | `trace::state_hash` reads grip state through one `Belts` accessor; the step's reading in `Belts` is never hashed | None | None | Private fields. No other reader reaches inside |
| `read` / `settle` / `close` | `settle` is the only function that returns a ground force, and it takes the solved claims | Called in that order by type | Out of order: unrepresentable, each consumes the last | The plugin is the only ECS caller. The type proves the order, not that the claims are all of the step's: that is why the three go private in slice 5 |

### 3.2 When each thing runs (all in `PhysicsSchedule`)

| Instant | Anchor | What | Shape |
|---|---|---|---|
| Read | after `PhysicsStepSystems::BroadPhase`, before `NarrowPhase` | Advances `Step`. Each awake authority tank places its stations at this step's belt phase and reads Applied claims under them: the terrain field and the solids the spatial query returns. Writes the rise the hook needs for stop and plate points | parallel by tank |
| narrow phase | Avian, with `Hook` | Pairs at the same poses. Admission and the margin's take-back for run points. The band rule for stop and plates. Friction for belt faces | Avian's |
| Settle = `BeltStep` | in `Solver`, after `PrepareJoints`, before `PrepareContactConstraints` | Reads late for a tank the step woke. Reads Solved claims from run manifolds. Joins. Advances grip strain once. Commits, the support index included | compute parallel by tank; commit as section 7 |
| drivetrain opens | `.after(BeltStep)`, before `PreSubstep` | Builds its step from `Traction::of(step)` | the drivetrain's |
| substeps | Avian | Solver rows and the drivetrain's surface exchange. Nothing of this module | Avian's |
| Close | after `PhysicsStepSystems::Solver`, before `Sleeping` | Reads `BeltHold`. Judges rest. Restarts `SleepTimer` when not at rest. From slice 4 folds the step's solver impulses on belt faces and writes `BeltReport` | parallel by tank |

Both readings are of one world: nothing integrates between Read and Settle, and both read the
collider tree as the broad phase left it (U4). A force set at Settle acts in every substep (V4).
Every wake of the step has landed by Settle (V5, U2). Settle removes no `Sleeping` and holds no
`Commands`. The engine does not guard this instant: the fork's membership assert covers
`PreSubstep` to `PostSubstep` only, and a body woken at Settle would enter the solver with a
default solver body, unseen.

### 3.3 The delivery rule rests on a physical fact

From slice 3: `contact::delivery(sensor, layers, body) -> Option<Delivery>`.

- `None`: a sensor, a collider with no solid layer permission, or a disabled body. Not support.
  Also a collider on `Layer::TrackBelt` or `Layer::TrackSide`: another belt's run and plates.
  That belt's stop answers for it.
- `Solved`: the body is `RigidBody::Dynamic`.
- `Applied`: anything else solid. A static body, a kinematic body, a collider with no body.

The fact is whether the contact force can change the other body's motion. A dynamic body has
finite inverse mass, so the force on it must be solved together with the hull's. A static body, a
kinematic body and a bodiless collider do not respond to force, so setting the force on the hull
alone is exact. A kinematic body's surface speed is still read for friction and for rest. The law
is the same in both deliveries: the same k', c', datum and budget. Delivery is a `Resolution`, who
integrates the law, never what the law states. It decides who integrates, never whether a contact
answers.

It is not a rule by kind of object. A loose piece that freezes becomes static and is Applied. A
standing wall section that starts to fall becomes dynamic and is Solved. A tank is Solved for the
same reason a brick is. Layers cannot carry this: `construction::element_layers` puts standing and
falling matter on the same layers, and `debris::freeze` changes a piece's body type in place.

One function serves four readers: Read's support gather, `Hook::filter_pairs`,
`Hook::modify_contacts`, and `world_contact::admission`. Every collider `delivery` can call Solved
accepts `Layer::TrackBelt` in its filter. The check reads layers alone, never the body type, at
insertion and on `Changed<CollisionLayers>`, where `admission::admit_changed` runs today. A
collider that fails it would have neither delivery once its body turned dynamic; it is refused
with a panic naming the entity, as `refuse_unsupported` does.

Run pairs. The run's filter becomes every layer except `TrackBelt` and `TrackSide`. `filter_pairs`
refuses a run pair whose other body is not dynamic, so terrain and standing matter cost the run
one hook call and no geometry query (V6). `modify_contacts` asks the same function every step
(V13), so a pair admitted while dynamic and later frozen gives no manifold (V7). A refused pair
whose body turns dynamic is found again at the next broad phase (U1). Two runs never pair, so no
manifold has two law writers. A tank's run never meets its own body (V9).

Known differences, named in TC by slice 3:
- Belt on belt. Tank A's run meets tank B's stop and B's run meets A's stop: two springs side by
  side where two suspensions in series would be softer. Rare. `StandIn`; #378's contact source is
  where it would be fixed. The owner looks at it when driving track onto track.
- A Solved claim covers its whole station (D10).
- The cap law (a run's lateral faces) stays the one law outside the budget, a `StandIn` (#378).
- A loose piece's pair gives at most four points, so one piece loads at most four stations. A
  piece longer than four stations is under-carried by the belt until the stop; the other stations
  over it read the ground beneath it. `StandIn`; #378's contact source removes it.

### 3.4 The join (slice 2)

Per station `i` of a side, with `g(u)` the upper envelope of Applied claims over the footprint
`u` (three Simpson columns across, the station's length along; today's
`forces::collect_column_contacts` and `world_contact::convex` partition), and each Solved claim
`m` on the station holding one depth `d_m` over the whole footprint:

1. Displacement: `x(u) = max(g(u), d_top)`, `d_top` the deepest Solved depth. Equal depths go to
   the Applied claim, as `world_contact::convex` breaks ties today.
2. Budget: `forces::support_load` once per visible region, as `forces::collect_column_contacts`
   calls it today: the region's own area under `x`, its own bearing length, the closing speed
   against its own surface, the engage ramp on its own deepest depth. The Solved region is one
   more region, with closing speed zero: its damper is the solver's.
3. Applied share: the visible regions where `g ≥ d_top`. Each becomes hull forces and, on
   standing matter, asks. A station with no Solved claim is computed exactly as today.
4. Solved share: `S` is the Solved region's load, spring term only. Claim `m` takes
   `S · d_m / Σd`. As a law on its manifold: stiffness `S / Σd` (the same for every claim on the
   station), damping `stiffness · c'/k'`. `rest` is the side's largest free travel `T`, the
   margin's own value. The hook leaves on each kept point `depth - T`, `depth` being `admit`'s
   result, so `penetration + rest` is that point's own depth from the droop envelope and nothing
   rounds to the manifold's deepest point.

A manifold's law is the sum over the stations its points fall in, divided by its bearing points:
the engine holds one law per manifold (V12). That is a `Resolution`, stated beside the code. A
cap manifold keeps today's cap law with `rest` zero, and its points keep their true overlap.

The Solved reading. The run collider is the rest-face hull with `CollisionMargin` equal to `T`
(V8). The hook takes the margin back off every point it keeps.

`contact::admit(side: Side, face: Face, point_local: Vec3, penetration: f32) -> Option<f32>`

returns the point's depth from the droop envelope when above zero. Free travel counts only on a
rim face that faces the ground, the sampled support's own test in
`forces::collect_column_contacts`. On any other face the depth is the true overlap. Penetration
runs along the manifold's normal and travel along the station's; on a ground-facing rim face the
two agree to the face's tilt. That is a `Resolution`, stated beside `admit`.

The hook and Settle both call `admit`; nothing else decides whether a run point bears. A pair
with no admitted point returns `false`: no constraint, no island link, no wake. A run manifold
that reaches `PrepareContactConstraints` without a law is a bug and panics naming the pair.
`avian_ext::compliance::Laws::set` panics on a second law for one pair and manifold in one step.
Together: each run manifold has exactly one law. Points bin to stations by arc at this step's
phase, the same offset Read used.

Beyond the droop envelope a belt bears nothing. That is the law's free length, not a rule that
stops a contact answering.

## 4. The drivetrain seam: components

Today the game and the sandbox each run the same three substep systems around
`transmission::DriveTick` (`sim::{prepare_surface_speeds, collect_surface_speeds,
commit_drivetrains}` and their twins in `track_sandbox::belt`). They differ only in where five
values are stored: components on a tank, resources in the sandbox. The sandbox hull already
carries `TrackDrive` and `TrackRise`.

A port with `begin`, `surface`, `settle`, `end` and `idle` has the pass's own phases as its
methods. An adapter must know when each is called and what state the pass is in. Its interface is
about as large as the call order it hides: shallow. It also makes the plugin generic twice over.

The component seam is two records and one set. Contact writes `Traction` in `BeltStep`. The
drivetrain opens after `BeltStep`, and writes `BeltHold` at its commit. Per substep the
drivetrain already sits behind `avian_ext::surface_motion::SurfaceModel`, a real port with two
adapters (`track::surface_motion::Coordinates::{drivetrain, Prescribed}`); contact only binds
its faces to that port (`stop_contacts::prepare_belt_surfaces`) and never calls it.

Depth: the caller learns two structs and one ordering edge, and the module hides every instant.
Leverage: a test of contact sets `TrackDrive` and reads `Traction`, with no trait to fake. Two
adapters exist, so the seam is real: the game's drivetrain and the sandbox's both read `Traction`
and write `BeltHold`. Locality: the stale-step panic sits in `Traction::of`, one place.

What moves with it. `sim::belt_reactions` and the reduction inside `sim::feel_tick` (the sums
over `SideReport`) move into `settle` and fill `BeltLoad`. `driver::DriverSense::tick` stays the
drivetrain's: `sim::feel_tick` fills its `driver::Contacts` from `BeltLoad` and the solver faces'
reactions, so `driver.rs` changes only in the move until slice 4. The resting trial in
`sim::wake_driven_tanks` steps a sleeping tank's drivetrain on `Traction::at_rest()`, where it
reads `LastPass::loads` today.

## 5. Slice order, and why

1. **The pass moves.** Same laws, new instants. `track::contact` exists with Read, Settle, Close.
2. **One budget.** Issue #354: the join, the droop datum for Solved claims.
3. **Movers are solved.** B's rule.
4. **One account.** `BeltReport`; the Driver reads one closed step.
5. **One kit.** The facts' single owner, built at spawn from tank data.

#354 cannot honestly land before slice 1. Its law needs the ground force to be decided after the
narrow phase has read the loose pieces. With the pass in `FixedUpdate` the only way is a load
subtraction, the form the owner declined. It lands directly after.

Slices 1 and 2 are not merged. Slice 1 touches wake, rest and the drivetrain's opening. If a
tank creeps or will not sleep after a merged slice, nobody can say whether the instants or the
law did it. Slice 1 compares before and after once and should move nothing the owner feels.

The kit is not first. #354 needs nothing the kit adds: the travel profile, k', c' and the run's
shape are all readable today (`TrackGear::travel_knots`, `SupportLaw`, `RunShape`). A
no-behaviour-change slice in front of the fix would delay the one result the owner is waiting to
feel, and would write the kit's geometry for readers slices 2 and 3 delete. Last, the kit's
interface is written from the readers that remain. The price is stated: slices 1 to 4 read
`TrackGear` and `SupportLaw` as `belt_tick` does today, and the sandbox publishes a `TrackGear`.
Slice 5 replaces both in one pass.

B's rule is third, as the owner ruled. It also could not be earlier: before slice 2 a run reads
from the rest face, the defect itself.

Two pieces are written to be deleted, and each slice's report names them and the slice that
deletes them: the held force on a dynamic support that is not a loose piece, with the wake of
such a support (today's path P3 at the new instant, about 40 lines, DERIVED; slice 3 deletes it,
forced by the owner's order); and the sandbox's `TrackGear` publication (slice 5 deletes it).
Slices 3 and 5 are committed, not optional.

## 6. The slices

Line estimates are DERIVED from file sizes read with `wc -l` and from the items named. Production
lines today: `sim.rs` 1,800 of 4,733; `forces.rs` 1,466 of 3,519; `soft_run.rs` 549 of 1,118;
`rubble.rs` 663 of 1,980; `stop_contacts.rs` 355 of 992; `bump_stop.rs` 248;
`track_sandbox/belt.rs` 1,018. Line count is evidence, never a target.

No slice changes a line under `vendor/avian3d-0.8.0-overmatch/src/`. Every engine attachment
used is upstream's own (`CollisionHooks`, `CollisionMargin`, `ActiveCollisionHooks`) or an
existing seam (`avian_ext::compliance`, a divergence filed in PATCH; `avian_ext::surface_motion`).
Slice 2's panic in `Laws::set` is game-side. PATCH's prose names `src/track/stop_contacts.rs`;
slice 1 corrects the path.

No slice changes what rolls back or what is built late. Belt state is built in the spawn batch
from the template's data in every slice (ADR-0014). Nothing here is predicted on a client
(ADR-0037).

### 6.1 Slice 1: the pass moves

**Adds.**
- `src/track/contact.rs`: `plugin::<M>`, `Hook`, `BeltStep`, `Step`, `FixedMatter`, `Ask`,
  `Kept`, `impl FixedMatter for ()`, `Rest`, `Traction`, `BeltLoad`, `BeltHold`, and the three
  systems. A private component `Pass` holds a tank's `Reading` between Read and Settle and its
  `Settled` between Settle and Close. `TrackGripElements` requires `Pass`, `Traction` and
  `BeltHold`. None is hashed, replicated or rolled back.
- The core's three entry points, cut from `forces::contact_side` where it already divides: `read`
  is `collect_column_contacts` up to the depth profiles; `settle` is `support_load`,
  `update_grip_elements` and `emit_contact_forces`. In this slice `settle` takes no solved claims.
- `construction::breakage::bounded::BeltYield`, a `SystemParam` with
  `impl FixedMatter for BeltYield<'_, '_>`. It is `bound_belts` with its inputs as `&[Ask]` and
  its give-back as the returned `Kept`. It prices per owner in parallel and records `Pressed` as
  today. It holds no `Forces` query; each `Ask` carries the body's motion. It reads the step's
  `Time`, as `bound_contacts` does, where `bound_belts` reads `Time<Fixed>`.
- `bounded::bound_contacts` is ordered `.after(BeltStep)` (section 7).
- Read wakes a sleeping dynamic support that a station bears on. Settle sets the opposite force
  on it as a held force. Today's impulse cannot be used at Settle: solver bodies have taken their
  velocities by then (C, V5 there).
- Three `cost::stages::Stage` brackets, Read, Settle and Close (section 8).
- The sandbox mounts `plugin::<()>`. Its hull carries the tank's belt components. It publishes
  `TrackGear` (through `TrackGear::from_construction`) beside the `SupportLaw` it already
  writes, and rebuilds both in `refresh_envelope`.

**Outcomes named in this slice.**
- A tank the step woke that bears on a sleeping dynamic support (slices 1 and 2 only): Settle
  sets the support's opposite force with the waking call. Its sleep timer restarts, it wakes at
  this step's `Sleeping` set and takes the force in its first step awake. One step late: a game
  state, named beside the call, deleted by slice 3.
- A support despawned between Read and Settle: its claim is dropped at Settle, a game state
  named beside the skip.

**Deletes.**
- `sim.rs`: `gather_drive_supports`, `apply_track_forces`, `commit_track_contacts`, their place
  in `driving_systems`, `DriveSupports`, `Loads`, `belt_tick`, `belt_reactions` and the report
  sums of `feel_tick` (moved), `NotResting` and its doc, `DriveKind::ContactOnly`, the
  `get_or_insert_with` arm of `prepare_surface_speeds`, `LastPass::{loads, pushes, colliders}`,
  `SampledSupports` (it becomes the module's private support index; `debris::Carried` and
  `debris::sim_plugin` stop naming it).
- `transmission/advance.rs`: `DriveTick::contact_only`. Every tank in the solver has had its
  pass, so no unsampled interval exists. `transmission.rs` changes only in the move: one `use`
  path.
- `bounded.rs`: the `bound_belts` system, `BoundBelts`, its registration. `breakage.rs`:
  `BeltSet`. `cost/phases.rs`: `Phase::BoundEcs`.
- `contact_transfer.rs`: `StagedForce`, `ContactTransfers::{stage, staged}`.
- `rubble.rs`: `apply_pushes`; `RubbleBodies::record_static_contacts` returns asks instead of
  staging.
- `track_sandbox/belt.rs`: `apply_belt_support_field`, `PendingDrivetrain`'s contact-only arm,
  the resources `BeltContacts`, `BeltGrip`, `BeltGripElements`. Their readers in `mod.rs`,
  `panel.rs`, `harness.rs` and `suspension_viz.rs` read the hull's components.

`soft_run`'s two systems keep their place; they share `BeltStep`'s slot and no data with it, so
`soft_run.rs` is not edited beyond the move.

**Results that move.** None is intended. Possible, and each goes in the report:
- A tank woken inside a step by a contact now has its applied forces in that step, where it ran
  one step without them.
- The force on a dynamic support is spread over the step where it was an impulse at its start.
- Any reader that runs between `SimPhase::DrivingForces` and the physics step now reads the
  previous step's contacts, grip and rise; the report lists them.
- The pass reads the hull's velocity after every `FixedUpdate` and `FixedPostUpdate` writer,
  where it ran before the later ones.
- `BitprobeCapture`'s contact and element capture moves with the pass in this slice.

The owner looks at: a parked tank stays asleep and wakes without a twitch; flat ground, slopes
and standing walls drive as before; pushing through a wall still takes the wall's price; the
sandbox panel is live.

**Tests.** Added, each on the shipped plugin unless said:
- A tank in the solver at Close had its pass in that step. The drivetrain relies on it
  (`Traction::of` panics otherwise). Mutant: a tank woken by the hook runs the solver without
  applied forces.
- The asks' forces times `Kept` equal, with opposite sign, what the hull took on standing
  matter. `bounded` relies on it for the work its cells take. Pure core with a keep-half
  adapter. Mutant: the hull takes the full force.
- A force set in `BeltStep` acts in the same step. The whole design relies on V4. Mutant: the
  set ordered after `PreSubstep`.
- A wake raised between the broad and narrow phases, by a system's command and by the hook's,
  lands in that step's solver. Read's wake and the late read rely on U2. Mutant: the wake
  applied after `PrepareSolverBodies`.
Removed: tests of the pass's place in `FixedUpdate`; tests of `DriveKind::ContactOnly` and
`DriveTick::contact_only`; `bound_belts` system tests in `bounded/tests.rs`, re-homed on
`BeltYield::yield_to` with the same invariant (the belt keeps what the cells return);
staged-force tests in `contact_transfer.rs`; sandbox tests that compare its pass with the
game's, which become one code path. `sim.rs::a_holding_brake_holds_on_a_solver_slab` keeps its
invariant; its 64-ulp allowances become an expectation with an absurd end: over the hold the
hull moves less than one shoe pitch. `headless_test.rs::assert_simulation_mutators_are_ordered`
loses the pass's entries. The no-behaviour-change comparison is run once, in the report, and
leaves no test.

**Wire.** None. `WIRE_TYPE_DEFS` names `src/track/sim.rs` and `src/track/transmission.rs` for
`TrackDrive`, `TrackDriveSide`, `DriveSignal`, `TankTransmission`, `EngineRpm` and the
transmission's states; those items and those paths do not move. `PROTOCOL_REV` stays 109 (READ,
`src/net/protocol.rs`).

**Lines.** About +850, −1,150, plus the move of `forces.rs`, `rubble.rs`, `world_contact.rs`
and its folder, `stop_contacts.rs`, `bump_stop.rs` and its tests, `soft_run.rs` and
`envelope.rs` under `src/track/contact/` (paths only).

#### Brief

The builder reads this file, `AGENTS.md`, the six lenses and TC. Subject: the game's track
model. Game state only.

**Before the lane starts.** The queue is drained: section 10.1's (b) fixes have landed and
section 10.2's issues are filed with their rows deleted. The orchestrator confirms it in the
brief.

**Commits, in order.** Each is green under the gates before the next.

1. The tripwires, on main's composition, as `src/tests/avian_step_instants.rs` beside the fork's
   other guards. First: a sleeping body whose `Sleeping` is removed by a command queued at the
   Read anchor, and one whose `Sleeping` is removed by a command the collision hook queues, each
   has a solver body at the `BeltStep` anchor of the same step and its pair is solved in that
   step. Second: a force set at the `BeltStep` anchor changes the body's velocity by `F·dt/m` in
   that step. The first pair exists as commit `a7e322ba8` (green; the lane takes it with
   `git cherry-pick`). The second is added to that file at the `BeltStep` anchor of section 3.2,
   from the text in `.agents/scratch/track-contact-tripwires-2026-12-04.md`.
2. The move: `git mv` of the seven modules under `src/track/contact/`, `src/track/contact.rs`
   as their parent, module paths in `src/track.rs`, the 29 importers outside `src/track/` and
   the twelve inside it. No other change. The commit message lists the backlog rows and
   findings it met.
3. The core cut: `forces::contact_side` becomes `read` and `settle`; `belt_tick`,
   `envelope::calibrate`, the sandbox's pass and calibration, and the tests in `scatter.rs` and
   `rubble.rs` call the pair. Same results; no instant moves.
4. The sandbox's belt state moves onto its hull: the hull carries the tank's belt components
   and the sandbox publishes `TrackGear`; the resources `BeltContacts`, `BeltGrip` and
   `BeltGripElements` go, and their readers in `mod.rs`, `panel.rs`, `harness.rs` and
   `suspension_viz.rs` read the components. Its pass still runs where it does.
5. The pass moves, game and sandbox in one commit, because both call `sim::feel_tick`,
   `sim::belt_reactions`, `sim::DriveKind` and `DriveTick::contact_only`: the plugin and its
   three systems, `Step`, `BeltStep`, `Pass`, `Traction`, `BeltHold`, `Rest`, `FixedMatter`,
   `BeltYield`, `impl FixedMatter for ()`, the startup assert on `optimize_in_place`, the
   `bound_contacts` edge, the two named outcomes, the stage brackets, the re-anchored `cost` and
   `contact_census` edges, the bitprobe capture, and every remaining deletion of section 6.1.
   The added tests come with it.
6. Prose: section 11's row for slice 1, and the backlog rows slice 1 closes or narrows
   (`sim-step-31`, `sim-step-22`).

**Gates, before each commit.** `cargo fmt --all --check`. CI clippy through
`scripts/serial-cargo clippy --locked --workspace --all-targets --features dev_ui,bitprobe --
-D warnings`. Targeted tests through `scripts/serial-cargo test --lib --features
dev_ui,bitprobe <module>` for `track` (the move touches twelve modules under it),
`track_sandbox`, `construction::breakage`, `contact_transfer`, `debris`, `cost`,
`net::contact_census`, `net::protocol`, `headless_test`, `tests::avian_step_instants`, and the
tree guards `doc_citations` and `flow_boundary`. Format per file with `rustfmt --edition 2024`.
The lane works in its leased bay, commits to its lane branch, never pushes, and keeps temporary
files in the bay's `tmp/`. The six lenses run over the lane's commits before the merge.

**One known hazard.** `headless_test.rs::contact_law_roll_kick_decays` holds a recorded bound,
0.003 rad/s, and a reading of 0.00301664 is on record against it (section 10.2, I12). If a
commit carries its reading across the bound, the lane stops there and reports the reading. The
bound is the owner's to set; no number is changed to meet it.

**Carried code.**

| Piece | Where | Deleted by |
|---|---|---|
| Read's wake of a sleeping dynamic support; Settle's held opposite force; the waking call for a late-woken tank | `contact.rs` | slice 3 |
| `soft_run`'s own law (`read_runs`, `write_runs`, `RunContacts`) | `contact/soft_run.rs` | slice 2 |
| The sandbox's `TrackGear` publication | `track_sandbox/mod.rs` | slice 5 |
| The core taking `(&TrackGear, &SupportLaw)` | `contact/` | slice 5 |
| `TrackContacts`, `TrackGripEffect`, `LastPass::at_rest`, written by Settle and Close | `sim.rs` | slice 4 |

**The report shows.**
- Both tripwires' results.
- The before and after, once: main against the lane on the same three nudged trajectories. A
  parked tank's time to sleep and its wake; a flat drive's readouts; a slope hold; a push
  through a standing wall. Every quantity that moved, as an observation.
- The readers between `SimPhase::DrivingForces` and the step, by file and system, that now read
  the previous step.
- Cost on TC's 30-tank local fixture: the three stage brackets against `Stage::BeltContacts`
  and the belts' part of `Stage::Bound` before; the phases `Driving`, `BoundEcs` and
  `PhysicsStep` summed before, `Driving` and `PhysicsStep` after. This prices the pass's move
  from the multi-threaded executor to a single-threaded schedule.
- Every ordering edge the schedule forced, with its data dependency.
- The two carried pieces of section 5 and the rest of the table above, each with its slice.
- Tests added and removed, each by its invariant.
- Lines added and removed against the estimate.
- The rows closed, rewritten and met.

### 6.2 Slice 2: one budget (issue #354)

First commit: the 48-start probe of DESIGN-354, restored on this lane, and its "before" run. An
observation for the report; no count gates the law (REVIEW-354).

**Adds.** `contact::join` (section 3.4) and `SolvedClaim`; `settle` takes `&[SolvedClaim]`.
`contact::admit`. `CollisionMargin` on the run collider. The hook's take-back and admit-before-
wake for run points. The panic for a run manifold without a law.
`avian_ext::compliance::Laws::set` panics on a second law for one pair and manifold in one
step. TC and the glossary gain "claim".

**Deletes.** `soft_run.rs`: `RunContacts` and its `read`, `solve`, `shared`, `read_runs`,
`write_runs`, `plugin`, `SoftRun::{links, link, link_at}` (a run bins by station). The rest-face
datum for loose pieces. `sim_plugin`'s and the sandbox's `soft_run::plugin`. What stays of the
file is the run's shape and its `Face` reading.

**Results that move.** Everything on loose pieces; nothing on fixed matter alone (section 3.4,
step 3). Expected, as ranges with absurd ends, never values: a tank on a heap rides on its belts
(carried mostly by its underside is absurd; floating above the pieces is absurd). A short loose
slab and the same slab fixed lift the hull alike. A slab or trunk longer than four stations is
under-carried between its points (section 3.3). Landings off a heap may reach the stops
(REVIEW-354, W9): the owner looks at them. A piece under one shoe edge lifts as a whole station
(D10). Frozen piles thaw a little earlier near a moving tank, because `debris::freeze::Reach`
reads the run's margin. The owner drives the hall junction and a brick row. The junction result
is an observation: other laws share that outcome (REVIEW-354, finding 4). The join and the trial's
addition cannot be told apart in a drive, so that drive judges the reach, not the join. A
reference for "rides on its belts": on the trial the hall tank rests 38 to 41 % of its weight on
its belts on pieces and about 0 to 2 % on its underside, where main's rests 69 to 85 % on its
underside (MEASURED, `slice2-probes-2026-12-05.md`; a reference, never a target).

**Tests.** Added, pure core, generic fixtures, class invariants only:
- A station bears its law once whatever lies under it: fixed, loose, or both. #354 relies on it.
  Mutant: shares added, not partitioned.
- The shares of several solved claims are continuous when their depths cross. The solver relies
  on it for a stable heap. Mutant: deepest takes all.
- A run point bears exactly where `admit` says, in the hook and in the reading, on a
  ground-facing rim face, on the upper run and on a cap. Mutants: the margin left on a kept
  point; free travel credited to a face that does not face the ground.
- On the shipped plugin: a slab one station long and shoe-wide. The law gives the two lifts
  equal; the allowance is the solver's own contact tolerance under the loose slab, read from its
  owner and never from a run (no lift is absurd; twice the lift is absurd).
Removed: `soft_run.rs` tests of `RunContacts::solve` and `shared` (their invariant, shares by
depth sum to the law, is the first test above); tests that pin the rest-face datum;
`src/tests/avian_compliant_contact.rs` stays, it guards the fork seam.

**Wire.** None.

**Lines.** About +520, −750.

### 6.3 Slice 3: movers are solved

**Adds.** `contact::delivery` and its four readers (section 3.3). `ActiveCollisionHooks::
FILTER_PAIRS` on the run and `Hook::filter_pairs`. The run's wider filter. The admission check
on layers. `net/contact_census.rs` reads `SoftRun` today; `net/ram.rs` does not. The ram reading
gains the run-on-hull class because run pairs between hulls are new. The rest verdict's support
term becomes "every Applied support is still at the claim", a fact read from surface motion.

**Deletes.** `rubble.rs`: `Push`, `reactions`, `SurfaceMotion::tangent_mobility`,
`RubbleBodies::mobility_at`, the `dynamic` flag on `Surface`, the layer test in
`RubbleQuery::supports`. Slice 1's held force and wake for dynamic supports, with its one-step-
late outcome. The moving-support term of the rest verdict. ADR-0041's admitted limit.

**Results that move.** Tank on tank; a tank on a falling wall section; anything dynamic that is
not a loose piece. Another tank's plates and run are no longer sampled as support; its stop
answers. Expected: a tank driven onto another hull climbs it on its belts and both can come to
rest and sleep (never resting is absurd; passing through is absurd). No one-tick kick when a
belt meets a parked tank. The owner judges it by driving: ram, climb, park on a hull, push a
parked tank, drive over a wall as it falls.

**Tests.** Added:
- Every solid collider has exactly one delivery, for each body type and across a type change
  inside a run's bounds. The join relies on it: two deliveries is the stitch. Mutant: Read and
  the hook asking different questions.
- A collider `delivery` can call Solved that does not accept `Layer::TrackBelt` is refused at
  insertion and on a layer change, whatever its body type. Mutant: the check reading the body.
- A tank at rest on a dynamic support sleeps with it. Mutant: the old moving-support term.
Removed: `rubble.rs` tests of `reactions` and `apply_pushes` (momentum given to a pushed body is
the solver's own invariant now); tests of the admitted limit.

**Wire.** None.

**Lines.** About +180, −450.

### 6.4 Slice 4: one account

**Adds.** `BeltReport`, `SideAccount`. `close` folds the step's solver impulses on belt faces
from `ContactTransfers` (today `stop_contacts::{by_owner, reactions}`, read one step late in
`FixedUpdate`). The Driver's ledger, the HUD, `debug`, `trace`, `bitprobe`, `tank/battle.rs` and
the headless scorecards read `BeltReport`. Grip capacity is reported along travel: each
contact's `μ·N` times the length of the forward axis projected on its tangent plane.

**Deletes.** `TrackContacts`, `TrackGripEffect`, `LastPass`, `coarse_grip_digest`,
`stop_contacts::{BeltImpulse, HardReaction, by_owner, reactions}` as public items,
`BeltRig::hard_reactions`, `TrackGear::braking_deceleration`'s scalar sum.
`track_sandbox/belt.rs`: the drivetrain copy slice 1 carried (`PendingDrivetrain`,
`open_drivetrain`, `prepare_surface_speeds`, `collect_surface_speeds`, `commit_drivetrain`): the
sandbox hull mounts the game's drivetrain, after the changes to it that the slice 1 report names
(`track-contact-slice-1-2026-12-05.md`, carried pieces).

**Results that move.** The Driver reads applied and solved traction of the same step, where it
read this tick's beside last step's (map, section 10). A belt face pressed nose-on into a wall
no longer adds stopping capacity. The owner looks at: bots' braking and stopping distances, the
drive HUD under impact, launch feel.

**Tests.** Added: the report's loads by claimant sum to the hull's support of that step (HUD and
Driver rely on it; mutant: a term from the previous step). Removed: tests reading
`TrackGripEffect` or `LastPass` fields; each is re-homed on `BeltReport` if its invariant is not
the one above.

**Wire.** None. `Tank`'s `#[require]` list changes; `Tank` is not a wire type.

**Lines.** About +350, −500.

### 6.5 Slice 5: one kit

**Adds.** `src/track/contact/kit.rs`: `BeltKit`, `Refused`, `Role`, `Datum`, `Belts`. One route
builder gives the droop, rest and compression outlines, the stations, the travel profile; one
convex-hull function. `TankTemplate` holds an `Arc<BeltKit>` per tank kind. The sandbox rebuilds
its kit on a retune. `trace::state_hash` reads grip state through one `Belts` accessor; the
step's reading in `Belts` is never hashed. A replica carries `Belts` with an empty reading.

**Deletes.** `sim.rs`: `TrackGear`'s contact half (`loop_pts`, `count`, `plane_x`,
`travel_knots`, `columns`, `params`, `rubble_radius`, `max_droop`, `face_offset`), the contact
half of `init_track_gear`, `TrackGrip`, `TrackGripElements`, `TrackRise`, `Pass` (folded into
`Belts`). `forces.rs`: `SupportLaw`, `ForceParams::support_law`. `bump_stop.rs`:
`TrackColliders`, `of_blueprint` (the second `RigGeom::build`), `spawn_track_colliders`,
`spawn_replica_track_colliders`, `hull`. `soft_run.rs`: `RunShape`, `outline`. `envelope.rs`:
`EnvelopeSide`, `calibrate`'s public form, `MIN_ENVELOPE_TRAVEL`. `derive.rs`:
`impl Default for SuspensionParams`; tests take a `cfg(test)` fixture. `spec.rs`:
`SuspensionSpec::params`. `view.rs`: its reads of `spec.track.suspension.bump_stop` and
`TrackGear::max_droop`. `track_sandbox/belt.rs`: `EnvelopeLaw`, `calibrate_envelope`,
`force_params`, and slice 1's `TrackGear` publication. The crate-wide visibility of `read`,
`settle` and `close`; the `scatter.rs` test that calls them is re-homed on the shipped plugin.
`LinkRise` becomes `StationRise`, `for_links` becomes `for_stations`.

**Results that move.** k' moves for a tank whose sides differ: today `calibrate` takes one
travel, the larger side's and floored, while the stations use per-side travel. The view's wheel
band moves by the same amount. For a tank with equal sides nothing should move; the report
says which the fixture is. The owner looks at ride height at rest and the sandbox's live retune.

**Tests.** Added: a kit's flat-ground rest pose carries the tank's weight (every tank kind
relies on it; mutant: calibration and live law reading different travel); a tank file with no
droop travel is refused naming the field. Removed: tests of `TrackColliders::new`,
`RunShape::build`, `calibrate` that pin today's three builders against each other; one builder
has nothing to agree with.

**Wire.** `TrackDrive` loses `#[require(TrackRise)]`. It is a replicated type's attribute: run
the `net::protocol` tests, re-pin the wire-types hash if it moves and bump `PROTOCOL_REV` to
110. No byte on the wire changes.

**Lines.** About +500, −800.

**Total.** About +2,400, −3,650 (DERIVED, the five estimates summed).

## 7. Commit order and what runs in parallel

`PhysicsSchedule` runs one system at a time (V1). Parallel work exists only inside a system, on
the compute pool. On the hosted two cores that is two workers.

| Step | Shape | Reason |
|---|---|---|
| Read | parallel by tank | Each tank reads its own state and immutable inputs: the field, collider shapes and poses |
| Settle, compute | parallel by tank | Own `Pass`, own grip elements; the contact graph and the facts are shared reads |
| Settle, yield | one call, `FixedMatter::yield_to`; parallel by owner inside | Atomic visibility: a block's bound applies to the sum of every belt pressing it, so all asks are gathered first, in ascending tank entity, then side, then emission order |
| Settle, apply | parallel by tank | Each tank sets its own hull forces at its kept fractions, in emission order, and writes its own `Traction`. Within a tank the order is fixed: accumulation order is part of a repeatable drive |
| Settle, shared | serial, ascending tank entity | Two shared maps: `avian_ext::compliance::Laws` and the support index, whose only writer this is. In slices 1 and 2 also the held forces on dynamic supports, which two tanks can share, so their sum has one order |
| `bounded::bound_contacts` | `.after(BeltStep)` | Both take `Owners` mutably and write `Pressed` in the same slot; `bound`'s opening assert expects the belts' staged points first, as `bound_belts` leaves them today |
| Drivetrain | parallel by tank | Its own state |
| Close | parallel by tank | Own state; `SleepTimer` is the tank's own |

Effects between owners commit in this order and nowhere else: asks, then hull forces, then laws,
then the index. No effect depends on worker count or on the order tanks were visited.
Determinism binds only local repeatability here; no client derives this state (ADR-0037).

Before slice 1 the pass ran in `FixedUpdate` under Bevy's multi-threaded executor and could
overlap other systems of its phase. After, it cannot. It is parallel by tank inside, so both
cores stay busy during it. Unpriced; slice 1's report fills it.

## 8. Server step cost

The step is 31.25 ms (DERIVED, 1/32 s). The owner's target is a mean at or under about 60 % of
it, 18.75 ms (DERIVED from that share).

What is known:
- Ground in the solver against the sampled support, 30 tanks: 9.0 ms against 1.0 ms (MEASURED,
  ADR-0041; READ). Every slice keeps ground Applied.
- The sampled pass, 30 tanks, local: 0.79, 0.51, 0.38, 0.32 ms at 97, 48, 24, 16 stations
  (MEASURED, TC "Resolution"; READ). The game runs 48.
- The belt-reach trial of E3 grew the house tank's island to 1.6 to 2.9 times main's (MEASURED,
  E3; READ). Returning `false` for run pairs that bear nothing brings run constraints back to
  main's level, 14.6 to 15.4 a step against main's 11.5 to 17.7, but leaves the island at 0.95 to
  3.1 times main's: the growth comes with the reach and with how the house comes down, not with
  margin pairs (MEASURED, `slice2-probes-2026-12-05.md`; READ).
- Among loose pieces, 9.4 to 12.2 geometry queries per awake piece per tick with recycling off
  (MEASURED, PATCH; READ).

| Slice | Expected | Why | Label |
|---|---|---|---|
| 1 | No change within noise | The same work at another instant. One system fewer in `FixedUpdate`; `yield_to` prices what `bound_belts` priced | DERIVED from the diff's shape |
| 2 | Narrow phase up near tanks on heaps; run constraints near main's; islands about as on the trial | The margin widens each run's bounds by the largest free travel, 0.1726 m on the fixture (READ, REVIEW-354 finding 1), so more piece pairs are queried, and it enters the stationary-miss key (V8). A pair with no admitted point returns `false`: no constraint. The island follows the pieces the belts bear on | Counts MEASURED on the trial (`slice2-probes-2026-12-05.md`); step time unpriced |
| 3 | Small rise near other tanks; small fall in Read | Run pairs with dynamic non-pieces are new and few. `filter_pairs` costs two component reads per static collider inside a moving run's bounds per step. Read stops clipping dynamic bodies' faces | DERIVED; unpriced |
| 4 | No change within noise | `close` reads `ContactTransfers`, already built | DERIVED |
| 5 | No change within noise | A component read replaces two resource reads | DERIVED |

How to measure. Add three `cost::stages::Stage` brackets (Read, Settle, Close) beside
`Stage::BeltContacts` and `Stage::Bound`. `Phase` partitions the tick and `Phase::PhysicsStep`
already holds all three. `Phase::BoundEcs` goes with `BeltSet`; `boundary(Phase::PhysicsPrepare)`
and `contact_census::activate` re-anchor on `PhysicsSystems::Prepare`. A before and after of
phases sums `Driving`, `BoundEcs` and `PhysicsStep`. For slices 1, 4 and 5, re-run TC's 30-tank
local fixture before and after; it is the same fixture the 0.51 ms came from, so the figures
compare. For slices 2 and 3 add counts to the report:
`CollisionDiagnostics::broad_phase_candidates`, geometry queries, touching pairs, constraints
and island sizes, per tank on a heap. E3's rubble drive is not a ruler until issue #408 is done
(its `Shuttle::turn` blind spot). A world-behaviour figure needs three nudged trajectories, never
repeat runs: E3's three spanned 377 to 605 (MEASURED there; READ). The hosted two-core figure is
taken after the push, as every landing's is.

## 9. One owner per fact, after slice 5

| # | Fact (map, section 4) | Single owner |
|---|---|---|
| 1 | A link's position and displacement | `contact::join`: one displacement profile per station, from `Datum::Droop`. The stop is the end of travel at `Datum::Compression`, a rigid limit, not a second displacement |
| 2 | The free-travel profile | `BeltKit::travel_at(side, z)`, built once per side in `BeltKit::build` |
| 3 | Bump travel | `BeltKit::bump_travel()`, read once from `SuspensionSpec::bump_stop` in `BeltKit::build`. The view asks the kit |
| 4 | Stiffness and damping per metre | `BeltKit`, calibrated in `build` by its own `read` and `settle` on flat ground. No global resource |
| 5 | Link length | Two names, two owners: `BeltKit::shoe_pitch()` (the material link, from `RigGeom`) and `BeltKit::station_len(side)` (the contact station). The run bins by station; its own link length is gone. "Link" in an identifier means shoe pitch only |
| 6 | The load on a link | `Settled`, one `StationLoad` per station, published in `BeltReport` |
| 7 | Belt surface speed at a contact | The drivetrain: `TrackDrive` at the step's start, `track::surface_motion::Coordinates` per substep. Contact holds one sample, `BeltLoad::speed`, labelled with its instant |
| 8 | Contact-pair friction | `world_contact::surface_under`, one function for both deliveries: `settle` reads it for Applied claims, the hook writes its value on Solved manifolds |
| 9 | The belt's hull-local outline | `BeltKit::outline(side, Datum)`: one route builder, one convex-hull function |
| 10 | Which bodies count as support | `contact::delivery` |
| 11 | The rest judgement | `Settled::close`, with `Rest` the only waker |
| 12 | The drawn belt's shape | The view (`track::view`, `track::wrap`), from `BeltKit` geometry and replicated `TrackDrive`. A view fact, not sim state (ADR-0014) |

## 10. The backlog queue

A row comes due when a slice edits a file it names. Counted from each slice's own file list and,
for slice 1, from the seven moved modules and the move's importers: 29 outside `src/track/` and
twelve inside it (MEASURED, `grep` of the backlog's file column). The backlog only shrinks: a
row is closed, narrowed to the files that still hold its finding, or deleted when its issue is
filed. Open sweep issues on GitHub naming these files were not read here; the orchestrator
checks them with the brief.

REVIEW's change 10 keeps `transmission.rs` out of slice 1 by narrowing `sim-step-27`. That does
not hold: the move rewrites `use super::forces::GripParams` in `transmission.rs` and
`use super::super::forces` in `transmission/tests.rs`. The rows naming those two files come due
with the move, and `sim-step-27` is drained whole.

Dispositions: **(a)** closed by a slice's own change; **(b)** drain first, a mechanical fix that
changes no behaviour slice 1 relies on; **(c)** re-scope to a GitHub issue, because the row
needs a law, an owner decision or a hosted price.

### 10.1 Rows due before slice 1

| Row | File that brings it due | Disposition | One line |
|---|---|---|---|
| `driving-19` | `headless_test/track_scorecard.rs` (the move) | (b) | `slope_hold` demands window travel only on rows whose acceleration bound is positive, as `contact_law_brakes_capture_below_moving_limits_and_move_above_total_resistance` does |
| `driving-20` | `headless_test/track_scorecard.rs` (the move) | (b) | `park_on_pieces` reads the reaction ratio only once the hull is at rest; a hull that never rests fails the section by that name |
| `driving-21` | `headless_test/track_scorecard.rs` (the move) | (c) | Issue I1: a cause is not found, and slice 2 replaces the law it was measured under |
| `driving-22` | `track/soft_run.rs` (the move) | (a) slice 2 | Slice 2 is aimed at this outcome: with the droop datum for loose pieces the belts should carry on a heap. Its report says, on three nudged trajectories, whether a hull still high-centres, and the owner judges it by eye; the row is deleted there, what remains of its finding carried to #354 |
| `driving-23` | `track/sim.rs` | (c) | Issue I2: the vehicle's own compliance is a missing truth, and tank data |
| `driving-24` | `track/sim.rs` | (c) | Issue I3: a law term, grip projected on travel; slice 4 carries it |
| `driving-25` | `track/sim.rs` (`apply_track_forces`, deleted) | (c) | Issue I3, with `driving-24`: one closed step; slice 4 carries it |
| `sim-step-05` | `headless_test.rs` | (c) | Issue I12: the bound is a recorded number; what counts as a settled ride is the owner's acceptance |
| `sim-step-11` | `track/transmission.rs` (the move) | (c) | Issue I13: a timing contract to decide |
| `sim-step-13` | `track_sandbox/harness.rs` | (b) | `parse_spec` returns a typed error naming the field and the failure; startup formats it at the refusal |
| `sim-step-20` | `track/transmission/tests.rs` (the move) | (c) | Issue I13, with `sim-step-11`: a tick identity or an elapsed duration |
| `sim-step-22` | `construction/breakage/bounded/tests.rs` | (a) slice 1 | Its site there is `cells_a_belt_advances_into_leave_on_the_step_that_spends_their_work`, a belt test, re-homed on `BeltYield::yield_to` with its `due` precondition's reason stated. The row is narrowed to its other two files |
| `sim-step-25` | `headless_test.rs` | (b) | The MEASURED meeting tick beside `SCRIPT_CHECKPOINTS` is re-measured on the re-timed script and restated. The row is narrowed to its other four files |
| `sim-step-27` | `track/transmission/advance.rs`; `track/transmission.rs` and `track/driver.rs` (the move) | (b) | The Driver's tick comes from `SIM_STEP` and the mechanical advance takes its interval as its own argument, so `TransmissionInput` cannot carry the wrong one. The contact-only witness is not written: slice 1 deletes that path |
| `sim-step-28` | `track/transmission.rs` (the move) | (c) | Issue I14: a law term, the crank's hold near rest |
| `sim-step-29` | `track/sim.rs`; `net/physics.rs` | (b) | `wake_driven_tanks` runs only while `Time<Physics>` is unpaused, as an awake tank's drivetrain does, and says so; one witness that the trial advances the step's substep intervals; one witness of `certify_step`'s `PreStartup` refusal |
| `sim-step-30` | `track/transmission/tests.rs` (the move) | (b) | The ground work is restated from the solver's f64 end speeds, which takes the affine reaction's cancellation out of the inequality; the allowance left is derived beside it |
| `sim-step-31` | `track/sim.rs` | (a) slice 1 | The 64-ulp allowances become an expectation: over the hold the hull moves less than one shoe pitch |
| `sim-step-35` | `construction/breakage/bounded/tests.rs` | (c) | Issue I4: where the overlap recovery's spin comes from is not known |
| `destruction-04` | `construction/breakage.rs`; `construction/breakage/tests.rs` | (c) | Issue I5: a missing law, a resting body's weight on the supports under it |
| `destruction-05` | `construction/breakage/bounded.rs` | (c) | Issue I7: a law or the truth that separates the two cases |
| `destruction-07` | `construction/breakage/bounded.rs` | (c) | Issue I8: a hosted price |
| `destruction-10` | `construction/breakage.rs` | (c) | Issue I6: an owner decision on placements |
| `destruction-11` | `construction/breakage/bounded.rs` | (c) | Issue I9: cause not found |
| `destruction-14` | `construction/breakage.rs` | (c) | Issue I7, with `destruction-05`: the holder follows that decision |
| `destruction-16` | `construction/breakage/bounded.rs` | (c) | Issue I8, with `destruction-07`: whether the dispatch wins on two cores is a hosted price |
| `destruction-17` | `construction/breakage/bounded.rs` | (c) | Issue I10: a missing law, friction's work on standing cells |
| `destruction-24` | `construction/breakage/bounded/tests.rs` | (c) | Issue I4, with `sim-step-35`: the allowance's missing factor is not known |
| `destruction-28` | `construction/breakage/bounded.rs` | (c) | Issue I11: an owner decision on what a body at rest pushes along |
| `destruction-35` | `construction/breakage/bounded.rs` | (b) | A checked newtype for an ascending chunk group, one constructor; `bounded::cut`, `debris::crumble::fragments` and `fracture::State::retain_group` take it |
| `destruction-41` | `debris.rs` | (b) | `retire_below_floor` declares its own edge before `SimPhase::Publish`; the comment says the unordered compositions are test fixtures |
| `destruction-42` | `construction/breakage/tests.rs` (the move) | (b) | In `a_group_struck_by_one_crossing_the_floor_lands_before_that_one_retires` the witness reads `groups()`, as the law does; the literal `3` reads `composed_kind`'s own value; the headline keeps only what the test adds |
| `dev-23` | `headless_test.rs` | (b) | Each of the three switches gets the tracked script that sets it named beside it; one that no tracked script sets is deleted with its arms |

Thirty-three rows: three (a), eleven (b), nineteen (c) in fourteen issues. `driving-22` is the
one row left standing when slice 1 starts: its owner is the lane, slice 1 touches `soft_run.rs`
only in the move, and slice 2 exists to answer it. `driving-24` and `driving-25` are (c), not
(a) slice 4: slices 1 to 3 each edit `sim.rs`, and a row left there would come due three times
before the slice that closes it.

### 10.2 The issues to file

Each is filed by the orchestrator in the project's tracker. Game state only. Its rows are
deleted when it is filed.

Filed, and their rows deleted: I1 #409, I2 #410, I3 #411, I4 #412, I5 #413, I6 #414, I7 #415,
I8 #416, I9 #417, I10 #418, I11 #419, I12 #420, I13 #421, I14 #422.

- **I1. A hull parked on a pile of loose pieces does not come to rest.** A hull braked over a
  pile and held parked for 4 s moves vertically by 0.22 m RMS (MEASURED before and after the
  parry fix; `src/headless_test/track_scorecard.rs::park_on_pieces`, "pile ahead, 0.6
  throttle"). A parked tank on rubble should rest. The reading predates the one-budget join
  (#354). Slice 2's report re-takes it on three nudged trajectories: close if the hull rests;
  if not, find what keeps pile and hull exchanging energy before any damping number. From
  `driving-21`.
- **I2. A hull has no give of its own: a massive fixed object stops it within one tick.** The
  stop's distance and the hull's attitude through it come from the contact alone. The owner's
  picture: the hull stops over a short distance, the nose dips, nothing bounces, the tracks
  slip. Not needed until a bunker-class structure exists. Direction: the vehicle's own
  compliance as tank data, from which the stop emerges. From `driving-23`.
- **I3. Belt account: grip capacity along travel, read over one closed step.** Two findings on
  the stopping capacity (`TrackGripEffect::traction_capacity_n`,
  `TrackGear::braking_deceleration` in `src/track/sim.rs`). Grip is summed as a scalar whatever
  the contact's normal, so a belt face pressed nose-on into a wall adds capacity it cannot give.
  The sum's solver term is the previous step's and its sampled term this step's, so an impact
  step can report a one-tick spike. Both close with slice 4 of
  `.agents/scratch/track-contact-build-design-2026-12-04.md`. From `driving-24`, `driving-25`.
- **I4. The no-work test: an underived allowance and an unwitnessed free box.**
  `src/construction/breakage/bounded/tests.rs::a_body_pushed_out_held_or_resting_does_no_work`.
  `POINTS` counts 16 where the box lays 4; at 4 the held arm fails its derived allowance
  (0.00064 J against 0.00019 J, MEASURED), so the derivation is short by a factor it does not
  name. A free 1 t box born 50 mm inside a wall charges the cells 0.026 J at 32 Hz and none at
  64 Hz (MEASURED, `.agents/scratch/hz32-switch-report.md`); the fixture locks rotation and the
  free case is witnessed nowhere. Find the spin's source in the overlap recovery and the
  missing factor; then witness the free box with its work derived. From `destruction-24`,
  `sim-step-35`.
- **I5. A body resting on a floor does not load the floor's supports.** The support check and
  the gravity preload hear no contact (`src/construction/breakage.rs`;
  `src/construction/breakage/tests.rs::a_standing_structure_hears_no_contact` pins it). A
  resting body's weight reaches neither the supports under it nor the friction term of a price.
  Direction: give that weight to the part solve as a load, by the law
  `.agents/docs/design/construction-destruction.md` names in "Bodies in contact". P2. From
  `destruction-04`.
- **I6. Ground joints stand clear of the terrain on sloped placements.** 161 of the buildings'
  5,732 ground joints on the shipped map lie over the terrain by 1 mm to 0.46 m (MEASURED;
  `assets/maps/kalinovo`, `src/construction/breakage.rs::Site`); the trees add 1,715 of 3,810,
  none over 5 cm. A joint holds its chunk to ground that is not there. Decide: carry a
  foundation down to the terrain at placement, or refuse such a placement. From
  `destruction-10`.
- **I7. Bonded cells in a moving group answer rigidly, and their work has no owner-only
  holder.** Cells on a placed owner answer a body by their bonds' price; the same cells in a
  moving group answer rigidly and break only by the landing law
  (`src/construction/breakage/bounded.rs::Owners`). The work bonds have taken sits on `Live`,
  which a piece shares (`src/construction/breakage.rs::Live::work`). Decide: price a moving
  group's cells by the same bonds, or state the truth that separates them; then move the work
  to an owner-only holder. After slice 3 of the build design a belt meets a moving group
  through the solver. From `destruction-05`, `destruction-14`.
- **I8. Price `bound`'s gather and prefixes and `release`'s departures on a hosted step.**
  `src/construction/breakage/bounded.rs`. The gather walks the touching pairs serially (about
  1,486 a tick in the hosted junction rubble, MEASURED); each owner's prefix is one task opened
  from `PARALLEL_OWNERS`, a floor not measured; `PARALLEL_UNITS` rests on a unit cost that
  predates force-first pricing; `release` prepares departures inside its ordered loop. A hosted
  two-core profile decides each. From `destruction-07`, `destruction-16`.
- **I9. Where standing cells return a hull most, its pose advances far less than its velocity
  says.** At 20 km/h a step moves the pressing points 3.9 mm where end speed times the step is
  37 mm; the impulse-weighted ratio is 0.28 at 20 km/h and 0.93 at 2 km/h (MEASURED, a plain
  wall and a house; `src/construction/breakage/bounded.rs::settle`,
  `src/avian_ext/reaction_bound.rs`). Cause not found. Trace one such step through the
  substeps. From `destruction-11`.
- **I10. Friction's work on standing cells has no owner.** A solver point counts its normal
  impulse's work alone (`src/construction/breakage/bounded.rs::Point`,
  `src/avian_ext/reaction_bound.rs::account`), so a body sliding along a face does work no bond
  takes. A belt's force is counted whole. Decide: count the tangent impulses' work into the
  same count, or name the law that says a slid face takes none. P2. From `destruction-17`.
- **I11. What does a body that is not travelling push along?**
  `src/construction/breakage/bounded.rs::pushes` prices a body along its travel whatever its
  speed: 70 to 82 % of those pricings are for a piece under 1 cm/s, and the direction turns by
  more than 8° between ticks in 83 to 88 % of comparable pricings (MEASURED locally, counts
  only). Decide: derive the direction from the persistent force and the faces pressed, or state
  why a direction of no magnitude bounds a block. From `destruction-28`.
- **I12. The roll-kick test holds a recorded bound.**
  `src/headless_test.rs::contact_law_roll_kick_decays` kicks a parked hull at 0.3 rad/s in roll
  and requires the third second's roll-rate RMS under 1 % of the kick, 0.003 rad/s. The 1 % is
  recorded, neither derived nor an owner's choice, and a reading of 0.00301664 rad/s is on
  record against it. Decide what a settled ride is after a kick, as an expectation with absurd
  ends (still rolling at the kick's rate after three seconds is absurd), or derive the bound
  from the support's own damping. Slice 1 of the build design moves the pass's instant and may
  move this reading. From `sim-step-05`.
- **I13. Transmission timing under the 32 Hz step: two contracts to decide.**
  `src/track/transmission.rs::TransmissionParams::from_authoring` rounds `shift_secs` to the
  nearest tick, so a cut can end before its authored duration: if the duration is a minimum, it
  takes the shared ceiling.
  `src/track/transmission/tests.rs::idle_settling_preserves_the_free_launch_choice` keeps the
  fuel-activation boundary at tick 128 while its window reads four seconds from the owner, so
  the activation's elapsed time changes with the step: decide whether activation is a tick
  identity or an elapsed fixture duration. From `sim-step-11`, `sim-step-20`.
- **I14. A free crank creeps where static friction would hold it.**
  `src/track/transmission.rs::free_crank_impulse` clamps drag's decrement by the
  interval-start speed alone. With fuel plus catch below Coulomb drag near rest, drag stops at
  the old speed and the crank advances `fuel·dt/J` per interval. Unreachable with the shipped
  idle catch, which exceeds Coulomb drag. Direction: bound the decrement by the fuelled free
  speed, `abs(omega + fuel·dt/J)`, and witness a sub-Coulomb fuel holding at rest. From
  `sim-step-28`.

### 10.3 Rows due before later slices

`destruction-40` (`net/ram.rs`, the `retired` count) comes due before slice 3. Proposed (b):
trace whether a contact whose body is gone can still occur; if not, it becomes an `expect`; if
so, a game state named beside the skip. Once 10.1 is done no other row names a file slices 2 to
5 edit (MEASURED, `grep` of the backlog's file column by each slice's file list).

## 11. Prose that changes

| Slice | Prose |
|---|---|
| 1 | New module doc for `track::contact`: entry points, the instants, the invariants and units, the two tripwires; it points at TC for the rest. TC: the pass's instant; the "Rest" paragraph's claim that sleeping tanks are carried by implicit contacts is false and goes (map section 9, row 1, with `NotResting`'s doc). `forces` module doc's "piece snapshot" (row 3). `contact_transfer.rs` module doc: the staged-forces paragraph. `bounded.rs` module doc: the `bound_belts` bullet. `net/physics.rs`: the comments naming `wake_driven_tanks` and the pass's schedule. PATCH: the hook's path. ADR-0041 is read for any sentence naming the pass's schedule; one is corrected in place if found |
| 2 | TC: "The datum" leaves the known differences; "Partial coverage" is restated as D10; the four-station limit is named; the soft-run section becomes "Solved claims"; the join is described once, there. ADR-0041: a dated amendment of three lines (the droop datum for both deliveries; one budget; see TC). `avian_ext/compliance.rs`: "who relies on it" and the one-law panic. `BeltFace::stands_at`'s "a stop or a run is rigid" (row 4). GLOSSARY: "claim" |
| 3 | TC: "The boundary, one rule" becomes the delivery rule with its named differences. `lib.rs`: the docs of `Layer::Debris`, `Layer::TrackBelt`, `Layer::TrackSide`. `bounded.rs`: the comment on a belt on a moving group. GLOSSARY: "delivery". After the owner has driven it: one new ADR supersedes ADR-0041 (the module, the instants, one budget, the delivery rule, one owner of facts); it cites ADR-0041's measurement. ADR-0041 is marked superseded |
| 4 | TC: "One builder of the transmission input" and the Driver's reading. `driver.rs`: the doc of `Contacts::hard` |
| 5 | `spec.rs`: `SuspensionSpec`'s "ONE conversion seam" (row 2). `derive.rs`: `SuspensionParams`' doc and the default it describes (row 5). The "link" names (row 6). `envelope.rs`'s module doc folds into the kit's. `tank/template.rs`: the docs naming `TrackGear` and `init_track_gear` |

No ADR is written during slices 1 and 2: the decision's consequences are not known until the
owner has driven the fix and the delivery rule.

## 12. Risks, in order, each with its cheapest probe

1. **The step's instants.** Retired by the tripwires: a wake queued at the Read anchor or by
   the collision hook lands in that step's solver (U2), and a force set at `BeltStep` acts in
   that step once the set is ordered after `PrepareJoints` (V3a). They stay as guards on an
   engine upgrade.
2. **What #354 does on heaps.** E3's step A already showed belts carry on pieces and that the
   trial's two errors were a few tenths of a percent of weight. Unknown: how far the join's
   partition differs from the trial's addition where standing stubs lie under pieces. Probe,
   before slice 2, no law code: REVIEW-354's finding 4. On the trial's branch re-run its three
   main-row drives with traces kept, and read the sampled "standing" share and the runs' load
   through lateral normals over the stretch where main is held. This comes first. The 48-start
   probe does not: it is slice 2's first commit and an observation. Answered
   (`slice2-probes-2026-12-05.md`, MEASURED): standing construction under the belts carries 0.06
   to 0.19 % of the hall tank's weight there, so the join and the addition differ by 0.05 to
   0.16 % of it on average, 5.3 % on the worst tick.
3. **The margin's cost.** More pairs near heaps, earlier thaws, a wider stationary-miss key, and
   E3's island growth if admission does not remove it. Probe, before slice 2: on the trial's
   branch make the hook return `false` for a run pair with no bearing point, about ten lines,
   and count candidates, queries and island sizes on three trajectories. Answered
   (`slice2-probes-2026-12-05.md`, MEASURED): it removes the extra constraints, not the island
   growth. The hosted step time prices the reach after the push.
4. **Four points a piece.** A long slab or a felled trunk is under-carried between its points
   until the stop. It is the engine's manifold, which the owner kept. Probe: none cheaper than
   the owner driving over a trunk in slice 2; it is named in TC.
5. **Belt on belt.** Two springs side by side. Probe: none cheaper than the owner driving it in
   slice 3; it is named in TC.
6. **The pass on a single-threaded schedule.** It no longer overlaps other systems. Probe:
   slice 1's report, the phase sums before and after.
7. **The Driver's reading moves in slice 4.** Stopping plans and launch feel may shift. Probe:
   before slice 4, log both readings for one drive on main and compare them on impact steps.
8. **The kit moves k' where a tank's sides differ.** Probe, before slice 5: read the fixture's
   per-side droop travel from the sandbox panel and compare with the single travel `calibrate`
   takes today. No build.
9. **The ruler.** Heap results cannot be priced on E3 until #408. Until then slice 2's cost
   claim rests on counts, not on step time.
10. **The queue.** Eleven drain fixes and fourteen issues stand before slice 1 (section 10).
    Most drain fixes are small; `sim-step-27`'s is the largest. Together they are a lane of
    their own before the brief goes out. Probe: none; the count is the price of the move
    commit, which alone brings nine of the rows.
