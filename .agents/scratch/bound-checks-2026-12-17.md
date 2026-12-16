# Bound checks (#445), 2026-12-17

Subject: the game's building-destruction model, game state only: what a standing brick cell holds
when a body (resting rubble, a tank's hull) presses it. These are the two cheap checks in
`bound-premise-2026-12-17.md`, section "The cheapest checks that could refute it". They ran on
`park/bound-statics` (`6f1711688`), and no law code was kept. Every number is MEASURED (here, one run
unless stated), DERIVED (inputs named) or ASSUMED.

## 1. Refuting conditions (copied from the premise note before any run)

**Paper.** "G is refuted if a held cell's least turn is not under its slide's bound; if the retard
summed at every press's least way still meets the hull's drive; if a held cell is boxed in so no
turn is free; or if a resting press in the hole has its line outside its rest's bed and would free
a rest that should stand."

Line 9: "The verdict at an edge does not flip as the hull-on-brick friction goes from 0.3 to 0.8.
DERIVED for cell 325 at 0.3: the turn's bound is 223 to 437 kN if the base bears none of the
press; if it bears the downward part, the turn prices at or above the run. So this line can fail,
and the paper check prices it first."

**One line.** "The parked branch with line 619's depth term deleted, run on the rams, thrown away.
It says how much of the wedge was that term alone. If every start crosses, the turn is for lines 7
and 8, not for line 5, and round 2 may land with that deletion before the turn is built. If starts
still stand, the bound's height is the cause and the paper check decides."

The lines it is read against:

1. No pier brick moves.
2. No brick whose rest still stands leaves its bed. The bricks over the opening, whose rests the
   event removed, are the only ones off their beds.
3. With shipped mortar the event releases nothing and every cell stands.
5. Every start crosses, with reach in main's range, 17 to 30 m.
6. No hull stands under drive against cells whose printed least way is under what it brings.
7. A flank press peels the edge by cells. It never releases a course run of 5 to 13 cells.

## 2. What ran

- **The print** (thrown away). On every press of a block the hull touches, it printed the cell,
  the point, the normal, and the normal impulse summed over the step. It also printed the solver's
  warm-start normal and friction, and the hull's pose and velocity. For each way it printed the
  force, the work, the push and the bound. For each pressed cell it printed the faces as the law
  reads them: joint, area, centre, normal, preload and planes. In the hole it printed every
  body's presses.
- **The hole fixture.** The parked branch has no hole fixture, so a throwaway test rebuilt the
  recipe in `settle-physics-check-2026-12-16.md`:
  - a 12 × 12 running-bond wall of 0.24 × 0.08 × 0.12 m bricks on a static floor;
  - at tick 1, the 11 bricks of courses 0 to 2 between x = −0.48 and 0.48 m go to dust;
  - "no tension" zeroes every joint's tensile strength, bending and cohesion.

  On the parked branch it reads within one brick of round 2 (MEASURED; round 2 in brackets):
  101 stand (100), 32 sit on their beds (33), 6 are off them (6), the event releases 38 (39),
  KE peaks at 19.2 J at tick 5 (the same), and all sleep at tick 27 (28). Both checks compare
  against this fixture's own parked run.
- **The pricing** is Python in the bay's `tmp/`, off the tree. It prices G as the premise
  defines it:
  - The hinges are the edges of each face that a held way closes (`BEHIND`), with face patches
    cut from the bake's hulls.
  - The resistance is each boundary face's `translation_resistance` for the motion of its centre,
    times its arm, using the law's own printed preloads and planes.
  - The drive is the presses' moment, with the hull-on-brick friction μ_h acting along the tangent
    of the travel.
  - A turn is free when no other pressing face's centre closes within 45°.

  Checked by hand on cell 150: M_R 15.0 against the script's 15.1 kN·m, and the drive within 8 %.
- **The drive**: 503 kN, the belts' grip limit, 0.9 × 57 t × g. This is DERIVED from the
  fixture tank's data and is the number the premise lists as ASSUMED.
- **The rams** used `scripts/perf/collapse.sh --target local --rehearsal --ram` with the gable
  recipe at 0, 1 and 2 mm, 20 km/h and a 10 s deadline. Each run waited until no other bay
  process and no server were running. The paper runs ran once per start with the print on, so
  their tick costs include it. The one-line runs ran twice per start.

## 3. Paper check

The table covers blocks held at their bound while the hull stood (forward < 0.1 m/s), at
μ_h 0.57 (the printed pair, MEASURED). Forces come from the printed impulses over the 1/32 s
tick, read at each block's median held tick (DERIVED). Every least turn is about an edge of a
backing joint on the wall's far face. The cell swings out of the wall along the travel, driven
by the hull's friction, which is how the premise priced cell 325.

| start | block | held ticks | slide bound (law) | least free turn: M_R over drive | G releases at | free turns |
|---|---|---|---|---|---|---|
| 0 mm | 275 + 280 | 164 | 1188, 1345 kN | joint 782: 114 kN·m / 0.57 m | 200 of 2733 kN | 6 of 24 |
| 0 mm | 280 | 19 | 1249 kN | joint 781: 54.5 kN·m / 0.40 m | 136 kN | 1 of 4 |
| 1 mm | 150 | 1 | 1062 kN | joint 451: 15.1 kN·m / 0.24 m | 63 kN | 2 of 4 |
| 2 mm | 150 | 291 | 1065 kN | joint 451: 15.1 kN·m / 0.31 m | 49 kN | 2 of 4 |
| 2 mm | 181 | 287 | 1059 kN | joint 526: 91.5 kN·m / 0.34 m | 271 kN | 1 of 4 |

1. **Holds.** Each held block's least turn is 4 to 26 % of its slide's bound. The nearest case is
   cell 181: 271 kN against 1059 kN.
2. **Holds against 503 kN; the drive the belts deliver while wedged would be met.**
   - At each block's least way, every press the hull makes retards it by at most (DERIVED,
     friction fully along the travel):
     - 0 mm: 239 kN, from blocks 275 + 280 and cell 294. The hull rides on cell 294, and G tips it
       at 166 kN of its 2.6 MN.
     - 1 mm: 41 kN.
     - 2 mm: 193 kN, from cells 150 and 181.
   - At 0 and 2 mm, the presses as they stand would retard 1.4 to 3.4 MN.
   - While the hull stands, the belts deliver less than 503 kN (DERIVED: the solver's MEASURED
     sum along forward, less the hull's weight along its pitch):
     - 0 mm: 151 kN; one belt slips at 1.3 m/s and the other is stopped;
     - 2 mm: 190 kN; both belts slip at 0.66 m/s.
   - Against those drives the 0 and 2 mm sums meet it. The paper cannot say whether the hull
     brings more once it is not wedged.
3. **Holds.** Every held block has a free turn its press drives. The blocked turns close these
   joints:
   - 275 + 280: 779, 780, 782, 785, 796;
   - 280: 796;
   - 150: 453;
   - 181: 518, 530.
4. **Holds.** At the end, 14 bodies rest on standing cells. Twelve are steady over ticks 16 to 18
   and then sleep; two are steady over ticks 25 to 27. They press 19 blocks, and 12 of those
   presses have their line outside the rest's bed.
   - G frees 10 of those rests, and in each one the statics fall. Its own weight, the loads its top
     faces carry by the static law, and the presses together meet the bed's plane outside its bed.
     Cell 79, under 126 N, is 6 cm outside its half bed.
   - G keeps cells 16 and 20: their turn prices at 14 times the press, and their statics stand.
   - G frees no rest that should stand.
   - The parked law keeps all 10 standing. That is the note's absurd end of a rest carrying a load
     whose line falls outside its bed. Under G they go, which changes the hole's picture; that
     change is not run here.

**Line 9** (DERIVED; kN):

| μ_h | 0.3 | 0.4 | 0.5 | 0.57 | 0.65 | 0.8 |
|---|---|---|---|---|---|---|
| retard sum at least ways, 0 mm | 296 | 264 | 247 | 239 | 230 | 220 |
| retard sum at least ways, 2 mm | 353 | 264 | 212 | 193 | 179 | 162 |
| 275 + 280 releases at | 431 | 303 | 234 | 200 | 171 | 135 |
| 181 releases at | 1059 (slide; turn 1280) | 521 | 339 | 271 | 219 | 163 |
| 150 (2 mm) releases at | 67 | 69 | 55 | 49 | 40 | 32 |

Against 503 kN the hull's verdict does not flip. Cell 181's verdict does, between 0.3 and 0.4. At
0.3 its turn rises past its slide (s 1.06 to 1.52 over its held ticks), so it holds by its slide,
and its friction alone retards 318 kN. Line 9 fails at that edge, as the premise warned it could.

## 4. One-line check

Line 619's term was deleted, along with the bindings only it used, and nothing else changed. All
figures are MEASURED, one run each. Reach is measured from the contact. "Still" means forward
speed under 0.1 m/s.

| start | reach | still: first, longest | crossed | cracked | fallen | worst tick (structure) |
|---|---|---|---|---|---|---|
| 0 mm a | 37.5 m | never | 6.8 s | 827 | 448 | 19.9 ms (10.6) |
| 0 mm b | 23.6 m | never | 9.5 s | 1008 | 445 | 22.9 ms (12.9) |
| 1 mm a | 30.7 m | never | 7.8 s | 1051 | 423 | 12.1 ms (5.8) |
| 1 mm b | 40.4 m | never | 6.5 s | 1097 | 430 | 20.6 ms (11.1) |
| 2 mm a | 19.1 m | 6.2 s, 0.25 s | no, 3.8 m short | 831 | 425 | 23.0 ms (12.5) |
| 2 mm b | 26.9 m | never | 8.8 s | 758 | 430 | 21.6 ms (11.3) |
| parked 0 mm | 8.1 m | 4.2 s, 4.1 s | no | 73 | 27 | 18.8 ms (10.4) |
| parked 1 mm | 13.3 m | 1.3 s, 0.4 s | no | 106 | 35 | 18.5 ms (9.7) |
| parked 2 mm | 3.6 m | 1.3 s, 8.8 s | no | 37 | 13 | 21.6 ms (11.7) |

The parked rows are the paper runs. Every worst tick falls at contact or on the tick after. Two runs from the same start
differ by up to 14 m of reach.

What the deletion moves (MEASURED):

| | parked | one-line |
|---|---|---|
| most cells freed in one tick | 7 | 50 to 99, in the second tick after contact |
| ticks freeing 5 or more | 1 or 2 | 16 to 26 |
| cells freed in all | 13 to 35 | 361 to 432 |
| hall in place | 92 to 98 % | 28 to 43 % |
| opening | 8.0 to 8.4 m² | 23.5 to 29.9 m² |

**The hole** (MEASURED):

- Shipped mortar: 139 stand, nothing is released, and all sleep at tick 3.
- No tension:
  - 101 stand, 32 are released onto their beds, 6 are off them, 0 freed, 0 crushed;
  - the event releases 38, and none of the 24 pier bricks moves;
  - KE peaks at 19.2 J at tick 5; the last change is at tick 1, and all sleep at tick 27;
  - the worst tick is the event's, 16.7 ms.
- Every chunk matches the parked run, so the term plays no part in the hole.

Against the note's lines:

1. Holds: no pier brick moves.
2. Holds, as on the parked branch: the same 6 bricks are off their beds, in courses 3 to 5
   straight over the opening.
3. Holds.
5. Fails. 5 of 6 starts cross, in 6.5 to 9.5 s. Reach runs from 19.1 to 40.4 m, and two starts go
   past main's 30 m.
6. Not engaged: no hull stands against a standing cell. The one start that does not cross,
   2 mm a, stalls on rubble. In its 18 still ticks the hull presses no standing block and the
   solver's standing channel is zero. It is on the fallen hall with its belts slipping.
7. Fails in every start. Runs of 50 to 99 cells leave in one tick, and 423 to 448 of the hall's
   458 chunks fall. That passes the absurd end of one pass cracking most of the building: 758 to
   1097 joints cracked, against main's worst of 983.

## 5. Verdict

The wedge was line 619's term. With the term gone, no hull stands against a standing cell. The
paper check also finds every held cell's least turn far under its slide. By the note, then, the
turn is for lines 7 and 8, not for line 5.

Decided: 2 mm a does not count as a start that still stands. Nothing standing holds it, so the
bound's height is not its cause.

The deletion cannot land alone. The term was keeping runs of cells in place. Without it, every
start sheds most of the hall, which fails line 7 and pushes line 5's reach past 30 m. So
"round 2 may land with that deletion before the turn is built" does not hold. The deletion
lands only together with the turn that peels the edge by cells.

The paper check does not refute G on any of its four conditions, with two exceptions to its
assumptions:

- line 9 fails at one edge (cell 181 at μ_h 0.3);
- condition 2 holds only if the hull brings more than the 151 to 190 kN its belts deliver while
  wedged.
