# Settle slice (#445): lane report, 2026-12-16

Subject: the game's building-destruction model, game state only: how push-only faces (rests and
cracked seams) between brick and timber pieces come to rest. DESIGN is
`settle-faces-2026-12-16.md`; its §5 lines were written before any run. MEASURED: a throwaway
harness on `e9cfd5a1c`, not kept, unless another source is named. DERIVED: arithmetic here.

## 1. The check (DESIGN §6)

The harness ran three readings: the no-tension fixture hole, the 448 single-brick removals of
house_1 and hall_1 (each run to rest), and every shipped kind at rest.

**1. The premise holds.** A face counts as *pressed* when its edges, rebuilt sticking, read a
compression past `IDLE` with the pressure centre inside the hull, on a later pass's field. Both of
its chunks must still stand.

| | fixture event, kernel | house_1 removals, part law | hall_1 removals |
|---|---|---|---|
| settling holds, most passes | 4 of 5, 7 | 19 of 91, 15 | 12 of 389, 2 |
| faces opened | 83 | 428 | 9 (+1 kernel) |
| of those, pressed later | 34 | 279 | 0 |
| kept slips (summed over holds), stuck shear against their direction | 12 of 54 | 0 of 3,204 | 0 of 3 |

- Both counts are non-zero on the fixture, so §2 stands.
- Re-stuck on the final field, 10 of the fixture's 54 slips read neither slipping nor open.
- As built the fixture drops 41 bricks. Two of them (course 9, at 0.60 and 2.04 m) rested whole
  on two standing bricks. That is §5's absurd end, reached today.
- house_1's pressed faces all come from 8 of its 71 removals. Each of those brings down 18 to 24
  chunks over 3 to 4 ticks.

**2. B does not end, and it stalls on tipping faces.**
- On the fixture, B reaches a repeated state in 5 holds: the event's longest, and 4 in the ticks
  after. Each repeat is a cycle of 2 passes.
- The event's cycle changes 8 joints. Six alternate tip and close; two tipped first, then alternate
  lift and close. The 4 later cycles alternate tip and close on 1 or 2 joints.
- No cycle is on faces that only lift or slide.
- Committed at its first repeat, B drops 33 bricks, 4 of them on standing rests.
- In the removals B changes nothing: no kernel face there is pressed again.

**3. What moves at rest.** The readings are on the sustained field of each shipped kind's part
graph:

| kind | push faces (joints) | with a hull corner in tension (joints) | worst corner opening ÷ centre closure |
|---|---|---|---|
| house_1 | 44 (48) | 6 (6) | 0.20 |
| wall_boards | 12 (108) | 1 (9) | 1.20 |
| hall_1 | 16 (42) | 0 | 0 |
| every wall, fir_1 | 0 | 0 | 0 |

- No set's kernel holds a push edge at rest.
- C changes the stiffness of these 7 faces at rest, and of no others.
- On a rectangle with linear closure, the opening ratio `r` puts the resultant at `e = a (1 + r) / 3`
  (DERIVED). At `r = 1.2` that is `0.73 a`: inside the face, so it bears on part of itself.

**Decision: build C.** §6.2's second row applies: B repeats on tipping faces, so §2's jump is
confirmed on the fixture. It does not end, so the build does not start from B. No repeat is on a
lift-only or slide-only face, so plain reading is not refuted and D is not called.

## 2. The build

C as DESIGN §4 states it, in `parts::contact::Settle::run`, called by the part law and by
`Kernel::hold`. Deleted with no switch: the lift and tip verdicts and the hull test, a pulled
crack's separation at both levels, and parting a mechanism within a pass. The build added four
rules that DESIGN does not state. Each answers a case that it met:

- **A free motion that no load works on is held.** When a factorization fails, the field is
  solved on the failed factor. A mechanism parts only where that field leaves a load past `IDLE`
  on a node it moves. Otherwise the held coordinate gauges it, and its group stays. Without this
  rule a brick whose faces slide (its vertical translation free and undriven) departed from two
  standing rests on the fixture.
- **A moving mechanism parts at the edges across it.** `carriers` measures a joint's motion over
  its patch. A joint pressed at one point has no polar moment, so the point a mode pivots on reads
  no motion, and the first hall ram broke its invariant.
- **A landing pass that parts anything cracks nothing.** Its bonds wait for the field whose
  shares `m_f / M` follow the parting. Without this, a far drop's fragments cracked under
  unshared force. Under the rule the far drop gives 10 cracks, 7 partings and 3 fragments, with
  31.2 J of 104,241 J (MEASURED, `debris::crumble::tests`).
- **Each hole event warm-starts its later settles.** DESIGN §4 step 1 asks for this: a set's
  settles after its first start from that set's last settled state. The fixture event fell from
  235.6 M to 180.3 M operations (MEASURED). The edges-across rule then took it to 214.3 M.

`FactorPattern::refactor` now counts the operations of a failed factorization too.

## 3. Readings (MEASURED, final code)

**At rest.** Every shipped kind holds. The 137 sets' kernels hold with no failure, no joint
apart, 150 settle passes and no repeat. In the part law, 15 joints have points apart: the 6 of
house_1 and 9 of wall_boards from §1.3. The house's 48 roof-board rests slide, as before.

**The fixture hole** (no-tension seam): 15 bricks drop over the event and 5 ticks.

- They form a column two to three bricks wide from the opening up to course 8. That is the
  triangle's 11 and 4 more.
- Courses 9 to 11 stand, and no pier goes. Each dropped brick has a dropped rest (DERIVED from the
  course picture).
- Failures: 161 Shear and 51 Slide. The event costs 214,341,655 operations, against 19,796,722
  as built. The as-built count left out failed factorizations.
- The shipped seam drops nothing, at 3,701,572 operations, unchanged.

**The certificate wall** (`parts::tests`): 11,088 points read and 2,070 apart. There are 84
sliding joints, 26 passes, 1 repeat and 33 departures.

**The 448 removals:**

| | changes anything | falls | repeats | most passes in a tick | factor operations |
|---|---|---|---|---|---|
| house_1 (71) | 5 | 37 roof boards | 39 | 92 | 153 M |
| hall_1 (377) | 4 | 0 | 0 | 8 (3 to 4 a settle) | 4,617 M |

- house_1: removing one of 4 gable bricks brings down 6 to 13 roof boards. A pier brick cracks
  one seam. As built, 8 removals brought down 18 to 24 chunks each.
- house_1 removal 70 has one part-law settle of 92 passes with 20 repeats.
- hall_1: removing a brick of either inner_north pier, of inner_south's pier_1 or of the south
  gable cracks 1 or 2 joints. The hall's part graph refactors at about 11 M operations a pass.

**The hall rams.** These were run with `ram-hall-gable.json` held at 20 km/h on the dev build,
one at a time, with bay-1 clear. Counts are summed over the 321 ticks from contact. Settle passes
include each landing's settle: 2,170 landings in run 0.

| arm, start | contact tick | cracked | fallen | opening m² | least forward m/s | worst tick ms (structure) | kernel builds, chunks | settle passes | repeats | factor ops (+ failed) |
|---|---|---|---|---|---|---|---|---|---|---|
| #442, 0 | | 203 | 70 | 8.25 | 0.48 | 16.2 (11.5) | 57, 1,814 | | | 431 M |
| #442, 1 mm | | 197 | 70 | 8.38 | 1.94 | 15.2 (8.6) | 47, 1,533 | | | 343 M |
| #442, 2 mm | | 250 | 72 | 8.38 | 1.68 | 14.7 (10.9) | 60, 1,777 | | | 423 M |
| C, 0 | 546 | 309 | 77 | 13.62 | −0.05 | 543.9 (539.9) | 66, 1,979 | 2,719 | 27 | 3,386 M (+274 M) |
| C, 1 mm | 545 | 294 | 74 | 8.38 | 1.80 | 90.9 (86.0) | 60, 2,005 | 2,235 | 0 | 1,327 M (+185 M) |
| C, 2 mm | 546 | 207 | 71 | 8.38 | 1.58 | 78.8 (74.2) | 56, 1,529 | 2,465 | 0 | 523 M (+124 M) |

- One start does not repeat: contact lands at tick 545 or 546.
- Four more diagnostic runs carried a print for settles of 8 or more passes:
  - 0 mm: 183 cracked, 65 fallen, worst 12.4 ms, 6 repeats.
  - 1 mm: 192 cracked, 68 fallen, worst 11.8 ms.
  - 2 mm: 218 cracked, 72 fallen, worst 72.7 ms.
  - A third 0 mm run took 99.6 s on one tick and was invalidated (`world_changed`).
- In run 0 the hull's forward speed sat at or below 0 for 0.53 s at 320.1 m. The structure was
  quiet then. The hull then went on, but had not cleared the hall (325.8 m) when the window
  closed. Runs 1 and 2 crossed in 7.9 and 8.2 s.

## 4. Against DESIGN §5

| line | result |
|---|---|
| 1. Certificate | Holds. The one-way mutant fails it with 269 departures and apart points pressing. |
| 2. Order | Holds. A mutant that changes one point a pass fails it. |
| 3. Repeats | **Fails.** None at rest and none in the hall's removals. The house's removals repeat 39 times and ram 0 repeats 27 times. |
| 4. Passes | **Fails.** The fixture event costs about 5 ticks (214 M operations at 1.4 to 1.5 M a ms, DERIVED). Each hall removal stays within 4 passes a settle. |
| 5. Hand checks | Hold: 0.98 against 1.02, the §2 block on its edge, a rectangle's corners at `e = a/3`. |

Absurd ends:
- **Cost: reached.** The rams' worst ticks run 79 to 544 ms against §5's DERIVED 1 to 2 ms.
- **A stall: reached** in one of the three runs, as the 0.53 s stop.
- **Not reached:** no brick on standing rests drops, and no pier or gable falls in any removal.
- Cracked and fallen lie inside or below the six runs' spread.

## 5. Diagnosis

The cost lies in the part law's settle over the whole hall, not in the kernels. Printed settles:

- The graph has 113 to 116 parts, about 1,000 edges, 95 to 150 push joints, 857 to 1,352 points
  and 75 to 130 faces.
- They took 18, 73, 125, 833 and 18,525 passes in one tick. Each pass refactors that graph at 11
  to 15 M operations.
- Each pass changes tens to hundreds of points. A driven mechanism appears in about one pass in
  three and moves many more.
- Exact repeats are rare: 1 in 833 passes, none in 18,525. So the repeat rule seldom binds, and
  the settle ends only because its states are finite.
- Small settles do cycle and are bound, one point per repeat. A face between two loose fragments
  took 16 passes and 6 repeats.

This is the failure that line 3 names. Plain two-way reading does not settle a large coupled
graph, as DESIGN §3 C's narrower convergence class warned. By DESIGN, D (lowest energy) replaces
C. D is not built here: it is a new law, and this lane reports rather than stack a fix.

One more gap: a set that is a mechanism as built (`Kernel::of`) parts whatever drives it, while
a settle holds an undriven one.

## 6. D's lines (written before any D run)

D (DESIGN §3) is checked first and built only if it passes these lines. The check runs a
throwaway D that is never committed, at both levels. The part law warm-starts from the owner's
last settled state; a hole event's later settles start from the set's last settled one.

**Counting.** A Newton iteration is one factorization and one solve. The line search costs no
factorization. Factor operations count failed factorizations too.

- A hall part-law iteration costs about what a C pass on that graph costs: 11 to 15 M operations
  (MEASURED, §3 and §5).
- At the design's 1.4 to 1.5 M operations a ms, 62.5 ms is about 90 M operations and one tick
  (31.25 ms) about 45 M (DERIVED).

**Cases C failed.** The printed 833- and 18,525-pass settles were not kept: the print gave only
counts. In their place stand new captures of hall part-law settles that C takes 100 or more
passes on, replayed offline. Each replay prints C's passes beside D's iterations.

**Cost lines:**

| case | D must | C (MEASURED) |
|---|---|---|
| each captured hard hall part-law settle | converge within 6 iterations and 90 M operations | 18 to 18,525 passes, 14 to 15 M each |
| the rams with D (three starts) | keep every tick's structure time within 62.5 ms | worst 79 to 544 ms |
| the fixture event | stay within 45 M operations, one tick | 214 M |
| house_1 removal 70 | settle within 7 iterations (DESIGN §5's pass bound) and two ticks | 92 passes, 20 repeats |
| each hall removal | take at most 4 iterations a settle and 8 a tick (today's passes) | 3 to 4 a settle, 8 a tick |

- **Ending.** A settle ends when every node's unbalanced load is within `IDLE` of the owner's
  scales. The throwaway caps a settle at 200 iterations only to measure. A settle that reaches
  the cap fails the line.

**Bricks, removals, rams and rest** (DESIGN §5, unchanged):
- **The fixture hole.** Believable: from the 3 bricks with nothing under them up to the
  triangle's 11 and a chimney over it. Absurd: a brick whose rests all stand drops; a pier
  leaves; the 3 bricks with nothing under them stay.
- **The removals.** Believable: a few joints change. Absurd: a removal brings down a pier or a
  gable.
- **The rams.** Believable: cracked and fallen inside or below the six runs' spread (192 to 918
  and 66 to 143). Absurd: an untouched wall comes down; a stall.
- **At rest.** Absurd: a shipped construction that does not hold.

**DOC's hand checks of a slipping rest on a fixing** (`N = W cos θ`, `N = W/3`). D is expected to
raise N where the fixing confines the slide. Absurd: N below Coulomb's, or D releasing a block
that Coulomb holds.

## 7. D's readings

The subject is still the game's destruction model, game state only. The throwaway D was never
committed. It replayed offline the settles captured from C's runs, each from the start C was given:
the owner's last settled state for the part law, the set's last settled one for a hole event's later
settles. Captured: the 40 settles of hall ram 0 that C took 60 or more passes on, every settle of the
fixture event, house_1 removal 70, the 4 hall removals that change anything, and the hand checks.
Each replay runs C, uncapped up to 20,000 passes, beside D. Counts are MEASURED on the replays
unless labelled.

**D as built.** Each point carries the admissible force nearest its elastic one in the face's own
compliance: stuck, sliding or apart, in closed form. An iteration factors the set's graph with every
point's current regime and solves. Its step is cut at the lowest energy on its line, which costs no
factorization.

| case | C | D | line | D against it |
|---|---|---|---|---|
| hall part-law settles, 114 parts (7) | 73 to over 20,000 passes, 1,010 M to over 334,476 M | 9 to 18 iterations, 102 to 237 M | 6 iterations, 90 M | fails every one |
| the hall's smaller components that C took 100 or more passes on (28) | 108 to over 20,000 passes | 15 to 38 iterations; 3 never end | 6 iterations | fails every one |
| the fixture event (4 kernel settles) | 1 + 35 + 7 + 3 passes, 209 M | 1 + 8 + 5 + 6 iterations, 54 M (on C's starts, DERIVED) | 45 M | fails |
| house_1 removal 70 (4 settles) | 3, 11, 92 and 87 passes, 86 M | 9, 13, 27 and 11 iterations, 18 M | 7 a settle | fails |
| the 4 hall removals | 1 to 4 passes a settle | 1 to 5 iterations a settle | 4 a settle | fails by one, the south gable's |
| the rams | worst tick 79 to 544 ms | not run | 62.5 ms | fails, DERIVED |

- The captures hold the cases C failed: one took C 833 passes again, one 13,704, and three ran
  past 20,000.
- On the hall's own graph D is about 10 to over 1,600 times cheaper than C. One settle still runs
  1.1 to 2.6 times past the two-tick line: 70 to 170 ms at the design's rate (DERIVED).
- A D iteration refactors the hall at 11 to 13 M operations, as a C pass does. D needs fewer
  iterations, not cheaper ones. Its residual falls slowly while regimes still change, then
  quadratically once they stop: 0.13, 0.12, 5e-3, 1e-3, 7e-4, 4e-4, 1.5e-4, 7e-5, 1e-6, 8e-11
  of the scales on the 73-pass settle.
- **The rams were not run.** A ram needs D to end its loose fragments, which it cannot (below).
- **The hole's bricks and course picture were not read**, for the same reason: the 3 bricks with
  nothing under them must depart.

**How D meets a loose group.** D's energy is convex and grows as the square of the field. When no
admissible force carries a group's load, the group can move so that every point opens by at least
μ times its slip while its load does work. Along that motion the energy falls without bound, so
Newton has no minimum to reach (DERIVED: the convex alternative).

6 of the 40 ram captures were such cases: hall fragments of 14 to 84 parts that C ended in 60 to
3,110 passes. D ran 200 iterations on each without ending. On a 16-part fragment the field grew
from under a micrometre to 46 m in 20 iterations, then to 3e11 m.

The throwaway's rule did not catch them. It follows each unanchored set's fall and each driven
mechanism mode, and departs where the energy falls without bound. But a fragment's loads come
framed, so it has no net fall. Along the mode it found, some point does not open, so that line has
a lowest point, 3e11 m out.

**Rules D needs that DESIGN does not state:**
1. Departure: which group leaves, and when, once the energy is unbounded. Finding it is a cone
   feasibility problem: does an admissible force carry the load?
2. An unanchored set's step is taken in its accelerating frame.
3. An undriven free motion is held, as C holds it.
4. A point at the cone's apex counts as stuck.
5. Ending within `IDLE` of the owner's scales, and the line search's tolerances (Resolution).

**DOC's hand checks.** Both levels agree.
- The slope rest at 0.8 atan μ sticks: N = 1.000 W cos θ.
- At 1.2 atan μ it slips: N = 1.081 W cos θ, where C gives W cos θ.
- The oblique fixing: N = 1.043 W/3, where C gives W/3.

Where the fixing confines the slide, D raises N, and it releases nothing. That is within the
believable range. A single block takes 2 to 8 iterations, where C takes 2 to 3 passes.

**Verdict.** D fails the lines for the hall, the event, removal 70, the hall removals and loose
groups. It cannot run a ram without the departure rule that DESIGN does not state. Per step 2,
nothing more is built. This branch still carries C's commits, which do not land.
