# Attack round, from design B (2026-12-06)

Subject: the game's track and rubble physics, how a tank's belts bear on loose building pieces;
game state only. Paper only. A = `pinned-piece-design-a-2026-12-06.md`, C =
`pinned-piece-design-c-2026-12-06.md`, B = `pinned-piece-design-b-2026-12-06.md`; REPORT and AUDIT
as there (all in `.agents/scratch/`). Vendor paths are under `vendor/avian3d-0.8.0-overmatch/src/`.
Numbers are MEASURED, DERIVED (inputs named; an ASSUMED input says so) or READ (source named).

## 1. Design A: the law carries it

**Engine facts hold.** `initial_separation` enters every substep's separation (READ,
`dynamics/solver/contact/mod.rs` lines 82, 236, 353); the belt hook's friction budget is computed
game-side (READ, `src/avian_ext/surface_motion.rs` line 324); `contact_pairs_with` exists (READ,
`contact_graph.rs` line 454). No vendor line is needed. Its cost, 0.03 to 0.5 ms, is plausible.

**The case most likely to break it: a station over a free stack.** A's H4 rule: a piece whose chain
ends on a sliding flank piece is free.
1. Two cells rest on a flank piece on a 35° slope (ASSUMED, rubble's repose); a station bears on the
   top cell. Mean cell: 0.24 m, 26.9 kg (DERIVED: the fixture house's 15.71 m³ over 1,077 chunks,
   MEASURED in `construction-destruction.md`, × 1845 kg/m³ READ).
2. The flank piece slips under any vertical share, since tan 35° = 0.70 passes μ (0.65 brick on
   brick, 0.57 on terrain, READ). Both cells are free this step.
3. The station reads the next held surface, a cell or two lower. A's stations are massless (A §1),
   so the shoe's face moves there in the same step and sits 0.24 to 0.48 m inside the free cells.
4. Avian removes overlap at its bias, 7.26 /s between bodies (A's figure), scaled by `mass_scale`
   0.94 at 24 Hz: 3.6 % a substep, 20 % a step (DERIVED). The face stays inside the cells for about
   ten steps, 0.3 s, to 11 % left (DERIVED: 0.80¹⁰). The relax pass takes the bias velocity back, so
   nothing flies; the cells are shoved aside at 1.6 to 3.3 m/s while the belt passes through them.
5. The hull loses that station's support in one step and drops a cell's height.

Defect: the standing limit "no pieces passing through", and a jolt where a real wheel follows the
yielding cells down. **Fixture:** two cells on a 35° flank piece under a station at rest; refuted
if a belt face overlaps a piece by more than 10 mm for more than one step.

**A held piece is about 330 times too slippery sideways.** Its friction in the solver is its
weight's: a held brick resists 0.57 × 38 N = 22 N where the truth is 0.57 × 12.44 kN = 7.1 kN
(DERIVED). A names it (its point 7), but its H4 needs held pieces to stay put. **Fixture:** a held
brick under a station, nudged sideways by a loose cell at 0.5 m/s; refuted if it moves over 1 mm.

**H4's snap figure takes the wrong strength and the wrong piece.** "A brick bridging 0.2 m snaps
above 1.35 kN" applies the mortar seam's 0.69 MPa (READ, the brick row's masonry modulus of rupture)
to a brick's section. A fired unit's own flexural strength is about 3.7 MPa (DERIVED: 0.1 of the
row's 36.5 MPa compressive, ratio ASSUMED), which gives 7.3 kN for that brick. And the heap's pieces
are cells, which snap at 26.5 kN bridging their own length (DERIVED: `4·f·W/L`, f 0.69 MPa, W
2.3e-3 m³). Singles go to dust far less often than H4 says, and where they do, the heap loses the
volume it needs to pack (A's point 2). **Fixture:** A's own census; refuted if most loaded singles
stay under rupture.

**Rules.** A's inert run rows are a contact that stops answering, which the standing limits bar,
and the piece reaction law ADR-0041 rejected returns. A's case for both is sound; both are the
owner's call.

## 2. Design C: statics decides

**Engine facts hold.** Inserting `RigidBody` drops a body's pairs (READ,
`collision/narrow_phase/mod.rs` line 148, `remove_body_on::<Insert<RigidBody>>`); static-static
pairs are skipped (READ, `collision/broad_phase/bvh_broad_phase.rs` line 135).

**The case most likely to break it: H2, the pivot brick, solved right.**
1. The belt slides over the ground at 0.24 m/s (MEASURED). If the brick stays, the belt slides over
   the brick, and the friction on its top is kinetic: 0.624 × 12.4 kN = 7.74 kN (DERIVED, C's pair
   value), fixed in size, not a cone.
2. The ground's cone holds at most 0.570 × 12.44 kN = 7.09 kN (DERIVED). No static solution exists.
   The one consistent motion is the brick sticking to the belt and sliding on the ground.
3. C's LP finds "held" only by treating the sliding top's friction as a cone and choosing 7.09 kN. C
   admits the brick should move (its O1), but the cause is an error in the statics, not a choice.
4. Solved right, the brick is yielding, and a yielding claim keeps the run's law in the solver. That
   is the slice 2 lane branch's case, whose pivot brick reads 3.424 m/s against the guard's 0.708
   (MEASURED, REPORT §12). C's own target case returns red.

**Fixture:** C's LP with kinetic friction on a pair that slides, on H2, then the throw probe's pivot
brick; refuted if the brick stays held, or stays under the guard once yielding.

**"Yielding pieces carry momentum, never the station's load" is false for sliding.** A piece that
slides under a station keeps the station's normal load through its supports; only one that tips or
falls clear sheds it. Q4's bound, `b·d/sin α` = 2.2 m/s, covers the run law's push alone, not the
support's store. Under that law the store threw the brick at 3.42 m/s and the small piece at
5.35 m/s, and the heap's fastest pieces peaked at medians of 5.9 and 7.2 m/s (MEASURED, REPORT §12).
**Fixture:** C's own wedge sweep at the brick's and the small piece's mass; refuted if a yielding
piece passes 2 m/s.

**Cost and rules.** At 5 m/s C counts 4 to 32 joins and as many releases a tank a step (DERIVED in
C). Each drops every pair of the piece, its neighbours' included, and they return cold. Cold starts
fed the slice 2 failure (152 of 192 pivot steps, MEASURED, REPORT §12), and the churn adds more on
the yielding path. The switches are unpriced. So the 2026-11-10 ruling C leans on ("where faster and
simpler") is not yet met, and it was given for settled rubble, not for pieces under a moving tank.

## 3. What makes a heap of bricks give way under 57 tonnes

Loads: 35 kN a station at rest (DERIVED: 57 t READ `tiger_1.tank.ron`, 16 stations READ, an even
share). A track presses about 107 kPa (DERIVED: a 0.725 × 3.6 m footprint a side ASSUMED). About six
mean cells lie under a station (DERIVED: a 0.725 × 0.45 m patch ASSUMED), about 6 kN each, and
about 2 kN on each of three contacts.

| Mechanism | Magnitude (DERIVED) | What it does |
|---|---|---|
| Crushing at point contacts | The patch grows to F/σ_c: 1.0 cm² at 2 kN and 20 MPa (the owner's 10 to 30 MPa anchor, READ). A cube corner (section 2.6δ² along its diagonal) sinks 6.2 mm, a 0.1 m edge 0.5 mm; through 3 to 4 layers, 2 to 25 mm | Shaves corners, makes fines; never tens of centimetres |
| Snapping across a gap | A brick lying flat over 0.2 m at 7.3 kN; a mean cell over its own length at 26.5 kN (section 1). Force chains carry several times the mean contact force (ASSUMED, a granular commonplace) | Collapses arches over voids, so what lies above drops a piece's size |
| Sliding and rolling | Loose dumped rubble bears 39 kPa in local shear (φ 35° ASSUMED, 25° after Terzaghi's ⅔ rule; N_γ 10.9; γ 9.95 kN/m³ at porosity 0.45 ASSUMED). Dense rubble bears 468 kPa (φ 40°, N_γ 109, porosity 0.35) | Against 107 kPa a loose heap is punched: packing from porosity 0.45 to 0.35 settles 15 % of its depth, and its flanks flow out. This is the give itself: tens of centimetres |

**So:** a loose heap gives way by rearrangement, pieces sliding and rolling until it is dense, with
snapping opening the voids it packs into; crushing adds a few centimetres. A dense heap carries the
tank. This corrects B's own H4, which took general shear (140 kPa): right for dense rubble, wrong for
the loose heap a fallen house leaves.

**Which design can host it honestly.**
- *Rearrangement* needs every contact on the load path to carry the load, with friction scaled by
  it, while the pieces move. B does this in the solver. A's held pieces are rigid spacers with weight-
  scale friction in the solver, and its per-body split cannot see a coupled move (its point 3). C's
  held pieces are static.
- *Snapping* needs each piece's forces, which all three have, and something to break inside a cell,
  which none has. A's dust also removes the volume packing needs.
- *Crushing* needs a yield at each contact: force capped at σ_c·A(δ), the crushed depth kept. B can
  host it at the solver's points: the fork's per-point limiter (`NORMAL_LIMIT`, READ
  `contact/mod.rs`, today `reaction_bound`'s alone) caps the force, and `initial_separation` keeps
  the depth. A can host it only in its law, where the solver's positions do not follow. C cannot.

**What it takes in B:**
- Rearrangement: nothing new.
- Snapping: a cell fracture level. Either a second bake level, a cell's bricks as sub-chunks on the
  brick row's seams (about 7 bodies for a mean cell, DERIVED: 26.9 over 3.87 kg), or a runtime
  planar cut of a convex cell at its bending plane, which keeps volume but needs the cut on the wire
  and in the view. The owner's call.
- Crushing: a crush yield last, since it is worth only centimetres.

## 4. What I take, and my pick

**From A:**
- Its two-face Coulomb verdict as an oracle B must reproduce emergently (held while
  μ_t·F ≤ μ_g·(F + mg), else dragged), with its fixture of belt friction below, then above, the
  ground's.
- Its heap census, run with B's walk to log path loads, contact forces and bending stresses: it
  prices B and predicts what would snap. And `contact_law`'s contactors as the crush patch geometry.

**From C:**
- Its LP as an instrument only: the held share predicts a lump for any design.
- Its wedge sweep as B's fixture for the no-history split (B's point 4), with its self-locking angles,
  61.7° and 65.0° (DERIVED in C), as the expected boundary.

**A gap all three share:** the hull's stops and belly pinch light pieces in the solver, where no law
names the load (a stop on 3 of the 19 fast pieces, MEASURED, AUDIT). B has no known load to
reference there; it stays as main has it.

**I still pick B.** A and C take the station's load out of the solver only for the pieces their
verdicts hold, and hand the rest back: C with the full load (the slice 2 failure, which its H2 hides
by a statics error), A with a shoe face placed inside the free pieces. B has no such boundary: one
law carries every piece on the path. Only B lets the heap's main give, rearrangement under
load-scaled friction, emerge. Order: B's throw probe, to kill or keep it; the census on the heap;
the 48-start drive; then, if a lump shows, the cell fracture level before any crush yield.
