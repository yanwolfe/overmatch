# Pinning: a piece trapped under a track is part of the ground (#354), 2026-12-11

Subject: the game's track physics on the loose pieces a building breaks into, game state only. A
paper design: nothing was built or run. MEASURED: a cited report's run. DERIVED: arithmetic here.
READ: a cited file. ASSUMED: an input chosen here. AUDIT is `track-contact-audit-a-2026-12-11.md`,
B its counterpart's last section, EXP `track-contact-experiments-2026-12-11.md`, LAND the landing
report, BUILD-B `pinned-piece-build-2026-12-07.md`. Step 31.25 ms, substep `h` 5.208 ms (READ).

## 1. The state

**Free, pinned, released.** A piece is *pinned* in a step when a station's footprint bears on it
and its rests can carry that load to a chain end. Otherwise it is *free*, an ordinary Avian body.
*Released* is the step a pinned piece is judged free. The verdict is taken anew each step from that
step's poses and contacts: no memory, so no hysteresis and no timer.

**What decides it: statics.** The loads on the piece are its stations' forces this step (the
support law along the surface normal, and the grip law's shear up to what the rests return) and its
own weight. It is pinned when reactions exist at its touching rests that balance them: each along
its normal, none pulling, each inside its pair's friction cone (data). A rest counts only on fixed
matter, standing construction, a body the support law carries, or another pinned piece. So the walk
runs top-down and repeats until no verdict changes; verdicts only fall, so it ends. Nothing in it
reads a mass limit, a size or a body type: a piece's weight enters as one of its loads.

**What a pinned piece is.** A dynamic body that the pin holds on its supports:
- *The solver cannot move it.* It carries Avian's `Dominance` one rank above free bodies and tanks,
  so every row with them treats it as fixed matter does (READ `contact/mod.rs:158`): they take the
  impulse, it takes none. The owner's first idea put the rank on the tank, the wrong half. Here the
  rank is on the trapped piece, and statics, not weight, awards it.
- *Its own rests keep answering its weight.* Ground outranks every dynamic body (READ
  `solver_body/mod.rs:324`), and two pinned pieces are equals, so those rows are Avian's own.
- *It passes the load on.* The sampled support reads its top as it reads any solid. The hull takes
  the station's force. The chain end takes the opposite: nothing on terrain, `Ask` on standing
  construction, `Push` on a hull. The pieces between take none.
- *Its velocity is its supports'.* The pin writes it each step the piece is pinned: zero on fixed
  matter. This is the clamp's stick law: 1 m/s under 23.6 kN stops in about 1 mm (DERIVED: μ 0.57,
  29.6 kg). Zero means zero: EXP's stock half board reports 0.47 m/s every step while it lies
  still, and no reader of a pinned piece may see that.
- *At the step it becomes pinned its rows start cold*, as a zero law's row does on the lane. What
  they stored balanced a load that no longer passes through them.

**ADR-0014.** Every loose piece is spawned with `Dominance(0)`, required by its kind. The pin
changes that value and the velocity, both present from spawn. Nothing is inserted on a replicated
entity, and the verdict is a per-step result in a resource cleared each step, as `Laws` is.

**Instant.** After the narrow phase, before `SolverSystems::PrepareSolverBodies`, which reads the
rank each step (READ `solver_body/plugin.rs:130, 236`). The builder checks that order first.

**The run's face.** The run stays one collider per side, cut at the droop outline, Avian's own
contact. Against a free piece its row starts from the belt's face under that station, its force
bounded by that station's law at the overlap (the fork's `NORMAL_LIMIT`): a shoe presses no harder
than its spring is compressed, 12.4 kN a station at full travel (READ landing plan). Against a
pinned piece the row answers from the travel's end, where the stop answers ground.

## 2. Audit B's attacks

- **Two books (A2).** There is one book. A pinned piece's grip is not its weight's (0.17 kN for the
  board against a 13.7 kN clamp, B's figures): the solver cannot move it at all. That over-grips,
  so slice 3 puts every load in the same balance: the reactions the solver measured on the piece
  from bodies that are not its supports, one step late. A push the clamp cannot return fails the
  balance, and the piece is released. Named difference: an impact shorter than a step is absorbed,
  as ground absorbs it, so a struck board does not swing.
- **The face readmits the squeeze (A3).** For a pinned piece it cannot: the piece takes nothing,
  and the hull's 29 mm of travel inside a step (B, DERIVED) meets the station's law, then the stop.
  For a free piece the law bounds it: one station's 12.4 kN for the one step before the verdict,
  where AUDIT priced an unbounded 36 to 51 kN.
- **The arm cannot fail (A4).** Agreed, and withdrawn. Slice 1's fixture (section 7) exercises the
  yield, the face, the bound and the flip, and names what fails it.

## 3. The risks

- **A heap of pinned chunks rides like fixed rubble.** It can. The heap gives where the balance
  fails: a chunk on edge, a rest past its friction cone, a stack whose base slips (a rest on a
  free piece does not count). The face pushes freed pieces down and out until they rest and pin:
  packing. Crushing is not modelled. Bounds: the 16 times heap rose 0.339 to 0.582 m (MEASURED,
  mass scaling), the fixed heap 0.94 m (MEASURED, slice 2 report). The owner's eye decides.
- **The indeterminate split.** The verdict asks only whether a balance exists, which no split
  changes. The split apportions load to lower pieces and chain ends: equal rest springs, a
  `StandIn` whose value cancels (READ BUILD-B). It can misjudge a lower piece, never throw one.
- **Yield, then jam.** A freed piece that lands is squeezed for at most the rest of that step, at
  the law's bound. One substep of it unreturned is 1.1 m/s on 58 kg (DERIVED: 12.4 kN). Next step
  it pins: cold rows, its supports' velocity. A piece at a cone's edge may pin and free on
  alternate steps, each free step moving it toward rest; slice 2 counts the flips.
- **The stop pressing rigidly.** On a pinned piece it presses fixed matter, as on a map block.
- **Arrival.** The verdict is taken in the step the load arrives, before the solver. A touching
  piece pins in that step and the load never enters it. A piece with air under it is free until
  the face closes the gap at Avian's overlap speed, 7.26/s × overlap (DERIVED at 24 Hz). EXP's
  first step, 71 to 74 mm into the bricks in both arms, is rigid rows 1 mm apart taking 24 to
  51 kN at once: under pinning no row takes it.
- **Release.** A pinned piece holds its own weight's impulses and its supports' velocity, so it
  leaves pinning at rest with nothing stored. Released under a face, it gets one bounded push at
  the overlap speed: at most 1.26 m/s over the 0.1726 m travel (DERIVED).
- **A load step.** EXP's hop comes 0.4 to 0.6 m before the run last bears the piece, the law on it
  halving in a tick in 4 of 7 (54 to 27 kN). Under pinning that step is the hull's: 27 kN on 57 t
  is 0.47 m/s² (DERIVED). The piece feels none of it.
- **The pivot's free length.** The whole board is pinned, so its unloaded length lies where it
  lay while the belt slips over the held end. EXP's lift and slap came from the end's load. Named
  difference: a real board's end may follow the belt. *Carried* (the lower face slips, the piece
  moves at the belt's speed) is a playtest fork, section 7.

## 4. The standing ban, item by item

- *No contact stops answering.* Every pair is generated and solved. A pinned piece's rows with
  tanks and free pieces change role: it answers them as ground does, and its own rests answer its
  weight. The role follows a physical state, recomputed each step. The cost: momentum given to a
  pinned piece is absorbed (section 2).
- *No phasing.* A pinned piece is solid to everything; a free one meets the face.
- *No tuned number, size or count limit.* None. The ranks 0 and 1 are an order, not a magnitude.
- *No admission by type or mass.* The balance alone, for every body without a suspension.
- *No damping, decay, threshold or grace period.* The verdict has no memory. The stick law and the
  cold rows are stated in section 1, to be attacked.

## 5. What pinning deletes, and what remains

- **Deleted:** the fork's compliant contact (`ContactNormalPart::{compliant, spring}`), its patch
  note and `upstream/` draft; `avian_ext/compliance.rs` and `tests/avian_compliant_contact.rs`;
  `soft_run.rs`'s law (`RunContacts`, `shared`, `read_runs`, `write_runs`); `rubble.rs`'s clause
  hiding run-meeting colliders from `supports`; ADR-0041's layer boundary and its sentence that a
  piece takes its reaction through the solver.
- **Slice 2:** its aim, one budget per station, is met by the reader. Its code goes: `admit`,
  `rest`, `run_laws`, `SolvedClaim`, `StationLaw`, the join's solved share, the run's
  `CollisionMargin`. Its probes and the slab test stay as fixtures, re-laid to start clear.
- **#434:** closes with the cap `StandIn`. No face has a law of its own.
- **The carried range:** ρ and the solver's reason for `BuildingCut::Whole` go. #436 is unblocked:
  a cut is chosen by wood's strength and by look.
- **Not built:** B's clauses (a) and (c). EXP's E2 gate fix moves no kill line; pinning needs none.

## 6. The cases, by hand

Each fixture starts clear and drives or lowers the run onto the piece. EXP found the spawn step
alone gives 1.25 to 1.29 m/s in every arm.

**The board held by one end** (29.6 kg, 0.05 × 0.20 × 6.60 m; 23.6 kN, MEASURED EXP). The wrap's
stations reach its top; it lies on ground, so it pins in that step. Reactions sit under the load:
no moment. The hull stands 0.05 m up there. Its rows hold 290 N. In a pivot the belt slips over it
and all 6.6 m stay. *Believable:* still; with the carried fork, its end following the belt.
*Absurd:* any reported speed; the free length lifting. *Fixture:* EXP's phases 1 and 3, driven on.

**The masonry chunk at the rear hand-off** (57.7 kg). Carried by no one: it pins where it lies and
the run passes over. Each station leaving its top takes at most 9.3 kN from the hull (DERIVED:
72 kN/m × 0.129 m). When the last one leaves it is free, at rest. *Believable:* it lies where it
lay. *Absurd:* a hop at z −2.03 to −2.18 m. *Fixture:* EXP's hand-off probe, 16 s.

**The board on two bricks: run, board, bricks, ground** (bricks 88.5 kg, 0.250 m tall).
1. The run arrives. The board touches both bricks; the bricks touch terrain.
2. Board: a station at `a` and `b` from the bricks over span `L` needs `F·b/L` and `F·a/L`, both
   pushing: balanced.
3. Each brick: that load falls inside its base: balanced. With the belt's shear it tips before it
   slides if shear over load passes 0.52 (DERIVED: half of 0.259 m over 0.250 m, lay ASSUMED).
   Then the belt slips on the board instead; under the carried fork the brick would tip.
4. All three pin. The hull climbs a 0.30 m step, past its 0.1726 m travel, so the stop bears on the
   board as on a ledge. No row carries more than a piece's weight.
5. Station outside the span: the far brick's reaction would pull. Not balanced: the board is free,
   the face presses its end down, it see-saws, and it pins when it rests.
*Believable:* the board stays on the bricks and the tank climbs it, or the board snaps (below).
*Absurd:* the board inside the bricks (71 to 74 mm in one step, then 1.5 to 3.8 m/s, MEASURED
EXP); a stack that stands when stepped on outside its span. *Fixture:* EXP's phase 2, lowered on.

**An 800 kg chunk under a pivot.** Pinned: 7.8 kN of weight and the load inside its base. The belt
slips over it; the hull's grip there is the pair's friction. *Believable:* still, or slewed at up
to the belt's speed under the carried fork. *Absurd:* rattle, sink, or a spin. *Fixture:* the carry
probe's heaviest chunk under the creeping pivot.

**The heap climb.** The nose meets a chunk on a surface leaning α. Load and grip lean α − atan μ,
and the rest holds inside its own cone: balanced to α = 61.6° (DERIVED: μ 0.624 and 0.570, READ
BUILD-B). Below that it pins and the nose climbs it; above, it is free and the face shoves it
ahead until it rests. Under the hull the loaded chunks pin down to terrain; a chunk whose rest
slips frees what stands on it. *Believable:* a rise between 0.34 and 0.94 m, flank chunks pushed
at up to hull speed. *Absurd:* a piece thrown; the hull on a chunk on edge; a crest that never
gives. *Fixture:* the 48-start drive on the 0.8 m heap, then the owner's drive.

**A long board pinned and snapping (#436).** The same board over a 1 m gap (ASSUMED) with a station
at mid-span. The balance gives the reactions, so the section's moment is known before the solve:
`F·L/4`, 6 kN·m at 24 kN, 72 MPa on the board's section (DERIVED: W 8.3e-5 m³). The hall's rafter
(0.100 × 0.206 m) over the same gap reads 17.5 MPa (DERIVED: W 3.4e-4 m³). Wood's bending strength
is `Unknown` in data; a softwood's lies between the two (ASSUMED, 30 to 60 MPa). With timber cut
again, the pin asks each bond with its section's force, as the support law asks standing
construction. The refused bond parts; next step each half is judged alone, its broken end free
until the face lays it down. Weight enters nowhere. *Believable:* the board snaps, the rafter
holds. *Absurd:* a plank carrying a tank across a gap. *Fixture:* #436's done-when.

## 7. The build, in slices

1. **Pin on fixed matter.** The reader, the verdict for rests on fixed matter, the rank, the
   velocity, the face and its bound; the compliant law deleted. *Kill lines:* a pinned piece
   reports any velocity but its supports'; a loose slab and the same slab fixed lift the hull
   differently; a piece passes the belt's speed plus the overlap speed. *Cheapest refuting
   fixture:* a chunk stood on end, the run driven onto it. It must tip (free), land (jam) and pin.
   It fails on a speed gained in the landing step past the 1.1 m/s bound, on a verdict that
   alternates without the chunk coming to rest, or on a kick to the hull past one station's law.
2. **Chains.** Piece on piece, the split, deliveries to `Ask` and `Push`. *Kill lines:* the board's
   underside below the bricks' tops; the stack standing when stepped on outside its span; on the
   heap, every touched piece pinned and none freed while the owner calls the ride a lump.
3. **The clamp's grip.** Measured loads enter the balance. *Fixture:* B's struck board, the hall
   chunk slid into its free end at 1 m/s. *Kill lines:* the board slides out from under its
   station; a tank is held by a plank for longer than the step's lag.
4. **Snap (#436).** Section forces to bonds; timber cut again.
5. **Forks, each after the owner has felt slice 2.** *Carried.* *Frozen stays frozen:* a run
   bearing on a frozen heap reads it as fixed matter, and thaw waits for a failed balance.

## 8. Server cost (2 cores, 32 Hz, 6 substeps; budget 31.25 ms, mean bar 18.75 ms)

- **Once a step, never per substep.** The reader adds N + L × P bounds checks and the clips that
  pass (READ `rubble.rs`). The walk is one balance a piece: BUILD-B's cost 22 to 31 µs in the edit
  profile, 246 at most (MEASURED). All 63 pieces of the 0.8 m heap: 1.4 to 2.0 ms at that profile
  (DERIVED); the release cost is Unknown. Proposed kill line: over 5 % of the budget, 1.6 ms mean
  (DERIVED), for one tank on the house heap.
- **The solver.** Row counts are unchanged and no saving is claimed.
- **Thaw.** EXP's E0 peak, 1,498 to 1,553 candidates, is the step a frozen heap turns dynamic and
  112 to 137 proxies move (MEASURED). Pinning changes a rank, not a body's kind or tree, so
  releasing any number of pieces in one step moves no proxy: the spike does not recur. The
  freeze's own thaw stays, until slice 5's fork.
- **Ownership.** Each tank's verdicts compute from its stations and the step's immutable poses and
  manifolds. Tanks that share a chain piece form one group: that piece's balance sums their loads.
  Ranks, velocities, face rows and deliveries commit at the pass's boundary in entity order, face
  rows by constraint colour as `apply_laws` writes today.

## Decision

Pin by statics and hold by rank: a trapped piece is a dynamic body one `Dominance` rank up, at its
supports' velocity, read by the sampled support as ground, its load delivered to the chain end.
EXP's E4 held the lone board and failed on the stack, the lever and 14 of 36 carry runs: a load
through a stack does not hold, and pinning is built for that. Build slice 1 and try to break it
with the chunk stood on end. Still open: Avian's schedule order, the heap's ride, wood's strength.
