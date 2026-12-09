# Wall release, attack round from design B (2026-12-10)

Subject: the game's environment destruction model, game state only: how a rammed masonry wall's
cells come free and how the freed blocks first move. Paper only; nothing built or run. Code read at
`17a000c74`. Labels: MEASURED (the trace, `wall-release-trace-2026-12-10.md`, unless another record
is named; one run a case, [brackets] 128 Hz), DERIVED (inputs named), READ (code or a file),
ASSUMED. The follow-up what-ifs (`wall-release-trace-2-2026-12-10.md`) had not landed when this was
written; section 3 says what each of its rows decides.

**Decision.** Build two changes, neither of them a release design. The limiter takes back only
where a solve pass follows (the face-on law). The soil holds only what is in it, so matter standing
above the ground is never unbreakable (the end-on law). B's breach loop, A's pass-on and travel at
birth, and C's dust are not built. A's free-mass answer and C's bearing bound are follow-ons, each
waiting on one reading.

## 1. Design B against the trace

| part of B | verdict | the reading or code |
|---|---|---|
| §4 assumed mechanism, "hold, then cut" | survives, face-on only | the sill matches the piece's 606 to 1401 N·s for four substeps with the block at or under 0.31 m/s; then the limiter takes back 1250 N·s and the block goes from 0.2 to 12.3 m/s in one pass (MEASURED) |
| §4 kill reading 2, holders the loop cannot free | fires, end-on | the holder is buried cell 83, which `bounded::cell` gives no cell (READ, `bounded.rs` l.204), and L5 ends "where the push runs into ground or buried matter". B does not remove the end-on launch |
| L1 to L5, the breach loop between steps | dies as the launch fix | end-on it cannot reach the pier. Face-on it would free the sill a step early on a forecast from a head creeping at 0.31 m/s, where the pass a cut lands in decides the launch, not the kinematics (section 2, C's defect 2). (d) is the warning for any change to every release: 11 of 25, 16 of 34 and 18 of 27 bound-freed pieces moved (MEASURED) |
| §4, "nothing is cut inside the solve by a press the slot saw" | dies | it needs an exact forecast; the sill's budget ran out in-solve under a block the hull never touches. Where nothing is cut at all the hull pays: (c) leaves it 1.18 [1.21] m/s after the step and 0.23 [0.17] m/s at +0.5 s (MEASURED) |
| "no seam call, no fork line" | dies | the face-on law is in the seam: `reaction_bound::limit` |
| §5, the breach rate | unproven, shelved | not a launch law. Stock frees 96 cells by 1 s at 32 Hz against 122 at 128 Hz (MEASURED, one start): read again after section 3's changes, before any breach design |
| §6, "the soil holds what is in it" | survives and widens | B clipped a freed chunk at the ground and kept the centroid rule for what is held. The trace shows the other half: of the 1,944 chunks the soil holds at 0.5 m, 1,374 stand partly above the ground (DERIVED: 3,076 straddle, 1,702 of them not held; MEASURED census, the release probe) and answer there without bound. Cell 83 is one. Section 3, change 2 |

## 2. Designs A and C

**A** named the take-back in advance ("L1 carries the fix") and L1 answers it. The rest fails:

| defect | shown by |
|---|---|
| 1. Its kill reading fires end-on, on both arms | (d): born at 6.28 m/s, the block is stopped to 0.49 m/s, then turns over the same edge to 16.0 [13.2] m/s, 1.63 [1.43] × 2V against stock's 1.46 [1.47]; and warm starts add 12.6 of its 14.3 m/s [11.8 of 14.0] (MEASURED). A §4: then "no release design removes the launch" |
| 2. It keeps the fulcrum | L4: "The centroid rule stays as the rule for what is held"; L2: a buried cell answers "rigidly". Cell 83 stays rigid above the ground |
| 3. `hold()` is what-if (c) in small: the limit lifted by a rule on what stands behind | L2's third arm makes the body's points rigid on a plug with the ground or a buried cell inside `BEHIND`. The pier lies 52° under the level (DERIVED, atan 0.79/0.61; its joint face ASSUMED along the contact normal), so a face push over 7° down has it behind. A's test asserts the outcome, "the body is stopped inside the step"; (c) measured it. The plug is then "born at rest where [it] stand[s]": the trace's starting state, every contact cold between the hull and a rigid pier |
| 4. The first-step model leaves out what the launch runs on | the free mass has "no spin, no friction"; end-on is a spin, −0.8 to −7.4 rad/s, over a pier whose friction is within 3 % of its cap (MEASURED). Both return at birth, as in (d). The earlier verdict read it: a virtual plug "cannot replace a body squeezed against neighbours" (READ, `in-step-parting-review/verdict.md`) |
| 5. Blocks are born inside standing matter | up to 0.14 m into a neighbour slid along, 0.20 m into the next cell at a chain's end (DERIVED in A). The trace clears the overlap only for a block born at rest; in (d)'s moving birth the standing pairs absorb 706 kJ against 179 (MEASURED) |
| 6. `pass_on` is serial work inside the substep loop that changes owners' structure outside `release` | six calls a step, parting cells mid-step on a preload read at the step's start; `release` is where owners' effects commit in owner order (READ, `bounded.rs` l.830). A's risk 4: its readers are "not verified" |
| 7. Left-out physics carries the `Resolution` label | A §2: "no spin, no friction" and a neighbour "not pressed in the step". The label is for a number with a stability or cost reason (READ, AGENTS.md) |

**C** aims at the right matter end-on (the buried pier must be able to give) and its class by
corners is the right type. The rest fails:

| defect | shown by |
|---|---|
| 1. Its own clause fires face-on | C §4 names "the seam's deal or cut" on a bounded far-side point as the case where "the seam is fixed first, on its own, and this design is not sufficient". The sill is bounded and not buried, and the limiter's cut is the law. C §3: "The seam is unchanged" |
| 2. "Which pass leaves the residue ... does not matter" is wrong | the same piece and sill: taken back in a relax pass, 1.86 × 2V; in a biased pass, 0.89 × 2V (MEASURED, one history each) |
| 3. End-on it trades the lever for the take-back, larger | the pier becomes `Footed`, crush-only, at 8.8 kJ (DERIVED: 210.6 kg, 1845 kg/m³ and 77.5 kJ/m³, READ in C) against some 126 kJ the rigid pairs absorb in that step (DERIVED, 179 − 53.0; a coarse ledger). It is spent inside the step while holding 8.5 to 26.5 kN·s, and the unchanged limiter takes that back with the hull's 21.2 to 40.1 kN·s solved against it: 7 to 21 times the face-on 1250 N·s (DERIVED; sizes carried from the stock run, ASSUMED) |
| 4. Its force bound does not decide the fulcrum | the pier's peak is 5.1 MN (DERIVED, 26.5 kN·s over a 5.2 ms substep). `F_c` over its 0.23 m² (DERIVED; 0.5 m along the push ASSUMED) is 8.3 MN at the row's 36.5 MPa and 2.8 MN at the prism's 12.3 MPa: C's unsourced strength (its risk 1) straddles the reading |
| 5. Where no way is open, the crushing work is a hold | the seam counts work as impulse times mean closing speed (READ, `reaction_bound` module doc), and a held block only creeps. A sill priced at 17.9 kJ (DERIVED, 426.1 kg), pressed at 1401 N·s and 0.31 m/s, takes at most 0.43 kJ a substep: at least 41 substeps, 0.21 s, of holding the train (DERIVED). The option lost once for this: "it was a hold" (READ, the 11-21 design). With open air behind it the sill keeps today's price, and defect 1 |
| 6. Neither traced block is shown to be the shed's | C §4 ASSUMES both; no reading gives a way. Both are launched as loose bodies in a later step (every contact cold; the hull never touches 6636): C's K2 case, which it says needs "a larger design" |
| 7. Dust takes server-owned cells off the server | 343 kg at once at 0.8 m, 5.2 t for 6 m of wall (DERIVED in C). No tank rides it and no shell meets it, so it changes what happens: by ADR-0037's test it is the server's. `Fate::Dust` as a `StandIn` for a heap law also carries the cost saving: two jobs |
| 8. A fifth of all chunks get one way by what they are | 3,076 of 14,874 at 0.5 m become crush-only (MEASURED census, READ in C). At the prism's strength "nearly every rammed cell crushes before it shears" (C §2): whether a ram shoves blocks or makes dust hangs on one unsourced number, 77.5 against 8.7 kJ/m³ |

## 3. What I would build now

Two changes, one per law. Together they are the smallest set that could remove both launches.

**1. The limiter takes back only where a pass follows** (the face-on law).
- As built, `limit` cuts a point to the impulse its budget can still pay for in both solves of a
  substep: the hook is called after every normal solve and is not told which (READ, the fork's
  `contact/mod.rs` l.49 and l.372). A cut in the relax solve is the substep's last word, and the
  presser, solved first, is never solved again against the freed block.
- Change: the hook hands the limiter the solve (`USE_BIAS`, one argument). The biased solve is as
  built. In the relax solve a point is never cut below what it held entering the solve; a rise is
  still capped by what the budget has left. `account` counts the relax solve's work as built, so a
  budget overdrawn there is spent from the next substep's first solve, with a relax behind it.
- `Resolution`: the work bound is evaluated to the pass. The overdraw is at most one relax solve's
  work on points that rise no further; the reason is a one-pass solve's stability.
- Fork: one argument on the existing bounded-contact hook, a divergence at its seam
  (`avian_ext::reaction_bound`). No system, no state, no cost; the limiter stays under the
  constraint's own body ownership, so nothing serial is added.
- For it: (d)'s history, where the relax solve returned 6.6 of 13.2 m/s (MEASURED, one history).
  Against stopping here: 0.89 × 2V is still 1.8 times the ram's speed (DERIVED).
- The hull: strengths and works do not change; a cell answers at most one relax solve longer, at
  no more than it held. In a release step the hull's points held 6.1 [6.4] kN·s on the cells it
  spent (MEASURED): 0.11 m/s of the hull if all of it slipped a pass (DERIVED, over 57,000 kg).

**2. The soil holds only what is in it** (the end-on law, and the foot freed in the ground).
- As built, the soil holds a chunk whose centroid is under the ground (`Site::covers`), and what it
  holds is unbreakable: `bounded::cell` gives it no cell, and `fracture::bound` asserts "a body
  presses standing matter above grade" (READ, `bound.rs` l.344, l.386). The message's premise, that
  held matter is under the ground, is false for 1,374 chunks at 0.5 m.
- Change: `Chunk::buried: bool` becomes a class by corners, built at siting from
  `HeightGrid::height_at` (C's enum): `Clear`, `Footed` (corners on both sides of the ground),
  `Buried` (wholly under). Only `Buried` is matter the law does not move. A `Footed` chunk is a
  cell like any other; what holds it to the soil is a ground anchor (`Side::Ground`, READ
  `fracture.rs` l.752) over its section at the ground, at its material's own joint strength
  (ASSUMED: a same-material row exists), priced as any boundary joint. Freed, its body is its part
  above the ground, hull and mass clipped there (B §6, A's L4); what is below makes no body.
  `loose_groups` keeps its form: a live anchor or a `Buried` chunk grounds a group.
- No authored number: the section is construction and site data, the strength the row's. Deleted:
  the centroid rule, the bool, and the asserts' premise. Pricing stays in the per-owner tasks.
- The hull: a strength falls from unbounded to the wall's own, which moves away from F22's item 1.
  Stock, the lever takes 3.2 of the hull's 6.40 m/s in one step (MEASURED); picking the 2606 kg
  block up as free mass takes 0.28 m/s (DERIVED, momentum kept).
- Open: the block presses the pier 52° under the level, so the ground shuts its shear-out and it
  is priced by its shed alone (READ, `walk`; the price is not computed here). If no way opens, it
  stays a fulcrum: follow-on b.

**Follow-ons, each built only on its reading.**
- a. A's L1 alone: a spent budget's points answer as the freed plug's mass, and the plug is born at
  the velocity the solve gave it (the body pays inside the solve; (d) gave it free, its hull pair
  making 437 kJ, MEASURED). Reading: after 1 and 2, first blocks still squirt between V and 2V. It
  replaces "its points do no more work for the rest of the step" (READ, module doc), a contact
  that stops answering by rule: against the 426.1 kg sill the block keeps 3.0 m/s of the piece's
  1615 N·s, not 12.3 (DERIVED, shared over 543.9 kg). Not `pass_on`, `hold()` or travel at birth.
- b. C's bearing bound alone: `σ_c · A` as a force bound on any section, the shed kept, no dust.
  Reading: a `Footed` cell with every way shut still levers a block. Owed first: the strength a
  cell bears at (C's risk 1).
- c. The warm start stays stock. Once the block was free, the passes returned a stale 1615 N·s
  whole (MEASURED, face-on substep 5); end-on they return 14 and 15 % with the pier still holding
  (MEASURED). I read the warm start as the lever's carrier, not a third law (ASSUMED). Reading
  that reopens it: with the pier bounded, the block still gains at warm starts as the plate parts.

**Not built:** B's breach loop; A's `pass_on`, `hold()` and travel at birth; C's `Way::Crush`, the
shed's deletion and `Fate::Dust` for cells.

**What trace 2 decides.** "The limiter spending only in the biased solve" is change 1 if its relax
solve neither cuts nor lets a spent point rise. "Bounding buried contacts" is change 2's effect
without its foot. "Both" is the set. If "both" leaves a first block over 2V, the set is not enough
and follow-on a is the next build. If it leaves the hull under stock's 3.17 [3.07] m/s after the
step, the bound it used is a hold and follow-on b's question comes first.

**Kill lines for the build** (the trace's three cases and the probe's starts; no fix round): a
first block over 2V; the hull after the end-on first step under stock's 3.17 m/s; a body born with
a corner under the ground; a cut below a held impulse in a relax solve.
