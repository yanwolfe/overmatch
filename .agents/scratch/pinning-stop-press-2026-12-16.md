# Pinning: how the hold verdict reads the stop's press (#354), 2026-12-16

Subject: the game's track physics on the loose pieces a building breaks into, game state only. A
read-only plan: nothing built or run. MEASURED: a cited report's run. DERIVED: arithmetic here.
READ: a cited file or commit. ASSUMED: an input chosen here. NOTE is
`pinning-direction-2026-12-12.md`, DESIGN `pinning-design-2026-12-11.md`, PLAN
`run-face-immovable-2026-12-11.md`, REPORT the lane's `pinning-slice-1-2026-12-11.md` at
`440ffe293` (its sections "Arm A" and "Held means held"), TABLES its `held-tables.md`, A the code
at `9f660e080`, B the code at `643cbab73`, AVIAN the fork's `src/dynamics/solver`. Step Δt
31.25 ms. Hull 57,000 kg (READ PLAN, fixture data), 559 kN (DERIVED).

## 1. Verdict

(b) was refuted for how it read the stop, not for reading it. It asked a piece to return each
stop point alone, along its normal, at every size, and passed down one set of reactions out of
many (READ B `verdicts`, `judge`; REPORT's gap 5). The stop's press has a real size that is known
before the solve and needs no memory: it is what the hull's own balance over the step asks of the
matter its rigid colliders touch. A held piece is ground for the step, so that balance does not
wait on the pile's. The hull is the chain's top: solved first, its reactions passed down as (a)
already passes a held piece's. That is option 2 without the large solve, and it is my pick.
Option 1 reads its own last verdict. Option 3 either repeats (b) or is the pick without its split.
The frame is not refuted; section 2 names the line that would refute it. Two cautions. The stop
explains 100 of (a)'s 171 changes at rest; the other two cycles, 61, are not traced to it, and the
pick does not claim them. And a true reading frees some pieces that (a) holds as bedrock under the
stop. How many is the number that decides whether the owner wants it, and a shadow probe on (a)'s
merged tree reads it before any build.

## 2. The options, attacked

**What the record says of the stop's press** (MEASURED REPORT unless labelled).
- *Its size at rest:* 62 to 121 kN on two pieces in pivot-2, 11 to 22 % of the hull's weight
  (DERIVED); 374 kN on the stack's board and 310 kN on the fixed stack (DERIVED: 11.7 and
  9.7 kN·s a step).
- *How often:* it bears on 6.3 to 6.9 judged pieces a step, averaged over each pivot run (DERIVED
  TABLES: 3,706/543, 6,707/972, 4,145/662). On a heap the hull rides its stops for much of a run.
- *It follows the verdict:* a piece held for one step handed the hull 27,012 N·s, 11 the step
  before and 1 the step after (straight-0, t152). Re-held pieces carried 1,938 to 3,789 N·s,
  released ones none (pivot-2).
- *A piece's other presses:* a station at full travel, 26.8 kN (DERIVED PLAN); the heaviest
  chunk's weight, 8.1 kN (DERIVED: 827 kg, READ DESIGN).
- *What (a) does with it:* a piece under the stop alone is not judged, so its fate hangs on a
  neighbour's station press (0.161, 0.076, 0.024 N, then none: pivot-2's chain of 16 to 19). Where
  no station of the tank loads a judged piece, the tank's stop is read as that piece's rest (READ
  A `gather`, the `loaders` test).
- *What it explains:* of (a)'s 171 changes at rest (25, 40, 106), pivot-2's cycle from its stop to
  its sleep is 100. Pivot-1's 37 and pivot-0's 24 come with the press moving on unchanged rests,
  its moving part not printed.

**1. The solver's impulses on the step before.**
- *It reads its own verdict.* The size swings 2,500 to 27,000 times with the last verdict
  (DERIVED from the record above). A piece that cannot return the held press is held on the free
  step's reading and freed on the held step's: a two-step cycle at rest, by construction
  (DERIVED). That is pivot-2's cycle again, and a hold with memory by another door.
- *The split is the wrong one.* Among several points, a sequential-impulse split depends on its
  history (READ `destruction-survey-2026-08-13.md` §1.7: The Finals circled it as wrong on an
  arch). The fork runs six substeps of one biased and one relax pass (READ PLAN §1).
- *Its worth is as an instrument.* On a piece (a) holds, the same step's impulse is the press it
  bore. Section 4 uses it so.

**2. One solve for the hull and the held pile.**
- *In full it is unpriced.* 33 judged pieces at most in a step (MEASURED NOTE) and the hull are
  204 unknowns. One dense factorisation is 2.8 M multiply-adds, 0.7 to 2.8 ms at 1 to 4 G a
  second (DERIVED, rate ASSUMED), and points that open and slide need several. The Finals'
  0.5 to 1.5 µs an update is an incremental solve of joined parts, not of contacts (READ §1.7).
- *The stop does not need it in full.* Held pieces are ground for the step, and the stations'
  law is explicit, so the hull's reactions at its rigid points depend on no piece's balance. The
  solve factors: the hull, then the pieces top-down, the pass (a) makes now. For it: (a)'s chain
  already passes real-size reactions down, and the stack parks on them for 286 steps (MEASURED).
- *What stays open:* the pile's own redundancy. `answer` is one split, a piece at a time (DESIGN
  risk 2): 615 of arm A's 665 frees at rest failed it (MEASURED).

**3. A bound from the hull's weight and momentum.**
- *The loose bound is (b) again.* Weight plus momentum is 559 kN at rest: 5 to 9 times pivot-2's
  whole stop load, 21 times a full station (DERIVED). The piece's own presses stop counting, and
  the verdict is (b)'s direction test, which freed 30.8 % of stop-pressed piece-steps (DERIVED
  TABLES: 4,958 of 16,104).
- *The tight bound is the pick without its split.* Weight less the stations' law, plus momentum,
  is the stop's real total. Asking each of 6 to 9 pieces for the whole of it over-asks 6 to 9
  times. Each piece's share is the hull's balance.

**4. The frame is wrong.**
- *Not shown.* Where every press is read, the verdict holds: twelve single pieces and the stack
  park with no change, and every heap sleeps (MEASURED, arm A). (b)'s failure is its reading's;
  option 1's would be its own echo.
- *Its two weak places.* Held and free differ by a piece's whole load in one step (464 flips past
  KL5's line, up to 27,297 N·s, MEASURED arm A), so a piece at the margin of its cones flips. And
  free under the stop is not an ordinary body in this solver: a rigid row from 57 t sinks 58 mm
  into a 9.4 kg piece at one station's load (DERIVED PLAN, R1). Each true free under a stop is
  paid there, as (b)'s lower ride showed (0.140 to 0.176 m against 0.170 to 0.233, MEASURED).
- *The line that would refute it:* the pick built, and verdicts still changing by the hundred
  with the hull under 0.05 m/s. Then no reading of presses steadies a yes or no taken each step.
  What replaces it is option 2 in full, where held is an outcome of one solve and not a verdict.
  A hold with memory would hide the cycle (NOTE §3) and needs the owner's ruling.

## 3. The pick, as one law

> **The hull is the chain's top.** Before the pieces are judged, each tank read this step is
> balanced over the step as one rigid body. On one side: its weight, its momentum and its
> stations' support law. On the other: impulses at the points where its rigid colliders touch
> matter that is not free, each along its normal, none in tension, sized to stop the closing
> there. Each impulse over Δt is a press of real size on the piece it lands on, judged in one
> wrench with that piece's stations, weight and momentum. A piece judged free takes its points out
> of the tank's balance, which is solved again. Verdicts only fall, so it ends.

**Inputs, all read this step.**
- The hull's mass, inertia, pose and velocity, as the pin reads them now, and gravity.
- Every patch of the support, terrain's included, by the one evaluation the pieces' loads use
  (`forces::SideReading::loads`, which today drops patches with no collider, READ A).
- The contact graph's points of the tank's stop, side slices and hull colliders: point, normal,
  gap. Not the run face: its rows on held matter are dropped (`run_face::assign`, READ A).
- No memory, no new data, no fork line, no wire change.

**The balance.** A point short of touching may close its gap over the step, as Avian's row
allows. Several points split as a piece's rests do, one equal spring a point, taken at its rigid
limit against the hull's inertia. How near the limit is the one new number, a `Resolution`.
(a)'s `solve6` is the kernel. No friction is read: the stop's shear is no press, as the belt's is
none (DESIGN §1).

**ASSUMED.** A free piece under a station returns its station's law, the run face's own clamp
(READ DESIGN §1). Where it yields, the balance under-reads the stop for that step, and the hull's
gained speed shows in the next step's momentum.

**Who is judged.** A piece a station bears on, a piece a tank's balance presses, and each piece
a held piece presses. A tank that touches a judged piece presses it or does not bear on it. It
is never that piece's rest.

**What it deletes.**
- (b) whole: `Press`, `exists`, `split`, `fixes`, `EDGES`, `ROUNDING`, `PIVOTS`, `MARGIN` (the
  owner's revert).
- From (a): `Loads::loaders`, and `gather`'s arm that makes a tank with no station on a piece
  that piece's rest. "A station bears on it" stops being the only door to judgment.
- From DESIGN §7: slice 2's striker law as its own mechanism (it is this balance), and the fork
  "the stop's last slope" as the verdict's remedy. From PLAN: R3. The stop's press reaches the
  chain's ends by the shares the stations' force takes (`Pins::ends`).

**Where it lives.** `src/track/contact/pin.rs`: one function at the head of each pass of
`verdicts`, its presses entering `passed`; `station_loads` gathers each tank's support and
points. `forces.rs`: `loads` yields every patch. Each tank's balance computes from its own state
and the step's contact graph; tanks sharing a piece sum in its wrench, as stations do now.

**The anvil.** Covered for tanks, by the same function. A second tank's hull, stop or slice on a
held piece brings the impulse its own balance takes from the piece as ground: 57 kN·s at 1 m/s,
1.8 MN over the step (DERIVED). A 58 kg chunk whose clamp returns 231 N·s a step (READ DESIGN
risk 4) cannot return it, so it is free that step and meets the striker as an ordinary body under
the first tank's clamped face. Not covered:
- A striker with no balance read: a free piece falling on a held one, whose press is its weight
  and momentum (827 N·s for the heaviest chunk at 1 m/s, READ DESIGN). The same function fits
  it. This slice builds it for bodies with a support law, where the gap is 62 to 374 kN.
- Friction. The rows' shear on a held piece stays the solver's, unread.

**The ban.** No row is dropped or added, and no piece stops answering. The law admits by no size,
count, type or mass; the slice's reach is the gap named above. No damping, threshold, grace or
memory.

## 4. The cheapest check that could refute it: a shadow on (a)'s merged tree

**What.** A probe that changes no law, in a bay, landing nothing. About 250 lines with its reader
(my estimate), on the lane's `wire-probes.patch`. Each step:
- at the pin's instant, the balance, with (a)'s held pieces and fixed matter as ground;
- after the solve, the same points' impulses from `ContactTransfers`;
- then `judge` once more in shadow, for each pressed piece and the chain below it, under (i) the
  balance's press, (ii) the solver's normal press, (iii) the solver's whole press. (ii) and (iii)
  exist only for pieces (a) holds.
- Also printed: at each of (a)'s frees of a held piece at rest, the wrench's parts (stations,
  momentum, passed), this step and the last. That traces the two cycles the stop does not explain.

**Runs.** Fixture 1's stack, loose and fixed, and fixture 2, three starts each; `heap_probe`'s
six runs of 10 to 35 s (MEASURED REPORT). They are also (a)'s first readings on the merged tree.

**Refuted if** (the balance is not the press):
- parked on the fixed stack, where no verdict exists, the balance's summed press is off the
  solver's by more than the shear it does not read: 22 kN (DERIVED: 559 kN × sin 2.25°), against
  310 kN carried;
- or, in a heap run with the hull under 0.05 m/s (the lane's rest line), shadows (i) and (ii)
  disagree at a hundred or more piece-steps.

**Absurd** (the reading does not repeat): parked on the loose stack, shadow (i) changing from one
step to the next. Nothing moves there (the parked hull's jitter is 0.008 mm sd, MEASURED, the
lane's `fixture-1-tables.md`, before the lock), so whatever it says, it must say it at every step.

**Missed its purpose if** shadow (i) frees, at the tank's press, 15 % or more of the piece-steps
at which a tank's rigid collider presses a loose piece: half of (b)'s 30.8 % (DERIVED), as (b)'s
own line took half of arm A's.
- *Reason:* the pick's premise is that real size and real proportions hold most of what (b)
  freed. If it frees half as often, the direction decides and the size does not: rubble under a
  bottomed hull cannot return its press. That is section 6's third item.
- *The stack is the sharp case.* (b) freed brick 2 for 167 to 169 steps. The board is expected
  held: (b)'s board returned each stop point alone at all but one of 855 piece-steps (MEASURED
  TABLES), and the real press is a mix of them (DERIVED, convexity). Brick 2 is not derived. If
  (i) frees it and (iii) does too, the stack stands in (a) only as bedrock.

**Then the build, by NOTE §4's lines.** Refuted if verdicts change by the hundred at rest, or a
pivot seed is awake at 15 s. Absurd: a piece released within three steps past 7.07 m/s; a rise
past 0.94 m; a change on the parked stack; fixture 2's own ends (REPORT), its verdict alternating
while the chunk is not at rest.

## 5. Cost

- **The shadow:** the probe, 15 runs, no law.
- **The pick, a step (DERIVED).** The balance is one `answer`-sized solve a tank a pass: 22 to
  31 µs for 22 points and 5 passes (READ DESIGN §8), here about 28 points on pieces (DERIVED: 7
  pieces; 4 points a pair ASSUMED). Judged pieces: (b)'s count, 17 to 18 a step (DERIVED TABLES),
  at (a)'s 8.8 to 11.0 µs each (MEASURED arm A): 150 to 200 µs. Together about 0.25 ms, between
  (a)'s 0.17 and (b)'s 0.59 (MEASURED, edit profile): 1.3 % of the 18.75 ms mean bar, under
  DESIGN's proposed 1.6 ms line. Unknown on the host.
- **Why not (b)'s rise:** (b) ran a split for each stop point and the cones' search, 31 to 51 µs
  a judged piece-step (MEASURED). The pick runs `answer` once a piece a pass.
- **Sleep is still the larger item.** (a)'s heaps sleep 0.66 to 2.81 s after the stop; (b)'s
  pivot-1 never did (MEASURED). The stage timer and the sleep line read both.

## 6. What the owner decides

1. **Run the shadow first?** It changes nothing in play. It tells whether the tank's real press,
   worked out before the step, is what the solver then applies, and how many pieces under the
   stop cannot carry it. *My pick: yes, before any build.*
2. **If most can carry it (under 15 %): build the pick, and close the anvil for tanks with it?**
   The same balance reads a second tank's strike, so a struck piece gives way when its rests
   cannot stop the striker. Leaving the anvil open would need an extra rule. *My pick: close it.*
3. **If many cannot (15 % or more, or the stack's brick):** the true reading is that rubble
   under a bottomed hull gives way. Tanks then sink lower into heaps, as under (b), and a board
   on bricks may drop. The choice is that ride, or (a) as landed with the stop as a standing
   exception: what the stop leans on stays bedrock to its own hull. *I would bring the shadow's
   count and a clip before asking.*
4. **Trace the two smaller cycles in the same run?** 61 of (a)'s 171 changes at rest are not the
   stop's: a press moving on unchanged rests, and a resting piece the spring split cannot hold.
   *My pick: yes; it is one print.*
5. **Nothing to decide yet:** if the built pick still flips by the hundred at rest, the
   step-by-step yes or no is what fails. I would then price one solve for tank and pile together,
   and ask for a ruling on a hold with memory only as its alternative.
