# Track–world interface, design C: one pass a step, behind the narrow phase (2026-12-04)

Subject: the game's track model, how a tank's belts touch ground, standing construction, loose
building pieces and other hulls. Game state only. Paper design; nothing built or run. Constraint:
optimise for the game's server step and make time part of the interface. Short names: the map =
`track-world-interface-map-2026-12-04.md`, SUB = `belt-law-per-substep-design-2026-12-01.md`,
VERDICT = `belt-law-review/verdict.md`, REVIEW = `belt-one-displacement-review-2026-12-04.md` (all
in `.agents/scratch/`), TC = `.agents/docs/design/track-model/track-contact.md`. V1–V8 are engine
facts read in `vendor/avian3d-0.8.0-overmatch/src/`, listed in section 11; anything else about the
engine says "to verify". **Station** is the glossary's contact station (the brief's "link": one
displacement, one budget); "link" alone is one shoe pitch. A **claim** is what a **claimant**
under a station asserts: its depth from the droop envelope over the footprint it covers.

## 1. The answer

The module is `track::contact`. It owns how a belt meets the world, and it owns *when*: each
physics step it reads the world once, decides once, and accounts once.

The interface in one paragraph: a tank kind's belts are built once from data into a `BeltKit`; a
tank gets one bundle from it at spawn; the game adds one plugin and may order against one set,
`BeltStep`. Inside a step the module **reads** fixed matter under every station before the narrow
phase, lets the narrow phase read loose pieces at the same poses, then in `BeltStep`, at the
solver's start, **settles**: every station gets one displacement (the deepest claim at each point
of its footprint) and one budget (the support law on that displacement), and each claimant takes
the share of the budget where it is deepest. The effects are data (a held force on the hull, the
equal and opposite force on a body that can move, an ask to fixed construction, a compliant law
for a loose piece's solver contact, the belt reaction for the drivetrain) and are committed in a
declared order. After the solver the module **closes** the step into one `BeltReport`.

What a caller no longer needs to know: Avian's substep order; `ContactGraph`, `Laws`,
`ContactTransfers::stage`, `Forces::non_waking`; which of three datums a channel uses; `TrackRise`,
`LastPass`, `DriveKind`, `SupportLaw`; that a tank woken mid-step runs it without its springs.

The stitch is not rejected by a rule; it cannot be written. `Reading::settle` is the only function
that returns a ground force, and it takes the loose claims as an argument.

## 2. Interface

```rust
// track::contact: everything a caller names. Sketches.
pub fn plugin<W: World>(app: &mut App);     // server, single-player client, sandbox; replicas' faces on clients
pub type Hook = /* Avian's one collision hook set, handed to PhysicsPlugins at composition */;
#[derive(SystemSet)] pub struct BeltStep;   // the one instant to order against (Settle, below)
pub struct BeltKit { /* outlines, stations, travel profile, k' and c', shapes: private */ }
impl BeltKit {
    /// The only reader of `SuspensionSpec`. Calibrates k' by running `read` and `settle` on flat ground.
    pub fn build(gear: &RigGeom, track: &TrackSpec, weight_n: f32) -> Arc<Self>;
    pub fn belts(self: &Arc<Self>, role: Role) -> impl Bundle;     // Belts + child colliders
    // Geometry for the view and the drivetrain: outline(Datum), travel_at(side, z), sprung(normal),
    // bump_travel(), face_offset(), station_len(side), contact_radius().
}
pub enum Role { Authority, Replica }        // a replica gets stops and plates: no run, no pass, no report
pub enum Datum { Droop, Rest, Compression }
#[derive(Component)] pub struct Belts { /* kit, reading, grip elements: private */ }
#[derive(SystemParam)] pub struct Rest { /* support index, commands: private */ }   // the only waker of a tank
impl Rest { pub fn demand(&mut self, tank: Entity); pub fn support_changed(&mut self, collider: Entity); }
/// Written in `BeltStep`. The sampled share's pull on each belt, linearised at the step's start.
#[derive(Component)] pub struct Traction { pub speed: [f32; 2], pub reaction: [f32; 2], pub slope: [f32; 2] }
/// Written by the drivetrain at its commit, read at Close: no drive demand and both belts held.
#[derive(Component)] pub struct BeltHold(pub bool);
/// Written at Close: one whole step. Per side: load by claimant kind (ground, fixed, mover, loose,
/// stop), traction on the hull from the sampled share and from the solver, the belt residual, budgets.
#[derive(Component)] pub struct BeltReport { pub step: u64, pub sides: [SideAccount; 2], pub at_rest: bool }
pub trait World: SystemParam {              // what the belts bear on that the solver does not move
    type Ground: TerrainOracle;
    fn ground(&self) -> &Self::Ground;
    fn yield_to(&mut self, asks: &[Ask]) -> Vec<Kept>;   // fixed supports answer, in the order asked
}
// The pure core, no ECS: the test surface and the sandbox's lab entry.
impl BeltKit { pub fn read(&self, pose: Pose, phase: [f64; 2], ground: &impl TerrainOracle, solids: &Solids) -> Reading; }
impl Reading { pub fn settle(self, loose: &[LooseClaim], hull: HullMotion, belts: [f32; 2], grip: &mut GripElements, dt: f32) -> Settled; }
impl Settled { pub fn close(self, kept: &[Kept], solver: &[FaceImpulse], hold: BeltHold) -> BeltReport; }
// Settled { hull: Vec<ForceApp>, movers: Vec<ForceApp>, asks: Vec<Ask>, laws: Vec<(ManifoldKey, ContactCompliance)>,
//           traction: Traction, stations: Vec<StationLoad> }
```

### When each thing runs (all in `PhysicsSchedule`)

| Instant | Anchor | What | Shape |
|---|---|---|---|
| **Read** | after `PhysicsStepSystems::First`, before `BroadPhase` (where `debris` wakes today) | Each awake authority tank places its stations at this step's belt phase and reads fixed matter under them: the terrain field and the solids the spatial query returns. Writes the band the hook needs. Wakes a sleeping mover a station bears on. | one shared snapshot, then parallel by tank |
| narrow phase | Avian, with `Hook` | Pairs at the same poses. For a run pair the hook admits a point only where a station can bear on it, takes the look distance back off what it keeps, and only then wakes a resting tank. Plates keep the band rule. Belt-face manifolds get their friction. | Avian's |
| **Settle** = `BeltStep` | in `Solver`, after `SolverSystems::PrepareSolverBodies`, before `PrepareContactConstraints` (the soft run's slot today) | Reads late for a tank the step woke. Reads loose claims from run manifolds. Joins claims, sets each station's displacement, budget and shares, advances grip strain once. Commits. | compute parallel by tank; commit ordered |
| drivetrain opens | its own system, `.after(BeltStep)` | Builds its step from `Traction` and the last `BeltReport`. | the drivetrain's |
| substeps ×6 | Avian | Solver rows and the drivetrain's surface exchange. Nothing of this module. | Avian's |
| **Close** | after `PhysicsStepSystems::Solver`, before `Sleeping` | Folds the step's solver impulses on its faces, writes `BeltReport`, judges rest, restarts `SleepTimer` when the tank is not at rest. | parallel by tank |

Commit order, ascending tank entity, then side, then emission order: (1) asks go to
`World::yield_to` and come back as kept fractions; (2) each hull takes its forces, an ask's at its
kept fraction, through the non-waking call; (3) each mover takes the opposite force through the
waking call; (4) laws enter `avian_ext::compliance::Laws`; (5) the support index is replaced.

### Why there, and why once

- **Behind the narrow phase**: the only instant at which a step knows where loose pieces stand
  without reading them twice. Both readings are of one world: Avian writes poses and refits bounds
  at a step's end (V6), nothing integrates between Read and Settle, and a dynamic tank's pose is
  never written outside the solver (the invariant Read relies on).
- **At the solver's start, not before the solver set**: every wake of the step has landed by then
  (V4; the soft run and `avian_ext::compliance` rely on it today), so a tank awake in a step has
  had its pass in that step, the late Read included. A force set there still acts in every substep
  (V3). An impulse would not, because solver bodies have taken their velocities (V5); so a mover
  takes the opposite force, held as the hull's is, and the pair's momentum is exact each substep.
- **Once a step, not in the substep loop.** SUB evaluates the law per substep on geometry read
  once. VERDICT's points stand: depth advanced by relative motion cannot see a sideways departure
  or a changed face (3); several springs on one shared mover are not certified stable (2); the
  cost is unpriced and adds a parallel barrier per substep (6); and #354 does not need it. Taken
  from SUB: the stored contact set, the ordered commit. Taken from VERDICT: one delivered account,
  per-step behaviour named `Resolution`. The interface promises instants and an account, never a
  cadence, so a per-substep sampled share would change no caller. It is not built here.
- **The map's two clocks** (belt speed at tick start for the sampled paths, per substep for the
  solver's) become one clock, the drivetrain's, sampled once where it starts; the gap is reported.

### Frozen and recomputed

| Frozen at Read | Frozen at the narrow phase | Frozen at Settle | Recomputed each substep | Published at Close |
|---|---|---|---|---|
| poses; fixed claims with their surface facts; the band | manifolds: loose claims, stop and plate contacts | displacement, owner and share per station; held forces; kept fractions; laws; grip strain; `Traction` | by the solver: separations, compliant and rigid impulses. By the drivetrain: belt speed and the sampled reaction along `slope` | `BeltReport`, the rest verdict, the support index |

The held force is the one `Resolution` of time, stated once with its costs: ride frequency +5.6 %
and decay −8 % at 32 Hz (DERIVED, SUB §2, rechecked in VERDICT 4); the shear floor at the step's
length (DERIVED, SUB §2); the belt residual below.

### What the two readers may trust

- **The solver.** Every law it meets was written from this step's manifolds. Every held force is
  set before `PreSubstep` builds increments (V3). No body enters or leaves the solver after Settle
  (V8 would panic). A run manifold that reaches `PrepareContactConstraints` without a law is a bug.
- **The drivetrain.** Traction reaches it by two routes, one per delivery, and no third: the
  sampled share as `Traction`, the solver's shares (loose pieces, stop, plates) through the surface
  exchange it already answers each substep. `reaction` is what each belt meets at `speed` while the
  hull moves under every held force of this step; `slope` is how that moves with the belt's speed.
  It may not assume the hull took the same impulse: the hull took `reaction × dt`, the belt
  integrated along `slope`. That residual is zero in steady state, corrected by the next step's
  strain, and reported. VERDICT 5's affine row would close it: a law change behind this interface.
- **The Driver** reads one `BeltReport`: sampled and solver traction of the same closed step.
  Today it reads this tick's sampled traction beside last step's solver impulses (map §10).

### Invariants

1. **One budget.** A station's claimants' springs sum to the support law integrated over the upper
   envelope of their claims, their dampers to the station's own; the engagement ramp enters once.
2. **One reading.** Every claim of a step is read at that step's start poses.
3. **One pass.** An authority tank in the solver at Close has a `BeltReport` of that step.
4. **Equal and opposite.** The held forces on movers and the asks sum to minus the hull's.
5. **The layer decides.** A collider on the run's layers is read by the narrow phase and answered
   through the solver; any other solid by the query, and by force (it can move) or ask (it cannot).
6. **Order-free.** Effects do not depend on worker count or on the order tanks were visited.

### Failures, each with one outcome

| Failure | Outcome |
|---|---|
| Ground force computed before loose claims | unrepresentable: `settle` takes them |
| A replica running a pass; a tank without its belts | unrepresentable: `Role` at spawn, `Belts` required by the tank's model |
| `SuspensionSpec` number without a job label; a `Fixture` in a shipped file; a kit whose flat-ground calibration finds no area | refused before play, naming file and field |
| A body that can move, built on a non-run layer, too light for a kit's held spring at this step (`dt²k/m + 2dt·c/m < 4`, TC; about 5.5 t for the fixture at 32 Hz, DERIVED, SUB §2) | refused before play, naming the body's data and the kit (VERDICT 7) |
| Run manifold without a law; awake tank without a report at Close; a mover asleep at Settle; a dynamic tank before its world publishes a field | a bug: panic naming the pair or tank (ADR-0011) |
| A claimant despawned between Read and Settle | a game state: its claim is dropped at Settle, named beside the skip |

### Performance a caller may rely on

Nothing of this module runs per substep. Per tank per step: one spatial query, fixed claims under
at most 48 stations a side, one join, one commit. No collider or constraint is added for ground,
so ADR-0041's measurement binds and is respected: 1.0 ms against 9.0 ms, 30 tanks (MEASURED there).

## 3. Usage

**The game.** Composition: `PhysicsPlugins` with `contact::Hook`, then
`contact::plugin::<GameWorld>`. `GameWorld` is the adapter: `ground()` is `terrain::TrackField`'s
field; `yield_to` is `construction::breakage::bounded`'s belt law (today's `bound_belts`, which
prices per construction in parallel and now returns kept fractions instead of writing the hull's
forces). The tank template builds one `BeltKit` per tank kind; spawn inserts `kit.belts(role)`.
The drivetrain adapter (what is left of `sim`) keeps intent shaping in `SimPhase::DrivingForces`,
calls `Rest::demand`, opens its step `.after(BeltStep)` from `Traction`, writes `BeltHold` at its
commit. `debris` calls `Rest::support_changed`. HUD, trace, debug and probes read `BeltReport`.

**The sandbox.** The same plugin with `SandboxWorld`: its own terrain field, `yield_to` keeping
everything. Its hull carries the same bundle, so it stops repeating the sampled pass with a waking
force call and no reactions (map §10). A live retune rebuilds the kit; its lab calls the core.

**A test.**

```rust
#[test] // Relied on by #354: a station bears its law once, whatever lies under it. Mutant: laws added, not shared.
fn a_station_bears_its_law_once() {
    let kit = BeltKit::fixture();                       // cfg(test) Fixture numbers
    for (fixed, loose) in [(slab(H), none()), (none(), slab(H)), (slab(H / 2.0), slab(H))] {
        let step = kit.read(POSE, PHASE, &flat(), &fixed).settle(&loose.claims(&kit, POSE), REST, [0.0; 2], &mut grip(), DT);
        for s in &step.stations {
            assert_close(s.spring_total(), kit.law().spring(s.envelope()));   // one budget
            assert_close(s.shares().sum(), 1.0);
        }
    }
}
```

## 4. What the implementation hides

- The belt's geometry family: one route builder gives the droop, rest and compression outlines,
  the stations and their arcs, the travel profile, one convex-hull function, the bounds.
- The fixed reading: slabs, the snapshot of solids, clipped faces, one facet plane per column
  (today's `forces::collect_column_contacts`, `world_contact`, `rubble`).
- The loose reading: a rest-face run with `CollisionMargin` at the largest reach (V7), the hook's
  admission and take-back, manifold points binned to stations by arc. An internal seam: #378's
  radial contact source replaces it without the interface moving.
- The join, one function: the upper envelope of claims over the footprint, ties broken as
  `world_contact::convex` breaks them today, the field first. The support law, the grip elements,
  rolling resistance and the reaction's linearisation sit behind it.
- The stop and the side plates: shapes, layers, the band, the faces' binding to the drivetrain.
- The deliveries (`Forces`, `Laws`, the fork seams `avian_ext::compliance` and `surface_motion`),
  the four Avian anchors, the rest verdict, the support index. Internal seams for the module's own
  tests: `read`/`settle`/`close`, `join`, `admit`.

## 5. Dependency strategy

| Dependency | Strategy |
|---|---|
| Terrain field | Port `World::Ground: TerrainOracle`. Real adapters: the game's `BlockField`, the sandbox's field, the calibration's flat rest, test planes. |
| Fixed construction's capacity | Port `World::yield_to`. Real adapters: `bounded` (game), keep-all (sandbox, tests). |
| Fixed solids, other hulls, loose pieces, the solver | Internal: Avian itself, local-substitutable, run headless in tests. One adapter, so no port. The fork patches stay as `OVERMATCH_PATCH.md` files them (compliant contact a divergence at its seam `avian_ext::compliance`); none is added. |
| Drivetrain | A caller for the step (`Traction` out, `BeltHold` in). For the substep it already sits behind `avian_ext::surface_motion::SurfaceModel` with two real adapters (drivetrain, prescribed); the module binds faces to that port and never calls it. |
| View | A caller of `BeltKit` geometry and reader of replicated `TrackDrive`. Never reads `Belts`, `Traction` or `BeltReport`, which exist on the authority only (ADR-0014, ADR-0037). Its probes of the field and of drawn pieces stay its own. |
| Driver, HUD, trace, net, debris | Callers. |

## 6. One owner per fact

| Fact (map §4) | Single owner |
|---|---|
| Station position and displacement | `Reading::settle`: one displacement profile per station, from `Datum::Droop`. The stop is the end of travel at `Datum::Compression`, a rigid limit, not a second displacement. The view's drawn displacement is the view's (ADR-0014). |
| Free-travel profile | `BeltKit::travel_at`, per side; the calibration runs on the profile the law runs; `BeltKit::sprung` is the one ground-facing test, the view's included. |
| Bump travel | `BeltKit::bump_travel`. `BeltKit::build` is the only reader of the spec. |
| Stiffness and damping per metre | `BeltKit`, per tank kind, held by each tank's `Belts`. No resource. |
| Link length | Two facts, two names: `BeltKit::station_len` (support and grip, run points included) and `RigGeom`'s shoe pitch (the material link: phase and view). `LinkRise` becomes the station's. |
| Load on a station | `Settled::stations`. A stop's impulse is reported beside it, never a share. |
| Belt speed at a contact | The drivetrain. The module reads `Traction::speed` once and hands back `slope`. |
| Contact-pair friction | One function `grip::pair(belt, claimant or ground row)`, called by Settle and by the hook, which writes it on every belt-face manifold. |
| The belt's outline | `BeltKit::outline(Datum)`. |
| What counts as support | One function of a collider's layers and its body's ability to move, used by Read, the run's layers, the stop, the plates and the hook. The view's set is the view's world. |
| Rest | The verdict at Close (`BeltHold`, no station sliding, no claimant that can move by itself), the only writer of a tank's `SleepTimer`; `Rest`, the only remover of a tank's `Sleeping`. Avian's island sleep is the mechanism: a tank and the pile under its runs share an island. |
| The drawn belt | `view`, as now, reading `BeltKit` in place of two resources and the blueprint. |

#354's rule holds by construction: one function emits normal support, it takes every claim, it
integrates the law over one envelope, and every delivery is a share of that integral. No channel
holds a spring of its own to add, and no ordering among claimants exists to get wrong.

## 7. What goes

- **Resources:** `forces::SupportLaw`, `sim::TrackGear` (its transmission half becomes the
  drivetrain's spawn-built state), the `RigGeom` resource, `sim::DriveSupports`,
  `sim::SampledSupports` (private, behind `Rest`), `init_track_gear`.
- **Components:** `TrackRise`, `LastPass`, `Loads`, `TrackContacts`, `TrackGripEffect`,
  `TrackGrip`, `RunContacts`, `TrackGripElements` (each folded into `BeltReport` or private).
- **Code:** `soft_run::{read_runs, write_runs, RunContacts::solve, outline}`, `SoftRun::link`;
  `rubble::{Push, reactions, apply_pushes, record_static_contacts}`; `contact_transfer`'s staged
  belt forces; `bounded::bound_belts` as a system and `BeltSet`; `stop_contacts::{by_owner,
  reactions, HardReaction}`; `sim::{gather_drive_supports, apply_track_forces,
  commit_track_contacts, belt_tick, feel_tick}`; `DriveKind::ContactOnly` and
  `DriveTick::contact_only`; the non-test `derive::SuspensionParams::default`;
  `track_sandbox::belt`'s pass, `refresh_envelope` and `EnvelopeLaw`.
- **Doc limits:** TC "The datum"; the stale step in `TrackRise`'s doc; TC's "one builder of the
  transmission input"; the "IMPLICIT CONTACTS" claim (map §9); "every solid has one channel".
- **ADR-0041 stays:** ground and fixed structure outside the solver at a fixed station count; the
  stop for walls and steps; loose pieces answered through the solver's compliant contact; the
  layer as the boundary; one support law; one drivetrain reader; rest; the admitted limit of a
  support that moves by itself. **Replaced:** "three channels" becomes one suspension with three
  deliveries; the rest-face datum and the datum difference as a named property. **Added:** the
  three instants and what is frozen at each.

## 8. Test surface

At the pure core, on generic fixtures, class invariants only: one budget for any set of claims;
equal lift for one shape fixed, loose and half each (shoe-wide); equal and opposite; order-free
under permuted claims and tanks; a kit at its rest pose on flat ground carries its weight; a side
touch at zero true overlap takes nothing (REVIEW 1).

Through the shipped plugin, headless: every awake authority tank has a report for every step, the
step that wakes it included; every run manifold of an awake tank holds a law that is a share; a
tank at rest sleeps with its pile and each wake cause wakes it; tank plus mover momentum is
conserved across a step; the composition's mutators are ordered against `BeltStep`.

These replace: `soft_run`'s tests of `solve`; `forces` and `rubble` tests that reach `contact_side`
past the new seam (those stating the law move to the core, the rest go); `sim` tests of `LastPass`
and the wake step; the scorecard's reads of `TrackRise`, `BeltFace`, `SoftRun`, `HardReaction` and
the name string in `assert_simulation_mutators_are_ordered`; `contact_census`'s `SoftRun::fixture`.

## 9. Server cost

| | Today | This design |
|---|---|---|
| Per tank per step | gather, sampled pass, commit in `FixedUpdate`; `read_runs` and `write_runs` in the solver; `by_owner` next tick | the same arithmetic at Read, Settle and Close; `read_runs` and `solve` fold into the join; `by_owner` folds into Close |
| Per substep | drivetrain prepare and collect; solver rows | unchanged |
| New | | the run's look distance: bounds across a shoe 0.726 → 1.071 m, 1.48× (DERIVED, REVIEW 6); admission per run pair; a larger reach against frozen piles (REVIEW 6) |
| Gone | | the contact-only drivetrain path; the separate law pass; pushes |

References: the belt stage for 30 tanks is 0.51 ms at 48 stations (MEASURED 2026-11-08, TC
"Resolution", local); the driving bracket is 70–120 µs per tank per tick (MEASURED, cited in SUB
§1). Parallel: Read, Settle's compute and Close by tank; `yield_to` by construction owner inside
its adapter. Ordered: the commit, for three named dependencies: a mover or a construction shared
by two tanks, and the one `Laws` store. The hosted cost is still decided outside this module, by
how many pieces stay awake (38.2 µs each, MEASURED, cited in REVIEW 6).

## 10. Migration

1. **The pass moves (first slice).** `track::contact` with `plugin`, `BeltStep`, Read, Settle,
   Close, the ordered commit with `yield_to`, movers on held forces, `BeltReport`, `Rest`. No law
   changes: the run keeps its rest-face datum and its law, called from Settle. Deleted with it:
   `ContactOnly`, the stale step, pushes, staged forces, the `FixedUpdate` pass. One comparison.
2. **One displacement (#354).** Reach per station from the travel profile; the look distance, the
   admission and take-back; the join; laws as shares. Deletes `RunContacts::solve` and TC's datum
   limit. The owner drives it; REVIEW's observations apply unchanged.
3. **One account.** The Driver's ledger reads `BeltReport`; friction through `grip::pair`.
4. **One kit.** `BeltKit` owns geometry and law per tank kind; the three resources and the view's
   bypass go; `SuspensionSpec` takes job labels.

Can "the belts reach loose pieces from the droop envelope" land early? As slice 2, directly after
slice 1, and there it is final. Not before slice 1: without Settle behind the narrow phase the
reach has two deliveries, the stitch or a second spring over the ground's, and this design is
the removal of both.

## 11. Trade-offs

- **Leverage is high** where the defect was: one budget across kinds of support, one reading
  instant, one report. Three orderings callers had to know (pass before narrow phase, laws at
  solver start, impulses read next tick) become none.
- **Leverage is thin** at the stop and the plates: the module owns them, but they stay Avian's
  rigid contacts with the hook's filters. Thin also for the kit, which mostly moves facts.
- **Not solved, named.** The cap law stays a `StandIn` outside the budget, the one law the module
  writes that is not a share (#378). A loose claim covers the station's whole width, because a
  manifold carries none: a `Resolution` of the loose reading, and REVIEW's case (f) keeps its size.
- **What the constraint cost.** The module sits inside Avian's solver set and must know four
  engine anchors. Readers in `FixedUpdate` see the last closed step, so the Driver feels sampled
  traction one step later than today. The sandbox mounts the whole plugin. Slice 1 moves results
  with no law change (the damper reads velocity after the tick's impulses; movers take force, not
  impulse). The belt residual of a held force is reported, not removed.
- **Engine facts read.** V1 step sets chain First, BroadPhase, NarrowPhase, Solver, Sleeping
  (`schedule/mod.rs`). V2 solver sets chain PrepareSolverBodies … PreSubstep, Substep, PostSubstep
  (`dynamics/solver/schedule.rs`). V3 pending accelerations are scaled into increments in
  `PreSubstep` and applied each substep (`dynamics/integrator/mod.rs`). V4 contact status changes
  drain at First and at the solver's start and queue island wakes (`dynamics/solver/plugin.rs`).
  V5 solver bodies copy velocities in `PrepareSolverBodies`. V6 bounds refit in the broad phase
  and after `StoreContactImpulses`. V7 the margin widens bounds and contact distance and is added
  to each point's penetration. V8 the fork panics if solver membership changes mid-substeps.
- **Could not check.** Anything by running. To verify: that a wake queued between First and
  BroadPhase returns the island's pairs to that step's narrow phase; the sync point between the
  solver-start wake and Settle (relied on today by `soft_run`); that `bounded`'s belt law reshapes
  into `yield_to` with its `Pressed` records intact; the Driver's ledger on a closed-step report;
  what a replica's faces meet on a client (map §11); the hosted price of the pass inside the
  solver set; `children!` with eight child bundles; whether the trace needs `TrackGripElements`.
