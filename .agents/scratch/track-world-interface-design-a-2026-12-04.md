# Track–world interface, design A: the smallest interface (2026-12-04)

Subject: the game's track model, how a tank's belts touch ground, standing construction, loose
building pieces and other hulls. Game state only. A paper design under one constraint, minimise
the interface; nothing was built or run. "The map" is
`.agents/scratch/track-world-interface-map-2026-12-04.md`. Words are the codebase-design skill's.
Numbers are MEASURED (file) or DERIVED (inputs); the seed tank's are fixture data, never the spec.

## 1. The answer

One module, `track::footing`, owns everything between a belt and what it touches. A caller does
three things: builds a tank kind's `Belts` from data, spawns them on a body, mounts one plugin. It
reads one component back, `Footing`: each link's displacement and load, each contact's load and
traction. The module asks for one thing, the drivetrain, through one port.

Inside, a side's belt is one table of links. Each step a link gets one displacement, measured from
the droop envelope to the deepest thing under it, and one load, its spring's at that displacement.
What stands within the engagement depth of that deepest thing shares the load. How a share reaches
its support follows the layer the collider was built on: ground and fixed solids take a force held
over the step, a loose piece takes a compliant solver contact. Past the band the stop is rigid.
Readers report depths only and one function turns depths into load, so no second spring exists.

A caller no longer knows: channels, datums, outlines, link lengths, layers, `SupportLaw`, which
system sits in which Avian set, the side slices' band, or what rest is judged from.

## 2. Interface

Sketch; the whole public surface of `src/track/footing.rs`.

```rust
/// A tank kind's belts as the sim meets the world with them. Immutable, shared by its bodies.
#[derive(Component, Clone)]
pub struct Belts(Arc<Gear>);                          // Gear is private
pub enum Role { Authority, Replica }
impl Belts {
    /// From measured running gear and tank data. Refuses before play: field and fix.
    pub fn build(geom: &RigGeom, track: &TrackSpec, weight_n: f32) -> Result<Belts, Refused>;
    /// Hangs them on `body` in this flush: stop, slices; an authority's run and `Footing` too.
    pub fn spawn(&self, commands: &mut Commands, body: Entity, role: Role);
    /// What a view clamps and gathers by: travel below and above rest per side, face, radius.
    pub fn limits(&self) -> &Limits;
}
pub fn plugin<D: BeltDrive>(app: &mut App);
pub struct WorldContacts;                             // the world's one contact hook set
#[derive(SystemSet)] pub struct Resolved;             // this step's loads are committed
/// What the last physics step's belts did. One writer. A resting tank keeps the one it rested
/// under. `Hash` covers the element strain the determinism trace reads.
#[derive(Component, Hash)]
pub struct Footing { /* private */ }
impl Footing {
    pub fn links(&self, side: Side) -> &[Link];
    pub fn contacts(&self) -> &[Contact];
    pub fn at_rest(&self) -> bool;
    pub fn rests_on(&self, collider: Entity) -> bool; // a support outside the solver
}
pub struct Link { pub displacement: f32, pub load: f32 } // m in from the droop envelope; N
pub struct Contact { pub side: Side, pub part: Part, pub link: Option<u16>,
    pub collider: Option<Entity>, pub point: Vec3, pub normal: Vec3, pub load: f32,
    pub traction: Vec3, pub rolling: Vec3, pub grip_limit: f32 }
#[derive(Component)] pub enum Part { Links, Stop, Slice } // also marks the child colliders
/// What turns the belts. The module asks, an adapter answers; no adapter names a schedule.
pub trait BeltDrive: Component {
    fn belts(&self) -> [TrackDriveSide; 2];                  // speed, phase: the one clock
    fn begin(&mut self, held: [Held; 2], footing: &Footing); // a step starts under `held`
    fn surface(&mut self, h: f32) -> Box<dyn SurfaceModel>;  // one substep's belts
    fn settle(&mut self, exchanged: &dyn SurfaceModel, h: f32);
    fn end(&mut self) -> bool;                               // commit; may the drive rest?
    fn idle(&mut self, held: [Held; 2]) -> bool;             // a resting tank's tick
}
pub struct Held { pub reaction: f32, pub slope: ReactionSlope } // N; today's `forces` type
```

Three entry points: `Belts::build`, `Belts::spawn`, `plugin`. One component read back, one port of
six methods. Twelve public names: a spawner needs two, a reader four, the drive's author three.

**Invariants.**
1. A link has one displacement in `[0, reach + bump]`, from the droop envelope, and one load, its
   law at that displacement. The hull gets exactly that load from that link; shares sum to one.
2. A collider's layers and whether its body is static choose the mechanism; mass chooses nothing.
3. Every force on a support has its opposite on the hull over the same substeps.
4. Every tangential impulse a belt contact puts on the hull is pushed once into the drive.
5. `Belts` never changes after `build`; all sim state exists when `spawn`'s flush ends (ADR-0014).
6. Effects between tanks commit in ascending tank, side, link, bearing order.

**Ordering a caller must know.** `plugin` goes after Avian's plugins, which are built with
`WorldContacts` as their hook set, and after `avian_ext`. A neighbour that prices the step's staged
construction forces (`breakage::bounded::bound_belts`) runs `.after(Resolved)` and before
`SolverSystems::PreSubstep`. Outside the physics step `Footing` is the last completed step's.

**Failures, one outcome each.**

| Case | Outcome |
|---|---|
| Travel not above zero, fewer than three links, an outline that encloses no area | Refused before play by `build`: `Refused { field, fix }`; the bake adds the file |
| A second spring, a second datum, a load not drawn from a link | Unrepresentable: readers return depths; the law has one private call site (section 6) |
| A body with `Belts` and no `D`; an awake tank with no terrain field; a run pair reaching the solver without a law; a non-finite pose | A bug: panics in every build, naming the entity or pair |
| A moving support outside the solver, lighter than the explicit spring's bound (stable while `dt²k/m + 2dt·c/m` stays under 4, track-contact.md) | A bug: panics naming the collider and the bound `build` derived; the layer it was built on is the wrong fact |
| Nothing under a link | Game state: `displacement == 0.0`, `load == 0.0` |
| A support under a resting tank goes, is disabled or changes | Game state: `debris` reads `rests_on` and wakes it |
| A replica | `Role::Replica` spawns no run and no `Footing`, and gets no pass |

**Performance a caller may rely on.** A sleeping tank costs one `idle` call a tick. An awake tank
costs one sense, one resolve and six substep exchanges; ground never enters the solver. Cost
follows awake tanks and the solids under their belts, never map size. Reference: today's belt
stage is 0.51 ms for 30 tanks (MEASURED, track-contact.md "Resolution", local Mac).

## 3. Usage

**The game.**
```rust
let belts = Belts::build(&geom, &blueprint.spec.track, weight_n)?; // bake; on `TankTemplate`
template.belts().spawn(commands, root, Role::Authority);           // tank::spawn
PhysicsPlugins::default().with_collision_hooks::<footing::WorldContacts>(); // lib.rs
app.add_plugins(footing::plugin::<Drivetrain>);
```
`Drivetrain` is the drive's own component. On an authority it wraps `transmission::DriveTick`:
`begin` builds the tick's orders and runs the Driver's feel on `footing` (this step's held
contacts, the last step's solver ones, as today), `surface` is `prepare_contact`, `settle` is
`finish_contact`, `end` commits `TrackDrive` and `TankTransmission`, `idle` is the resting trial.
On a replica it answers `surface` with the streamed speeds (`surface_motion::Prescribed`). Driver,
HUD, battle, trace and debug read `Footing`; `debris` asks `rests_on`; the view reads `limits()`.

**The sandbox** spawns its hull with the same `spawn` and mounts the same `plugin::<Drivetrain>`
over its own `TrackField`. A retune rebuilds `Belts` and respawns, as it respawns colliders today.

**A test** for #354: a mutant that adds a spring or moves a datum breaks it.
```rust
for layer in [Layer::Default, Layer::Debris] {             // the same slab, built two ways
    let mut app = headless(flat_field(), footing::plugin::<FixedBelts>); // shipped, fake drive
    spawn_slab(&mut app, layer, shoe_wide(&belts), H);
    let tank = settled_tank(&mut app, &belts);             // generic fixture gear, `Belts::spawn`
    let f = app.world().get::<Footing>(tank).unwrap();
    for (side, i, link) in loaded_links(f) {               // one budget, whatever is under it
        assert_close(link.load, sum_loads(f, side, i));
    }
    rise.push(hull_height(&app, tank));
}
assert_close(rise[0], rise[1]);                            // one displacement: equal lift
```

## 4. What the implementation hides

Internal seams, all private, each with its own tests:

- **gear** (`build`): the link table, a side's `Resolution` count of equal links round the loop
  (today 48, `forces::CONTACT_RESOLUTION`), each with rest pose, outward normal, reach below rest
  and bump above. One function gives the belt's outline at a travel: droop envelope, rest face,
  compression wrap. Stop, slices and run are cut from it. `k'` is calibrated by the module's own
  resolve on a flat pad, so the profile calibrated is the profile run. `depth(link, point)` is the
  one datum.
- **sense**: the terrain field and fixed solids under each link, as bearings `(link, depth, point,
  normal, surface facts)`: today's probes and convex clip (`forces::collect_column_contacts`,
  `world_contact`, `rubble`) without their load arithmetic. Its seam to terrain is
  `oracle::TerrainOracle`: `BlockField` in play, flat pads and steps in the module's tests.
- **admit** (the hook): a run point is kept if it truly overlaps or lies under a ground-facing
  link within that link's reach on a radial normal; the rest is space no link can occupy. The
  look distance (`CollisionMargin` at the largest reach) is taken back off every kept point; a
  pair with none left is not touching. A slice point is kept by exposed face and band, as today.
  It writes the pair's grip from one function. Admission precedes the wake of a resting tank.
- **pieces**: the run's manifolds as bearings on links (`soft_run::RunContacts::read`); the seam
  where #378's radial contact source would replace the run.
- **resolve**: per link, `displacement = max depth`; `load = (k'·l·x + c'·l·ẋ)⁺` through the
  engage ramp; a bearing's share is its engagement, `max(0, d − (x − engage))`, normalised, and the
  damper acts once, each share on its own closing speed. `engage` is the tank's existing datum
  (`<tank>.tank.ron`, `suspension.engage`): the depth over which a touch comes to bear fully. A
  support below that band is not reached. A piece lying on ground stands higher than the ground,
  so the piece carries the link and the ground carries the piece.
- **deliver**: a share on the field or a fixed solid becomes a force on the hull held over the
  step, with belt-element grip; its opposite is a staged force on standing construction or a held
  force on a moving body. A share on a loose piece becomes its manifold's compliance law.
- **exchange**: surface binding, the per-substep drive calls, delivered impulses into `Footing`.
- **rest**: held forces go through the non-waking call. The verdict zeroes the rest timer when a
  gripping side slides whole, a support outside the solver can move, or `drive.end()` says no. A
  sleeping tank runs no sense and no resolve, so it sleeps with its pile through Avian's island.

**When each thing runs.** One pass per physics step, inside the step.

| Where | What | Why there |
|---|---|---|
| `PhysicsStepSystems::First` | `idle` for resting tanks, waking on a false answer. Sense for awake tanks, parallel by tank; it writes the band and wakes sleeping moving supports within reach | The narrow phase reads these poses; the hook needs this step's band; wakes land before the solver admits bodies |
| Narrow phase, once | Avian finds run, stop and slice pairs; `WorldContacts` admits | Avian's one filter point |
| Solver start: after `PrepareSolverBodies`, before `PrepareContactConstraints` | Resolve, parallel by tank (a tank woken since `First` is sensed here). Then the ordered commit: held forces, staged forces, laws, `drive.begin` | The first instant both readings exist, after Avian's island wake; laws must precede constraint preparation |
| `SolverSystems::PreSubstep` | Surfaces bound to constraints; Avian scales forces to increments | Constraint geometry is kept over the loop |
| Each of 6 substeps | `drive.surface`, the solve, `drive.settle` | Traction and belt speed exchange inside the solve |
| `SolverSystems::PostSubstep` | Delivered impulses into `Footing`; `drive.end`; the rest verdict | The whole step's verdict precedes Avian's sleep pass |

Verified in `vendor/avian3d-0.8.0-overmatch/src`: the step's set order (`schedule/mod.rs`,
`dynamics/solver/schedule.rs`); a force through `Forces` is an acceleration in
`VelocityIntegrationData` until `IntegrationSystems::UpdateVelocityIncrements`, inside `PreSubstep`,
scales it, and Avian applies its own constant forces in that set (`dynamics/integrator/mod.rs`,
`dynamics/rigid_body/forces/`); solver bodies copy velocity at `PrepareSolverBodies`
(`dynamics/solver/solver_body/plugin.rs`), so the commit applies forces, never velocity impulses;
the margin is added to each point's penetration and the hook's answer sets touching
(`collision/narrow_phase/system_param.rs`).

The held share stays held over the six substeps: 9.0 ms against 1.0 ms (MEASURED, ADR-0041, 30
tanks) binds, and the per-substep form was reviewed and not recommended
(`.agents/scratch/belt-law-review/verdict.md`); `deliver` is where it would change. A run contact
on a lateral cap is no bearing and draws from no link: it keeps today's cap law, the one `StandIn`
left, typed apart from links, and #378 owns its removal.

## 5. Dependency strategy

| Dependency | Category | How it sits |
|---|---|---|
| Terrain field (`terrain::TrackField`) | Local-substitutable | A resource the caller publishes; game and sandbox write the same type. No port at the external seam; `TerrainOracle` is an internal seam |
| Fixed solids, other hulls, loose pieces | Local-substitutable | Real Avian colliders in a headless app. The layer is the only fact read |
| The solver (vendored Avian) | Local-substitutable | Internal, through `avian_ext::{compliance, surface_motion}` and the hook. The compliant contact stays the fork patch behind `avian_ext::compliance`; this module is its one writer |
| Construction's load reading | In-process neighbour | `contact_transfer` staging, as today; `bound_belts` orders on `Resolved` |
| The drivetrain | Port, two real adapters | `BeltDrive`: the authority's transmission and the replica's streamed speeds; tests add a fixed belt |
| The view | A caller | Reads `Belts::limits`, its own probes and the drive's replicated phase. Never `Footing` (ADR-0037) |
| Measured running gear (`rig_geom::RigGeom`) | In-process neighbour | Input to `build`, kept per tank kind on `TankTemplate` beside `Belts`, no longer a resource; the view reads it there for drawn geometry |

## 6. One owner per fact

| Fact (map section 4) | Single owner |
|---|---|
| Link displacement | `resolve`. The stop is the same table's band end. The drawn displacement stays the view's, clamped by `Belts::limits`: two owners on purpose, one per timeline |
| Free-travel profile | `gear`: reach per link, per side. `calibrate`'s max over sides and its floor go |
| Bump travel | `gear`; the view reads `limits`, never the spec |
| Stiffness and damping per metre | `gear`, per tank kind, on the body. No global |
| Link length | `gear`: one length per side, loop over link count. Shoe pitch stays drivetrain and view data |
| Load on a link | `resolve`'s budget; `Link.load` is its only readout |
| Belt speed at a contact | The port: `belts()` at resolve, `surface()` per substep, one adapter behind both |
| Contact-pair friction | One function in `deliver`, also written to belt-face manifolds by `admit`. No rolling resistance on a loose piece stays a named limit, stated there once |
| Hull-local outline | `gear`'s outline-at-travel; one convex hull |
| Which bodies count as support | One layer predicate in `gear`, read by `sense`, `admit` and the colliders' layers |
| The rest judgement | `rest`; `debris` keeps the wakes Avian lacks and asks `rests_on`; Avian keeps island sleep |
| The drawn belt's shape | The view, unchanged |

**#354 by construction.** `sense` and `pieces` return bearings, which hold a depth and no force.
`depth` is the only datum function. `resolve` is the only caller of the spring law, once per link.
`deliver` takes shares and cannot create load. A second spring needs a second call of a private
function with one call site. No channel exists to subtract from another.

## 7. What goes

- **Modules folded in:** `soft_run`, `bump_stop`, `stop_contacts`, `envelope`, `world_contact`,
  `rubble`, `forces`, and the contact half of `sim`. The drivetrain half of `sim` and of
  `TrackGear` becomes the drive adapter's own.
- **Types and resources deleted:** `forces::SupportLaw`; `sim::{TrackGear, TrackRise, LastPass,
  SampledSupports, DriveSupports, TrackContacts, TrackGripEffect, TrackGrip}`;
  `DriveKind::ContactOnly` and `DriveTick::contact_only` (a step cannot run without its pass);
  `stop_contacts::HardReaction` and `by_owner`; `rubble::{Push, reactions, apply_pushes}`;
  `bump_stop::TrackColliders`; `soft_run::{SoftRun, RunContacts, outline}`;
  `sim::init_track_gear`; `forces::{ForceParams, SideInput, SideReport, LinkRise}` and
  `sim::TrackGripElements` as public types; `derive::SuspensionParams::default` outside
  `cfg(test)`; `track_sandbox::belt`'s adapter, `EnvelopeLaw`, `calibrate_envelope`, `force_params`.
- **Doc limits deleted** (track-contact.md): "The datum", "Partial coverage", "No engagement
  ramp", and the datum half of the `soft_run` module doc's #354 limit. The prose the map found
  wrong about a resting tank's kept reaction goes with `NotResting`'s doc.
- **Tests deleted** with what they reach: the `RunContacts` law tests,
  `a_cap_contact_carries_one_links_law_outside_the_links` as a fed-law test,
  `headless_test::assert_simulation_mutators_are_ordered`'s system-name string, the scorecard's
  reads of `TrackRise`, `BeltFace`, `SoftRun`, `HardReaction`.
- **ADR-0041.** Stays: ground and fixed structure outside the solver, with its cost reason; the
  stop for walls and steps; loose pieces' reaction through the solver by the compliant contact;
  rest as amended; the boundary is the layer; one drivetrain reader; the admitted limit on moving
  supports. Replaced: "three channels and one law" by one suspension with three deliveries; "`k'`
  and `c'` are shared by the channels" by one budget per link; the 2026-11-14 amendment's rest-face
  datum; the consequence that the coverage and datum differences are named properties.

## 8. Test surface

At the interface, through the shipped plugin, on generic fixture gear and generic solids. These
replace the tests in section 7; none is layered on them.

1. Equal lift and one budget (section 3), swept over slab heights inside the band.
2. At authored rest on a flat field every bearing link's displacement equals its reach.
3. Momentum of a tank plus a moving support, and of a tank plus a loose piece, is conserved.
4. Each belt's traction impulse on the hull equals what the fake drive was pushed, by part.
5. A parked tank sleeps with its pile; a support going, demand, and a moving body each wake it.
6. A collider rebuilt on another layer changes `Contact.part` and no link's displacement.
7. A replica has no run and no `Footing`; results do not change with worker count or spawn order.
8. `build` refuses each bad datum, naming its field.
9. A piece touching a shoe's side at zero true overlap takes no force from a link.

Inside the module, pure-function tests on `resolve` (shares sum to one, load is the law at the
maximum, continuity as a second support comes level) and on `gear` (the outlines nest). No test
asserts a split, a ride height or an earlier run's number; the house-heap probe is an observation.

## 9. Server cost

| Per awake tank | Today | This design |
|---|---|---|
| Per tick, field and fixed solids | One sampled pass, at most 864 probes (DERIVED: 2 sides × 48 × 3 × 3) | The same probes, in `sense` |
| Per tick, loose pieces | `read_runs`, `write_runs` | The same read, inside `resolve` |
| Per tick, law | Load per patch; law per run link | One law call per loaded link, at most 96 (DERIVED: 2 × 48) |
| Per substep | Surface prepare and collect | The same, through the port |

New cost: the run's look distance. Its bounds across the shoe grow from 0.726 m to 1.071 m, 1.48
times (DERIVED, review finding 6, from a 0.1726 m reach), and so do candidate pairs and the reach
against frozen piles. A reach build that kept every reported point roughly doubled a never-held
tank's island (MEASURED, `.agents/scratch/e3-held-or-working-2026-12-04.md`, arm R); here an
unadmitted pair is not touching and joins no island. Awake pieces after the change are unknown.

Parallel: sense and resolve compute per tank from its own state, its own manifolds and one
immutable snapshot. Ordered: the commit (invariant 6) and the per-substep surface install.

## 10. Migration

Each slice lands whole; none leaves a shim.

1. **`Belts`: the facts.** Build the link table, band, law and shapes per tank kind; spawn them
   on every body; the sampled pass, the run, the stop, the hook and the view read them. Deletes
   `SupportLaw`, `TrackGear`'s contact half, `TrackColliders`, the second hull, the view's spec
   read, the `Default` fixture. No law or timing change. Moved: `k'` where a tank's sides differ.
2. **The step and the link law.** Sense in `First`, resolve at solver start, the run's reach,
   one budget, `Footing` as the resolve's output with its readers moved, `bound_belts` on
   `Resolved`. #354's datum closes here. Moved results to report: ride on heaps, grip on thin
   rubble, kerbs under one shoe edge, readers seeing the last step.
3. **The port and rest.** `BeltDrive`; `ContactOnly` goes; one rest owner.
4. **Second caller.** The sandbox mounts the plugin; its adapter copy goes.

Slice 1 is first: the reach is a fact of a link before it is anything a reader uses. "The belts
reach loose pieces from the droop envelope" lands as slice 2, as the design's own resolve, not a
step toward it. It cannot land sooner: before both readings meet in one function after the narrow
phase, any reach is the subtraction the owner declined.

## 11. Trade-offs

**Leverage is high** at spawn (one call hangs every collider and all state), at composition (one
plugin owns every schedule slot), and for #354's class: the next datum or budget error has one
function to be in. The sandbox and every test cross the same seam as the game.

**Leverage is thin** at the port. Six methods is the drivetrain's whole step, because the solver
exchanges traction with it every substep. The alternative, the drive scheduling its own systems
against Avian's sets, is a smaller trait and a larger interface.

**What the constraint cost.**
- A large implementation behind three entry points: about 5,300 production lines before `sim`'s
  contact half (DERIVED: the map's size table, production counts of `forces`, `soft_run`,
  `stop_contacts`, `bump_stop`, `world_contact` and its four children, `envelope`, `rubble`,
  summing to 5,260). Its internal seams carry the locality.
- No caller can run half of it: the sandbox's support-only calibration pad becomes internal, and
  scorecards lose `TrackRise`, `BeltFace` and `SoftRun`. What `Footing` does not show is not read.
- The rigid-plate rule reaches the ground: a kerb under one shoe edge lifts its link whole, where
  today it takes its column's share. That is ADR-0041's stated law on every support: a moved result.

**Decisions taken without asking.** Links are the `Resolution` cell, not the shoe. The sharing
band is `engage`, which gains its job label when touched. The opposite of a held force on a
moving support is a held force, not an impulse before the step. The pass moves into the step.

**Could not check** (each to verify at build): that nothing but Avian writes a pose between
`First` and the narrow phase; Bevy 0.20.1's sync point between two `First` systems for the `idle`
wake; how `bound_belts` takes its force back (the verdict says the force accumulator); every later
reader of a point's penetration once the hook takes the margin back; whether a client holds any
`Layer::Debris` collider, which decides if `Role` can go; thin-rubble grip, heap ride and landings,
which the owner judges by driving; the cost of resolve on the two-core host.
