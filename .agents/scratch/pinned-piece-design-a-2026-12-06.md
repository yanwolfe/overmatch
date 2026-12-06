# Pinned piece, design A: the law carries it (2026-12-06)

Subject: the game's track model, how a tank's belts bear on loose building pieces (rubble); game
state only. One of three paper designs: nothing built or run. REPORT is the slice 2 report
(`track-contact-slice-2-2026-12-05.md`, its cited files on the slice 2 lane branch), AUDIT
`slice2-premise-audit-2026-12-05.md`, DESIGN `track-contact-build-design-2026-12-04.md`, E3
`hosted-e3-slice1-2026-12-05.md`, all in `.agents/scratch/`. Vendor paths are under
`vendor/avian3d-0.8.0-overmatch/src/`. Every number is MEASURED, DERIVED or READ, source named.

**Decision.** A piece whose rests hold what a station presses it with is ground to that station: the
support law carries the station's whole contact force through it to what holds it, and the solver
keeps the piece's weight and motion. A piece whose rests cannot hold it meets the shoe in the solver.
Nothing new in `vendor/`; the soft run's spring law and slice 2's solved share go.

## 1. The law, and the missing truth

At Settle the support law judges each *claimed* piece (one the run bears on under a station) from its
own contacts this step. Its *rests* are its manifolds with other bodies, one patch each, with their
normal, friction (data) and stiffness (`contact_law`'s contactors: both sides' moduli and curvature,
linearised at the even share). The station's force on it, support along the struck normal and the
grip law's shear, both as on fixed matter, is shared over the rests as on a rigid body on elastic
rests, under the active set of the construction's own rest law (READ, `construction/fracture/parts.rs`):
a rest in tension opens and one past Coulomb slips carrying μN. Bodies are taken top-down; each share
loads the body behind its rest, down to a *chain end*: rigid matter (terrain, any static body),
standing construction (an `Ask`), or a body a track's support law bears this step (a `Push`). A rest
on a body nothing holds opens. The piece is **held** if its rests carry support and shear: the law
reads its top as ground and carries both through it. It is **dragged** if they carry the support but
all slip under the shear: the law carries the support and the rests' sliding friction through it, and
the solver drags it with the belt. It is **free** if it can move against the support (it tips, slides
out or rests on nothing held): the solver meets it at the shoe's face, placed where the station stands
on everything else. A held or dragged piece is a *spacer*: the law's forces on its top and rests
cancel in force and moment, so the solver carries its weight and motion, never the station's load.

**The missing truth.** Matter between a shoe and what holds it is far stiffer than the suspension and
passes the load on: a brick under the station's 12.4 kN (MEASURED, REPORT §10) compresses 3.4 µm
(DERIVED: E 8.6 GPa, READ `materials.ron`; 0.12 × 0.25 m face, 0.07 m thick). The solver says
otherwise: a contact holds a point at `m_eff·ω²`, set by the piece's own mass, 110 to 152 kN/m for
the brick (READ, AUDIT §1), so it sinks 57.9 mm and stores the load (MEASURED, REPORT §10). Whether
matter can move along a push is a fact of its contacts this step (DESIGN D4's question, one level
down), not of its kind or mass. Two corollaries: Coulomb's bound on each face is μ times the load
through it, so the face with less μN slips; and matter that can get away is moved by the shoe's
motion, not by the suspension's stored force. Behind the last stands the shoe's own inertia
(unsprung mass); the game's stations are massless, so the design names it and does not model it.

## 2. Where it lives

- `src/track/contact/pinned.rs` (new): rests, the walk, verdicts, chain ends, presses.
- `src/track/contact.rs`: Settle walks before `settle_tank`; `commit` takes the walk's asks and
  pushes; `Supports` records held and dragged pieces, so `Rest::support_changed` wakes a resting tank.
- `contact/forces.rs`: the envelope (the slice 2 lane branch's `join`, its Applied part) takes held
  and dragged tops; a dragged piece's shear is its rests' sliding friction. `contact/soft_run.rs`
  keeps the run's shape, layers and `BeltFace`; a manifold's law is `Inert` (held, dragged) or `Shift`.
- `src/avian_ext/compliance.rs`: `Law::{Inert, Shift(m)}`, `Shift` moving `initial_separation` by the
  station's deflection under Avian's own softness. `surface_motion.rs`: a dragged piece's run points
  take their Coulomb budget from the law (`solve` reads `friction * normal_part.impulse` today, READ).
- `construction/fracture/parts.rs`, `debris/crumble.rs`: a press verdict beside `Assessment::landing`,
  its crack work paid by the dead load; crumble reads presses as it reads landings.

```rust
pub(crate) struct Rest { other: Entity, holder: Holder, points: Range<usize>, normal: Dir3, mu: f32, stiffness: f32 }
pub(crate) enum Holder { Rigid, Standing { structure: Entity }, TrackLaw, Rests, Nothing }
pub(crate) enum Verdict { Held, Dragged { slide: Dir3 }, Free }
pub(crate) struct Carried { piece: Entity, verdict: Verdict, top: Patch, shares: Range<usize> }
pub(crate) struct Walk { carried: Vec<Carried>, shares: Vec<Share>, asks: Vec<Ask>, pushes: Vec<Push>, presses: Vec<Press> }
/// One tank, or the tanks whose claims share a body. Reads this step's manifolds, awake and asleep.
pub(crate) fn walk(claims: &[Claim], graph: &ContactGraph, bodies: &RubbleBodies) -> Walk;
```

Invariants, each an assert or `expect` in every build (ADR-0011): a spacer's net force and moment
from the law lie within the split's tolerance; every share ends at one chain end, and the chain ends
take the opposite of what the hull takes; a verdict reads rests' geometry, friction and stiffness and
how each other body is held, never a mass or a kind; rests only go stick, slip, open, so the walk ends
(the parts law's own argument, READ). Free is a game state the solver owns, not a failure.

Instants in `PhysicsSchedule`:
- Read (`BeltRead`, after `BroadPhase`, before `NarrowPhase`): unchanged. `NarrowPhase` reports the
  run's pieces within its reach (`CollisionMargin`, kept from the slice 2 lane branch).
- Settle (`BeltStep`, in the solver after `PrepareJoints`, before `PrepareContactConstraints`):
  claims; `pinned::walk` per tank in parallel (`par_splat_map`, as `Ground::read`); the envelope;
  `settle_tank`; then `commit`, serial in tank order: asks, give-backs, pushes, `Supports`.
- After `PrepareContactConstraints`, before `PreSubstep`: `compliance::apply_laws`, then
  `reaction_bound`, as today. Close (`BeltClose`, after the solver, before `Sleeping`): the step's
  presses stored for the next breakage intake.

Deletes. From main: the soft run's link law (`SoftRun`'s links, `RunContacts`, `Face::Cap`'s law, the
laws `write_runs` publishes, the rest-face datum and #354's limit with it); the compliance seam's
spring arm, whose one user is the soft run (READ, its doc), so the fork's compliant patch can narrow
to its inert arm. From the slice 2 lane branch: `SolvedClaim`, `StationLaw`, `join`'s solved share
and stiffness by depth, the run margin's compliant law; kept: `contact::admit`, the reach,
`60ddf1a5b` (a zero law starts cold, which the inert row needs) and `d46840269`. From DESIGN's slice
3: `contact::delivery`; `rubble::Push` stays, for chain ends.

## 3. Numbers it adds

| Number | Job |
|---|---|
| Rest stiffness; μ on each face; `bulk.tensile`; fracture energies | none new: `contact_law` and `materials.ron` |
| Split tolerance: residual force and moment within 1e-5 of the station's, relative | `Resolution`: f32 epsilon 1.2e-7 (READ, IEEE 754) times a condition near 100 (DERIVED, rest stiffness ratios) |
| Bending sections: one plane per principal axis of the collider, through the top patch | `Resolution`: where a single chunk's moment is read |
| A free piece's shoe displacement | none: the station's deflection on everything else, per manifold |

No `Taste`, no `Unit`. One law is a `StandIn`: a single chunk (no joint to open) whose carried moment
passes its rupture modulus is spent to dust. It stands for chunk-scale fracture, which the bake lacks.

## 4. Hard cases

Inputs: station 12.4 kN (MEASURED, REPORT §10); brick 3.87 kg, 0.12 × 0.07 × 0.25 m (READ, REPORT §13);
pivot belt 0.24 m/s (MEASURED); guard 0.708 m/s (READ, `track_scorecard`). The solver's bias is
7.26/s between bodies and 13.98/s on fixed matter (DERIVED: `ω/(2ζ + hω)`, ζ 10, 24 and 48 Hz, h
5.208 ms, READ `dynamics/solver/plugin.rs::update_contact_softness`).

**H1, lone brick, straight, 1 and 5 m/s.** The leading curve meets the brick; the belt's shear runs
down onto it, so the curve's force lies in the rest's cone: held, and the front lifts as on a 70 mm
step. Where the shear is too weak it is free, shoved ahead at the curve's approach speed: the track's
own motion. Under the stations: one flat rest, load line inside it, held; 0.41 MPa on the face
against 36.5 MPa (DERIVED; READ `materials.ron`). Straight, the belt barely slips over the ground,
so the shear is the station's drive share, inside the cone. Each wheel lifts 70 mm in turn as on
terrain; the brick moves its weight's sag, 0.11 mm (DERIVED, g/ω² at 48 Hz). **Seen:** the track
rolls over a still brick, at 5 m/s with a 70 mm terrain step's heave. **Target:** met.

**H2, the brick in a pivot.** The belt slides over it; the grip law asks up to μ_t·F. Held while
μ_t·F ≤ μ_g·(F + mg) (DERIVED, Coulomb on both faces), always with equal coefficients. Else dragged:
the law carries μ_g·F from hull to terrain, and the run's points (budget μ_t·F) move the brick with
the belt against its weight's friction alone, at 0.27 to 0.32 m/s (DERIVED, AUDIT §3). The faces'
couple, 564 N·m (DERIVED: 0.65 × 12.4 kN × 0.07 m), lives in the split, shifting the rest's normal
45 mm (DERIVED, μh) inside the brick; the solver sees its weight's 1.7 N·m. **Seen:** the brick stays,
or slides with the belt and stops as it leaves. **Target:** met; under 0.708 m/s by construction.

**H3, brick on brick on terrain, one station.** The top brick rests on the lower (`Rests`), the lower
on terrain (`Rigid`): both held, the station lifts 140 mm. If the load line leaves the lower brick's
face, the top one is a mechanism: free, tipped off by the shoe face at ≤ 0.51 m/s (DERIVED: 70 mm ×
7.26/s). An overhang's moment against 0.69 MPa (READ, `bulk.tensile`) decides a snap. In a pivot the
top rest (N + mg) slips before the lower (N + 2mg): dragged off, then tipped. **Seen:** the station
climbs the stack, or the top brick goes over the side. **Target:** met.

**H4, a heap several layers deep under the front half, 5 m/s.** A station advances 0.156 m a step
(DERIVED), about a piece; most heap pieces rest on points. A brick bridging 0.2 m snaps above 1.35
kN, 11 % of a station (DERIVED: 4·f_r·W/L, f_r 0.69 MPa READ, W 9.8e-5 m³); a whole station gives 6.3
MPa (DERIVED). So the press verdict cracks loaded groups at their seams and spends loaded singles a
step after loading, and the station drops onto what is left. A piece whose load line leaves its
rests, or whose chain ends on a sliding flank piece, is free: pushed down or aside at ≤ 0.87 m/s
(DERIVED, the 120 mm block); the leading curve bulldozes what it cannot climb. **Seen:** the tracks
grind into the heap in dust, the hull rises less than the heap and settles. **Target:** met as far as
pieces break or tip; pieces that do neither carry the hull like ground (section 9).

**H5, a long slab or trunk under several stations.** Flat: one long rest, small bending, held; every
station rides its top as on the same slab fixed (#354's done-when). Over a gap: two end rests on
terrain. A 2 × 1 × 0.25 m masonry slab under two stations at mid-span carries 1.2 MPa (DERIVED: M
12.4 kN·m, W 0.0104 m³) against 0.69 MPa: its seams crack there and the halves fall free. A trunk's
wood holds by its own data, and the tank crosses on it. **Seen:** the slab breaks into the gap; the
trunk bears the tank. **Target:** met; trees are buildings of wood.

**H6, a wall chunk of hundreds of kg under one station.** No mass enters: a 231 kg chunk (0.25 × 0.5
× 1 m, DERIVED from 1845 kg/m³ READ) flat on terrain is held and the station climbs 0.25 m. On a 1 m
span its bricks carry 0.60 MPa (DERIVED), under 0.69; its mortar seams are the parts law's to judge.
If the station runs out of travel, the stop meets it in the solver, where its mass makes it stiff:
2.4 mm (DERIVED: 12.4 kN over 231 kg × (2π · 24 Hz)²). **Seen:** the tank climbs it like a step, or
it cracks along its mortar and settles. **Target:** met.

**H7, a tank at rest on a heap.** The law holds the hull on held pieces; the solver holds their
weights, 0.11 to 0.43 mm of sag (DERIVED, g/ω² at 48 and 24 Hz). Unchanged presses cost nothing (the
parts law's load tolerance, READ). The inert run rows keep the pile in the tank's island, which sleeps
whole when the tank's pass rests (READ, `debris.rs`); a held piece that moves, goes or breaks wakes
the tank through `Supports`. **Seen:** tank and pile settle and stop. **Target:** met.

**H8, the track rolls off a pinned piece.** The patch shrinks toward the piece's edge, still over its
rest, so the piece stays held while the law's load falls with the patch. The solver held only its
weight, so it keeps its velocity: zero, or the belt's if dragged. A piece whose rest is narrower than
its top tips when the line leaves the rest: free, ≤ 0.51 m/s (H3). REPORT §10's two stores need a
load in the solver; there is none. **Seen:** the piece stays. **Target:** met.

**H9, pinned against a moving body.** Another tank's hull has no rest toward the push, but its
support law bears this step (`TrackLaw`): the share is a `Push` at the rest, which its law carries.
Coupled through a spacer, two 50 t hulls score at most about 0.4 against the boundary rule's 4
(DERIVED: 0.2 for one, READ `track-contact.md`; 1/m doubles). A falling chunk is held by nothing: the
rest on it opens, and a piece with no other rest is free, shoved with the chunk at the shoe's motion.
**Seen:** the brick presses the other tank down, or goes aside with the chunk. **Target:** met.

**H10, pinned against standing construction.** The chain ends in an `Ask` at the rest points;
`FixedMatter::yield_to` returns `Kept`, and below 1 the hull gets the unkept share back and its pass
gives way (READ, `contact.rs::commit`). The construction breaks by its own law; next step the rest
is gone and the walk finds the piece free or held lower. **Seen:** the stub cracks under the brick and
the station drops with both. **Target:** met.

## 5. The questions

- **Q1, load path.** Station to hull through the support law (Applied, explicit, stable for the hull
  by the boundary rule); its opposite through held and dragged pieces, rest by rest, to rigid matter,
  standing construction (`Ask`, `Kept`, give-back) or a body a track law bears (`Push`). A free piece
  takes no station load: the station reads the ground beside it.
- **Q2, friction under load.** Both faces' bounds are the law's: the grip law's shear holds while it
  lies in the rests' cones (held), else the rests slide at μN and that passes on (dragged). The
  solver's friction stays at weight scale, so no couple of the station's load acts in it; its one
  load-scale budget, the belt's μ_t·F on a dragged piece, spends only what moves the piece.
- **Q3, the heap.** It gives way where the truths say: a loaded piece on points breaks, one whose load
  line leaves its rests tips, one whose chain ends on a sliding flank piece is free, a top piece whose
  rest slips first is dragged. Nothing bounces, since nothing is stored. What neither breaks nor tips
  holds the hull like ground: this design's open edge.
- **Q4, release.** Held: at rest. Dragged: the belt's 0.27 to 0.32 m/s. Free: pushed out at bias ×
  overlap, ≤ 0.51 m/s for the brick and ≤ 0.87 m/s for the block (DERIVED), capped at 4 m/s (READ,
  `SolverConfig::default`). The leading curve shoves at its own approach speed.
- **Q5, breaking.** The walk knows every force on a held piece. On a group they become `Touch`es on the
  chunks they meet, and the parts law judges every joint as for a landing (READ, `crumble.rs`), crack
  work paid by the dead load: 0.084 J a brick section (DERIVED: G_I 10 J/m² READ, 0.12 × 0.07 m) against
  12.4 J for 1 mm of give (DERIVED). Fragments stay server bodies (`PendingSplit`). A single chunk past
  the StandIn bending check against `bulk.tensile` is spent to dust. A flat face is far from crushing (H1).
- **Q6, rest.** H7: the solver holds weights only, so held pieces sleep as an unloaded pile does.
- **Q7, cost.** 0.03 to 0.5 ms a tick against a 17.0 to 19.3 ms contact solve (section 6).
- **Q8, Newton's third law.** Support and shear: hull and chain ends, opposite; spacers take nothing
  net. Weight, a dragged piece's drag (on to the drivetrain through `stop_contacts::by_owner`) and a
  free piece: the solver. Nothing is clamped or dropped: the old law's pile reaction ratio,
  0.58/0.56/0.012 (READ, `track-contact.md`), is 1 here by construction.

## 6. Cost against the contact solve (DERIVED)

- Inputs, MEASURED in E3: contact solve 17.0 to 19.3 ms a tick; solver 7.05 to 7.88 ms over 2,279 to
  2,614 constraints, 3.0 µs each; 114 to 133 solver points on belt faces a tick, so 29 to 133 run
  manifolds (assuming one to four points each; Avian keeps a `Vec`, READ `ContactManifold::points`).
- Bodies walked: each claim's chain to rigid matter is one to four layers at about two bodies a
  layer, shared between claims: 30 to 500 a tick (wide; the census in section 8 counts it).
- Per body: one `ContactGraph::contact_pairs_with` (READ, `contact_graph.rs`) and a 6 × 6 SPD solve
  per active-set pass, about 200 multiply-adds, a few passes: about 1 µs. **The walk: 0.03 to 0.5 ms
  a tick, 0.2 to 3 % of the contact solve, 10 to 170 constraints' worth.**
- Presses: one parts verdict per loaded group whenever its load moves past the parts law's tolerance.
  Unpriced; the landing law, which runs the same verdict, costs 0.67 to 0.79 ms a tick (MEASURED, E3).
- Saved: the soft run's link law (inside `belt_read_us` 0.36 to 0.38 ms and `belt_settle_us` 0.13 ms,
  MEASURED, share unknown) and every piece a throw woke. Unlike the old law: no union-find grouping.

## 7. What it bends, and what the owner decides

- **ADR-0041.** For loose pieces its boundary ("the layer a collider was built on") becomes whether
  their rests hold the station's force this step; "a piece takes its equal and opposite reaction
  through the solver" becomes "through the law, to what holds it"; the rejected custom piece reaction
  law returns, rebuilt. **What overturns the verdict:** (a) it was accepted 2026-11-08 at 64 Hz, pieces
  held at 96 Hz on fixed matter; `12a8ae99e` (2026-12-01) halved that, and a light piece now cannot
  carry a station's load at any setting the solver offers (AUDIT §1: a 16 to 19 m/s release bound,
  110 to 3,400 Hz needed, 96 Hz available); (b) both solver levers failed as measured (REPORT §12);
  (c) the old law failed by its mechanism, not its channel: its piece side took a clamped impulse, so
  the load never reached the pile (ratio 0.58/0.56/0.012), it moved 39 and 49 heap pieces where belt
  segments moved 17 and 18, and its 2.8 to 4.4 ms came with union-find recipient grouping (READ,
  `track-contact.md`); this law closes the reaction, moves no piece it holds and groups nothing; (d)
  #238's sampled support did what the owner accepted: a 0.1 m piece lifted the hull 0.0999 m and moved
  7 µm (READ, `pieces-under-belt.md`).
- **"Nothing asks what a body is or how heavy."** The verdict reads contacts. The chain end reads how a
  body is held (rigid, a structure, a track law, its rests, nothing): close to the sentence, never a
  kind or a mass.
- **"No rule that makes a contact stop answering."** A held or dragged piece's run row bears no normal,
  a held one's no friction: the law answers that face, as main's soft run already leaves a manifold's
  other points inert (READ, `soft_run.rs`). Nothing passes through: the station stands on the top.
- **DESIGN.** D4's delivery follows contacts, not body type; D5 and D9 stand with held tops in the
  envelope; D10's solved footprint goes.
- **Untouched:** ADR-0014 (step-local, nothing rollback-registered or late), ADR-0037 (server only),
  ADR-0034; parallel by ownership (per tank; serial along a chain, a named data dependency; tanks
  sharing a body walk as one group). It adds no threshold, grace, limit, tuned number or vendor patch.
- **Owner rulings used.** Settled rubble may rejoin the structure: a static body is a chain end, so
  frozen rubble needs no walk. Savings least noticeable first: a single chunk spent to dust under a
  track. Belly rare: the stop and hull colliders stay solver contacts. Trees are wood buildings (H5).
  Material anchors: the heap's give follows `bulk.tensile`, an owner's lever, never a crossing target.
- **The owner decides:** (1) amend ADR-0041's boundary for loose pieces; (2) dust for a single chunk
  past rupture, or a second fracture level in the bake; (3) if the census finds a lump, a missing truth
  (compaction, fragmentation), never a number; (4) drop the guard's lower clause (AUDIT §3); (5) keep
  `rubble::Push`, against slice 3's plan.

## 8. Refuting fixtures

| Claim | Fixture | Refuted if |
|---|---|---|
| A held piece stores no load | REPORT's throw probe: brick, small piece, block at 1, 2 and 4 times density, straight and pivot | a held piece outruns the shoe over the ground, or any piece passes 0.708 m/s |
| The verdict reads no mass | the same runs | a verdict differs between densities |
| The load reaches what holds it | the old pile-reaction fixture | delivered over applied differs from 1 past the split's tolerance |
| A lone piece lifts as a fixed one | #238's fixture | the rise differs from the piece fixed, or it moves past its sag |
| Both faces under load | the pivot brick, belt μ below then above the ground's | it moves in the first, or lags the belt in the second |
| Breaking follows material | a brick bridging two bricks, and one flat on terrain, under a station | the first holds or the second breaks |
| Rest | a tank parked on the heap fixture | the pile never sleeps |
| Chain ends | a brick between two hulls; a brick on a wall stub | the other hull's support misses the share; the stub keeps more than its law |
| The heap gives way | REPORT §11's 48-start heap drive | rise and landing heave sit at the fixed arm's 0.94 m and 40.6 m/s², not between it and the loose heap's 0.35 m and 13.4 m/s² (MEASURED) |

**The cheapest probe that would kill it: a heap census, one tick, nothing applied.** On the slice 2
lane branch's heap fixture at rest, press each top piece in turn with 12.4 kN along its struck normal;
record verdicts, bending stresses, parts verdicts and bodies walked. It kills the design if held,
unbroken pieces reach the terrain under most stations (the fixed arm's ride); it also prices section 6.

## 9. Where it is weakest

1. **The heap may be a lump.** Its give rests on breaking and tipping; big blocks on flat rests, or
   singles that hold, carry the hull like ground, toward the fixed arm's ride.
2. **Singles vanish.** A broken single is spent to dust, so a heap of singles under a track loses its
   volume instead of compacting by its voids, and the tank sinks further than a real one would.
3. **The split is per body.** It treats what is behind a rest as rigid, ignoring compliance in series.
   A coupled heap can get a false free verdict; the shoe face then meets a held piece and the solver
   stores the load in it again, REPORT §10's failure, for that piece.
4. **The stop and the hull's own colliders stay solver contacts**, so a light piece under them still
   stores load; the ruling makes that rare, not absent.
5. **The shoe has no mass,** and one displacement serves a manifold. A free piece is pushed out at the
   solver's bias where a real shoe follows it at its spring's pace: both under 2 m/s, not the same.
6. **Verdicts flip with no grace** (a grace is barred): a piece at a boundary alternates held and free,
   the station's reading jumps by its height, and the hull heaves with it.
7. **A held piece is soft sideways in the solver.** Its friction there is its weight's, so a neighbour
   shoved by a shoe face slides it under the station, where a real one would hold.
