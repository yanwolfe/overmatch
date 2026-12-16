# Bound law premise (#445), 2026-12-17

Subject: the game's building-destruction model, game state only: what a standing brick or timber
cell holds when a body presses it. A read-only premise check before a third build round. Nothing
was built or run; every number is labelled MEASURED (by an earlier lane, in the note named), READ
(from a file or a source, named), DERIVED (here, inputs given), ASSUMED or CLAIMED.

## Answer

1. **The shape is right in kind and stays**: a static bound per way, dealt against the solver's
   contact impulses, with work kept per way.
2. **Drag and a law for line 619 would not complete it.** At the printed hold (cell 325) the drag
   opens the slide along the travel only at 1.4 MN or more, above the 1.28 MN the run already
   holds; its verdict turns on 0.57 against 0.65, an ASSUMED coefficient against a CLAIMED one.
   Line 619's term is what made the holds last: without it the run's work is about 0.1 kJ and a
   moving hull spends it in a tick. So the pair may cross, but by letting a whole course run go
   at 1.28 MN, and a hull at rest between two such edges stays held (all DERIVED below).
3. **A fourth law is waiting, and it is the one masonry's own theory puts first: turning.** Every
   way the law has is a slide. The same cell turns out of the wall like a door at 0.1 to 0.5 MN
   (DERIVED below). I see no fifth at these fixtures: the solver's overlap push needs no law once
   no way is priced too high. A boxed-in cell, where no turn is free, is where one could hide.
4. **A different statement of the same shape answers all four cases with fewer laws**: a pressed
   block gives by the rigid motion, a slide or a turn, that its joints resist least, pushed by the
   body's whole contact force. Shear-out, shed and turn become one function; drag is part of the
   push, not a law; line 619's term is deleted, not replaced.
5. **Recommendation**: two cheap checks first, then build that on the parked branch in two
   rounds. If the checks refute it, land the parked round 1 alone.

## The premise, clause by clause

**1. A cell's hold is a static bound: the bound caps what the cell returns, and the cell leaves
when the work done on it reaches its way's.** Right, with one gap.

- READ: `src/avian_ext/reaction_bound.rs`, `Bounds::group`: a group's normal impulses, each
  weighted by its lean, sum to at most `F·dt`. `bounded.rs`, `settle`: a block leaves when its
  work reaches the way's, "and on nothing else".
- DERIVED: the bound is needed. Without it a hull at rest under drive does no work
  (`p · ½(c0 + c1)` is zero at rest), so any wall holds it.
- READ: `settle` books every point's work, whether or not its way's bound was met. A rigid bond
  takes no work under its strength. The gap is harmless for normals, which stop closing under
  the bound, and matters once friction is counted (option E).
- READ: PhysX documents the same seam, `PxContactSet::setMaxImpulse`, to "limit the impulse applied
  on a dynamic body", and warns of "bodies passing through each-other". Its cap is authored.

**2. The bound is per way.** Right, and the set of ways is the weak clause.

- READ: `fracture/bound.rs`, `Way { ShearOut, Shed }`, plus `Crush` on `park/bound-statics`. All
  three move the block without turning it.
- READ (secondary summaries of Heyman 1966, not the paper): masonry's standard collapse model
  assumes no tension, no crushing and no sliding, so blocks fail only by turning about an edge.
  Boothby and Coronelli (2024) add that sliding is also common. The law prices the two modes the
  model sets aside and omits the one it keeps.
- DERIVED from `assets/constructions/hall_1/hall_1.construction.ron` (cell 325: 0.25 m thick,
  0.36 m³; joints to 326 of 0.208 m², to 330 of 0.272 m², base 0.443 m²) and the Brick row
  (cohesion 0.165 MPa, tensile 0.69 MPa), for the press the bound-statics note printed, along
  (−0.90, −0.44, 0.00):
  - Slide along the travel under drag: drive 0.57 − 0.65 × 0.79 = 0.056 of the normal; the
    joints resist 79 to 152 kN; bound 1.4 to 2.7 MN. The run's shear-out is 1.28 MN (MEASURED), so
    the drag changes nothing here.
  - Turn about the far edge of the joint to 326: the drag's arm is 1.32 m, the press's own
    restoring arm 0.10 m, the three joints resist 67 kN·m (base resting) to 131 kN·m (base
    mortared), their preloads ASSUMED from the wall above. Bound: 100 to 200 kN if the base
    bears none of the press, 160 to 470 kN if it bears the press's downward part. Its work is
    the joints' fracture energy, about 22 J.
  - At that bound the edge retards the hull by 57 to 268 kN. Two such edges: 114 to 536 kN,
    against a drive of 503 kN (ASSUMED in the history). Two edges at the run's bound: 1.46 MN.
- DERIVED for any edge slanting θ into the path on a square backing: drive along the travel
  1.37 sin θ − 0.08 cos θ: shut below 3.3°, 0.016 at 4°, 0.16 at 10°, 0.37 at 19°. The note's own
  example was the 20° edge.

**3. It is read against the solver's contact impulses.** Right seam, two gaps.

- READ: only the normal impulse is bounded and counted (`reaction_bound.rs`: friction "the solve
  clamps to the normal impulse"). The friction a capped normal carries pushes the cell and
  retards the body unpriced: about 154 of the 394 kN that held the 0 mm start (DERIVED in the
  bound-statics note, by difference). The belt channel already bounds the whole force (READ,
  `give_to_belt`).
- MEASURED (bound-statics note): held groups return their whole bound, 24 to 49 kN·s a tick,
  while closing at under 0.2 m/s. DERIVED: the solver's overlap correction asks for whatever the
  bound allows, so in a squeeze the bound is the force. Any way priced too high is therefore a
  stop. This needs no law of its own; it is why each missing way shows as a wedged hull.
- READ: the press at cell 325 is exactly its own face's normal, with no part along the travel,
  while the hull moves 0.17 m a tick along it (DERIVED, 5.56 m/s × 31.25 ms). A deep overlap's
  normal is the face of least overlap, not the face the hull met. Only the friction says which
  way the hull is going.

**4. Work is kept per way.** Right; what the work contains is not.

- MEASURED (bound-statics note): pooled work let presses from above spend an up shear-out in 9 of
  12 parted blocks; kept per way, none.
- READ: `Standing::price` adds `friction × preload × sliding × depth`, the plug dragged out by its
  whole length. DERIVED: of cell 325's run's 392 kJ, the joints' fracture energy is about 0.1 kJ.
  Two such runs hold 484 to 1,074 kJ against the hull's 890 kJ at 20 km/h (½ × 57,600 × 5.56²).
- DERIVED: the held presses did 0.2 to 5.6 kJ a tick (MEASURED), so 0.1 kJ is spent in a tick.
  The term, not the bound's height, is what made round 2's holds last while the hull still moved.
- DERIVED: the term's own second replacement, "a solve that carries the neighbours' bearing", is
  what the game already does after a release: the static law decides whether the matter above
  stands or falls, and what falls is bodies the solver carries. The term counts that twice.

**5. The neighbours stand still: one block or plug against fixed matter.** Kept, with its price.

- READ: `construction-destruction.md`, "A standing construction's structure check hears no
  contact", Decided. Feeding presses to the static law was built and deleted: a 115 kN resting
  press took a house from 1,044 standing cells to 292 (READ, ram-cutter-zone note).
- DERIVED: mechanisms that move many cells at once, such as a whole panel going over, are not
  priced. A panel going over is weaker than a punched plug, so this errs toward the wrong picture,
  never toward a stop.

**6. The history.** READ, strength-limited-contact design: the hull sweep stopped the hull "on
matter a real wall gives up" in three builds, and a crush price for a boxed-in cell was "a hold,
not a way to give". Round 2 is the fifth such stop. Each time a more exact law removed a leak that
had carried the rams: on main, pooled work and membership by lean. MEASURED: round 1 kept both
leaks and matched main on the rams (crossed 3 of 8 against 3 of 6).

## Options

| | Hole | Rams | Stand-ins left | Rounds |
|---|---|---|---|---|
| A. Main as it is | fails: 78 off beds, 14 of 24 pier bricks moved (MEASURED) | 3 of 6 cross (MEASURED) | κ = 1, line 619, and two unnamed leaks | 0 |
| B. Parked round 1 alone | 6 pier bricks moved up to 9.3 mm (MEASURED) | 3 of 8 cross (MEASURED) | line 619 and the two leaks | 1 |
| C. Finish the parked laws: drag, a law for 619 | passes (MEASURED, round 2) | may cross, by whole runs; a hull at rest stays held (DERIVED) | none named; turning unpriced | 2, then more |
| D. The solve carries the neighbours | unknown | unknown | none | 4 or more |
| E. Friction's work added to the count | as round 2 | cross by whole runs; a graze releases bonded cells (DERIVED) | line 619 | 1 |
| F. An authored impulse cap, as shipped engines | by tuning | by tuning | the cap itself | 1 |
| G. One law over a block's rigid motions | predicted to pass | predicted to cross, edges peeling by cells | one, named below | 2 |

- **A.** Merit: nothing to build; shipped mortar releases nothing and 139 stand (MEASURED);
  the hole settles by tick 16. Cost: the absurd end stays wherever matter has cracked, and the
  rams cross on two leaks that the next exactness fix removes again.
- **B.** A measured gain over A on the hole at no cost to the rams, and it deletes the κ = 1
  StandIn. It does not meet "no pier moves". It is the fallback.
- **C.** Drag is true and cheap, and 619's term should go. As two more laws beside the others
  they leave cell 325's bound where it is, make a verdict hang on a difference of two unsourced
  coefficients, release runs where cells should peel, and leave turning to round 5.
- **D.** Two forms. Pressed cells as jointed bodies: the mass ratio defeats it for bricks (count
  late at 10,000, driver sinks through at 30,000, MEASURED, strength-limited-contact design); at
  the hall's 0.36 m³ cells the ratio is about 90 (DERIVED), untested; it needs a rule for which
  cells wake, which is a count limit by another name. The static law hearing the press: deleted
  once (clause 5); its exact form is a limit-load solve over the patch, which prices every
  mechanism and costs a solve per pressed block. Blast's stress solver is this kind (READ:
  impulses to the nearest node, per-bond limits) and its limits are authored.
- **E.** Leaving is already by work alone (clause 1), so this is one term: the friction impulse
  times the slide. Merit: one round, and at cell 325 a moving hull would spend the run's 392 kJ
  in about 3 ticks (DERIVED: 0.57 × 1.28 MN × 5.56 m/s is 127 kJ a tick). Costs: it releases the
  whole run, not the edge cell; a hull that has stopped does no work and stays; and counted
  without condition, a 1 kN graze at 20 km/h books 3.2 kJ/s against a bonded cell's 22 J
  (DERIVED). Dropping the bound as well fails by clause 1. Counted only while a way's bound is
  met, it is the work half of G.
- **F.** READ: PhysX caps the impulse; Bullet breaks a constraint at `m_breakingImpulseThreshold`;
  Blast damages bonds against material thresholds. None derives the cap from statics. Merit: one
  number, robust, shipped everywhere. Cost: that number decides whether a pass crosses, which the
  owner's third ruling names. Havok and Chaos were not read.
- **G.** Below.

## Recommendation: G, one law over a block's rigid motions

**The law.** A pressed block gives by the rigid motion its joints resist least. The motions are
slides, as now, and turns about the edges of the faces that back it. The push is the body's whole
contact force: its normal and the friction it carries along the body's slide.

- **Resistance**: one function for every motion. Each boundary joint resists the motion of its own
  centre, by `JointStrength::translation_resistance` as it stands; a turn multiplies by the
  joint's arm.
- **Drive**: what a unit of a press's normal impulse does along the motion, friction included,
  less the friction it adds on the joints it closes. This is round 1's statics, applied to every
  way. The borne gate is its all-or-nothing form and goes.
- **Work**: the fracture energies of the joints the motion opens or slides, kept per way as round
  2 keeps it. Line 619's depth term goes. What slides after a release is bodies. The drag's work
  over the body's travel counts on a way only while that way's bound is met: there the block
  goes with the body; under it the slide is the body's alone.
- **Crush**: kept as round 2 built it, for a press no motion relieves.
- **Seam**: unchanged. A turn's bound is a moment and each member's weight is its arm; the fork
  patch and `Bounds::group` already take weights.

**Deleted by it**: the κ = 1 StandIn, line 619's StandIn, pooled work, membership by lean, the
borne gate. **Not built**: a drag law, a law for 619, a law for the solver's overlap push.

**Inputs.** The bake's joints (area, centre, normal: `Derived`); the static law's preload under
gravity (`Derived`); the solver's contact point, normal, impulse and the body's velocity at it.

**Authored numbers, each with its job.**

| Number | Job | State |
|---|---|---|
| Seam tensile strength, shear cohesion, both fracture energies, compressive strength, modulus | fact (`Measured`, `Derived`) | in `materials.ron`, sourced |
| Brick friction 0.65 | fact | CLAIMED; needs its source |
| Armour friction 0.5 | fact | ASSUMED ("Avian's own default"); now carries the drag, so it needs a sourced steel-on-masonry value |
| `BEHIND`, `SAME_SIDE`, and one like it for equal hinge lines | `Resolution` | code |
| Friction taken as fully used along the body's slide when the cap is dealt | `StandIn` for a body that sticks; replaced by bounding the tangent impulse in the solver | new, named |

No `Taste`, no `Unit`, no number that decides a crossing.

**Cost against the 31.25 ms tick on two cores.** MEASURED (bound-statics note): the stage costs
124 to 219 µs a tick in round 2, worst 1.14 to 2.05 ms; main, 233 to 514 µs, worst 1.61 to
2.58 ms. DERIVED: a turn prices one block's own joints, 3 to 8 in the hall, at up to 4 edges per
backing face, with no plug walk; allow twice round 2's stage: under 0.45 ms mean (1.4 % of the
tick), under 4.1 ms worst (13 %). Not measured. Pricing stays per owner from its own state and
adds no shared state. The hole will widen back toward the hull's width, so body counts move
toward main's (worst tick 20.2 to 25.1 ms, MEASURED).

## Refuting lines and absurd ends, written before any run

**The hole.**

1. No pier brick moves.
2. No brick whose rest still stands leaves its bed. The bricks over the opening, whose rests the
   event removed, are the only ones off their beds.
3. With shipped mortar the event releases nothing and every cell stands.
4. No rest is freed by a turn under resting rubble: a press whose line falls inside the rest's
   bed drives no turn. Deleting the borne gate must not reopen what it closed.
- Absurd ends: a pier that creeps; a rest that lets go under one brick's weight. At the other
  end, a rest that carries a load whose line falls outside its bed.

**The rams.**

5. Every start crosses, with reach in main's range, 17 to 30 m.
6. No hull stands under drive against cells whose printed least way is under what it brings.
7. A flank press peels the edge by cells. It never releases a course run of 5 to 13 cells.
8. A hull at rest in the hole it made drives out. DERIVED for two edges like cell 325: it does,
   except at the top of the turn's range, where 536 kN meets a drive of 503 kN.
9. The verdict at an edge does not flip as the hull-on-brick friction goes from 0.3 to 0.8.
   DERIVED for cell 325 at 0.3: the turn's bound is 223 to 437 kN if the base bears none of the
   press; if it bears the downward part, the turn prices at or above the run. So this line can
   fail, and the paper check prices it first.
10. A body sliding along a wall under every edge's bound releases nothing, at any speed.
- Absurd ends: round 2's 3.1 to 8.6 s standing still; a hole narrower than the hull. At the other
  end, a reach past 30 m, the wall taking nothing; one pass cracking most of the building, as
  main's worst start did (983 cells).

**A wall nothing presses stands.**

11. With no contact the law prices nothing, books no work and releases nothing: an untouched
    hall and the shipped-mortar hole show zero of each. A press under its least way's bound is
    returned whole.

**Class lines, any material.**

12. A tall thin block pushed high turns before it slides; a low wide one slides before it turns;
    one pressed through the middle of its backing does neither and crushes at its strength.

**The cheapest checks that could refute it, before anything is built.** Cell 325 is priced
above. Two more, neither with any law code:

- **Paper.** One print on the parked branch as it stands of every press at its bound while the
  hull stands in the 0, 1 and 2 mm starts (cell, point, normal, impulse, the hull's velocity),
  and of every resting press in the hole. Price each cell's turns from the bake's joints by hand
  or script, off the tree. G is refuted if a held cell's least turn is not under its slide's
  bound; if the retard summed at every press's least way still meets the hull's drive; if a held
  cell is boxed in so no turn is free; or if a resting press in the hole has its line outside its
  rest's bed and would free a rest that should stand.
- **One line.** The parked branch with line 619's depth term deleted, run on the rams, thrown
  away. It says how much of the wedge was that term alone. If every start crosses, the turn is
  for lines 7 and 8, not for line 5, and round 2 may land with that deletion before the turn is
  built. If starts still stand, the bound's height is the cause and the paper check decides.

Three detached runs of existing fixtures and an hour of arithmetic.

**Build rounds.** Two. Round 1 builds the law on the parked branch and runs both fixtures against
lines 1 to 12. Round 2 is the commitment pass, or one fix with a named cause. If a start still
stands with every press's least way above what the hull brings, the one-block premise is refuted:
no sixth piece is built, B lands, and the patch-scale solve (D) goes to the owner as a redesign.

## For the owner

The law is the right kind, but it only lets a brick slide out, and walls give by bricks turning
out like a door on its hinge; that missing motion, plus one stand-in number that makes a row of
bricks thousands of times too hard to finish off, is why the tank wedges. I recommend one more build
of two rounds that adds turning and counts the tank's rubbing as part of its push, which removes
stand-ins instead of adding laws and costs under half a millisecond a tick on average. Before any
build, two existing runs and an hour of arithmetic can prove this wrong, and if they do we land
the first parked round alone and keep main's behaviour otherwise.

## Sources

- READ, repo: `.agents/scratch/settle-premise-2026-12-16.md`,
  `settle-physics-check-2026-12-16.md`, `bound-statics-2026-12-17.md`,
  `strength-limited-contact-design-2026-11-21.md`, `ram-cutter-zone-design-2026-11-21.md`;
  `src/construction/fracture/bound.rs` on main and on `park/bound-statics`;
  `src/construction/breakage/bounded.rs` on both; `src/avian_ext/reaction_bound.rs`;
  `src/construction/fracture/bondsolve.rs` (`JointStrength`); `src/track/contact/run_face.rs`;
  the fork's `contact/normal_part.rs`; `assets/materials/materials.ron`;
  `assets/constructions/hall_1/hall_1.construction.ron`; issue #445's comments.
- READ, web: PhysX 5.4.1 guide, Advanced Collision Detection, contact modification; Blast stress
  solver extension and damage shader pages; Bullet `btTypedConstraint.h`.
- READ at second hand: Heyman, "The stone skeleton", Int. J. Solids Struct. 2 (1966), through
  search summaries of papers that quote its three assumptions; Boothby and Coronelli, "The Stone
  Skeleton: A Reappraisal", Heritage 7 (2024). The 1966 paper itself was not opened.
- Not read: Havok; Chaos Destruction (the page returned no text); rigid-block limit analysis as a
  linear programme (Livesley 1978, CLAIMED from memory), which is the exact form of option D.
- Run faces: READ, they meet only loose pieces and are bounded by their station, through the same
  `Bounds::group`. Nothing here changes them.
