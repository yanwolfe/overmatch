# How push-only faces settle (#445): paper design, 2026-12-16

Subject: the game's building-destruction model, game state only: how the faces between simulated
brick and timber pieces (rests and cracked seams) come to rest, in the part law and in
`Kernel::hold`. A read-only paper design; nothing was built or run. MEASURED: the lane report
(REPORT, `gable-fix-2026-12-16.md` §11 and §12) unless another note is named. DERIVED: arithmetic
here, inputs named. CLAIMED: a cited source (§7). ASSUMED: chosen here. DOC is
`.agents/docs/design/construction-destruction.md`.

## 1. Answer

- **The premise holds in kind.** "Can this set rest under these loads?" is a static question at
  both levels. The passes are a search for its answer.
- **It fails in three places** (§2): a step of the search is kept as a fact; the face law jumps, so
  some loads have no settled state at all; a pulled crack parts before any settle.
- **Recommended: C, "the field decides"** (§4). A face's state is read from the field, both ways,
  on a face law made continuous. Nothing is committed until a pass reads back the state it solved.
  Only a piece that leaves parts for good.
- **Both of the lane's directions lose.** One face a pass (A) still never closes a face and costs
  a factorization per face. Closing a pressed face on the as-built law (B) has no reason to end.
- **Cost:** a pass costs what it does today. Passes per settle are Unknown; believable 2 to 6.
  **Cheap check first** (§6): three readings from one throwaway harness, before any build.

## 2. Premise check

**The truth to reach.** A settled field is one on which every face reads as it was solved:
1. where a face bears, it presses, its pressure lies on the face, and its friction is inside its
   Coulomb limit;
2. where a face carries nothing, its two sides are apart on that same field;
3. where a face slides, its friction opposes the slide on that same field.

This is the complementarity statement of no-tension contact with friction. It names no pass, so a
result that meets it owes nothing to pass order. The as-built law checks line 1 only. The
fixture's 41 bricks include bricks resting whole on two standing bricks (MEASURED, #445): if
their beds press on the final field, line 2 is breached (§6 reads it).

**Where the as-built law departs from it.**
- **A step is kept as a fact.** A face opened on one pass's field is gone for the event and
  enters the ledger. A slip keeps the direction of a field that never existed, so its `μN` can
  push a piece that nothing drags any more (DERIVED from `Slip`; Unknown in the fixture, §6). A
  mechanism found on a pass parts at once.
- **The law jumps, twice.** A face bears whole until its pressure centre leaves its hull, then
  carries nothing, though it still presses on its edge. A sticking face carries any shear until a
  later pass judges it. With jumps, some loads have no settled state. DERIVED example: a block of
  weight `W` on a rest (half-width `d`, normal stiffness `k`, gyration `i`) and a fixing at the
  same centre (height stiffness `0.1 k`, rotation stiffness `10 k i²`), turned by a couple
  `20 W d`. Closed, the face's pressure centre is at `2 d`: it tips. Open, the same face is
  pressed with `10 W` at `0.2 d`. Neither state is settled; in truth the face bears on its edge.
- **A pulled crack parts on the bond field.** The hole's first pass cracks 139 seams and the
  settle then judges 90 faces (MEASURED), so up to 49 seams parted before any settle (DERIVED).

**Each level.**
- **Part law, every tick.** Its memory (slips, the last field) is a warm start, not a history that
  forces one-way steps. One pass a tick would commit an unsettled field, so the settle stays
  inside the tick; an unchanged tick still costs nothing.
- **Kernel, one event.** It keeps nothing, so its answer has to be a function of the set and its
  loads. Only the settled-field statement gives that.
- **Not a physics step.** Relaxing the set in time needs made-up damping, which the owner's rules
  exclude. The physics engine answers contact between bodies the static laws have released.

## 3. Candidates

**A. One face a pass** (the lane's second direction).
- Law: as built, but a pass changes only the face furthest past its limit.
- Ends: a face only advances (stick, slide, open): at most two changes a face.
- Truth: no. An opened face still never closes, and the first faces are still read on the hanging
  field. "Furthest past" needs one scale across a pull (N), a tip (m) and a slip (a ratio): an
  authored number with no job.
- Predicts: fixture Unknown, order decides. Removals and rams nearly as today: no shipped event
  changes more than two faces (MEASURED: 4 factorizations over 3 removals, none in the rams).
- Cost: a factorization per face change. The fixture's 98 contact failures (MEASURED) make up to
  98 factorizations against 11: near 60 ms (DERIVED: 10.2 M operations over F3's event across
  those 11, at the hall's 1.4 to 1.5 M a ms). The 742-chunk set: 20.7 ms each (MEASURED).

**B. Close a pressed face** (the lane's first direction), the law otherwise as built.
- Law: each pass also reads the opened faces; one pressed inside its hull closes.
- Ends: no reason from the law. Faces go both ways, so the bound of one pass a face is gone.
  Reading every face both ways on one field is the Newton-min method. It is proven to end for a
  narrower class of matrices than contact stiffness (CLAIMED, Hintermüller et al.) and has
  cycling counterexamples from three coupled unknowns up in the wider class (CLAIMED, Ben Gharbia
  and Gilbert). With whole-face tip some loads have no settled state (§2): there it cannot end.
- Predicts: the fixture's column over the apex closes again, if it ends; slips stay frozen, so a
  dragged brick can still leave. Removals and rams as today.
- Cost: today's per pass; the pass count has no bound.

**C. The field decides** (recommended; §4).
- Law: a face presses at points and never pulls; friction is today's Coulomb law. Every point and
  face is read from the field, both ways. The settled field is the one that reads back as solved.
- Ends: states are finite and none is solved twice (§4). Predicts and cost: §5.

**D. Lowest energy** (the convex form robotics simulators use).
- Law: each bearing point carries the admissible force nearest its elastic one, measured by the
  face's own compliance. The settled field is the set's lowest energy.
- Ends: proven. The energy is convex and falls every pass (Newton, each step cut at the lowest
  point of its line); one settled field, whatever the order (CLAIMED for the same construction in
  time-stepping, Castro et al.).
- Truth: not Coulomb. A sliding face spreads as it slides, so where a fixing confines it, it
  presses harder and holds more. It never drops what Coulomb holds (CLAIMED, Gilbert et al.).
- Predicts: fixture, removals and rams as C or holding more. DOC's hand checks of a slipping rest
  on a fixing (`N = W cos θ`, `N = W/3`) would move (DERIVED in kind; size Unknown).
- Cost: C's per pass. Rejected as the law; kept as the named fallback (§5, line 3).

**E. Follow the change** (event path).
- Law: start from the last settled field and bring the change on gradually. Fields are linear
  between events; an event is one face reaching a limit, either way.
- Ends: the change only advances; finite while every state's factor keeps the sign of its
  determinant (CLAIMED, Fujisawa and Kuh).
- Truth: a real path for the part law's tick. In the kernel a crack is sudden: fading it hangs
  groups meanwhile and can name a bystander a mechanism (DERIVED). Predicts C's field where
  there is only one. Cost: A's, and every face's carried wrench kept between events.

## 4. The recommended law (C)

**The face presses at points.** Each push-only joint bears at its hull's corners, its centre and
the centres of its fan triangles; a disk at its centre and its 32 rim sites (the existing
`Resolution`). Point `k` carries `N_k = w_k K_n ×` its closure, or nothing.
- The weights give a joint pressed at every point today's normal and bending stiffness exactly
  (DERIVED: a triangle's corners at 1/12 and centre at 3/4 match its second moments; a polygon is
  its fan; a disk is 1/2 at the centre and `1/(2n)` a site). Such a joint reads as it does today.
- Lift and tip stop being verdicts. Lift is no point pressed; a tip is the points of one side
  pressed. The pressure centre lies in the hull by construction.
- A rectangular face of half-width `a` starts to open when its resultant leaves its middle third
  (DERIVED: the far corners reach zero at `e = a/3`, the handbook kern) and bears on its edge at
  the hull. It cannot carry a resultant beyond the hull, so today's tip limits keep their loads.
- DOC's "push-only joints bear as faces" (ASSUMED there) becomes "a joint presses at points"
  (ASSUMED here; CLAIMED practice in block limit analysis, Livesley, Portioli et al.). C authors
  no number: the weights are the law's algebra and the rim sites exist.

**Friction** is today's law on the pressed points' forces: `F = Σ μN`, the twist, the elliptic
limit, a slide carried in the system. A point apart carries no shear. Friction is read both ways:
a face sticks when its stuck shear is inside its limit, and a slide whose stuck shear turns
against it sticks again. A slide keeps its direction while it lasts (ASSUMED, as today).

**The settle** (one function in `parts::contact`, called by both levels):
1. Start from a state: the owner's or the event's last settled one; a new face, and a kernel at
   an event's start, pressed at every point and sticking (ASSUMED: as if the loads came on
   together).
2. Solve that state exactly: factor and solve, as today.
3. Read every point and face on that field, both ways. `IDLE` keeps its job.
4. If the reading is the state just solved, it is settled, and bonds are judged on that field, as
   today. Otherwise solve the reading.

**Loose groups.** A state can leave a group with nothing stiff to the rest. It is solved as today,
balanced by its own acceleration. Its faces are read by where its own load takes it with the
pieces around it held still: a point it moves toward is pressed, one it moves away from is apart
(ASSUMED: gaps are elastic-sized, so a moving group meets every face in its way). This is what
keeps a brick on a standing rest, and it reads a stack of loose pieces in one pass.

**What is permanent.** A departure only. A group still loose at the settled state leaves; its
joints to the rest part then, and enter the ledger. An apart face is read each settle and stored
nowhere, so a face pressed again bears again. A bond that cracks is a face in the next settle:
"cracks while pulled, so it separates" goes, at both levels.

**Why passes end.** A pass solves one state exactly, and the next state is read from that solve.
States are finite, so the only way not to end is to solve a state twice. A state met again shows
that the points and faces which changed since its first reading cannot settle by reading alone.
The lowest-numbered of them then only advances for the rest of that settle (pressed to apart,
stick to slide: today's rule, for that one), and the record of states starts again. Each repeat
binds one more and a bound one cannot return, so repeats are at most the points and faces. No
count, tolerance or time enters. The price: a bound point can end pressed while read apart, so
the settle reports each one, and §5's line 3 counts them. How often a state repeats is Unknown;
friction aside, never with fewer than three coupled points (CLAIMED, Ben Gharbia and Gilbert).

**Uniqueness.** Without friction the settled field is the lowest of a convex energy,
`Σ ½ w_k K_n closure²`, and is unique (DERIVED). Coulomb friction follows compression, so the law
has no energy (DERIVED: the slide term is not symmetric) and can settle more than one way (how
often is Unknown); the start selects.

**Deletes:** the lift and tip verdicts, the hull test, the pulled-crack separation, a mechanism
parted on a pass, and DOC's limits "an opened face never closes" and "a slip never re-sticks".
**Keeps:** Coulomb friction and its hand checks, `Slip` in the system, the factor, `IDLE`, sets,
designs, the bond verdict, the ledger's meaning. **Parallel work:** a settle is one set's or one
owner's loop over its own state; sets still solve apart and commit in set order.

**Decided here.** Points over a single edge point: one kind of state, no edge stiffness to
assume. Plain reading over a line search: no measure has to fall under Coulomb friction. Friction
lagged a pass is out: DOC's oblique fixing alternates forever under it. Kept limit: a slide keeps
its first direction. Coulomb friction stays; D is only the fallback.

## 5. Predictions, refuting lines and absurd ends (written before any run)

**Cost.** A pass is one factor and one solve, as today; reading points is linear in faces.
- A hall wall's pass takes 0.33 to 0.42 ms (MEASURED). Six walls asked in one tick at `p` passes
  cost `2.5 p` ms on one core and `1.3 p` on two (DERIVED in REPORT): the 18.75 ms mean bar is
  crossed past `p = 7` on one core.
- The fixture event as built is 19.8 M operations (MEASURED), 13 to 15 ms (DERIVED); a tick is
  31.25 ms (DERIVED from the bar at 60 %).
- The 742-chunk set's single pass (20.7 ms, MEASURED) is over the bar today and stays so. C does
  not answer that; fewer chunks in a set or a cheaper factor would.

**The fixture hole.** Believable: #445's range, from the 3 bricks with nothing under them to the
45° triangle's 11 and a chimney over it. Where head joints hold nothing the low end is 6: 3, 2
and 1 on the three courses over the opening rest only on each other (DERIVED: running bond). The
brick at each side is left on half its bed with its weight over that bed's edge (DERIVED), so
what else goes is a knife-edge. Absurd: a brick whose rests all stand leaves; a pier beside the
opening leaves; the three bricks with nothing under them stay.

**The 448 removals.** Three settle today (MEASURED). Under C the four whose first pass cracks
something can settle. Joint 809 slides and stays a face unless its chunk leaves. Believable: a
few joints change at those lintel ends. Absurd: a removal brings down a pier or a gable.

**The hall rams.** No kernel event settles a face today (MEASURED), because a pulled crack parts
at once. Under C a pulled crack is an apart face, so a settle runs where one occurs: at most one
per kernel build (47 to 60 a ram, about 30 chunks each, MEASURED), 1 to 2 ms on the worst tick
at `p = 5` (DERIVED: two builds, a 30-chunk pass near 0.15 ms, between house_1 north's 0.07 and
a hall wall's 0.37). Believable: cracked joints and fallen chunks inside or below the six runs'
spread (192 to 918, 66 to 143, MEASURED). Absurd: an untouched wall comes down; a stall.

**At rest.** No shipped set holds a face at rest (MEASURED), so the kernels do not move. The part
law's rests move only where a rest is pressed outside its kern at rest (Unknown; §6). Absurd: a
shipped construction that does not hold at rest.

**Refuting lines.**
1. Certificate: after a settle with no repeat, reading every face again on the committed field
   changes nothing. One mutant: a reading made one-way.
2. Order: numbering the fixture's joints in reverse changes no departure.
3. Repeats: none at rest and none in the removals. More than a handful in a ram's events means
   plain reading does not settle this law, and D replaces C.
4. Passes: a hall removal's settle past 7 passes, or the fixture event past one tick, and the
   cost case fails.
5. Hand checks: every existing lift, tip, slide and twist limit holds at 0.98 and changes at
   1.02; the §2 block settles on its edge; a rectangular face's far corners lift at `e = a/3`.

## 6. The cheap check (before anything is built)

One throwaway harness in a bay, on the hole test and the 448-removal run, not kept.
1. **Is the premise true?** At each settling pass as built, read each opened face whose two
   chunks still stand on that pass's new field: count those pressed inside their hull. At the
   end, stick every slip again, solve once, and count the faces whose stuck shear opposes their
   kept direction. Both counts zero on the fixture refutes §2: the 41 bricks have another cause.
2. **Does plain two-way reading end on the as-built faces?** In `Kernel::hold`'s loop, let a
   pressed opened face close and an eased slip stick, and commit at the end (B). Record passes,
   states solved twice and faces alternating between tipped and pressed.
   - It ends and no brick on standing rests leaves: C's points rest on §2's example alone, and
     the build can start from B.
   - It repeats on tipping faces: §2's jump is confirmed on the fixture.
   - It repeats on faces that only lift or slide: plain reading is refuted there; go to D.
3. **What moves at rest?** Over the shipped part graphs, count push-only faces with a hull corner
   in tension at rest. These are the only faces whose stiffness C changes at rest.

## 7. Sources

- Hintermüller, Ito, Kunisch, SIAM J. Optim. 13 (2002): the primal-dual active set strategy as a
  semismooth Newton method. Ben Gharbia, Gilbert, Math. Program. 134 (2012): nonconvergence of
  plain Newton-min for a P-matrix. Fujisawa, Kuh, SIAM J. Appl. Math. 22 (1972): piecewise-linear
  networks. Castro, Permenter, Han, IEEE Trans. Robotics 39 (2023): convex compliant contact.
- Gilbert, Casapulla, Ahmed, Comput. Struct. 84 (2006): masonry limit analysis with
  non-associative friction. Livesley, IJNME 12 (1978), and Portioli et al., Comput. Struct. 143
  (2014): rigid blocks with contact points at the corners of an interface.
