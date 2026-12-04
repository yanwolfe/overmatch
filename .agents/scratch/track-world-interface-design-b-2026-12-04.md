# Track-world interface, design B: the suspension owns the links, the world answers through ports (2026-12-04)

Subject: the game's track model: how a tank's belts bear on ground, standing construction, loose building
pieces and other hulls. Game state only; a paper design, nothing built or run. "The map" is
`.agents/scratch/track-world-interface-map-2026-12-04.md`; TC is `.agents/docs/design/track-model/track-contact.md`;
SUB is `.agents/scratch/belt-law-per-substep-design-2026-12-01.md`. Engine facts were read in
`vendor/avian3d-0.8.0-overmatch`; what was not is marked **to verify**. Fixture numbers give scale only.

Words. A **link** is the suspension's one unit of belt: the glossary's contact station, a `Resolution` count
round the loop (48 a side, MEASURED `forces::CONTACT_RESOLUTION`), carried with belt phase. A **shoe** is the
drawn plate (`RigGeom.pitch`). A link's **band** is the space its outer face can occupy, from the droop
envelope in to the compression wrap.

## 1. The answer

`track::suspension` is one module that owns every belt link: where it hangs, how far it travels, its spring,
and what it rests on this step. Before the step it looks at the ground and the standing things under each
link. Inside the step the physics engine's pairing pass asks the same question of the things that can be
pushed (loose pieces, other hulls), through the suspension's own reader. Then, once, each link is lifted to
the highest thing under it; that one displacement gives one load from one spring; and the load is shared
among what the link rests on: as a plain force on the hull where the thing cannot move, as a soft solver
contact where it can. Nothing under a link is a second spring, so nothing is subtracted afterwards.

The interface: build a `Suspension` from a tank's data; `spawn` it on a hull with a `Drive`; add
`suspension::plugin`; publish the ground (`TerrainOracle`); read `Footing`.

A caller no longer knows: the three datums and seven outlines; which layer meets which collider; the
collision hook, the compliant laws, the surface binding and the fork seams behind them; when a force is
applied and to what; how a reaction reaches construction; the per-substep systems (the sandbox keeps its own
copies today); the global law resource; what "at rest" needs.

**Seams.** A seam is placed only where two adapters exist:

| Seam | Where | Adapters | Verdict |
|---|---|---|---|
| Ground: what the terrain is made of | external port, `TerrainOracle` | `BlockField` (play), `envelope::FlatRest` (calibration); the depth half also `view::Sunk`, `HullField` | kept as it is |
| Drive: who owns the belts' momentum | external port, `Drive` | the game's tank drivetrain, the sandbox's rig; a held-belt fixture in tests | new; folds the six duplicated substep systems |
| Delivery: how a link's load reaches the world | internal | `Applied` (outside the solver), `Solved` (compliant solver contact) | real: the two halves of today's code |
| Reading: what stands under a link | internal | `Field` (probe the oracle), `Convex` (clip a collider's shape) | real: `world_contact::{terrain, convex}` today |
| Callers | the module's interface | `track::sim` (game), `track_sandbox` | real |

Refused: a seam per kind of solid (fixed, loose and hull are one reader; they differ in delivery, which the
layer decides); an impulse delivery (its only users are dynamic bodies behind the sampled support, the hulls
and a launched turret per `track::rubble`'s module doc; it is the explicit form of the reaction the solver
gives, and it goes in slice 2); a port to the solver (one adapter, the vendored Avian, reached through
`avian_ext`); a port to construction's load reading (one adapter, `contact_transfer`); a view port (the view
reads immutable geometry, section 5).

## 2. Interface

```rust
// track::suspension: everything a caller names.
#[derive(Component, Clone)] pub struct Suspension(Arc<Gear>);   // links, bands, law, faces: private, immutable
impl Suspension {
    // Once per tank kind, in its template: calibrates k' and c' on `FlatRest` from the data.
    pub fn build(rig: &RigGeom, data: &SuspensionData, mass_kg: f32) -> Result<Self, GearError>;
    // The one constructor of a tracked hull. Authority: band, stop, side faces, `Footing`, grip elements.
    // Replica: stop and side faces only.
    pub fn spawn<D: Drive>(&self, commands: &mut Commands, body: Entity, role: Role, drive: D);
    pub fn band(&self, side: Side) -> &Band;                // outline(Datum), reach, bump, link length
}
pub enum Datum { Droop, Rest, Bump }                        // one outline at three displacements

#[derive(Component)] pub struct Footing { /* rewritten each step its tank is resolved */ }
impl Footing {
    pub fn links(&self, side: Side) -> &[LinkFooting];      // displacement, load, shares, point, normal, slip
    pub fn applied(&self, side: Side) -> Traction;          // this step: reaction, slope, grip budget, reserve
    pub fn solved(&self, side: Side) -> Option<Delivered>;  // last step: friction the solver delivered
    pub fn carriers(&self) -> &[Entity];                    // fixed colliders that bear a link
}

pub trait Drive: Component {                                // port: the belts' mechanical owner
    type Surface: SurfaceModel;                             // avian_ext::surface_motion's trait
    fn belts(&self) -> [Belt; 2];                                  // speed and phase at the step's start
    fn begin(&mut self, footing: &Footing, hull: &Hull, dt: f32);  // this step's orders and state
    fn surface(&mut self, h: f32) -> Self::Surface;                // each substep, lent to the solver
    fn settle(&mut self, exchanged: Self::Surface, h: f32);        // each substep, after relax
    fn end(&mut self) -> Held;                                     // commit; did both belts hold
}
pub fn plugin<D: Drive>(app: &mut App);                     // reads Res<TrackField>, the ground port
#[derive(SystemSet)] pub enum SuspensionSet { Read, Commit }
```

Three entry points (`build`, `spawn`, `plugin`), one read (`Footing`), one port to implement (`Drive`), one
to publish (`TrackField`), two sets to order against. `SuspensionData` is `spec::SuspensionSpec::params()`
with `engage` added, so the spec has one conversion seam again.

**Invariants.**
1. Readers report depths and widths, never forces, each depth from `Datum::Droop` along the link's outward
   normal; no reader takes a datum. The field's depth under a link is its quadrature mean across the width
   (on a facet plane, the depth at the centre line); a solid's is its top's deepest point under the footprint.
2. Only `resolve` computes a link's displacement: the deepest reading under it, held within the band. Only
   `law(x, closing)` turns it into a `Budget` (load, tangent stiffness, damping), through the engage ramp.
   The budget is the plate's: it does not scale with the width a support covers.
3. `Budget::split` is the only constructor of a load. It shares the budget among the link's readings by
   depth times the width on which each is the upper surface, whatever their delivery. The loads sum to the
   budget and move continuously as supports rise and fall.
4. Every solid collider has exactly one delivery: `Solved` if its layers meet the band's, else `Applied`.
   The band's mask is the one statement of that; nothing asks what a body is.
5. A link draws only on what is under it: the reader emits contacts along link normals. Beside a shoe the
   steel is the stop's and the side faces', rigid, as today.
6. Nothing a link reaches goes unanswered: every reading with depth draws its share from the step it is
   read, and the stop and side faces answer whatever they touch.
7. All of it is built at spawn from data (ADR-0014) and none of it crosses the wire (ADR-0037).

**When each thing runs** (32 Hz, six substeps: MEASURED, the map's tick table).

| When | What | Why there |
|---|---|---|
| `FixedUpdate`, `SuspensionSet::Read`, parallel by tank | Gather fixed solids near each awake authority hull; read the field and those solids under every link into `Readings`: depths and widths, no force | The spatial query stays outside the step: Avian optimises its collider trees between `BroadPhaseSystems::Last` and `SolverSystems::Finalize` (`collider_tree/mod.rs`; what a query reads in that window is **to verify**). The hook needs this tick's edge readings |
| Narrow phase, parallel by pair | The contact source answers each band pair with the `Convex` reader's contacts. `modify_contacts`: side-face admission, pair friction | The solver bears only what the narrow phase paired; islands, matching and sleep follow from the pair |
| Solver start, after Avian's solver-start wake: `Resolve`, parallel by tank | Band manifolds to readings; `resolve`; grip elements advance once; hull force through `Forces::non_waking`; `Drive::begin` | The first moment both readings exist, for one pose. A force set here acts over this step: accumulated accelerations become increments in `IntegrationSystems::UpdateVelocityIncrements`, inside `SolverSystems::PreSubstep` (`dynamics/integrator/mod.rs`) |
| Then `SuspensionSet::Commit`, serial, ascending tank entity | Stage reactions on fixed construction (`ContactTransfers::stage`); write `compliance::Laws` | Effects between owners, in a declared order. `bound_belts` moves from `FixedPostUpdate` to after it and before `bound_contacts`; `contact_transfer::keep` clears the stage in `PreSubstep` |
| Each substep | `Drive::surface` after `IntegrationSystems::Velocity` and before `WarmStart`; `Drive::settle` after `Relax` | Today's slots, owned once |
| `SolverSystems::PostSubstep` | `Drive::end`; the rest verdict restarts `SleepTimer` | Today's slot |

The `Applied` load is evaluated once a step and held over its substeps: a `Resolution` (the step), named as
SUB's verdict asked. SUB is not taken: the narrow phase runs once a step, so a `Solved` reading exists once
a step, and a law evaluated more often than its readings brings back two clocks.

`Readings` persist while a tank sleeps, since its pose does not change. A tank woken inside a step resolves
on them, so no step runs without its `Applied` support or without a begun drive: `DriveTick::contact_only`
and `DriveKind::ContactOnly` go.

**Failure modes.**

| Failure | Outcome |
|---|---|
| Free travel, bump travel, engage, ride frequency or link count that gives no band or no law; an unlabelled suspension number | Refused before play: `GearError` names the tank file and field; the load gate stops in every build. `MIN_ENVELOPE_TRAVEL`'s floor goes |
| A tracked hull without `Footing` or a `Drive` | Unrepresentable: `spawn` is the one constructor and inserts them together |
| A solid neither delivery reads | Unrepresentable: `Applied` reads the complement of the band's mask |
| A collider under a band that the `Convex` reader cannot read | Refused when the collider is inserted (today's `world_contact::admission`), naming it |
| A band pair reaching the solver with no law; a tracked hull with no field published | A bug: panics, naming the pair or the tank (ADR-0011) |
| A tank woken inside a step | A game state: it resolves on the `Readings` it slept with |

**Performance a caller may rely on.** `Applied` work per tank grows with links times columns plus nearby
fixed solids, never with loose pieces. `Solved` work grows with band pairs in reach. Nothing of the
suspension runs per substep but the `Drive` exchange. A sleeping tank is not read or resolved.

## 3. Usage

**The game.** `track::sim` keeps the wake on drive demand, the damage-model gate on the axes, `TrackDrive`
and its replication, and schedules none of the contact. Debris reads `Footing::carriers`; HUD, battle, trace
and debug read `Footing`.

```rust
// tank::template, once per tank kind; tank::spawn, per hull:
let suspension = Suspension::build(&rig, &spec.track.suspension.data(), mass_kg)?;
suspension.spawn(&mut commands, body, role, TankDrive::new(&drive_gear));
// track::sim:
app.add_plugins(suspension::plugin::<TankDrive>);
app.configure_sets(FixedUpdate, SuspensionSet::Read.in_set(SimPhase::DrivingForces));
impl Drive for TankDrive { /* drive target, the Driver's feel, DriveTick: today's code */ }
// construction::breakage: bound_belts.after(SuspensionSet::Commit).before(bound_contacts)
```

**The sandbox** adds `suspension::plugin::<RigDrive>` (`RigDrive` wraps the rig's transmission). Its viz
and touch list read `Footing::links`; a retune builds a `Suspension` from the panel's data and spawns again.

**One test.** Invariant: one datum and one displacement, whatever a support is built as (#354's rule, relied
on by every drive over pieces). It mounts the shipped plugin.

```rust
#[test] fn a_slab_lifts_the_hull_by_its_height_whatever_it_is_built_as() {
    let rise = [Slab::FieldBlock, Slab::FixedCollider, Slab::LoosePiece].map(|slab| {
        let mut app = fixture_app(suspension::plugin::<HeldBelts>);
        let hull = spawn_fixture_hull(&mut app, &fixture_suspension());
        slab.spawn_under_both_belts(&mut app, HEIGHT);
        settled_height(&mut app, hull)
    });
    assert_all_within(rise, law_allowance());   // derived from k', c' and the step; not pinned
}
```

## 4. What the implementation hides

- **Links.** `Gear` holds, per side, the link chain: rest face, outward normal, reach (the travel profile at
  the link), bump, length. `outline(Datum)` and one convex-hull function cut every shape.
- **Two readers, one question.** `Field` probes the oracle from the droop envelope (today's
  `world_contact::terrain` and `ColumnOracle`). `Convex` clips a collider's shape against a link's slab
  (today's `world_contact::convex` and `rubble::Slab`): fixed solids in `Read`, pushable solids by the same
  function in the narrow phase's pair loop.
- **The band.** The solver collider per side is the band's own solid: the droop-envelope outline across the
  shoe, where today's run is the rest face. Its faces are the datum, so a contact's penetration is a depth
  with no reach arithmetic, no `CollisionMargin` and no admission ring.
- **The contact source.** Parry answers a convex pair with one normal, the least way out; under a shoe's
  edge that normal turns sideways (#378, and the 2026-11-14 build). The suspension answers band pairs
  itself, along link normals, at most four points a face (Avian prunes a manifold to four and skips matching
  past four manifolds a pair; read in `narrow_phase/system_param.rs`). This needs the fork's contact-source
  hook in the form its own draft prefers (`upstream/avian-contact-source.md`): a `CollisionHooks` method
  that reads the ECS, where today it is a function of two shapes. The hooks are in scope at the call site
  (read there); `avian_ext::solid_ground` moves with it. The reshaped hook is **to verify** by building it.
- **`resolve` and the split** (invariants 2 and 3). Readings are compared and shared, never summed; the
  upper-surface widths come from today's envelope partition (`convex::patches`), now over pushable solids
  too. `Applied` holds its shares for the step at their patches, runs the grip-element law on them, and
  stages the whole opposite reaction on fixed construction. `Solved` writes one `ContactCompliance` per
  manifold (stiffness, damping and rest offset that reproduce its share at the step's start;
  `soft_run::shared` is its seed) and binds the face to the belt.
- **Faces.** Stop, side faces and band are one family of belt faces under one hook: normal admission, the
  side faces' vacated band read from this tick's `Readings`, the stale-band wake.
- **Rest.** One function: no drive demand, the `Applied` grip holding without slip, `Drive::end` held. It
  lets Avian's sleep timer run, and Avian sleeps the island, pile included. Wakes come from outside it.

## 5. Dependency strategy

| Dependency | Category | Strategy |
|---|---|---|
| Terrain field | port with real adapters | `TerrainOracle`, published as `TrackField`. Tests build a `BlockField`; calibration uses `FlatRest` |
| Fixed solids (standing construction, map solids) | in-process | Read by `Convex` from a tick snapshot; the reaction is staged in `contact_transfer`, which construction prices. No port: one adapter |
| Loose pieces, other hulls | in-process, through the solver | `Convex` in the pair loop; compliant contact; reaction, island and sleep are Avian's |
| The solver | local-substitutable | The vendored Avian runs in tests as it ships. Fork seams stay in `avian_ext` (`compliance`, `surface_motion`, the contact source); no port |
| Drivetrain | port with real adapters | `Drive`. The module calls it; callers schedule nothing. On a replica only `surface` is called, and the game's drive answers with its streamed speeds (`surface_motion::Prescribed`) |
| The view | a caller of geometry | Reads `Suspension::band` (reach, bump, outlines) and replicated `TrackDrive`, and probes its own `DepthOracle`s (the sunk field, drawn pieces). It reads no displacement: `Footing` exists on the authority only |
| Game and sandbox | callers | Each implements `Drive` and adds the plugin |

## 6. One owner per fact

| Fact (map, section 4) | Single owner |
|---|---|
| Link position / displacement | `suspension::resolve`. Readers supply depths from one datum; the band's penetration is that depth by the collider's shape. The view's drawn lift is the view's own, bounded by `Band` |
| Free-travel profile | `Gear::reach`, per side, built once; calibration, law, band shape and view read it. The max-over-sides fork in `envelope::calibrate` and the view's own ground-facing threshold go (slice 4) |
| Bump travel | `Gear::bump`, from `SuspensionData`; the view reads `Band`, never the spec |
| Stiffness and damping per metre | `Gear::law`, per tank kind, on the entity. No resource, no second writer |
| Link length | `Gear::link_len`, belt length over the link count. The shoe pitch is `RigGeom.pitch` and belongs to the drawn chain |
| Load on a link | `resolve`'s `Budget`; `Footing` reports it; `Drive` and the Driver read `Footing` |
| Belt surface speed at a contact | The `Drive` port: `belts()` at the step's start for `Applied` shares (the reaction slope carries it through the substeps), `surface()` each substep for solver contacts. One state behind both |
| Contact-pair friction | One function of the reading's surface: the field's ground row, or the pair of substances for a collider. `Applied` takes capacity from it; the hook writes it into band, stop and side-face manifolds |
| Belt's hull-local outline | `Gear::outline(side, Datum)` |
| Which bodies count as support | Invariant 4: one predicate on layers, beside the band's mask |
| The rest judgement | `suspension::rest`, one function, one writer of `SleepTimer` |
| The drawn belt's shape | The view chain, as today |

**#354's rule by construction.** The datum: both readers measure from `Datum::Droop`, and the band's faces
are it, so a tank carried on pieces alone rides where it rides on ground. One displacement: `resolve` is its
only author, for whatever is under the link. One budget: adapters receive shares and never price a depth,
and one split serves both deliveries, so no order stands between them. The cap law has no contact to act on.

## 7. What goes

- **Modules folded into `track::suspension`:** `soft_run`, `bump_stop`, `stop_contacts`, `rubble`,
  `world_contact` (with `convex`, `terrain`, `admission`), `envelope`, and the support half of `forces`
  (`contact_side`, `SideInput`, `ForceParams`, `TravelField`, `SideReport`, `ForceApp`,
  `collect_column_contacts`, `support_load`). The grip-element law stays, called by `Applied`.
- **Types and resources deleted:** `forces::SupportLaw`; `sim::TrackGear`'s contact half and the resource
  form of `rig_geom::RigGeom` (one tank's numbers in a global, ADR-0034); `sim::TrackRise` and
  `forces::LinkRise` (now `Readings`); `sim::TrackContacts`, the contact part of `LastPass`,
  `SampledSupports`, `DriveSupports` (now `Footing`); `soft_run::{SoftRun, RunContacts, Face::Cap, facing,
  outline}`; `rig_geom::hard_stop_polyline` and the second convex hull; `rubble::{Push, reactions,
  apply_pushes}`; `sim::{belt_tick, belt_reactions, feel_tick, gather_drive_supports, apply_track_forces,
  commit_track_contacts, prepare_surface_speeds, collect_surface_speeds}`; `DriveTick::contact_only`; in the
  sandbox `apply_belt_support_field`, its three substep systems, `calibrate_envelope`, `EnvelopeLaw`,
  `force_params`; `derive::SuspensionParams::default` (fixture numbers in shipped code).
- **Doc limits that end** (TC): the datum; partial coverage; no engagement ramp in the compliant contact;
  the cap law; one face per piece, for band contacts; the light-recipient stability bound of the explicit
  reaction. From ADR-0041: that a tank on a support that can move never rests.
- **ADR-0041.** Stays: ground is sampled outside the solver; the stop takes walls and steps; loose pieces
  take their reaction through the solver by the compliant contact; a tank at rest sleeps with what carries
  it; the layer a collider was built on decides its support; one support law; one drivetrain reader.
  Replaced: "three channels" (one suspension, two deliveries, one stop); the run as "a convex collider of
  the rest belt's outer face" (the band at the droop envelope, read by the suspension); the partial-coverage
  and datum differences as named properties (they end); the 2026-11-14 amendment's datum sentence. Extended:
  "a shoe is a rigid plate" holds for every solid. The ADR is rewritten after slice 4, its effects seen.

## 8. Test surface

Tests at the interface, each through the shipped plugin on generic fixtures; class invariants only.

| Test | Invariant a mutant breaks | Replaces |
|---|---|---|
| The slab test of section 3 | One datum and one displacement: a mutant datum or an added spring changes one of three rises | `soft_run`'s tests that feed laws directly, `a_cap_contact_carries_one_links_law_outside_the_links`, the rest-datum tests |
| A link's support equals its law at the deepest thing under it, for field, fixed and loose in any mix | One budget: additive deliveries exceed it | `forces` support tests on `contact_side`; `rubble` stacking tests |
| A piece in the band below the rest face bears; one outside the envelope or beside the footprint takes nothing from a link | Reach, and invariant 5 | the scorecard's `risen_past` and `bears_in_band`, which reach `TrackRise` and `BeltFace` |
| Tank and loose piece keep their summed momentum over a step; a fixed solid's staged force equals the share it bore | Reactions are whole | `rubble` reaction tests |
| Traction on the hull equals what `Drive` was handed, for both deliveries | One drivetrain reader | `stop_contacts::reactions` tests; `hard_reactions` in the scorecard |
| A tank and its pile sleep together and wake on demand; a tank woken inside a step is supported in it | Rest | the `sim` rest tests that read `LastPass` |
| Two fixture suspensions with different data in one world each ride at their own height | No global law | none exists |
| Worker order changes no result | Ordered effects | `assert_simulation_mutators_are_ordered`, which names a system by string, names `SuspensionSet` |

Tests past the interface that go with their subjects: `construction::breakage::tests` and
`net::contact_census` reaching `run_layers()` and `SoftRun::fixture()`; `tank::template`'s test reaching
`RigGeom::build`. Reader arithmetic (clipping, probes) keeps its tests behind the internal reading seam.

## 9. Server cost

- **Per tank per tick, `Applied`:** today's read, split in time only: 0.51 ms for 30 tanks at 48 links
  (MEASURED, TC "Resolution", local). Ground stays outside the solver, so ADR-0041's 9.0 ms against 1.0 ms
  (MEASURED there) still binds and is honoured. `resolve` adds one pass of arithmetic over the links.
- **`Solved`:** per band pair in reach, the `Convex` clip replaces parry's convex query; it is not added to
  it. Its price per pair is not measured. Laws are written as today.
- **Pairs:** the band's bounds reach one free travel lower than the run's (0.173 m on the fixture, MEASURED,
  TC "The datum"), downward only. Pieces found there are ones the law must read. A frozen pile's thaw reach
  grows with those bounds (`debris::freeze`); counted before and after in slice 4.
- **Per substep:** nothing new. **Parallel:** `Read` and `Resolve` by tank, the reader by pair.
  **Ordered:** `Commit` by ascending tank entity, then construction's bound. The serial part is one `Laws`
  insert per band manifold and one stage per fixed patch; its named dependency is those two shared stores.

## 10. Migration

Each slice is final where it lands; none writes code a later slice rewrites.

1. **The suspension owns the links** (claims no behaviour change). `Suspension::build` in the tank template;
   `Gear` owns reach, bump, law, link length and `outline(Datum)`; `SupportLaw`, `TrackGear`'s contact half,
   `EnvelopeLaw`, the second hull and the fixture `Default` go; view and sandbox read `Band`. The
   calibration's max-over-sides fork is logged and left. **First slice.**
2. **Pushable bodies are solved.** The run's mask gains the hulls' layer; `Push`, `reactions`,
   `apply_pushes`, the moving-support term of the rest verdict and ADR-0041's admitted limit go; `Applied`
   has no dynamic recipient left. Observation: until slice 4 a hull under a belt carries #354's datum.
3. **One pass, behind the `Drive` port** (timing moves, the law does not). `Read` keeps its place; force,
   grip advance, staging and the drive's start move to the solver's start; `Drive` replaces the substep
   systems in game and sandbox; `bound_belts` moves after `Commit`; `ContactOnly` goes. Observations: the
   pass sees the tick's recoil impulse; the wake step is supported.
4. **One displacement** (#354; the slice a player feels). The contact source takes its hook form; the band
   replaces the run; `resolve` and the split serve both deliveries; `soft_run`, the cap law and the travel
   floor go. Its first commit restores #354's measuring drive and runs it before, as an observation.

**Can the reach land early?** No, and it should not be made to. A reach without `resolve` is a second spring
under every ground-held link (the 2026-11-14 build) or the stitch's subtraction. A `resolve` without the
reach steps a hanging link to its whole static load at first touch (10.1 kN per 0.130 m shoe on the fixture,
DERIVED in the review from k' and the free travel). They are one slice, the fourth; slices 1 to 3 make it small.

## 11. Trade-offs

- **Leverage is high** for the two callers (the sandbox loses its copy of the adapter), for tests (three
  kinds of support through one fixture), and for locality: datum, reach, law, split and outline each change
  in one place. **It is thin** at `Drive`: five methods mirror today's schedule slots, so the port is as
  wide as the solver's substep contract. `Footing` is a wide read: trace, HUD, debris and the Driver each
  want a different part of it.
- **What the constraint cost.** Ports want the suspension to ask and the world to answer, and the narrow
  phase answers convex pairs in its own terms. Keeping one reader meant taking the pair query for band
  pairs, which reshapes a fork hook (31 of the fork's 1270 lines, MEASURED, the vendored
  `OVERMATCH_PATCH.md`) toward the form its upstream draft prefers: a divergence at its existing seam, not a
  new patch. A design that accepts parry's manifold needs no fork change and keeps #378. The constraint also
  keeps two deliveries where a single one would be simpler to state.
- **Law moves that follow from one resolve**, to be judged by eye: a fixed kerb under one shoe edge lifts
  its whole link, where today it adds its covered share (an edge column is 1/6, MEASURED
  `rig_geom::EDGE_COLUMN_SHARE`); ground beside a piece under the same link keeps a share, not its whole
  spring; a piece under a shoe's edge lifts the link, with no cap spring; heaps ride a free travel higher.
- **Named limits kept.** A reading well below the link's face still draws its share: the plate does not tip,
  today's rule among pieces, now for everything. A step that lives in the field is read as a mean across the
  width, the same step built as a solid by its top. The shares are fixed for a step. No rolling resistance
  acts on a `Solved` share. Four points a manifold, as TC states.
- **Could not check.** The `Convex` clip's price per pair in the pair loop, against parry's. The reshaped
  contact-source hook, unbuilt, and where its per-pair widths are kept. That a compliant point starting cold
  (pairs past four manifolds, a hull across a wrap) is harmless. What a spatial query reads while Avian
  optimises its trees, which is why `Read` stays in `FixedUpdate`. That the wake's commands land before the
  `Resolve` slot (`soft_run` reads there today). Everything built on the hulls' layer before slice 2 widens
  the mask, and that colliders of one body never pair. Whether the band's outline is convex for every
  running gear (the run's hull has that limit today). `bound_belts` after its move, with its waking `Forces`.
