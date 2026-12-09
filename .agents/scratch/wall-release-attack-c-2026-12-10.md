# Wall release, attack round: design C against the trace, and A and B (2026-12-10)

Subject: the game's environment destruction model, game state only: how a rammed wall's cells come free
and how the freed blocks first move. Paper only. Read: the per-solve trace and its `cells.txt`, designs A,
B and C, and the code at `17a000c74`. Labels: MEASURED (the trace unless named), DERIVED (inputs given),
READ, ASSUMED. [Brackets] are 128 Hz, as in the trace. The follow-up what-ifs
(`wall-release-trace-2-2026-12-10.md`) did not exist when this was written; section 3 predicts them.

The trace's two laws, named here. **T1, the take-back** (face-on): `reaction_bound::limit` cuts a point to
what its budget has left, below what it held, in a relax pass, after the presser's contact was solved
against the hold. **T2, the fulcrum** (end-on): a block turns about a buried chunk, which `bounded::cell`
gives no cell (`bounded.rs:204`, READ), beside bounded cells that let go.

## 1. Design C against the trace

**Survives.**
- The premise, as the price of matter that cannot leave. T2 is a support no strength bounds, and C's
  bearing law is the only price in the three designs for one; B's own kill reading names "a crush law" as
  the missing truth. C's foot already reaches the traced pier: chunk 83 stands 0.29 m proud with its
  centroid 0.10 m under the ground (DERIVED, `cells.txt`), so it straddles, is `Footed`, and can crush.
- Neither traced block is made (ASSUMED until C's way census, P1). Block 6388 is 26 chunks on its pier
  with standing cells ahead, above and beside: no shear-out frees it. Chunk 3 has the sill ahead, and the
  sill straddles too (centroid 0.14 m above the ground, reaching 0.56 m under, DERIVED), so the walk shuts
  there and chunk 3 crushes.
- Sections 5 to 7 (the breach rate, the foot, the cost): the trace does not touch them.

**Dies.**
- "The design does not need to know which pass leaves the residue", and "the seam is unchanged". T1 is
  made by the seam, in its last pass. C had the branch ("the seam is fixed first … this design is not
  sufficient") with the sign wrong: the bounded point does not keep pushing, it takes back.
- Jaw 2, "the anvil gives". The anvil giving is T1. Under C the footed sill is bounded by its crushing
  work, and the 192.6 kg piece the hull pushes into it is a loose block between a presser and a budget.
  When that budget runs out in a relax pass the piece keeps the hull's substep impulse: 1.8 kN·s (MEASURED,
  substep 4) on 192.6 kg is 9.3 m/s over its 5.0 (DERIVED). C alone moves the launch one body back.
- The row's 36.5 MPa. It bounds the pier at 25 to 29 kN·s a substep (DERIVED: 210.6 kg and 0.715 m tall,
  `cells.txt`; plan 0.32 × 0.5 m ASSUMED; pressed 0.61 along and 0.79 down, so `A` is 0.13 to 0.15 m²),
  against the 8.5 to 26.5 it held: it barely binds, and the lever stays. A cell is masonry, and the row's
  modulus is already derived from the masonry's 12.3 MPa. There the pier is bounded at 8.4 to 9.6 kN·s a
  substep, binds in substep 2, when the block's centre moves at 3.8 m/s (DERIVED, 2.1 rad/s × 1.8 m), and
  crushes for 1.0 kJ (DERIVED, 8.7 kJ/m³ × 0.114 m³). The trace closes C's risk 1: 12.3 MPa.
- "Which way: the least work". At 8.7 kJ/m³ a 0.5 m cell crushes for 0.69 kJ where a single leaf shears
  out at 3 to 10 kJ (READ, the 11-21 fixtures), so a slow push would crush its plug on work done at a
  tenth of the crushing force (DERIVED: 250 to 470 kN, READ, against 3.1 MN). That is C's kill line K5,
  met on paper. A way is entered when its force is reached: the force-first choice stays, as built.

**Changes.** `Buried` is a cell too: every chunk a contact reaches has a strength. A fulcrum does almost
no counted work, because it does not close, so it lets go only when its force bound binds; then it closes
and is spent within the substep. The limiter change of section 3 joins the design.

## 2. A and B

**A: free mass in the step, pass-on, born as moved.**
- Its mechanism is contradicted. A: a block born at rest has `c0 = 0`, so a standing cell "stops it at no
  counted work, its budget is never spent". MEASURED: 53.0 [52.2] kJ counted on the bounded cells in that
  step, 47 to 86 of their 204 points cut a pass from substep 3, the sill's budget run out. The anvil that
  never gives is the one with no budget: the buried pier.
- Its kill reading is met end-on by what-if (d). Born at 6.28 m/s along the hull's travel, the block is
  stopped to 0.49 m/s and then turns over the same edge to 16.0 [13.2] m/s. A: "then the starting state is
  not the cause and no release design removes the launch". (d) lacks L1 and L2, but neither reaches T2:
  L2's third case makes the pier rigid by rule ("the ground, a buried cell … answer rigidly"), and L1 and
  L3 carry no spin, where the launch is spin (−7.4 rad/s; the centre at 10.6 m/s against the face's 3.5).
  A's bound for an anvil at an angle, 1.41 c from a wedge, does not bind a body that turns: 3.0 here
  (DERIVED, 10.6 / 3.5).
- T1 is A's "reading that reshapes it", and L1 is aimed at it. But the fault is when the answer drops,
  not how far. L1 swaps nothing for the freed mass's answer in the same call: the sill's point still falls
  from 1250 N·s to about 28 (DERIVED: 0.31 m/s over `K + 1/m`, 117.8 and 426.1 kg, no spin) in that relax
  pass, the block still takes the presser's 1615 N·s, and the sill's mass catches it a substep later. That
  works where the freed mass is heavy and in the way, and throws two bodies where it is light.
- L4 keeps the centroid rule, so the 1374 straddling chunks it holds at 0.5 m (DERIVED, 3076 − 1702, the
  probe's census) stay rigid, unbounded curbs. Chunk 83 is one. The clip cuts only the other 1702.
- Doctrine. L1 is a second solver inside the seam: a private body with mass, velocity and travel, no
  friction, spin, bias or warm start, beside Avian's. `pass_on` prices and parts between substeps, serial,
  on a preload from the step's start: the 12-01 design that was not built. L2's rigid case is a rule on a
  kind of backing. The test `a_breach_runs_as_far_at_any_step` pins an emergent set, against A's own
  one-stage-a-substep `Resolution`. And its "honest consequence", six cells a step loosened and
  bulldozed, is F22's item 5 and the 11-21 design's absurd end, by design.

**B: the ram pays ahead, between steps.**
- Its kill reading 2 is met end-on: the points that hold the block are on a buried cell "the loop cannot
  free". By contact the rigid cells take 52.0 m/s of the block's gain along the hull's travel and the
  bounded cells 7.8. B: "the missing truth is then … a crush law, which is not B's premise".
- It widens T2's other half. The law is a rigid support "beside supports that let go", and (c), the one
  what-if that removed the excess, is the one where they do not. B frees them a step sooner and leaves the
  block alone on its pier (ASSUMED from the law's form; not measured).
- T1 stays. B removes this sill if its loop reaches it (1.20 MJ pays), but L6's holders are the as-built
  bound and the seam is "untouched": a budget the closed form mispredicts still runs out in a relax pass.
  B's P4 counts those; the trace prices one, 0.2 to 12.3 m/s in a pass.
- Doctrine. The work a body does on a bond gets a second owner: counted in the solve by `account`, and
  charged again between steps by a write to `LinearVelocity` from a closed form, the family of the deleted
  hull sweep (B's own risk). Its law reads how heavy a body is (`E = Σ ½ m c²`) to decide a parting, where
  as built only the solve knows mass and the law reads work done (ADR-0041: "Nothing asks what a body is
  or how heavy"). It parts bonds on a prediction, which the 12-01 review ruled out (B's own risk). And the
  hull's energy pays for 120 to 400 generations (DERIVED, 1.20 MJ over 3 to 10 kJ) at 5 to 27 a step: the
  absurd end is the expected one, and B's remedy for it is a law it does not have (the shed's `κ = 1`).

## 3. What I would build now

Neither A nor B, and not C whole. The trace shows two faults in how contact is bounded, not in how a
block is released. Two changes, and they are the smallest set that could remove both launches:

1. **A budget cuts where the solve can still answer** (T1). In `reaction_bound::limit`, when the solve is
   the relax, the cut stops at what the point held; what that overdraws is counted by `account` and drawn
   at the next substep. A `Resolution`: one cut a substep, in the pass that has a successor. Evidence:
   (d)'s history of the same piece and sill, cut in a biased pass: 13.2 m/s, the relax returns 6.6, and
   the block leaves at 6.7 m/s, 0.89 × 2V (MEASURED, one start). The pass is `USE_BIAS` at the fork's
   call (READ, `contact/mod.rs`): one argument on the existing hook, a divergence at its own seam.
2. **Every chunk a contact reaches gives at its bearing strength** (T2). `bounded::cell` stops refusing
   soil-held chunks; `fracture::bound` prices a cell with no way out by `F_c = σ_c · A` and
   `g_c · V + m · v²` (C's law, σ_c the masonry's 12.3 MPa as a row fact); `release` wears a spent one to
   `Fate::Dust` (the record's existing `Dust`). What Yan approves is small: a stub the soil holds turns to
   dust once a body has paid for it. No wall cell leaves the server.

**Why neither holds the hull (F22's item 1).** Change 1 moves a release by one pass at most. Change 2
lowers a hold: the pier returned 121.6 kN·s along its normal in the step (DERIVED, the six substeps
summed), 74 of it against the hull's travel (DERIVED, × 0.61), of the 189.8 kN·s the hull lost; the
block's whole momentum at the hull's speed is 16.7 kN·s (DERIVED, 2606.3 kg × 6.40 m/s). Today's step is
itself a hold: half the hull's speed in 31 ms. The hull should leave it faster than 3.17 [3.07] m/s.

**Predictions for the follow-up what-ifs, and the kill lines.**
- Limiter only: the face-on block under 2V; end-on unchanged, since the pier has no budget to cut.
- Buried only: the price decides. A bound over 26.5 kN·s a substep changes nothing.
- Both: both blocks under 2V, the hull over 3.17 m/s after the step. Kill: the hull slower than stock, or
  the 118 kg block still over 2V.
- If "both" leaves the end-on block over 2V with the plate separating while its constraint holds 24 to
  31 kN·s, the rest is the warm start (coefficient 1, READ) carrying a squeeze into a substep where the
  holders are gone, and no design here covers it. The truth to price then is the loose block's own
  strength: 31 kN·s a substep is 6.0 MN (DERIVED) through a column the bound treats as rigid. The global
  warm-start coefficient is not the lever: resting heaps need it.

**After those two, in this order, each on its own measurement.**
3. The foot for the chunks the soil does not hold (1702 at 0.5 m): C's `Footed`, held and crush-only.
   After change 2 they are not "stubs … that nothing breaks", B's reason to clip, and no hull is cut. It
   fixes the probe's third launch, a body born in the ground, which the trace did not cover.
4. Crush replaces shed (C's jaw 1), force-first, at 12.3 MPa: only when the way census says the launched
   columns were shed products, and only on Yan's word about whole cells leaving the server. After 1 and 2
   the launch no longer needs it; its case is the breach rate and the body count.
5. A's L1 waits on one reading: change 1 still leaves a block at 1.5 times its presser's speed (6.7
   against 4.4 m/s, MEASURED in (d)). If that reads badly in play, the freed mass's catch is the next law.

**What stays wrong under 1 and 2.** A plug is still born up to 0.11 m inside the nose and pushed out at
0.81 m/s (the probe: MEASURED, DERIVED): the first half of F22's item 2. Work done below a way's force
still counts toward it (as built), so at 1.0 kJ a stub wears out under repeated light blows. And one
start a case stands behind every reading here (the trace's own caveat).
