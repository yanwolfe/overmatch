# Pinning: a piece trapped under a track is part of the ground (#354), 2026-12-11

Subject: the game's track physics on the loose pieces a building breaks into, game state only. A
paper design, revised after its attack: nothing was built or run. MEASURED: a cited report's run.
DERIVED: arithmetic here or in the cited file. READ: a cited file. ASSUMED: an input chosen here.
ATTACK is `pinning-attack-2026-12-11.md`, EXP `track-contact-experiments-2026-12-11.md`, BUILD-B
`pinned-piece-build-2026-12-07.md`, LAND the landing report. Step Δt 31.25 ms, substep `h` 5.208 ms.
Built as slice 1 and as (a) of `pinning-direction-2026-12-12.md`, whose outcome paragraph states
what landed; the readings are `pinning-slice-1-2026-12-11.md`.

## 1. The state

**Free, pinned, released.** A piece is *pinned* in a step when a station's footprint bears on it
and the test below finds its rests return its loads. Otherwise it is *free*, an ordinary Avian
body. *Released* is the step a pinned piece is judged free. The verdict is taken anew each step.

**The test, for one piece.**
- *Rest points:* every point the narrow phase reports, before reduction, on the piece's pairs with
  its supports: fixed matter, standing construction, a hull the support law carries, a piece
  already judged pinned. Each has its normal and its pair's friction μ (data). Depth is not read.
- *Loads, one wrench over the step:* each bearing station's normal force (the support law,
  evaluated here); the piece's weight; its momentum against its supports, `m(v − v_s)/Δt` and its
  angular twin; the reactions pinned pieces above pass down.
- *Solve* for the piece's small rigid displacement ξ, six unknowns, against one equal spring at
  each rest point: normal force `k·max(0, press)`, shear `k·slide`. A point whose shear passes
  `μ·normal` slips: its shear is held at `μ·normal` against its slide, and the solve repeats.
  Points only go stick, slip, open. `k` cancels: a `StandIn` (READ BUILD-B).
- *Pinned* when the solve ends with the wrench returned. *Free* when the points left cannot return
  it: the system is singular along some motion, or every point resisting that motion slips.
- *No self-stress:* a reaction exists only where ξ presses a point, so two opposed rests return
  nothing the load does not press into them. A piece loose in a notch slides; a wedged one holds.
- *One candidate, not existence.* A piece only another split would hold is judged free (risk 2).
- *The chain:* top-down from the stations. A support judged free takes its points from the pieces
  above, which are solved again. Verdicts only fall, so it ends. No mass, size or type is read.

**The grip's shear is not a load.** After the verdict the station's shear on a pinned piece is
capped at what each rest's cone has left, and the hull gets that. So belt shear never frees a
piece: the verdict is a support-polygon, slope and momentum test. A piece the belt would carry
stays. That is a stated difference (*carried*, section 7), chosen because the alternative leaves a
flat piece that cannot leave under the run's force for as long as the run stands on it.

**What a pinned piece is.** A dynamic body the pin holds on its supports:
- *The solver cannot move it.* Every axis is locked (Avian's `LockedAxes`), so its rows on fixed
  matter and on other pinned pieces carry nothing and it moves at the velocity the pin writes (READ
  `solver/contact/normal_part.rs:121`, `integrator/mod.rs:298-322`). It carries Avian's
  `Dominance` one rank above free bodies and tanks, so their rows on it take the softness of rows on
  ground (READ `contact/mod.rs:158, 182`).
- *It passes the load on.* The sampled support reads its top as any solid's. The hull takes the
  station's force. Each chain end takes what the rests on it returned, which carries the whole
  load (the stations', the weight, the momentum and the reactions passed down): nothing on
  terrain, a `Push` on a hull, an `Ask` on standing construction, made by the piece at its rest
  with the motion the pin holds it at. What standing matter does not return goes back along the
  chain to the stations whose load reached it, in shares of the pressed rests' normal forces.
- *Its velocity is its supports'.* That is the test's result, not a rule: the reactions returned
  its momentum, so the pin writes `v_s`. A piece whose momentum the rests cannot return in the step
  is free and keeps moving: 827 kg at 1 m/s holds 827 N·s where a full station and its weight
  return 365 (DERIVED, ATTACK).
- *On any step its rank changes, either way, every pair of the piece starts cold:* what a pair
  stores, it took under the other rank. A pinned piece's rests carry nothing but keep and report
  what they stored (READ `normal_part.rs` `solve_impulse`, `contact_transfer.rs`); a freed
  piece's rows with the hull hold the hull's weight.

**ADR-0014.** Every loose piece spawns with `Dominance(0)` and no axis locked, required by its kind
(`debris::DebrisPiece`). The pin changes values present from spawn; the verdict is a per-step
result in a resource cleared each step.

**Instant.** In `NarrowPhaseSystems::Last`, before `reduce_contacts`, the rank's other reader (READ
`contact_reduction.rs:985, 1037`), and so before `SolverSystems::PrepareSolverBodies` (READ
`solver_body/plugin.rs:130`). The support law for stations over pieces is evaluated there.

**The run's face.** One collider per side, cut at the droop outline, Avian's own contact. Against
a free piece its row starts from the belt's face under its station, and the rows pressing along a
sprung station share one impulse clamp: `reaction_bound`'s, one `Bounds::group` a station, no
work budget (READ ATTACK, the fork's ledger). The clamp is the support law's load on the free
pieces' patches under that station, read once at the pin, so one law answers a station whether
the piece under it is pinned or free. A row counts by its normal's share along the station's
outward normal; a row across the link and a row at a hull-fixed face are the shoe's rigid steel.
A clamped row still answers. A face point belongs to the station whose span holds it. One row
gives a piece its overlap speed and no more, 7.26/s × overlap: 1.25 m/s over the 0.1726 m travel,
at any mass (DERIVED). A pinned piece or fixed matter meets no row of the run: the support's
spring, the stop and the side slices meet it (`run-face-immovable-2026-12-11.md`, approved by the
owner 2026-12-12).

## 2. Audit B's attacks

- **Two books.** One book: the solver cannot move a pinned piece, so its grip is not its weight's
  (0.17 kN against a 13.7 kN clamp for the board, DERIVED by B). That over-grips: risk 4.
- **The face readmits the squeeze.** Not on a pinned piece, which takes nothing. On a free piece
  the clamp bounds the force, 12.4 kN a station (READ landing plan), not the time (risk 2).
- **The arm cannot fail.** Withdrawn. Section 7's fixtures name their absurd ends before they run.

## 3. The risks

1. **A heap of pinned chunks rides like fixed rubble.** It gives where the test fails: a chunk on
   edge, a rest past its cone, a stack whose base slips. Crushing is not modelled. Bounds: the 16
   times heap rose 0.339 to 0.582 m, the fixed heap 0.94 m (MEASURED). The owner's eye decides.
2. **A trapped piece judged free.** The test is one split. A piece it frees that cannot leave
   stays under the clamped face: the force is bounded, the time is not. On a 48 Hz rest ρ is 1.1
   for fir_1's 9.4 kg (READ ATTACK, from the landing plan), and timber cut again raises it.
3. **The wedge.** The stop, side plates and belly are rigid rows with no law, and a pinned piece
   under a free one no longer gives way. That is BUILD-B's reading of its own throw: 50.8 and
   59.1 m/s against 8.9 and 7.3 (MEASURED). Not excluded. The remedy, if the heap probe shows it:
   the stop as the support law's last slope, a bump-stop stiffness in tank data, `Unknown` today.
4. **The anvil.** Until slice 2 a pinned piece is bedrock to a side plate or a second tank: a hull
   at 1 m/s can lose 57 kN·s to a chunk whose clamp returns 231 N·s a step (DERIVED, ATTACK). A
   known gap for the drive-through (the owner, 2026-12-16).
5. **Flips.** The test's input moves: under load the reported points change every tick (29 to
   35 % warm, MEASURED EXP E2), and a pinned piece's sink relaxes, 4.6 to 0.1 mm for the board
   (DERIVED, ATTACK). The test reads no depth, only which points are reported. Each flip steps the
   hull's support and moves the piece's pairs between 24 and 48 Hz (READ `contact/mod.rs:182`).
   That free steps converge is unargued. Absurd end: any change of verdict in a parked scene.
6. **Arrival.** A touching piece pins in the step the load arrives, before the solver, so no row
   takes it. A piece with air under it is free until the face closes the gap. EXP's first step,
   71 to 74 mm into the bricks, was rigid rows taking 24 to 51 kN at once (MEASURED).
7. **Release.** A pinned piece holds its own weight's impulses and its supports' velocity: it
   leaves pinning at rest. Released under a face it gets one push at the overlap speed.
8. **A load step.** EXP's hop comes 0.4 to 0.6 m before the run last bears the piece, the law
   halving in 4 of 7 (54 to 27 kN, MEASURED). Here that step is the hull's: 0.47 m/s² on 57 t
   (DERIVED). And in a pivot the whole board is pinned, so its unloaded length lies still.
9. **The stop's press.** The test does not read it. When a station's press on a piece ends while
   the stop carries the hull on that piece, the piece and the chain under it leave (MEASURED,
   arm A's pivot-2). Read by its direction, as a press of unknown size, it must be returned at
   every size, so a piece's weight never counts. Built so, it freed at rest the pieces the stop
   slants on and those below them, and was reverted (MEASURED, the readings, "Held means held
   (2026-12-16)"). Reading its real press is designed on paper, for the owner.

## 4. The standing ban, item by item

- *No contact stops answering.* Every pair is generated and solved. A pinned piece answers tanks
  and free pieces as ground does; its rests return its load, its weight and momentum among it, to
  its chain's ends; a clamped face row still answers.
  The role follows the test, each step. The cost is the anvil.
- *No phasing.* A pinned piece is solid to everything; a free one meets the face.
- *No tuned number, size or count limit; no admission by type or mass.* Ranks 0 and 1 are an
  order, not a magnitude. The test alone admits, for every body without a suspension.
- *No damping, decay, threshold or grace period.* No memory. The stop of a pinned piece is the
  test's own cones in impulse form; nothing acts on a speed or at a load above zero.

## 5. What pinning deletes, and what remains

- **Deleted:** the fork's compliant contact (`ContactNormalPart::{compliant, spring}`), its patch
  note and `upstream/` draft; `avian_ext/compliance.rs` and `tests/avian_compliant_contact.rs`;
  `soft_run.rs`'s law (`RunContacts`, `shared`, `read_runs`, `write_runs`); `rubble.rs`'s clause
  hiding run-meeting colliders from `supports`; ADR-0041's layer boundary and its sentence that a
  piece takes its reaction through the solver. They go only when a piece on a piece pins.
- **Slice 2 of the lane:** its aim, one budget per station, is met by the reader. `admit`, `rest`,
  `run_laws`, `SolvedClaim`, `StationLaw`, the solved share and the run's `CollisionMargin` go.
  What the face needs instead is one function: a point's station, and that station's law.
- **#434** closes with the cap `StandIn`. **The carried range** goes with ρ, and #436 is unblocked.
  Audit B's clauses (a) and (c) are not built.

## 6. The cases, by hand

Each fixture starts clear, lowers or drives the run on, and runs from three nudged starts: EXP's
spawn step alone gives 1.25 to 1.29 m/s in every arm (MEASURED).

**The board held by one end** (29.6 kg, 0.05 × 0.20 × 6.60 m; 23.6 kN, MEASURED EXP). The wrap's
stations reach its top. It lies on ground: ξ presses the points under the load, they return it,
pinned. The hull stands 0.05 m up there. In a pivot the belt slips over it and all 6.6 m stay.
*Believable:* still. *Absurd:* its pose moving; the free length lifting. *Fixture:* EXP's phases
1 and 3.

**The masonry chunk at the rear hand-off** (57.7 kg). It pins where it lies and the run passes
over. Each station leaving its top takes at most 9.3 kN from the hull (DERIVED: 72 kN/m ×
0.129 m). When the last leaves it is free, at rest. *Believable:* it lies where it lay. *Absurd:*
a hop at z −2.03 to −2.18 m (MEASURED EXP). *Fixture:* EXP's hand-off probe, 16 s.

**The board on two bricks: run, board, bricks, ground** (bricks 88.5 kg, 0.250 m tall).
1. The run is lowered on. The board touches both bricks; the bricks touch terrain.
2. Board: a station `a` and `b` from the bricks over span `L` presses both; they return `F·b/L`
   and `F·a/L`. Returned.
3. Each brick takes that at its top, inside its base. Returned by terrain.
4. All three pin. The hull climbs 0.30 m, past its travel, so the stop bears on the board as on a
   ledge. No row carries more than a piece's weight.
5. Station outside the span: ξ lifts the board off the far brick, so that point opens, and the
   near brick alone cannot return the moment. Free: the face presses the end down at the overlap
   speed and the board see-saws until it rests.
*Believable:* the board stays on the bricks and the tank climbs it, or the board snaps. *Absurd:*
the board inside the bricks (71 to 74 mm in a step, then 1.5 to 3.8 m/s, MEASURED EXP); a stack
standing when stepped on outside its span. *Fixture:* EXP's phase 2.

**An 800 kg chunk under a pivot.** Pinned: 7.8 kN of weight, the load inside its base. The belt
slips over it. Sliding in at 1 m/s it is free until its momentum fits its cones, then it stops.
*Believable:* still. *Absurd:* rattle, sink or spin. *Fixture:* the carry probe's heaviest chunk.

**The heap climb.** The nose's stations press a chunk along its surface normal, leaning α. The
rest returns it inside its cone to α = atan 0.570, 29.7° (DERIVED; μ READ BUILD-B). Past that the
chunk is free and the face shoves it ahead until it rests. Under the hull the loaded chunks pin
down to terrain; a chunk whose rest slips frees what stands on it. *Believable:* a rise between
0.34 and 0.94 m, flank chunks pushed at up to hull speed. *Absurd:* a piece thrown; the hull on a
chunk on edge; a crest that never gives. *Fixture:* section 7's heap probe, then the owner's drive.

**A long board pinned and snapping (#436).** The same board over a 1 m gap (ASSUMED), a station at
mid-span. The test gives the reactions, so the section's moment is known before the solve:
`F·L/4`, 6 kN·m at 24 kN, 72 MPa (DERIVED: W 8.3e-5 m³). The hall's rafter (0.100 × 0.206 m) over
the same gap reads 17.5 MPa laid flat and 8.5 MPa on edge (DERIVED). Wood's bending strength is
`Unknown` in data; a softwood's lies between board and rafter (ASSUMED, 30 to 60 MPa). With timber
cut again the pin asks each bond with its section's force, as the support law asks standing
construction. The refused bond parts; next step each half is judged alone. Weight enters nowhere.
*Believable:* the board snaps, the rafter holds. *Absurd:* a plank carrying a tank across a gap.
*Fixture:* #436's done-when.

## 7. The build

**Slice 1: pinning, pieces on pieces included.** The reader, the test and its chain, the rank,
the face and its clamp, deliveries to `Ask` and `Push`. One set of kill lines:
- a pinned piece's pose, read after the solve, moves other than as its supports do;
- a parked scene changes a verdict, or leaves a piece free under a footprint;
- a loose slab and the same slab fixed lift the hull differently;
- any piece passes the belt's speed plus the 1.25 m/s overlap speed, read at each material's
  lightest chunk of the fixture building;
- the hull is kicked at a flip by more than one station's law.

Fixtures, in this order, each absurd end written down before the run:
1. *The parked piece.* A hull lowered onto a flat piece, then onto the board on two bricks (EXP's
   phase 1, 1b and 2 probes, started clear). Absurd: any kill line above.
2. *The chunk on end,* driven onto. It must tip (free), land and pin. Absurd: a verdict that
   alternates without the chunk at rest; speed past the line above.
3. *BUILD-B's heap probe* (commit `1a072368d`). Absurd: a fastest piece over the hull's speed plus
   1.25 m/s (it read 50.8 and 59.1 m/s there, MEASURED); a rise over the fixed heap's 0.94 m; the
   heap awake after the tank has left. It also counts piece-steps free under a footprint, notes
   which fast pieces lie under a stop, plate or belly, and times the pin's stages.

**Slice 2: the clamp's grip.** Momentum is a load for what strikes the piece too: each touching
body that is not a support brings the impulse that stopping it takes, known before the solve; the
solver's reaction at rank 1 is the striker's whole momentum, so it is not read. *Fixture:* B's
struck board. *Absurd:* a tank held by a plank; the board sliding out from under its station.

**Slice 3: snap (#436).** Section forces to bonds; timber cut again.

**Forks, each after the owner has felt slice 1.** *Carried.* *The stop's last slope* (risk 3).
*Frozen stays frozen:* a run bearing on a frozen heap reads it as fixed matter.

## 8. Server cost (2 cores, 32 Hz, 6 substeps; budget 31.25 ms, mean bar 18.75 ms)

- **Unknown.** The test is a six-unknown solve over at most 22 points and 5 passes a piece
  (MEASURED counts, BUILD-B). Its 22 to 31 µs was BUILD-B's predictor on one piece; the heap,
  1,320 to 2,860 points a step, was not timed (MEASURED). Fixture 3 times it. Proposed kill line:
  1.6 ms mean, 5 % of the budget (DERIVED), for one tank on the house heap.
- **Once a step.** The reader adds N + L × P bounds checks and the clips that pass (READ
  `rubble.rs`). Solver row counts are unchanged; no saving is claimed.
- **Thaw.** EXP's peak, 1,498 to 1,553 candidates, is the step a frozen heap turns dynamic and 112
  to 137 proxies move (MEASURED). Pinning changes a rank, not a body's kind or tree: releasing any
  number of pieces moves no proxy, so the spike does not recur. The freeze's own thaw stays.
- **Ownership.** Each tank's stations are read on its own, and each group of pieces one chain
  links is judged on its own, from the step's immutable poses and points, in parallel. Tanks
  sharing a chain piece meet in its group: its wrench sums their loads. Ranks, velocities, clamps
  and deliveries commit at the boundary in entity order.

## Decision

Pin by one test and hold by rank. A piece under a station is pinned when equal springs at its
reported rest points return its stations' load, its weight and its momentum inside their cones.
Pinned, it is a dynamic body one `Dominance` rank up, read by the sampled support as ground, what
its rests return delivered to its chain's ends. Build slice 1 whole, pieces on pieces included, and
try to break it in order: the parked piece, the chunk on end, the heap probe.

## Changes from the attack

1. *Momentum is a load.* Taken: section 1 (the test's loads; "its velocity is its supports'"),
   section 4's last item, the 800 kg case. The stick rule is gone.
2. *Name the bound.* Taken: section 1, "The run's face" (`Bounds::group`, no budget, the station's
   law named); section 5 keeps one function from the lane.
3. *Order.* Taken: section 1, "Instant" (before `reduce_contacts`).
4. *Kill lines.* Taken: section 7 (pose after the solve; one verdict when parked; the mass-free
   speed line at each material's lightest chunk). "1.1 m/s" is gone; the release figure is 1.25.
5. *Fixtures.* Taken: section 7's order, three nudged starts (section 6), absurd ends first.
6. *Slices 1 and 2 together.* Taken: section 7, and section 5's "only when a piece on a piece pins".
7. *Text.* Taken: one test (section 1), self-stress answered, the split named as one candidate
   (risk 2); "never throw one" gone; the wedge and the anvil are risks 3 and 4; the cost Unknown
   (section 8). Also: the shear is stated as capped, not tested; the rafter's lay is given; the
   heap case's angle is the rest's cone alone, since the shear is no longer a load.
