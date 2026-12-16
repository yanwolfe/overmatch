# What a part's kernel receives from the parts around it (#437), 2026-12-12

Subject: the game's building destruction model, game state only: the loads on the chunk-scale
solve inside a piece of masonry or timber. A read-only paper design. Nothing was built or run but
one counting script over the shipped assets, not kept. MEASURED: a cited note's run. DERIVED:
arithmetic here, inputs named. READ: a cited file. ASSUMED: chosen here. NOTE is
`hall-gable-at-rest-2026-12-12.md`; DOC `.agents/docs/design/construction-destruction.md`; COST
`destruction-law-cost-design-2026-12-01.md`; PLANK `plank-fracture-premise-2026-12-12.md`; DRIVE
`landing-energy-share-report.md`; TICK `counters-tick-2026-11-09.md`.

## 1. Answer

- **The base truth.** A boundary load is what a fixing hands one built thing from another. Inside
  one built thing there is no boundary: a chunk receives from the next what their joint carries
  when both sides deform.
- **The data already names the built thing: a component.** A seam joins chunks of one component,
  an attachment joins two, and the load gate refuses anything else (READ
  `src/construction/schema.rs`). An element is a terminal of the generator's split of a wall into
  piers, sills, lintels and a gable (READ `tools/src/construction/house.rs`), not a built thing.
- **The pick (F3): the kernel is its component's, not its element's.** Seams are its edges, buried
  chunks its anchors, and only attachments hand it loads from the rigid part field. No number is
  added and none tuned.
- **NOTE already measured this boundary:** hall_1's four gable walls, each solved as one kernel,
  hold at 0.012 to 0.072 (MEASURED NOTE), where their gables alone read 0.73 to 1.13.

## 2. What the kernel is handed today

- One kernel for each element. `Assessment::holes`, `Assessment::landing` and `Gravity::get` hand
  it each joint to a chunk outside its set as that joint's force in the rigid part field (READ
  `fracture/parts.rs`, `Graph::interface_loads`).
- That field was solved with the part itself rigid, so across an interface of several joints its
  tractions lie on a plane. The kernel exists to drop that rigidity and is loaded with tractions
  that encode it: on a seam as stiff as the part's own, the whole 44 kN·m NOTE measured.
- Counted from the shipped assets (READ, by script):

  | joints | hall_1 | house_1 |
  |---|---|---|
  | seams inside one element | 758 | 70 |
  | seams between two elements of one component | 151 | 57 |
  | mortared attachments, brick to brick (corners) | 65 | 22 |
  | mortared and resting, brick to timber | 100 | 65 |
  | nailed, timber to timber | 666 | 31 |

  hall_1's six walls are components of 7 elements and 59 to 67 chunks; house_1's four, of 5 to 10
  elements and 13 to 20 chunks. Every timber is its own component of one element. In the other
  eight shipped constructions every component is one element: the pick changes nothing there.
  The 151 and 57 seams are where today's boundary is false: an element's own mortar, as forces.

## 3. Formulations, each attacked

**F1. Interface joints as edges to the neighbour's motion** (NOTE section 6's first form). The far
side of each joint moves as the part field moved its part. Today's unknowns, factored at load, and
it mends the gable (DERIVED: a straight tilt has no second difference along a chain on springs).
- *Attack.* Weight from above stops being a fact. The neighbour's motion was solved with this
  part rigid; the kernel lets the part give, and the joint reads the difference. A pier of `n`
  courses of equal joint compliance `c` (ASSUMED) under a gable `W_g` reads
  `F = (2 W_g − W_p (n − 1)/2) / (n + 1)` (DERIVED: the rigid field's gable sinks
  `(2 W_g + W_p) c`, the kernel's pier top `(n F + W_p (n + 1)/2) c`). For inner_north/pier_1,
  `W_g` 31.86 kN (MEASURED NOTE) and `W_p` 68 kN (DERIVED: 4.75 × 3.15 × 0.25 m³ above grade, its
  hull READ, at 1845 kg/m³): −8 kN at `n = 4`, −12 kN at 5. The gable would pull its pier up.
  A loose member's kernel would also hold its nails as edges, and never match PLANK's load-time one.

**F2. Each interface's wrench through a rigid platen.** Keep the part field's resultant on each
interface and let the kernel spread it through the interface's joints.
- *Attack.* Refuted by statics. The gable's mid-section moment follows from the resultants alone:
  pier_1's 31.86 kN at 3.64 m against 32.2 kN of load at 2.17 m (NOTE) is the same 44 kN·m
  however it is spread. The rigid field's error is the wrench's moment, not its shape.

**F3. The kernel is its component's.** Section 4.
- *The plane moves to the attachments.* Corners and bedded plates are mortared attachments as
  stiff as a seam, and still hand over the rigid plane. At rest the walls hold with those loads
  on them (0.036 to 0.072, MEASURED NOTE); in a ram it is unmeasured. If a corner bites in play
  the question is the data's: `attachments.ron` calls it "a wall coursed into the next" (READ),
  and as a seam hall_1's brick is one set of 387 chunks, 1.4 ms a factor (DERIVED: 2,322 × 36²).
- *Two askers for one seam.* A seam between two elements is judged by the part law (whole
  interface, rigid plane, every solve: unchanged, the scale the owner drove) and by the kernel
  (each joint, events only), as a seam at grade already is (READ `Kernel::hold`: it judges every
  edge, anchors included). A cracked one sticks in the kernel while the part law may have it
  slipping: the kernel then carries more shear across it than friction allows.
- *One changed chunk refactors a wall,* not an element. *"Component" is authored too:* as a
  stated fact with a gate and a fixing's data, where an element line states nothing a law reads.

**F4. The part with the parts it is bonded to, as a ring** (NOTE's second form).
- *Attack.* Where the ring stops is a rule, not a fact. gable_0's ring is 57 of its wall's 59
  chunks (READ, counted): each of a wall's 7 elements owns a wall-sized kernel, about 7 times
  F3's work and seven fields for one seam. Closed over seams it is F3.

**F5. One rigid part for each component.** Drop the element from the part graph as well.
- *Attack.* It moves what the owner drove: piers tipping and gables leaving as units are the part
  law at element scale, the owner's 2026-11-05 decision (READ DOC). A push on a standing wall
  would ask nothing inside it.

**F6. The whole owner at chunk scale.** The truth F3 approximates, attachments included.
- *Attack.* hall_1 is 2,748 unknowns, its 666 nailed joints tying every wall into one band (READ,
  counted). DOC rejected this solve for landings at 25 to 35 M operations a tick (DERIVED DOC),
  12 to 16 ms (DERIVED at PLANK's 0.47 ns). Its cousin, the true at-rest forces stored at load
  and corrected by the rigid field's change, is stale from the first removed chunk.

## 4. The pick: F3

**The law.** A kernel's set is the standing, unburied chunks of one component that touching seams
join: bonded or cracked, never separated. Every seam inside it is an edge (a cracked one
push-only, as inside a part today). Joints to buried chunks and the ground are anchors. A joint to
another component is no edge: its force in the rigid part field is the load. The part graph, its
interfaces and its verdicts do not change.

**In code** (`src/construction/fracture/parts.rs`): `Structure` carries each chunk's component,
from the asset. `Assessment::kernels` is keyed by component, and `holes`, `landing` and
`Gravity::get` ask a set where they ask a part. `Graph::interface_loads` hands over attachments
only. `Kernel::of` and `Kernel::hold` stand: neither reads the element. The element kernel goes in
the same change, and DOC's "Inside a standing part" and "Limits" are rewritten.

**Against the rules and the ban.** No joint stops answering: a seam between elements gains an
asker. Nothing phases or is damped, and no number is added. No size or count enters: the set is
the data's, 13 chunks or 820. Nothing reads a body's kind or mass. A seam lies in one component,
so each joint is one kernel's and the sets solve apart, committing in order. A kernel is a cache
of the design: no sim state (ADR-0014), on the server alone (ADR-0037).

**At load, for each design:** each component's factor on its pristine chunks, in place of each
element's; the at-rest attachment loads and each set's at-rest field, which is the guard's subject
and an untouched instance's preload (`Gravity` builds it on an instance's first ask today, READ).
**On the tick:** the part field as today; the attachment loads read from it; one column for each
asked set; a factor only for a set whose chunks or seams changed.

**Cost** (DERIVED by `n b²`, which gives 41 M for PLANK's fine wall, MEASURED 44.9 M, and fits
DOC's 8-chunk kernel, MEASURED 16,408, at band 18.5; 0.47 ns an operation, DERIVED PLANK):
- *A hall wall:* at most 67 chunks, 402 unknowns, band 24 to 36 (ASSUMED: 4 to 6 chunks high, from
  3.6 to 5.1 m of wall at 0.9 m a chunk): 0.2 to 0.5 M operations, 0.10 to 0.24 ms a factor. Its
  elements today sum to about 0.15 M (DERIVED: piers of 21 and 20 chunks at band 24, the gable's
  11 at band 12): 1.3 to 3.4 times when the whole wall changed, 10 to 50 when only the gable did.
  *A house wall:* 13 to 20 chunks, 25 to 39 k operations, 12 to 18 µs.
- *Mean.* The house-and-hall drive built 992 kernels in 1,926 ticks (MEASURED DRIVE). Were each a
  hall wall: 0.5 G operations, 0.12 ms a tick. Builds can also rise: a crack between two elements
  leaves both element kernels current today.
- *Worst.* A hull in two hall walls with three hole passes (ASSUMED) is 2 × 4 × 0.24 = 1.9 ms, on
  a spike of 48 ms forecast at 34 to 41 (READ COST) against 31.25. If the counters ask, the lever
  is COST's kernel reuse: a tick's preload and first hole pass ask one set on one state.
- *Landings.* A falling piece is never its whole component, so its set is factored for the pass,
  as an element released from its anchors already is (READ DOC). The heaviest one-house tick built
  78 to 82 kernels on 829 to 841 chunks (MEASURED TICK): 1.6 M operations either way (DERIVED:
  42 sets of 20 chunks at 39 k, or today's 82 at 19 k).

## 5. What moves, and what the owner would see

Not moved: the contact law that prices a hull's push; the part law (what stands, tips, slides and
is released; interfaces crack whole); timber; the eight one-element constructions; the wire.

1. **Hall gables stop splitting when a brick beside them goes.** Today any removal beside one asks
   a kernel that sits at 0.73 to 1.13 before the event (MEASURED NOTE): four bonds crack for a
   58 kg wedge, 1.3 % of the gable's weight (DERIVED: 0.57 of 44.55 kN). The owner would see the
   hall's gables stay whole until their piers go. This is the one change expected to be plain.
2. **A hole's cracks follow the wall, not the element lines.** Today each element beside a hole is
   solved alone under its neighbours' fixed forces. Under the pick the wall answers: masonry above
   a hole can bridge it across a pier, lintel or gable line, and a seam on such a line can crack
   by itself. Which bricks come loose around a hole in a house or hall wall will differ. How
   often and which way is unmeasured: section 6's table says.
3. **A piece of wall spanning element lines breaks differently on landing:** along the blow's
   path through it, with no rigid plane between its elements. Piece counts move.
4. **A hull's price shifts near element lines,** where the preload becomes the kernel's. Bed
   pressures at rest are 20 to 35 kPa (MEASURED NOTE): at brick's friction 0.65 (READ
   `materials.ron`), 13 to 23 kPa against mortar's 690 in tension, 2 to 3 % of a face's hold
   (DERIVED; cohesion not read). No player reads it.

## 6. The cheapest check that could refute it

One throwaway test in a bay's `tmp/`, no game run, about an hour with its compile (ASSUMED). NOTE
built its last column this way.
1. **Every component at rest.** Each component of the 10 shipped constructions as one kernel, its
   attachment loads from the at-rest part field, then `Kernel::hold`. *Refuted* if any bond
   cracks. *Absurd* short of that: a wall past 0.5, where NOTE's lintel arms left the gables;
   the attachments' plane would then bend walls as the seams' plane bent gables.
2. **The wedge.** Remove inner_north/gable_1, solve the part field, hold the wall's kernel.
   *Refuted* if any bond cracks.
3. **The cost.** `factor.ops` of hall_1's six walls. *Refuted* past 1 M each, twice the estimate.
4. **The owner's table, an observation.** Remove each unburied brick chunk of house_1 and hall_1
   alone and count the first pass's failures under both boundaries: how many holes change, and
   which way, before anything is built.

## 7. The lane, and the tests that land with it

One lane. Its report compares once, on three nudged trajectories: the house-and-hall drive's
`kernel_of_calls`, `kernel_of_chunks` and `factor_ops`, its worst tick, and its pieces at the end.
- `every_element_holds_its_own_weight_at_chunk_scale`: every component of every shipped
  construction, its kernel asked at rest as a hole asks it, cracks no bond. Each element's seams
  lie in one such kernel, so the name holds. Mutant: seams between elements handed over as loads,
  today's boundary, cracks hall_1's inner north gable. `holes`, `landing` and `Gravity` rely on a
  standing design being at rest at chunk scale. PLANK's member guard folds in.
- An element line changes no kernel verdict: one fixture wall baked as one element and as two
  gives the same `Hold`. Mutant: a reader that splits a set by element; every reader relies on it.

## 8. The lintel's bearing: a separate lane, after this one

- Under the pick the kernel needs no bearing: the lintel's chunks are solved inside their wall,
  which holds as baked. The fact still matters to the part law, where a rigid lintel hangs 3.14
  of its 8.14 kN from the gable by mortar tension (MEASURED NOTE), and to how an opening breaks.
- It is the generator's: the lintel's prism past its jambs, the piers notched for it, and a
  rebake of house_1 and hall_1 that renumbers their chunks and joints. Landed together, the
  guard's green could be credited to neither change; alone, the lintel left 0.48 to 0.67 (NOTE).

## 9. With the plank pick (PLANK's F1, pending the owner)

- **Compatible.** A member is one component of one element: its kernel is the same chunks, and
  its sections stay the kernel's alone. Attachments stay loads, so a loose member still matches
  its load-time kernel and its compliance at each site, which PLANK's cost rests on.
- **One wording conflict.** "The struck part's kernel" becomes the struck set's. For a member
  nothing changes; for masonry spanning elements the compliance is the set's, factored for the
  pass, not read at load.
- **One file conflict.** Both edit `Assessment::landing` and the pass in `debris/crumble.rs`.
  This lands first, then PLANK's slice 2. Its slice 1, the block law's gather, is independent.
- **One open edge.** PLANK's pass leaves to the next solve a failure sharing a chunk with a bond
  just cracked; `holes` cracks every failing joint first (READ), and takes the rule or says why.

**Not verified:** any run of the pick beyond NOTE's four walls at rest; house_1's walls as sets;
how many of a wall's chunks are buried; a wall factor's real band; whether COST's lanes landed;
the build's size (ASSUMED under PLANK's second round, 2.4 h, plus the lens review). The errors
that stay are F3's first two attacks.
