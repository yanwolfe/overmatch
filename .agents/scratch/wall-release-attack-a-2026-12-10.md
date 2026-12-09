# Wall release, attack round, design A's author (2026-12-10)

Subject: the game's environment destruction model, game state only: how a rammed wall's cells come
free and how the freed blocks move. Paper only. Read: the trace (`wall-release-trace-2026-12-10.md`
and its `cells.txt`, `held.txt`, `second.txt`), designs A, B and C, and code at `17a000c74`. The
follow-up what-ifs (`wall-release-trace-2-2026-12-10.md`) had not landed. Labels: MEASURED (the
trace unless another report is named), DERIVED (inputs given), READ, ASSUMED. [Brackets] are 128 Hz.

**Decision.** Design A is withdrawn: its own kill reading fired twice. Build two small changes
instead, one per law the trace found (section 3): the ground line, and a cut that waits for a pass
that can answer it. Neither B nor C. A's foot law survives, widened; A's free mass is held in reserve.

## 1. Design A against the trace

| part of A | verdict | the reading |
|---|---|---|
| the kill reading (section 4) | fires, both clauses | What-if (d): a block born at 6.28 m/s with the hull at 6.40 is stopped (0.49 m/s after substep 2's warm start) and still leaves at 16.0 [13.2] m/s, 1.63 [1.43] × 2V against stock's 1.46 [1.47]. And warm starts add +12.6 [+11.8] of the block's 14.3 m/s: outside the solves A changes |
| the mechanism assumed: a block at rest spends no budget, so bounded cells are anvils all step | dead | The bounded cells are spent: 53.0 [52.2] kJ counted, 47 to 86 of 204 points cut a pass from substep 3. The anvil that never lets go has no bound at all: buried cell 83 (`bounded.rs:204`, READ). The probe's 42.2 kN·s point at (−0.43, +0.79, −0.44), which A read as a standing cell, is that pier (0.61 back, 0.79 up; DERIVED, √(0.43² + 0.44²) = 0.62) |
| L3, born as moved | dead as the launch's cure | (d) is its velocity half and the lever stays. Its travel half answers an overlap that asks 0.8 to 2.0 m/s (MEASURED, the probe). Not worth its machinery now |
| L2, the push passes on | dead for the launch, and one branch is harmful | Its third branch answers a ground-backed plug rigidly, and A's L4 made every foot chunk ground to it. That is what-if (c) by rule, and (c) stops the hull: 1.18 [1.21] m/s after the step, 0.23 [0.17] by +0.5 s, 47 cells by 1 s against 96. It also makes more of what the end-on law needs: rigid supports beside supports that let go. Its breach-rate job is unproven and carries the yield's price and the chain's end |
| L1, a spent budget answers as its mass | survives as an idea, in reserve | The face-on law is the reading A named ("the excess arrives in the solve after a standing budget is spent and its held impulse is taken back"). With L1 the sill's 426.1 kg shares the piece's 1615 N·s with the 117.8 kg block: 3.0 m/s (DERIVED) against 12.3 measured and the piece's 5.0. But it depends on the mass ratio (a cell lighter than the block still leaves it over the presser's speed) and leaves the pass order, which is the law the trace names |
| L4, the foot | survives, and must widen | Cell 83 is "buried" by its centroid yet stands 0.29 m proud of the ground; cell 11, the face-on sill, is 0.56 m under and 0.81 m proud (MEASURED, `cells.txt`). A kept the centroid rule: wrong. Section 3, change 1 |
| deleting F22; the cost section | withdrawn | They followed L2 |

## 2. B and C against the trace and doctrine

**B, the ram pays for the breach.** B read the hold-then-cut correctly and named the reading that
kills it; that reading is the end-on case.

| defect | what shows it |
|---|---|
| its kill reading 2 fires end-on | "If that cell is buried ... B does not remove this launch" (B, section 4). The holder is buried cell 83; B's loop ends "where the push runs into ground or buried matter" (L5). Along u the block gets −52.0 m/s from rigid cells, −7.8 from bounded cells and −0.9 from terrain and its neighbour: B can reach 13 % of the opposing impulse (DERIVED, 7.8 of 60.7) |
| it builds the lever's condition | The trace's law is "rigid contact at a support no strength bounds, beside supports that let go". B frees the bounded supports before the step and leaves the pier |
| the cut stays in the seam; B bets it is never reached | "No seam call" (B, decision). Face-on, B's loop does start from chunk 3 (spent at tick 432 under body 6422's press, 43.1 kJ counted, `held.txt`), and frees the sill only if L3 holds at "the head's closing speed": the head is a block born at rest and held at or under 0.31 m/s through substep 4's biased pass. B's L2 leaves "a press that pays by a persisting force" to be "paid inside the solve, as today", and that is this case: a sill spent over four substeps by a push through two loose bodies. Every misprediction (B's P4) and every first-touched generation meets the take-back unchanged |
| prices | B sizes its loop on `W` 3 to 10 kJ (READ there, 11-21 fixtures): "5 to 27 generations fit in one step". The three traced first blocks took 39.3, 39.8 and 43.1 kJ before they were spent (`held.txt`): 4 to 14 times that (DERIVED) |
| doctrine: it asks how heavy the body is | L1 and L2 gate parting on `E = Σ ½ m_i c_i²` (ADR-0041, as briefed) |
| doctrine: a charge outside the solver, on a prediction | L4 writes velocities between steps and parts a block before any force did the work: the ledger the narrative rejected as "a rule in disguise" (READ, "What the tick decides"), as B's own risk 5 says. It replaces "nothing is predicted" with a prediction |
| no evidence | None of the four what-ifs tests it; its P1 was not run |

**C, a wedged block crushes.**

| defect | what shows it |
|---|---|
| the seam is the face-on law, and C leaves it | "The seam is unchanged" (C, section 3) against "the seam is fixed first, on its own, and this design is not sufficient" (C, section 4), written for this reading. The face-on block is K2's case: already loose, squeezed between a piece and a bounded cell |
| its bound on the pivot does not bind | C makes cell 83 `Footed`, bounded at `F_c = σ_c·A`: 0.114 m³ over its 0.715 m is 0.16 m², 5.8 MN, 30 kN·s a substep (DERIVED from 210.6 kg, 1845 kg/m³ READ in C, 36.5 MPa, 5.2 ms; the section ASSUMED across the vertical) against at most 26.5 held (MEASURED). A pivot's point does not move, so `W_c` is never reached. The lever stays. At the prism's 12.3 MPa the bound is 10 kN·s and binds: the launch would turn on the strength C says is not yet sourced (its risk 1) |
| it multiplies near-rigid supports | 3076 chunks at 0.5 m become `Footed` (C, section 6), each holding 5.8 MN that "never binds at speed" (C's table): 12 to 23 times a single-leaf bound of 250 to 470 kN (DERIVED; READ in B). Today 1374 straddlers are rigid (DERIVED, 3076 − 1702). "No shot, crack or lost support makes it a body" is a rule on one kind of chunk |
| the premise is not measured | The launched blocks are "ASSUMED products of the shed" (C, section 4). The trace records no way. The end-on block is 26 chunks with bounded cells ahead, above and beside; C's P1 is still owed |
| crush would win nearly everywhere | Chunk 3 took 43.1 kJ before the bound freed it (`held.txt`); C's price for it is 7.9 kJ (DERIVED: 77.5 kJ/m³ × 0.064 m³ + 117.8 kg × (5.0 m/s)², the presser's speed ASSUMED the piece's). One sample, but at such prices a rammed cell is dust, not a block: C's "factor of 3" for shear-out (risk 1) is the other way |
| doctrine: matter leaves the shared world by the tonne | 5.2 t for 6 m of wall (DERIVED in C): its cover, support and heap. Yan's direction puts small rubble on the client; a 145.5 or 343.4 kg server cell is not small rubble. `Fate::Dust` stands in for a granular law, turning freed cells to dust was tried and lost (READ, narrative), `m·v²` is charged for rubble that then does not exist, and a client effect and a protocol bump sit on the critical path |

## 3. What I would build now

The two launches have two causes, and each has a small change that comes from a truth, not a rule.

**Change 1, the ground line (the end-on pivot).** *Law fixed: a support no strength bounds, beside
supports that let go.* The soil holds exactly the part of a chunk that is in it; the part that
stands proud is wall, with the wall's strength.
- At siting, from data (`Live::sited`, ADR-0014): every chunk with corners on both sides of the
  ground gets the ground level under it. 3076 of 14,874 house chunks at 0.5 m (MEASURED, the
  probe's census).
- The proud part is a cell like any other: `bounded::cell` returns it (`bounded.rs:204`), the walk
  prices it (`fracture/bound.rs:344, 386, 399`), its ground joint is its section at that level. A
  push down into the ground still finds no way, and the ground bears it: the one rigid answer left.
- Freed, its body is the proud part: hull and mass cut at that level (A's L4 and B's section 6
  agree; C's unfreeable stub is rejected above).
- Deleted: the centroid rule (`Site::covers` as the test of what is held), and "a buried cell" from
  the list of matter the law does not move (`bounded.rs:14`, `:187`).
- Expected, to be MEASURED: pier 83 held 8.5 to 26.5 kN·s a substep, 1.6 to 5.1 MN (DERIVED over
  5.2 ms). Bounded, it holds what its section's ways price, and the hull's hold that balanced it
  (21.2 to 40.1 kN·s) falls with it. The block is shoved and tips; it is not levered.

**Change 2, the cut waits for a pass that can answer it (the face-on take-back).** *Law fixed: the
presser's impulse, solved against a held block, lands on a free one.* In the seam only
(`reaction_bound::limit`): a budget is spent, and its points cut below what they hold, in the biased
solve alone; a relax pass that would overspend keeps what the biased pass left, and the cut comes
in the next substep's biased solve, with a relax pass after it.
- A `Resolution` of the pass order, stated as one: it says when in a substep a bond's failure is
  applied, never what the bond bears. The overspend is at most one relax pass at the bond's own
  strength, inside the narrative's named residual (overshoot within a substep, READ).
- The seam is told the pass by a system between `SubstepSolverSystems::SolveConstraints` and
  `Relax` (READ `schedule.rs`); if a flag cannot carry it, one argument on the existing hook.
- Expected from run (d)'s history, the one MEASURED instance: cut in a biased pass, 13.2 m/s, the
  relax after it returns 6.6, and the block leaves at 6.7 m/s, 0.89 × 2V. It is still 1.52 times
  its presser's 4.4 m/s (DERIVED).

**The hull's warm start on a separating face** (+3.7 [+4.4] m/s in substeps 5 and 6, the only place
the end-on block passes 2V): no change of its own. Its hold is sized against the pier's; change 1
removes what it balanced. This is DERIVED, and "both together" tests it.

**The smallest set that could remove both launches without holding the hull** is changes 1 and 2,
which are the follow-up's "both together". Neither can hold the hull: change 1 turns a rigid hold
into a bounded one, and change 2 extends a spent hold by one relax pass at its own strength. What-if
(c) is the opposite move, and it is the only one that stopped the hull.

**Kill lines, on the follow-up report:**
- "Both together" leaves either case over 2V: the set is not enough. Face-on, add A's L1 (the cut
  answers as the cell's mass, 3.0 m/s in the traced case, DERIVED). End-on, the warm start on a
  separating face is then a law of its own, and an engine default to question before any seam.
- The hull leaves the release step more than 0.37 m/s under stock's 3.17 [3.07] (the most (b) and
  (d) moved it, DERIVED), or frees fewer cells by 1 s, case for case, than the least of (a), (b)
  and (d): 92, 100 and 59 (MEASURED). Then the hull is being held: watch item 1.
- Not on that report, but a kill for the build: with change 1 a foot row gives way under a wall at
  rest. The ground joint's price is then wrong, and that is law or asset data, never a clamp.

**Not built now:**
- A's L2 and L3, B's pay-ahead loop, C's crush and its `Footed` class.
- F22 stays as it is: nothing here touches the breach rate.
- The row that unzips along a wall, which A and B both reach, and the shed's `κ = 1` stand-in that
  C deletes, are one open question (how a shed plug leaves). It is not needed for either launch.

**Owed before a build,** beyond the follow-up report: the trace's caveat is one start a case, so
the nudged starts (18 and 42) under "both together"; and the foot census again after change 1.
