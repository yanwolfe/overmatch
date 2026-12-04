# Track contact, the build design: one module, five slices (2026-12-04)

Subject: the game's track model, how a tank's belts meet ground, standing construction, loose
building pieces and other hulls. Game state only. Paper design; nothing built or run.

The shape is the owner's and is not reopened here: design C's spine, design B's delivery rule, and
one spawn-built owner of the track's facts. This file settles what those three left open and gives
the slices. A builder works from it slice by slice.

Short names. The map = `track-world-interface-map-2026-12-04.md`. A, B, C =
`track-world-interface-design-{a,b,c}-2026-12-04.md`. DESIGN-354 and REVIEW-354 =
`belt-one-displacement-{design-2026-12-03,review-2026-12-04}.md`. E3 =
`e3-held-or-working-2026-12-04.md`. All in `.agents/scratch/`. TC =
`.agents/docs/design/track-model/track-contact.md`. PATCH =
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
| D6 | Where Read is anchored. C: after `PhysicsStepSystems::First`, before `BroadPhase` | After `BroadPhase`, before `NarrowPhase` | `debris::freeze::thaw` changes body types before `BroadPhase`. Delivery reads the body type from slice 3. This anchor orders Read after the thaw through Avian's own chain, with no edit in `debris` |
| D7 | The 48-start probe of DESIGN-354 | Does not come first and gates nothing | Section 12 |
| D8 | ADR-0041: amend or supersede | A three-line dated amendment at slice 2. Superseded by one new ADR once the owner has driven slice 3 | Section 11 |
| D9 | How shares are split between several Solved claims on one station | By depth, as `soft_run::shared` does today | A solved claim has no footprint (D10). "Deepest takes all" would move a station's whole load between two pieces when their depths cross. Depth shares are continuous and sum to the budget |
| D10 | A Solved claim's footprint | The whole station, a named `StandIn` | A manifold gives up to four points, not a footprint. REVIEW-354 case (f) stands: a piece under one shoe edge carries the whole station. Issue #378's radial contact source removes it |
| D11 | File layout | `src/track/contact.rs` plus private files under `src/track/contact/`. Slice 1's first commit is a pure `git mv` | The module is real from slice 1; each later slice shrinks its inside |

Not taken, as the owner ruled: B's replacement of the engine's manifold for band pairs; the
per-substep belt law.

## 2. Engine facts, read in `vendor/avian3d-0.8.0-overmatch/src/` this session

| | Fact | Where |
|---|---|---|
| V1 | `PhysicsSchedule` and `SubstepSchedule` run on `SingleThreadedExecutor`, ambiguity detection set to error | `schedule/mod.rs`, `PhysicsSchedulePlugin::build`; `dynamics/solver/schedule.rs`, `SolverSchedulePlugin::build` |
| V2 | Step sets, chained: `First`, `BroadPhase`, `NarrowPhase`, `Solver`, `Sleeping`, `Finalize`, `Last` | `schedule/mod.rs` |
| V3 | Solver sets, chained inside `Solver`: `PrepareSolverBodies`, `PrepareJoints`, `PrepareContactConstraints`, `PreSubstep`, `Substep`, `PostSubstep`, `Restitution`, `ContinuousCollision`, `Finalize`, `StoreContactImpulses` | `dynamics/solver/schedule.rs` |
| V4 | Forces become velocity increments in `IntegrationSystems::UpdateVelocityIncrements`, inside `PreSubstep`. A force set before `PreSubstep` acts in every substep of that step | `dynamics/integrator/mod.rs`, `IntegratorPlugin::build` |
| V5 | Contact status changes drain at `First` and again in `Solver` before `PrepareSolverBodies`, and queue island wakes | `dynamics/solver/plugin.rs`, `SolverPlugin::build`, `apply_contact_status_changes` |
| V6 | `CollisionHooks::filter_pairs(&self, collider1: Entity, collider2: Entity, commands: &mut Commands) -> bool`. Called in the broad phase for a candidate pair that is not yet in the contact graph | `collision/hooks.rs`; `collision/broad_phase/bvh_broad_phase.rs` |
| V7 | `CollisionHooks::modify_contacts(&self, contacts: &mut ContactPair, commands: &mut Commands) -> bool`. Called in the narrow phase after point pruning, only when the pair has manifolds. `false` clears them and the pair is not touching | `collision/hooks.rs`; `collision/narrow_phase/system_param.rs` |
| V8 | A collider's `CollisionMargin` (its own, else its body's) widens the contact distance and is added to every kept point's `penetration` before the hook runs | `collision/narrow_phase/system_param.rs` |
| V9 | Colliders of one body never pair | `collision/broad_phase/bvh_broad_phase.rs` |
| V10 | The non-waking force call drops a force on a sleeping body. The waking call restarts the sleep timer and does not remove `Sleeping` | `dynamics/rigid_body/forces/query_data.rs`, `try_wake_up` |
| V11 | The fork panics if solver membership changes between the increments' build and their clear | READ, PATCH, "Sleeping bodies' velocity increments". Not re-read in source |
| V12 | `avian_ext::compliance`: `Laws` is cleared at `First`; `apply_laws` runs after `PrepareContactConstraints`; one law per pair and manifold index; `ContactCompliance::rest` moves the spring's zero across a gap | `src/avian_ext/compliance.rs` |
| V13 | Contact recycling is off, so the hook runs every step for every candidate pair that has manifolds | READ, PATCH, "Contact recycling" |

Not verified, each a probe in section 12: that a collider whose body changes type re-enters the
broad phase's moved set; that commands queued between `BroadPhase` and `NarrowPhase` are applied
before the narrow phase reads; the exact bound for a generic system parameter in Bevy 0.20.1.

## 3. The interface

Everything a caller names, as it stands after slice 5. Each item says the slice it arrives in.
Sketches of signatures; the builder checks every engine name against the pinned sources.

```rust
// src/track/contact.rs
pub fn plugin<M: FixedMatter>(app: &mut App);                       // slice 1
pub type Hook<'w, 's> = /* the one collision hook set */;           // slice 1 (today stop_contacts::WorldContacts)
#[derive(SystemSet)] pub struct BeltStep;                           // slice 1: the Settle instant
#[derive(Resource)]  pub struct Step(u64);                          // slice 1: counts physics steps, advanced at Read

pub trait FixedMatter: SystemParam {                                // slice 1
    fn yield_to(&mut self, asks: &[Ask]) -> Vec<Kept>;              // one Kept per Ask, same order
}
pub struct Ask { pub structure: Entity, pub collider: Entity, pub body: Entity,
                 pub motion: HullMotion, pub point: Vec3, pub force: Vec3 }
pub struct Kept(pub f32);                                           // 0..=1
pub struct Unyielding;                                              // keeps everything: the sandbox's adapter

#[derive(SystemParam)] pub struct Rest { /* private */ }            // slice 1: the only waker of a tank
impl Rest { pub fn demand(&mut self, tank: Entity);
            pub fn support_changed(&mut self, collider: Entity); }

#[derive(Component)] pub struct Traction { /* step, load: private */ }   // slice 1, written in BeltStep
impl Traction { pub fn of(&self, step: Step) -> &BeltLoad; }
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

// The pure core. No ECS. The test surface and the calibration's own caller.
pub fn read(facts, pose: Pose, phase: [f64; 2], ground: &impl TerrainOracle, solids: &Solids) -> Reading;
impl Reading { pub fn settle(self, solved: &[SolvedClaim], hull: HullMotion, belts: [f32; 2],
                             grip: &mut GripElements, dt: f32) -> Settled; }
impl Settled { pub fn close(self, kept: &[Kept], faces: &[FaceImpulse], held: bool) -> BeltReport; }
```

`facts` is `(&TrackGear, &SupportLaw)` in slices 1 to 4, exactly what `sim::belt_tick` takes
today. In slice 5 the three functions become `BeltKit` methods.

### 3.1 Each item

| Item | Invariant | Ordering | Failure outcome | What a caller must know |
|---|---|---|---|---|
| `plugin::<M>` | Mounts Read, Settle, Close and the faces' binding once. One composition per app | Added after `PhysicsPlugins` and `avian_ext::plugin` | Added twice, or without `Hook` handed to `PhysicsPlugins`: refused at startup, a panic naming the fix | The game passes `construction::breakage::bounded::BeltYield`. The sandbox passes `Unyielding`. Nothing else is mounted for belts |
| `Hook` | A run point is kept only if a station can bear on it. Its margin is taken back before anything reads it. A resting tank is woken only by a kept point on a moving body | Handed to `PhysicsPlugins::with_collision_hooks` at composition | A belt face whose body has no belt state: a bug, panic naming the collider | One hook set per app. `lib.rs::offline_physics` and the network composition name it |
| `BeltStep` | Every applied force, every law and every `Traction` of the step is set inside it | In `PhysicsStepSystems::Solver`, after `SolverSystems::PrepareSolverBodies`, before `PrepareContactConstraints` | None | The one set to order against. The drivetrain opens `.after(BeltStep)` |
| `Step` | One value per physics step. Advanced by Read | Read-only outside the module | None | Use it to ask `Traction::of` and to stamp `BeltHold::write` |
| `FixedMatter::yield_to` | Called once a step with every tank's asks together. Returns one `Kept` per `Ask`, in order. The hull keeps `force × Kept`; the structure is charged the same | Called inside `BeltStep`, before any hull force is set | A returned length that differs from the asks': a bug, panic. An ask naming a collider the adapter does not own: a bug, panic in the adapter (today's `expect` in `bound_belts`) | The adapter prices owners in parallel itself. It writes no force; the module does |
| `Rest::demand` | Wakes a sleeping tank whose drive would move it | Callable in `FixedUpdate` before the step | A tank without belts: a bug, panic. An awake tank: a game state, no effect, named beside the skip | The drivetrain adapter's resting trial calls it. Nothing else removes `Sleeping` from a tank |
| `Rest::support_changed` | Wakes every sleeping tank whose applied support stood on `collider` | Callable from observers | A collider no tank stands on: a game state, no effect | `debris` calls it where it calls `Carried::wake_sampled` today |
| `Traction::of(step)` | An authority tank in the solver has this step's load once `BeltStep` has run | Read after `BeltStep` | A stale step: a bug, panic naming the tank (invariant "one pass") | `reaction` is what each belt meets at `speed`; `slope` is how it moves with belt speed. The spawn value matches no step: "no pass yet" is in the type |
| `BeltHold::write` | The drivetrain's verdict for the step: no drive demand, both belts held, brakes not sliding | Written at the drivetrain's commit in `SolverSystems::PostSubstep`, read at Close | Not written for a tank that ran the step: a bug, panic at Close | One bool. The module does not look inside the drivetrain |
| `BeltReport` | One closed step: load by claimant kind, traction by delivery, budgets, the rest verdict | Written at Close: after `PhysicsStepSystems::Solver`, before `Sleeping` | An awake authority tank without this step's report: a bug | Authority only. The view never reads it (ADR-0014, ADR-0037) |
| `BeltKit::build` | The only reader of `SuspensionSpec`. k' and c' come from running `read` and `settle` on flat ground at the rest pose | At template build, before play | `Refused`: no droop travel on a side, or a flat-ground calibration with no area. Refused before play, naming the tank file and the field | No floor value exists (`envelope::MIN_ENVELOPE_TRAVEL` goes). Per-side travel is used on both sides of the calibration |
| `BeltKit::spawn` | Belt state and child colliders exist from the spawn command batch (ADR-0014) | In the tank's spawn batch | A body spawned without it and with `TrackDrive`: unrepresentable for the authority; `Tank` requires `Belts` | `Role::Replica` gets stop and plates only: no run, no pass, no report |
| `read` / `settle` / `close` | `settle` is the only function that returns a ground force, and it takes the solved claims | Called in that order by type | Out of order: unrepresentable, each consumes the last | Tests and the calibration call these. The plugin is the only ECS caller |

### 3.2 When each thing runs (all in `PhysicsSchedule`)

| Instant | Anchor | What | Shape |
|---|---|---|---|
| Read | after `PhysicsStepSystems::BroadPhase`, before `NarrowPhase` | Advances `Step`. Each awake authority tank places its stations at this step's belt phase and reads Applied claims under them: the terrain field and the solids the spatial query returns. Writes the rise the hook needs for stop and plate points | parallel by tank |
| narrow phase | Avian, with `Hook` | Pairs at the same poses. Admission and the margin's take-back for run points. The band rule for stop and plates. Friction for belt faces | Avian's |
| Settle = `BeltStep` | in `Solver`, after `PrepareSolverBodies`, before `PrepareContactConstraints` | Reads late for a tank the step woke. Reads Solved claims from run manifolds. Joins. Advances grip strain once. Commits | compute parallel by tank; commit as section 7 |
| drivetrain opens | `.after(BeltStep)`, before `PreSubstep` | Builds its step from `Traction::of(step)` | the drivetrain's |
| substeps | Avian | Solver rows and the drivetrain's surface exchange. Nothing of this module | Avian's |
| Close | after `PhysicsStepSystems::Solver`, before `Sleeping` | Reads `BeltHold`. Judges rest. Restarts `SleepTimer` when not at rest. Replaces the support index. From slice 4 folds the step's solver impulses on belt faces and writes `BeltReport` | parallel by tank |

Both readings are of one world: nothing integrates between Read and Settle. A force set at Settle
acts in every substep (V4). Every wake of the step has landed by Settle (V5). Settle changes no
body's solver membership (V11 would panic).

### 3.3 The delivery rule rests on a physical fact

From slice 3: `contact::delivery(sensor, layers, body) -> Option<Delivery>`.

- `None`: a sensor, a collider with no solid layer permission, or a disabled body. Not support.
- `Solved`: the body is `RigidBody::Dynamic`.
- `Applied`: anything else solid. A static body, a kinematic body, a collider with no body.

The fact is whether the contact force can change the other body's motion. A dynamic body has
finite inverse mass, so the force on it must be solved together with the hull's. A static body, a
kinematic body and a bodiless collider do not respond to force, so setting the force on the hull
alone is exact. A kinematic body's surface speed is still read for friction and for rest. The law
is the same in both deliveries: the same k', c', datum and budget. Delivery is a `Resolution`, who
integrates the law, never what the law states.

It is not a rule by kind of object. A loose piece that freezes becomes static and is Applied. A
standing wall section that starts to fall becomes dynamic and is Solved. A tank is Solved for the
same reason a brick is. Layers cannot carry this: `construction::element_layers` puts standing and
falling matter on the same layers, and `debris::freeze` changes a piece's body type in place.

One function serves four readers: Read's support gather, `Hook::filter_pairs`,
`Hook::modify_contacts`, and `world_contact::admission`. Admission gains one check: a solid
collider on a dynamic body must accept `Layer::TrackBelt` in its filter, or it would have neither
delivery. That is refused at insertion, a panic naming the entity, as `refuse_unsupported` does.

Run pairs. The run's filter becomes every layer except `TrackBelt` and `TrackSide`. `filter_pairs`
refuses a run pair whose other body is not dynamic, so terrain and standing matter cost the run
one hook call and no geometry query (V6). `modify_contacts` asks the same function every step, so
a pair admitted while dynamic and later frozen gives no manifold (V7). Two runs never pair, so no
manifold has two law writers. A tank's run never meets its own body (V9).

Known differences, named in TC by slice 3:
- Belt on belt. Tank A's run meets tank B's stop and B's run meets A's stop: two springs side by
  side where two suspensions in series would be softer. Rare. `StandIn`; #378's contact source is
  where it would be fixed. The owner looks at it when driving track onto track.
- A Solved claim covers its whole station (D10).
- The cap law (a run's lateral faces) stays the one law outside the budget, a `StandIn` (#378).

### 3.4 The join (slice 2)

Per station `i` of a side, with `g(u)` the upper envelope of Applied claims over the footprint
`u` (three Simpson columns across, the station's length along; today's
`forces::collect_column_contacts` and `world_contact::convex` partition), and each Solved claim
`m` on the station holding one depth `d_m` over the whole footprint:

1. Displacement: `x(u) = max(g(u), d_top)`, `d_top` the deepest Solved depth. Equal depths go to
   the Applied claim, as `world_contact::convex` breaks ties today.
2. Budget: the support law on `x`, `forces::support_load` unchanged: spring `k'` over the area
   under `x`, damper `c'` over the bearing length, the engage ramp once, on the station's
   deepest displacement.
3. Applied share: the part of the budget over the region where `g ≥ d_top`. It becomes hull
   forces and, on standing matter, asks.
4. Solved share: the rest, `S`. Claim `m` takes `S · d_m / Σd`. As a law on its manifold:
   stiffness `S / Σd` (the same for every claim on the station), damping `stiffness · c'/k'`,
   `rest` = the free travel at the manifold's deepest point.

A manifold's law is the sum over the stations its points fall in, divided by its bearing points:
the engine holds one law per manifold (V12). That is a `Resolution`, stated beside the code.

The Solved reading. The run collider is the rest-face hull with `CollisionMargin` equal to the
largest free travel of its side (V8). The hook takes the margin back off every point it keeps.
`contact::admit(side, point_local, penetration) -> Option<f32>` returns the point's depth from
the droop envelope, `penetration + travel_at(side, z)`, when above zero. The hook and Settle both
call it; nothing else decides whether a run point bears. A pair with no admitted point returns
`false`: no constraint, no island link, no wake. A run manifold that reaches
`PrepareContactConstraints` without a law is a bug and panics naming the pair. Points bin to
stations by arc at this step's phase, the same offset Read used.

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
drivetrain's and reads `BeltLoad` plus the solver faces' reactions.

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
feel. Last, the kit's geometry interface is written from the readers that remain, not guessed.
The price is stated: slices 1 to 4 read `TrackGear` and `SupportLaw` as `belt_tick` does today,
and the sandbox publishes a `TrackGear` for one more reason than it has now. Slice 5 replaces
both in one pass.

B's rule is third, as the owner ruled. It also could not be earlier: before slice 2 a run reads
from the rest face, the defect itself.

One thing in slices 1 and 2 is deleted by slice 3, forced by that order: the held force on a
dynamic support that is not a loose piece, and the wake of such a support when asleep. It is
today's path P3 at the new instant, about 40 lines (DERIVED, section 6.1).

## 6. The slices

Line estimates are DERIVED from file sizes read with `wc -l` and from the items named. Production
lines today: `sim.rs` 1,800 of 4,733; `forces.rs` 1,466 of 3,519; `soft_run.rs` 549 of 1,118;
`rubble.rs` 663 of 1,980; `stop_contacts.rs` 355 of 992; `bump_stop.rs` 248;
`track_sandbox/belt.rs` 1,018. Line count is evidence, never a target.

No slice changes a line under `vendor/avian3d-0.8.0-overmatch/src/`. Every engine attachment
used is upstream's own (`CollisionHooks`, `CollisionMargin`, `ActiveCollisionHooks`) or an
existing seam (`avian_ext::compliance`, a divergence filed in PATCH; `avian_ext::surface_motion`).
PATCH's prose names `src/track/stop_contacts.rs`; slice 1 corrects the path.

No slice changes what rolls back or what is built late. Belt state is built in the spawn batch
from the template's data in every slice (ADR-0014). Nothing here is predicted on a client
(ADR-0037).

### 6.1 Slice 1: the pass moves

**Adds.**
- `src/track/contact.rs`: `plugin::<M>`, `Hook`, `BeltStep`, `Step`, `FixedMatter`, `Ask`,
  `Kept`, `Unyielding`, `Rest`, `Traction`, `BeltLoad`, `BeltHold`, and the three systems. A
  private component `Pass` holds a tank's `Reading` between Read and Settle and its `Settled`
  between Settle and Close; `TrackGripElements` requires it.
- The core's three entry points, cut from `forces::contact_side` where it already divides: `read`
  is `collect_column_contacts` up to the depth profiles; `settle` is `support_load`,
  `update_grip_elements` and `emit_contact_forces`. In this slice `settle` takes no solved claims.
- `construction::breakage::bounded::BeltYield`, a `SystemParam` implementing `FixedMatter`. It is
  `bound_belts` with its inputs as `&[Ask]` and its give-back as the returned `Kept`. It prices
  per owner in parallel and records `Pressed` as today. It holds no `Forces` query; each `Ask`
  carries the body's motion.
- Read wakes a sleeping dynamic support that a station bears on. Settle sets the opposite force
  on it as a held force. Today's impulse cannot be used at Settle: solver bodies have taken their
  velocities by then (C, V5 there).
- The sandbox mounts `plugin::<Unyielding>`. Its hull carries the tank's belt components. It
  publishes `TrackGear` (through `TrackGear::from_construction`) beside the `SupportLaw` it
  already writes, and rebuilds both in `refresh_envelope`.

**Deletes.**
- `sim.rs`: `gather_drive_supports`, `apply_track_forces`, `commit_track_contacts`, their place
  in `driving_systems`, `DriveSupports`, `Loads`, `belt_tick`, `belt_reactions` and the report
  sums of `feel_tick` (moved), `NotResting` and its doc, `DriveKind::ContactOnly`, the
  `get_or_insert_with` arm of `prepare_surface_speeds`, `LastPass::{loads, pushes, colliders}`,
  `SampledSupports` (it becomes the module's private support index).
- `transmission/advance.rs`: `DriveTick::contact_only`. Every tank in the solver has had its
  pass, so no unsampled interval exists.
- `bounded.rs`: the `bound_belts` system, `BoundBelts`, its registration. `breakage.rs`:
  `BeltSet`. `cost/phases.rs` and `net/contact_census.rs`: their edges on `BeltSet`.
- `contact_transfer.rs`: `StagedForce`, `ContactTransfers::{stage, staged}`.
- `rubble.rs`: `apply_pushes`; `RubbleBodies::record_static_contacts` returns asks instead of
  staging.
- `track_sandbox/belt.rs`: `apply_belt_support_field`, `PendingDrivetrain`'s contact-only arm,
  the resources `BeltContacts`, `BeltGrip`, `BeltGripElements`. Their readers in `mod.rs`,
  `panel.rs` and `suspension_viz.rs` read the hull's components.

**Results that move.** None is intended. Possible, and each goes in the report: a tank woken
inside a step by a contact now has its applied forces in that step, where it ran one step
without them; the force on a dynamic support is spread over the step where it was an impulse at
its start. The owner looks at: a parked tank stays asleep and wakes without a twitch; flat
ground, slopes and standing walls drive as before; pushing through a wall still takes the wall's
price; the sandbox panel is live.

**Tests.** Added, each on the shipped plugin unless said:
- A tank in the solver at Close had its pass in that step. The drivetrain relies on it
  (`Traction::of` panics otherwise). Mutant: a tank woken by the hook runs the solver without
  applied forces.
- The asks' forces times `Kept` equal, with opposite sign, what the hull took on standing
  matter. `bounded` relies on it for the work its cells take. Pure core with a keep-half
  adapter. Mutant: the hull takes the full force.
- A force set in `BeltStep` acts in the same step. The whole design relies on V4. Mutant: the
  set ordered after `PreSubstep`.
Removed: tests of the pass's place in `FixedUpdate`; tests of `DriveKind::ContactOnly` and
`DriveTick::contact_only`; `bound_belts` system tests, re-homed on `BeltYield::yield_to` with
the same invariant (the belt keeps what the cells return); staged-force tests in
`contact_transfer.rs`; sandbox tests that compare its pass with the game's, which become one
code path. `sim.rs::a_holding_brake_holds_on_a_solver_slab` keeps its invariant; its 64-ulp
allowances become an expectation with an absurd end: over the hold the hull moves less than one
shoe pitch. `headless_test.rs::assert_simulation_mutators_are_ordered` loses the pass's entries.
The no-behaviour-change comparison is run once, in the report, and leaves no test.

**Wire.** None. `WIRE_TYPE_DEFS` names `src/track/sim.rs` for `TrackDrive`, `TrackDriveSide`,
`DriveSignal`, `TankTransmission`, `EngineRpm`; those items and that file path do not move.
`PROTOCOL_REV` stays 109 (READ, `src/net/protocol.rs`).

**Lines.** About +850, −1,150, plus the pure move of `forces.rs`, `rubble.rs`,
`world_contact.rs` and its folder, `stop_contacts.rs`, `bump_stop.rs`, `soft_run.rs` and
`envelope.rs` under `src/track/contact/` (paths only).

### 6.2 Slice 2: one budget (issue #354)

First commit: the 48-start probe of DESIGN-354, restored on this lane, and its "before" run. An
observation for the report; no count gates the law (REVIEW-354).

**Adds.** `contact::join` (section 3.4) and `SolvedClaim`; `settle` takes `&[SolvedClaim]`.
`contact::admit`. `CollisionMargin` on the run collider. The hook's take-back and admit-before-
wake for run points. The panic for a run manifold without a law. TC and the glossary gain
"claim".

**Deletes.** `soft_run.rs`: `RunContacts` and its `read`, `solve`, `shared`, `read_runs`,
`write_runs`, `plugin`, `SoftRun::{links, link, link_at}` (a run bins by station). The rest-face
datum for loose pieces. `sim_plugin`'s and the sandbox's `soft_run::plugin`. What stays of the
file is the run's shape and its `Face` reading.

**Results that move.** Everything on loose pieces. Expected, as ranges with absurd ends, never
values: a tank on a heap rides on its belts (carried mostly by its underside is absurd; floating
above the pieces is absurd). A loose slab and the same slab fixed lift the hull alike. Landings
off a heap may reach the stops (REVIEW-354, W9): the owner looks at them. A piece under one shoe
edge lifts as a whole station (D10). Frozen piles thaw a little earlier near a moving tank,
because `debris::freeze::Reach` reads the run's margin. The owner drives the hall junction and a
brick row. The junction result is an observation: other laws share that outcome (REVIEW-354,
finding 4).

**Tests.** Added, pure core, generic fixtures, class invariants only:
- A station bears its law once whatever lies under it: fixed, loose, or both. #354 relies on it.
  Mutant: shares added, not partitioned.
- The shares of several solved claims are continuous when their depths cross. The solver relies
  on it for a stable heap. Mutant: deepest takes all.
- A run point bears exactly where `admit` says, in the hook and in the reading. Mutant: the
  margin left on a kept point.
- On the shipped plugin: a loose slab and the same slab fixed give the same hull lift, shoe-wide
  slab (REVIEW-354's wording).
Removed: `soft_run.rs` tests of `RunContacts::solve` and `shared` (their invariant, shares by
depth sum to the law, is the first test above); tests that pin the rest-face datum;
`src/tests/avian_compliant_contact.rs` stays, it guards the fork seam.

**Wire.** None.

**Lines.** About +520, −750.

### 6.3 Slice 3: movers are solved

**Adds.** `contact::delivery` and its four readers (section 3.3). `ActiveCollisionHooks::
FILTER_PAIRS` on the run and `Hook::filter_pairs`. The run's wider filter. The admission check.
A "run on hull" class in `net/contact_census.rs` and `net/ram.rs`, which read `SoftRun` today.
The rest verdict's support term becomes "every Applied support is still at the claim", a fact
read from surface motion.

**Deletes.** `rubble.rs`: `Push`, `reactions`, `SurfaceMotion::tangent_mobility`,
`RubbleBodies::mobility_at`, the `dynamic` flag on `Surface`, the layer test in
`RubbleQuery::supports`. Slice 1's held force and wake for dynamic supports. The moving-support
term of the rest verdict. ADR-0041's admitted limit.

**Results that move.** Tank on tank; a tank on a falling wall section; anything dynamic that is
not a loose piece. Expected: a tank driven onto another hull climbs it on its belts and both can
come to rest and sleep (never resting is absurd; passing through is absurd). No one-tick kick
when a belt meets a parked tank. The owner judges it by driving: ram, climb, park on a hull,
push a parked tank, drive over a wall as it falls.

**Tests.** Added:
- Every solid collider has exactly one delivery, for each body type and across a type change
  inside a run's bounds. The join relies on it: two deliveries is the stitch. Mutant: Read and
  the hook asking different questions.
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
its kit on a retune.

**Deletes.** `sim.rs`: `TrackGear`'s contact half (`loop_pts`, `count`, `plane_x`,
`travel_knots`, `columns`, `params`, `rubble_radius`, `max_droop`, `face_offset`), the contact
half of `init_track_gear`, `TrackGrip`, `TrackGripElements`, `TrackRise` (folded into `Belts`).
`forces.rs`: `SupportLaw`, `ForceParams::support_law`. `bump_stop.rs`: `TrackColliders`,
`of_blueprint` (the second `RigGeom::build`), `spawn_track_colliders`,
`spawn_replica_track_colliders`, `hull`. `soft_run.rs`: `RunShape`, `outline`. `envelope.rs`:
`EnvelopeSide`, `calibrate`'s public form, `MIN_ENVELOPE_TRAVEL`. `derive.rs`:
`impl Default for SuspensionParams`; tests take a `cfg(test)` fixture. `spec.rs`:
`SuspensionSpec::params`. `view.rs`: its reads of `spec.track.suspension.bump_stop` and
`TrackGear::max_droop`. `track_sandbox/belt.rs`: `EnvelopeLaw`, `calibrate_envelope`,
`force_params`, and slice 1's `TrackGear` publication. `LinkRise` becomes `StationRise`,
`for_links` becomes `for_stations`.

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
| Settle, shared | serial, ascending tank entity | Two shared maps: `avian_ext::compliance::Laws` and the support index. In slices 1 and 2 also the held forces on dynamic supports, which two tanks can share, so their sum has one order |
| Drivetrain | parallel by tank | Its own state |
| Close | parallel by tank | Own state; `SleepTimer` is the tank's own |

Effects between owners commit in this order and nowhere else: asks, then hull forces, then laws,
then the index. No effect depends on worker count or on the order tanks were visited.
Determinism binds only local repeatability here; no client derives this state (ADR-0037).

Before slice 1 the pass ran in `FixedUpdate` under Bevy's multi-threaded executor and could
overlap other systems of its phase. After, it cannot. It is parallel by tank inside, so both
cores stay busy during it. Unmeasured; section 8.

## 8. Server step cost

The step is 31.25 ms (DERIVED, 1/32 s). The owner's target is a mean at or under about 60 % of
it, 18.75 ms (DERIVED from that share).

What is known:
- Ground in the solver against the sampled support, 30 tanks: 9.0 ms against 1.0 ms (MEASURED,
  ADR-0041; READ). Every slice keeps ground Applied.
- The sampled pass, 30 tanks, local: 0.79, 0.51, 0.38, 0.32 ms at 97, 48, 24, 16 stations
  (MEASURED, TC "Resolution"; READ). The game runs 48.
- The belt-reach trial of E3 grew the house tank's island to 1.6 to 2.9 times main's, through
  margin contacts that bore nothing (MEASURED, E3; READ).
- Among loose pieces, 9.4 to 12.2 geometry queries per awake piece per tick with recycling off
  (MEASURED, PATCH; READ).

| Slice | Expected | Why | Label |
|---|---|---|---|
| 1 | No change within noise | The same work at another instant. One system fewer in `FixedUpdate`; `yield_to` prices what `bound_belts` priced | DERIVED from the diff's shape |
| 2 | Narrow phase up near tanks on heaps; solver and islands near main's, not the trial's | The margin widens each run's bounds by the largest free travel, 0.17 m on the fixture (READ, REVIEW-354 finding 1), so more piece pairs are queried. A pair with no admitted point returns `false`: no constraint, no island link | DERIVED; unpriced |
| 3 | Small rise near other tanks; small fall in Read | Run pairs with dynamic non-pieces are new and few. `filter_pairs` costs two component reads per static collider inside a moving run's bounds per step. Read stops clipping dynamic bodies' faces | DERIVED; unpriced |
| 4 | No change within noise | `close` reads `ContactTransfers`, already built | DERIVED |
| 5 | No change within noise | A component read replaces two resource reads | DERIVED |

How to measure. Add three phases to `src/cost/phases.rs` (Read, Settle, Close) beside the ones
it has. For slices 1, 4 and 5, re-run TC's 30-tank local fixture before and after; it is the
same fixture the 0.51 ms came from, so the figures compare. For slices 2 and 3 add counts to the
report: `CollisionDiagnostics::broad_phase_candidates`, geometry queries, touching pairs,
constraints and island sizes, per tank on a heap. E3's rubble drive is not a ruler until issue
#408 is done (its `Shuttle::turn` blind spot). A world-behaviour figure needs three nudged
trajectories, never repeat runs: E3's three spanned 377 to 605 (MEASURED there; READ). The
hosted two-core figure is taken after the push, as every landing's is.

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

## 10. Backlog rows that name files the slices edit

Closed by a slice's own change:

| Row | Slice | How |
|---|---|---|
| `sim-step-27` (`DriveTick::contact_only` passes a substep as `dt`) | 1 | `contact_only` is deleted. The builder re-reads the row and closes what is left of it in the same lane |
| `sim-step-29` (the resting trial against a paused physics clock) | 1 | `wake_driven_tanks` is edited to call `Rest::demand`; it runs only on ticks whose physics step will run |
| `sim-step-31` (64-ulp allowances) | 1 | The allowances become an expectation (section 6.1) |
| `driving-22` (hull high-centred on loose pieces; `soft_run.rs`) | 2 | The datum was the missing truth. The report says, on three nudged trajectories, whether it still happens; if it does the row is rewritten against the new file with that evidence |
| `driving-24` (grip summed as a scalar) | 4 | Capacity along travel (section 6.4) |
| `driving-25` (capacity mixes two steps) | 4 | One closed step by construction |
| `dev-23`, `driving-19`, `driving-20`, `driving-21` (`headless_test.rs`, `track_scorecard*`) | 4 | The slice edits those files' readers; each row is closed there or drained first, as below |

Due only because the file is touched; not about belts. AGENTS.md asks for a drained queue before
a large project starts, so the orchestrator drains or re-scopes these before the slice named:

| Row | File | Before slice |
|---|---|---|
| `destruction-05`, `-07`, `-16`, `-17`, `-28` | `construction/breakage/bounded.rs` | 1 |
| `driving-23` (the hull has no give of its own) | `track/sim.rs`; the finding is about the hull's proxies, so the row is re-pointed to them | 1 |
| `destruction-40` | `net/ram.rs` | 3 |
| `sim-step-13` | `track_sandbox/harness.rs`, only if slice 1 edits it | 1 |

Not due: `destruction-36`, `-38`, `-41` (D6 keeps the slices out of `debris`); `sim-step-28`
(`transmission.rs` is not edited); `destruction-31`, `-32`, `-43`, `-44`, `-46` (no vendor or
`solid_ground` edit).

## 11. Prose that changes

| Slice | Prose |
|---|---|
| 1 | New module doc for `track::contact`: entry points, the instants, the invariants and units; it points at TC for the rest. TC: the pass's instant; the "Rest" paragraph's claim that sleeping tanks are carried by implicit contacts is false and goes (map section 9, row 1, with `NotResting`'s doc). `forces` module doc's "piece snapshot" (row 3). `contact_transfer.rs` module doc: the staged-forces paragraph. `bounded.rs` module doc: the `bound_belts` bullet. `net/physics.rs`: the comments naming `wake_driven_tanks` and the pass's schedule. PATCH: the hook's path. ADR-0041 is read for any sentence naming the pass's schedule; one is corrected in place if found |
| 2 | TC: "The datum" leaves the known differences; "Partial coverage" is restated as D10; the soft-run section becomes "Solved claims"; the join is described once, there. ADR-0041: a dated amendment of three lines (the droop datum for both deliveries; one budget; see TC). `avian_ext/compliance.rs`: "who relies on it". `BeltFace::stands_at`'s "a stop or a run is rigid" (row 4). GLOSSARY: "claim" |
| 3 | TC: "The boundary, one rule" becomes the delivery rule with its three named differences. `lib.rs`: the docs of `Layer::Debris`, `Layer::TrackBelt`, `Layer::TrackSide`. `bounded.rs`: the comment on a belt on a moving group. GLOSSARY: "delivery". After the owner has driven it: one new ADR supersedes ADR-0041 (the module, the instants, one budget, the delivery rule, one owner of facts); it cites ADR-0041's measurement. ADR-0041 is marked superseded |
| 4 | TC: "One builder of the transmission input" and the Driver's reading. `driver.rs`: the doc of `Contacts::hard` |
| 5 | `spec.rs`: `SuspensionSpec`'s "ONE conversion seam" (row 2). `derive.rs`: `SuspensionParams`' doc and the default it describes (row 5). The "link" names (row 6). `envelope.rs`'s module doc folds into the kit's. `tank/template.rs`: the docs naming `TrackGear` and `init_track_gear` |

No ADR is written during slices 1 and 2: the decision's consequences are not known until the
owner has driven the fix and the delivery rule.

## 12. Risks, in order, each with its cheapest probe

1. **Slice 1's instants.** The design stands on V4 and V5 and on a wake between the broad and
   narrow phases landing in that step's solver. Probe, before slice 1: two headless tests on
   main, about 30 lines each. A force set at the `BeltStep` anchor changes velocity by `F·dt/m`
   in that step. A body whose `Sleeping` is removed at the Read anchor has a solver index at
   `BeltStep` and its pairs are solved.
2. **What #354 does on heaps.** E3's step A already showed belts carry on pieces and that the
   trial's two errors were a few tenths of a percent of weight. Unknown: how far the join's
   partition differs from the trial's addition where standing stubs lie under pieces. Probe,
   before slice 2, no law code: REVIEW-354's finding 4. On the trial's branch re-run its three
   main-row drives with traces kept, and read the sampled "standing" share and the runs' load
   through lateral normals over the stretch where main is held. This comes first. The 48-start
   probe does not: it is slice 2's first commit and an observation.
3. **The margin's cost.** More pairs near heaps, earlier thaws, and E3's island growth if
   admission does not remove it. Probe, before slice 2: on the trial's branch make the hook
   return `false` for a run pair with no bearing point, about ten lines, and count candidates,
   queries and island sizes on three trajectories.
4. **`bound_belts` as `yield_to`, and a generic plugin.** `BeltYield` must not share a mutable
   query with the commit system, and the system-parameter bound must exist in Bevy 0.20.1.
   Probe: read `bounded::Owners` and `Owned` against the commit's queries on paper (constructions
   against tanks: disjoint by component); read `StaticSystemParam` in the pinned Bevy source
   before writing a line.
5. **A refused pair whose body turns dynamic.** `filter_pairs` is asked only for pairs the broad
   phase finds again. If a thawed piece under a still tank is not re-found, it has no delivery
   until something moves; the stop still holds the belt off it. Probe, before slice 3: one
   headless test on the fork, about 20 lines. A static body inside a filtered collider's bounds
   turns dynamic; the pair exists at the next step.
6. **Belt on belt.** Two springs side by side. Probe: none cheaper than the owner driving it in
   slice 3; it is named in TC.
7. **The Driver's reading moves in slice 4.** Stopping plans and launch feel may shift. Probe:
   before slice 4, log both readings for one drive on main and compare them on impact steps.
8. **The kit moves k' where a tank's sides differ.** Probe, before slice 5: read the fixture's
   per-side droop travel from the sandbox panel and compare with the single travel `calibrate`
   takes today. No build.
9. **The ruler.** Heap results cannot be priced on E3 until #408. Until then slice 2's cost
   claim rests on counts, not on step time.
10. **The queue.** Five destruction rows and one driving row come due with slice 1's files. The
    orchestrator drains or re-scopes them first, or slice 1 waits.
