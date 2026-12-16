# Is a whole-set settle the right question? (#445): premise check, 2026-12-16

Subject: the game's building-destruction model, game state only: what a push-only face (a rest or a
cracked seam) becomes once it opens, and which law answers it afterwards. Read only; nothing built
or run. MEASURED: the slice report (SLICE, `settle-slice-2026-12-16.md`) or the gable report (GABLE,
`gable-fix-2026-12-16.md` §12) unless named. DERIVED: arithmetic or code reading here. CLAIMED: a
source (§8). DESIGN is `settle-faces-2026-12-16.md`; DOC is the construction design doc.

## 1. Answer

- **The premise is false where it cost the most.** C and D asked the static law for the settled
  state of every face, loose fragments included. The code asks it less: who is released. A released
  piece is a body the same tick, and the physics step answers its faces as contacts from then on.
- **"Dropped" has meant "released", never "fell".** The fixture's 41 bricks and every removal count
  are `!state.standing(c)` in a harness that runs no physics step (`parts/tests.rs:765`). What a
  released brick on two standing bricks does next has not been measured.
- **What stays true.** One face has no answerer: one opened between two pieces that both stay in
  the same body. Its count at rest is Unknown (§7, reading 2).
- **Recommended: an opening is a departure** (§5). Keep main's one-way settle as the release test,
  at main's measured cost; judge #445's absurd end as a fall, in the stepped world; give the one
  unanswered face a rule only where the check counts it. C and D stay parked. **Check first**
  (§7): the fixture hole in a stepped world, on main, with no law change.

## 2. What an opened face becomes (DERIVED, code on main)

Both levels write the same bit, and the bit is the only thing connectivity reads.

| asker | writes | then |
|---|---|---|
| part law, `Assessment::settle_contacts` (`parts.rs:1497`) | `cracked` and `separated` on `State`, for good; ledger `Separate` | `loose_groups` (`fracture.rs:1754`) floods from grounded chunks through unseparated live joints |
| kernel, `Kernel::hold` through `holes` (`parts.rs:1663`) | the same bits | next tick the part graph is rebuilt without the joint; the same flood |
| a landing, `Assessment::landing` | `parted`, committed by the crumble | the group splits; each fragment is a body |

- A group the flood does not reach is `Fate::Fallen` that tick (`breakage.rs:2609`) and one dynamic
  body (`prepare_group`). Each chunk's contact hull stands 1 mm behind every face that carried a
  joint (`LOOSE_GAP_M`, Resolution). Standing chunks are static colliders.
- So after release the face that opened is a contact pair the solver steps with the piece's real
  mass: "gravity, contact and friction decide whether a group a cracked joint freed rocks back or
  topples" (`breakage.rs`, module doc). The bound law limits what a standing cell returns
  (`breakage::bounded`); a piece at rest sleeps, and its island turns static (`debris/freeze.rs`).
  A chunk freed in place takes no energy from its neighbours (MEASURED, the test of that name).
- **Opening is the release; release is the hand-off:** where a side departs, another law answers.
- **Unanswered:** a joint separated while both sides stay in one body. The solver pairs no two
  colliders of one body (`bvh_broad_phase.rs:278`, vendored) and no two static ones, and the static
  law has dropped the edge. Two places: a standing owner (a rest lifted beside a fixing that still
  holds), and a group released at rest, whose cracked seams stay rigid until a landing parts them.
  MEASURED upper bound, counted on later passes while both chunks stood: 34 of the fixture's 83
  opened faces, 279 of house_1's 428, 0 of hall_1's 9. How many are left at rest is Unknown.

## 3. The premise, clause by clause

**"One static question."** Two questions were fused.
1. *Can what stays rest?* Static. One admissible field answers it: in equilibrium, every bearing
   face pressing inside its hull, friction inside its limit (CLAIMED, Heyman's safe theorem). Main's
   settle ends on exactly such a field (DERIVED: its loop leaves only when `verdict` changes
   nothing). It is a sound witness and an incomplete search: it can release what a better search
   would hold, and it never holds on a field that pulls. Under Coulomb friction a witness is
   sufficient only where no sliding mode is free (CLAIMED, Bagi); main releases one as a mechanism.
2. *What becomes of what cannot rest?* Not static. Such a set has no settled field: D's energy has
   no lowest point for it (MEASURED, 6 of 40 captures), and C ends "only because its states are
   finite" (SLICE §5). With mass and a time step the same contact problem always has a solution
   (CLAIMED, Anitescu and Potra). The game already runs that solver.

C and D both removed release by opening ("a departure only", DESIGN §4), so every fragment stayed
inside the static solve until a settled state named it loose. The cost lies there (MEASURED): a
driven mechanism in one pass of three, loose fragments of 14 to 84 parts, departure as the first
rule D lacks. How much of the 114-part hall settles is contact-only matter is Unknown; replaying
C's captures with that matter released would settle it.

The other clauses:
- **"The same question at both levels."** The bit is the same; the jobs differ. The kernel judges
  bonds on events and keeps nothing; the part law carries rests on every changed tick. A kernel
  opening reaches the part law only as a missing edge.
- **"Over the whole set."** Reach already follows the change: `holes` asks only the sets beside a
  removed chunk, and an unchanged tick costs nothing. A lost support's reach is its load path to
  the ground (DERIVED: a removed reaction is not self-balanced); in a ram that is the hall.
- **"Inside one tick."** The part law is already staged, one support stage a tick, a crack
  redistributed on the next (`Assessment::advance`, StandIn, backlog destruction-49). What departs
  is carried by the physics step in real time.

## 4. Candidates

**1. A settle that reaches only what a change touches.**
- Law: the last state is kept, and only faces whose reading the change moves past `IDLE` are read
  again; the change is solved as a correction on the kept factor (one joint is at most rank 6).
- Ends: as the reading it carries. One-way, a pass a face. Two-way, no proof: C's counts.
- Cost: six columns a changed joint. On house_1 a column is 28,476 operations against 351,018 for
  its factor (MEASURED, DOC), so two changed joints cost a whole factor (DERIVED); the hall's
  column is Unknown. C's hard passes change tens to hundreds of points (MEASURED): no gain there.
- Predicts: the outcomes of the reading it carries: fixture 41 (main) or 15 (C), removals as that
  law and in budget already, and in the rams C's 18 to over 20,000 passes stay.
- Deletes nothing; a factor no longer depends on its assembled stiffness alone
  (`FactorPattern::eliminate`). Verdict: a cheaper pass; the failures were pass counts and no rest.

**2. A law that stands aside where another answers.** Two forms.
- **2a. An opening is a departure** (recommended; §5 and §6 carry its law, cost and predictions).
- **2b. Bonds make a structure.** Law: connectivity floods through intact bonds only, so matter
  held by contact alone is a body at once, and push-only faces stay in the static field only
  between pieces that bonds hold. Ends: a flood; a bond's patch holds its piece in all six
  coordinates (DERIVED from DOC's joint law), so no slip leaves a mechanism. Cost: the static law
  at or under main's; bodies more and earlier, Unknown. Predicts: fixture, every brick whose seams
  all cracked is released at the event (139 seams crack on its first pass, MEASURED; the bricks,
  Unknown); removals as main; rams, cracked-off pieces that still rest become bodies; at rest
  unchanged only if every shipped part has a bonded path (Unknown: a graph read at load settles
  it). Deletes: `Mechanism`, `carriers`, `Graph::mechanism`, `Kernel::loose`, `ContactCause::Slide`
  and DOC's mechanism paragraph. CLAIMED practice (Blast). The named successor, not now: it moves
  shipped ram behaviour and leans on the solver holding heavy resting compounds, neither measured.

**3. A time step carried by the parts' real inertia.**
- The physics step is that answer for everything that is a body: candidate 2's other half.
- In the law: D with each free coordinate's mass over the squared tick added, `M/h²`, 1,024 N/m a
  kilogram at 31.25 ms (DERIVED). Every group then has a lowest point; a loose one moves `½ g h²`,
  4.8 mm a tick (DERIVED). Castro et al. carry this term (CLAIMED); D as built left it out.
- Ends: Newton with a line search on a strictly convex energy (CLAIMED). Cost: D's iterations, 11
  to 13 M operations each on the hall; 9 to 18 of them without the mass term (MEASURED), Unknown
  with it. The 62.5 ms line allows 6.
- Predicts: where held, D's field (N raised to 1.081 W cos θ under a confined slide, MEASURED). A
  loose group leaves by moving, so "left" needs a distance, a threshold the rules exclude. And a
  standing owner is static to the solver (DOC, "Hand-off to moving bodies"): a part the law moves
  4.8 mm a tick moves no collider, and once it is a body the physics step is its time step.
- Deletes D's missing lowest point; adds a second dynamics solver, whose implicit step drains every
  mode faster than the tick (a Resolution to state). Verdict: rejected in the law; taken as the
  physics step.

**4. A factor reused across passes and ticks.**
- Already on main: designs factored at load and shared, the ordering kept on an equal pattern, an
  unchanged tick solving nothing, stiffness caches at both levels. Left: candidate 1's
  corrections, or D iterating on a frozen factor, a column an iteration (a twelfth of a factor on
  house_1, DERIVED; the hall Unknown), with convergence unproven while regimes change (Unknown).
- Ends, predicts, deletes: nothing changes; a loose group still has no lowest point. Verdict: a
  cost lever for a measured need, never a law.

## 5. Recommended: an opening is a departure

**The law.** The static law, at either level, asks one question: is there a field on which every
face left bearing presses, inside its hull, within its friction? It searches one way, as on main: a
face that lifts or tips on a pass's field leaves the search, a face past its friction slides, and
the search ends on the first field that reads clean. That field is the witness that what it holds
can rest. What it could not hold is released that tick, and the physics step answers each of its
faces with its real mass. The static law says who is released. It never says who falls.

**Why it ends.** A face only advances, so a settle has at most a pass a face, as today. A released
piece comes to rest in the physics step, which sleeps it.

**The one unanswered face.** `separated` marks a body boundary and nothing else. An opening between
two pieces that both stay is the owner's reading, as a slip is: kept beside `slipping`, written to
no ledger, and started bearing at the next rebuild. Inside a settle it stays one-way, so the bound
stands. Its limit: within one settle a face opened on an early field can be pressed on the last
(main's defect, confined to one settle; house_1's longest runs 15 passes, MEASURED). An exact
reading there is C's point face, well-posed only where bonds hold both sides: 2b's ground. The same
face inside a group released at rest is answered by dividing a departing group at its cracked
seams: more bodies, no solve. Each is built only where §7 counts it.

**Built now:** nothing in the law; DOC and the hole test say "released" where they say "dropped".
**Deletes:** DOC's Limits sentence naming closing a face, or one face a pass, as the answer, and
#445's reading of a release as a fall. The parked branch stays off main (2,197 added lines,
MEASURED, `git diff --stat`); its point face is the candidate for bond-held faces. **Parallel
work:** unchanged (sets apart, owners together, commits by entity). **Authored numbers:** none.

## 6. Predictions, refuting lines and absurd ends (written before any run)

**Cost.** The static law costs what main costs (MEASURED): the fixture event 19.8 M operations (13
to 15 ms, DERIVED in DESIGN); in the 448 removals the kernels settle on 4 factorizations and
house_1's part law in at most 15 passes of a 0.35 M factor; worst ram ticks 15 to 16 ms, 8.6 to
11.5 ms of it the structure. Bodies are main's: 70 to 72 fallen chunks a ram. The one-body rule, if
built, repeats at each rebuild the passes that reopen its faces. A hall pass is 8 to 10 ms
(MEASURED), so one more keeps a worst tick at 23 to 26 ms (DERIVED), inside the tick and over the
mean bar on that tick; two more cross the tick. Their count is Unknown.

**The fixture hole.** Released: 41, as today. Off its bed at rest, believable: #445's own range,
from the 3 bricks with nothing under them to the triangle's 11 and a chimney to the free top.
Released and still on its bed: every brick whose rests stand, 1 to 3 mm lower (DERIVED: its own
gap, and its rest's where that was released too).
**The 448 removals.** As main (MEASURED): hall_1 presses no opened face again; 8 of house_1's 71
release 18 to 24 chunks each. With the one-body rule, fewer, and no fewer than C's 4 gable bricks at
6 to 13 roof boards (believable; the split between one settle and several ticks is Unknown).
**The hall rams and rest.** As main; the rams are stepped-world readings already (MEASURED, three
starts): 197 to 250 cracked joints, 70 to 72 fallen chunks, no stall.

**Refuting lines.**
1. A released brick whose rests all stand ends off its bed. Release is then no answer at the chunk
   level, and the hand-off (the gap, the grouping, what a standing cell returns) is read first.
2. Fewer than the 3 bricks over the opening come down: a released group spans it as one rigid
   body. The one-body face is then live, and dividing a departing group at its seams comes first.
3. A piece released in place is still awake 10 s after the wall last moved (the check's window, no
   law number), or the event's tick, bodies included, passes 62.5 ms: cost refutes.
4. Reading 2 counts no pressed dead face in shipped content: the one-body rule is not built. It
   counts some: the rule is built at that level only, against the cost above.

**Absurd ends.** A brick resting whole on two standing bricks ends on the ground. A pier beside the
opening moves. The three bricks over the opening stay up. A piece gains speed from nothing. A wall
no hull touched comes down. A stall. A shipped construction that does not hold at rest. A pressed
face inside one body carries nothing two settles running.

## 7. The cheap check (before anything is built)

One throwaway harness in a bay, on main, with no law change, not kept.
1. **Fall, not release.** The fixture wall (`parts::tests::wall`, both seams) as a placed
   construction in a stepped headless app with the shipped construction, debris and physics plugins
   (the pattern of `freed_in_place` in `breakage/tests.rs`). Remove the hole and step until every
   piece sleeps, or 10 s. Print the course picture with three marks: stands, released on its bed,
   off its bed (centre moved more than half its height, 40 mm against gaps of 1 to 3 mm; the
   reading's own Resolution). Print the released groups' sizes, the cells the bound law freed
   after the event, the bodies awake at the end and the worst tick.
2. **Dead faces.** In SLICE §1's law-only harness, on the fixture and the 448 removals, at each
   cascade's rest: joints separated with both chunks standing, and of those the ones the resting
   field presses inside their hull.
3. **One ram on main:** reading 2 on the standing hall at each changed tick, and its passes.

Reading 1 alone can refute §5; 2 and 3 size the one-body rule. For the owner's eye, reading 1 as
a labelled clip: three tints, and "watch the bricks beside the chimney".

## 8. Sources

- Heyman, Int. J. Solids Struct. 2 (1966): the safe theorem; Bagi, same journal, 51 (2014): where
  it fails under frictional sliding. Anitescu, Potra, Nonlinear Dynamics 14 (1997), after Stewart,
  Trinkle, IJNME 39 (1996): time-stepped rigid contact with friction always has a solution. Castro,
  Permenter, Han, IEEE Trans. Robotics 39 (2023): convex compliant contact, mass term included.
  NVIDIA Blast SDK documentation: chunk islands no bond joins to the support become dynamic actors.
