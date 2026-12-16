# Pinning: the stop-press shadow, read (#354), 2026-12-16

Subject: the game's track physics on the loose pieces a building breaks into, game state only. The
shadow probe that `pinning-stop-press-2026-12-16.md` §4 specifies (NOTE below), run on `main` at
`5866239df` (the held-still slice merged). The probe changes no law and lands no code: it lives in
`pinning-stop-press-probe-2026-12-16/shadow-probe.patch`, its reader beside it
(`shadow_table.py`), its tables in `tables.md`. MEASURED: this probe's runs. DERIVED: arithmetic
here. READ: a cited file. ASSUMED: a choice made here. Step Δt 31.25 ms; hull 57,000 kg (fixture
data), 559 kN (DERIVED).

## 1. Verdict

| line | reading | verdict |
|---|---|---|
| R1: fixed stack, balance vs solver summed normal press | largest gap 19.5 kN (one start, one step), else at most 2.4 kN; medians 153.2 to 153.6 vs 154.4 to 155.1 kN | not refuted (line 22 kN) |
| R2: heap, hull at rest, (i) vs (ii) disagree | pivot-0: 144 piece-steps (315 with the centre line) | **refuted** (line 100) |
| A1: parked loose stack, (i) changes step to step | 0 changes in 3 × 128 parked steps | not absurd |
| M1: (i) frees at the tank's press | 28.9 % of the heap's pressed piece-steps (655 of 2,264); 15.1 to 62.9 % with the pieces the shadow cannot judge | **missed its purpose** (line 15 %) |
| Sharp case: brick 2 | held under (i) and (iii) at every parked step | the stack stands |
| #446 | 108 of 39,975 held piece-steps ask past μN, 84 of them at a rest on the hull | — |

All MEASURED. The pick fails its own refutation line on the heap: the hull's balance, worked out
before the solve, is not the press the solver then applies, in total or in where it lands (§4.2).
Taken at its word anyway, it frees the stop's pieces nearly as often as (b) did (28.9 % against
(b)'s 30.8 %), so NOTE §6's third item is the reading: rubble under a bottomed hull gives way. The
fixtures hold: the board on bricks and fixture 2's chunk stay held under (i) at every step.

## 2. The lines, restated, with their inputs checked

- **R1, refuted if** parked on the fixed stack, where no verdict exists, the balance's summed press
  is off the solver's by more than the shear it does not read: 22 kN (DERIVED: 559 kN × sin 2.25°),
  against 310 kN carried.
  - *22 kN keeps.* Its inputs did not move: the hull's mass is fixture data, and the fixed stack's
    parked roll on this tree is 2.2333, 2.2340 and 2.2468° (MEASURED, the lane's own
    `park_table.py` over these runs), the lens round's values.
  - *310 kN moved: it was a double count.* It is 9.7 kN·s a step summed from
    `ContactPoint::normal_impulse`, which Avian adds the whole accumulated impulse into on every
    solve call, twice a substep (READ `src/contact_transfer.rs`, module doc). At a parked step the
    old sum reads 9,708 N·s against `ContactTransfers`' 4,845 N·s, a ratio of 2.004 (MEASURED). The
    stop carries 155 kN (MEASURED), and that closes the hull's vertical balance: 401.4 kN support
    plus 157.7 kN at the stop is 559.1 kN (MEASURED). 22 kN is so 14 % of the carried press, not 7 %.
  - *The shear it does not read is larger than 22 kN.* The stop's friction on the fixed stack is
    64.5 kN sideways (MEASURED), equal and opposite to the tracks' own sideways traction on the
    hull: a friction pair locked between belt and stop, three times what the roll asks. The normal
    presses agree anyway.
- **R2, refuted if** in a heap run with the hull under 0.05 m/s (the lane's rest line), shadows (i)
  and (ii) disagree at 100 or more piece-steps.
  - *100 keeps* (no derivation).
  - *The rest line moved.* Since the lens round the held motion turns the hull in place on held
    pieces (112 to 243 of the pivot's 256 steps pass 0.05 m/s at the centre, MEASURED lens round),
    so a centre under 0.05 m/s no longer means a hull at rest. Re-derived: the hull's fastest point,
    |v| + |ω| × reach, under 0.05 m/s, with reach the farthest corner of the tank's collider boxes
    from its centre (ASSUMED as the bound). The verdict reads the re-derived line; both are given.
- **A1, absurd if** parked on the loose stack, shadow (i) changes from one step to the next. No
  number to re-derive. Nothing moves there: (a)'s parked jitter is 0.0010 to 0.0050 mm sd on this
  tree (MEASURED), down from the note's 0.008 before the lock.
- **M1, missed its purpose if** shadow (i) frees, at the tank's press, 15 % or more of the
  piece-steps at which a tank's rigid collider presses a loose piece: half of (b)'s 30.8 %
  (DERIVED). *15 % keeps:* (b)'s 30.8 % is a measurement on (b)'s tree, which was reverted, so it
  cannot be re-run and none of its inputs is this tree's. The sharp case: brick 2; if (i) frees it
  and (iii) does too, the stack stands in (a) only as bedrock.

## 3. What was built

At the pin's instant, before the piles are judged, each read tank is balanced over the step per
NOTE §3: weight, momentum and the support law over every patch (the normal part, terrain's
included, at the hull's motion at that instant) against impulses at its stop, side slices and hull
colliders' points on matter that is not free, along the normals, none in tension, each sized to
stop the closing there; run faces left out. Equal springs at the rigid limit, one `Resolution`
number (ε = 1e-4, the springs' compliance in the hull's own mass metric). It settled at every one of 7,738 tank-steps, in 1 to
18 Newton steps (median 1, MEASURED). After the solve, the same pairs' points are read from
`ContactTransfers`. Then `judge` runs again in shadow over (a)'s gathered pieces in (a)'s order,
with a tank never a rest:

| shadow | press | ground |
|---|---|---|
| (i-first) | the balance's first solve | fixed matter and (a)'s held pieces |
| (i), the pick | the balance, solved again each time a piece frees (its loop) | the same, less what (i) frees |
| (ii) | the solver's normal press | — |
| (iii) | the solver's whole press | — |
| (o) | none | — |
| (i′) | as (i), the support law kept only on ground (see §4.2) | as (i) |

Decisions (ASSUMED): ground is (a)'s held set, as §4 says, so pieces (a) leaves free are not judged
even where a rigid collider presses them (counted, §7); (ii) and (iii) exist only on pieces (a)
holds; the M1 count's denominator is the piece-steps of pieces (a) holds that the pick's balance
presses in any pass, its numerator those (i) frees; frees of pieces the balance does not press
(the chain) are counted apart. The #446 count is defined in §6.

Runs: fixture 1's stack loose and fixed, fixture 2 loose and fixed, three starts each; the heap's
six runs. They repeat bit for bit: a second full run gave the same (i) counts (MEASURED).

## 4. Readings

### 4.1 R1: the fixed stack

| start | balance (kN, median) | solver normal (kN, median) | largest gap (kN) |
|---|---|---|---|
| +0.0 | 153.2 | 155.1 | 2.4 |
| +0.5 | 153.2 | 155.1 | 2.3 |
| −0.5 | 153.6 | 154.4 | 19.5 |

MEASURED over 128 parked steps each. Start −0.5's 19.5 kN is one step, the second parked one, when
the hull's centre jumps from 0.009 to 0.025 m/s; the next step reads 13.7 kN, then 1.3 kN or less.
On the loose stack the balance reads 180.3 to 180.4 kN against the solver's 182.7 kN on the board.

### 4.2 R2: the heap at rest

Disagreements over pieces (a) holds (MEASURED; still = the fastest point under 0.05 m/s; centre =
the centre under 0.05 m/s):

| run | still steps | (i) vs (ii): still; centre | (i′) vs (ii): still; centre | (ii) vs (iii): still |
|---|---|---|---|---|
| pivot-0 | 80 | **144**; 315 | 44; 219 | 117 |
| pivot-1 | 51 | 3; 198 | 7; 95 | 36 |
| pivot-2 | 273 | 5; 13 | **254**; 268 | 493 |
| straight-0 to 2 | 19, 18, 20 | 0; 0 | 0; 0 | 0 |

Two causes, both MEASURED:

- **The total.** NOTE §3 ASSUMED a free piece under a station returns its station's law. On the
  heap it does not. At the still steps' medians, the law puts 76.6, 25.1 and 67.9 kN of the hull's
  support on free pieces; their run faces return 17.3, 2.7 and 33.0 kN (23 %, 11 %, 49 %,
  DERIVED). The solver's rigid rows on held pieces carry the rest: 180.2, 111.7 and 135.6 kN
  against the balance's 111.3, 86.5 and 116.4 kN. The shortfall matches the law's share that Settle
  does not apply, to within 2 kN in pivot-0 and pivot-1. Dropping that share, (i′) over-reads
  instead (200.3, 107.4, 165.2 kN), and its own run (pivot-2) crosses the line at 254. The share a
  free piece returns is known only after the solve, so (i) and (i′) bracket the solver and neither
  is it.
- **Where it lands.** The disagreements run both ways: in pivot-0, 80 piece-steps where (i) frees
  what (ii) holds, 64 the reverse. One piece under the front left carries 24.6 kN in (i) and 42.0 kN
  in (ii); one at the rear carries 141.5 kN in (ii) and nothing in (i). Equal springs at the rigid
  limit and the solver's soft rows split one hull over many points differently.

The shear, which the pick does not read, changes verdicts as often again: (ii) against (iii)
disagree at 117, 36 and 493 still piece-steps.

### 4.3 A1: the parked loose stack

Board, brick 1 and brick 2 are held under (i) at all 128 parked steps of each start, 0 changes
(MEASURED). The (i) changes during lowering (3 for the board, 1 for each brick) are each piece
entering judgment.

### 4.4 M1: the free share at the tank's press

| run | (a)-held piece-steps the balance presses | (i) frees | share |
|---|---|---|---|
| pivot-0 | 687 | 292 | 42.5 % |
| pivot-1 | 476 | 82 | 17.2 % |
| pivot-2 | 955 | 214 | 22.4 % |
| straight-0 | 66 | 29 | 43.9 % |
| straight-1 | 40 | 30 | 75.0 % |
| straight-2 | 40 | 8 | 20.0 % |
| heap | 2,264 | 655 | **28.9 %**, against (b)'s 30.8 % on its own tree |

MEASURED; fixtures 1 and 2 add 489 and 607 pressed piece-steps and free none (all runs: 19.5 %).
(i′) frees 41.6 % (1,038 of 2,496). The shadow cannot judge the pieces (a) leaves free that a rigid
collider presses: 2,077 heap piece-steps (MEASURED from the solver's rows). If the pick held every
one of them the heap's share would be 15.1 %; if it freed every one, 62.9 % (DERIVED). Every
reading is at or past 15 %.

### 4.5 The sharp case and fixture 2

Brick 2 is held under (i), (ii), (iii) and (i′) at every parked step of all three starts; so are
brick 1 and the board under (i), (ii) and (i′) (MEASURED). The stack stands. Under (iii) the board
is freed at every parked step: the solver's whole press on it is 201.3 kN, 75.7 kN of it sideways,
the same locked pair as on the fixed stack (the tracks' sideways traction is −75.7 kN, MEASURED),
against the 24.9 kN the 2.55° roll asks (DERIVED). Fixture 2's chunk is held under (i) at every
judged drive step of each start (215 to 217; press 38.4 to 38.8 kN mean); (iii) frees it at 179 to
183.

## 5. What a build of the pick would change in the ride

DERIVED from the shadow, which reads (a)'s world; a build's own world moves as it frees.

- **Fixtures:** nothing. The board on bricks and the chunk stay held at every step.
- **Which pieces:** at the tank's press, pieces under the bump stop, 649 of the heap's 655 pressed
  frees (6 pressed only in a later pass). No side plate or hull proxy press frees a piece.
- **Where:** the hull's rear half, 551 of 655 (84 %).
- **When:** driving or pivoting 442, at rest after the approach 129, approaching 69, after the stop
  15.
- **With the chain:** the pieces that rest on a freed piece, or that it was pressing, follow it: 1,411,
  486, 612, 22, 24 and 31 piece-steps beyond the pressed ones. Together (i) frees 16.8 %, 6.4 % and
  6.4 % of (a)'s held piece-steps in the pivot runs, 2.4 to 3.2 % in the straight runs (3,241 of
  36,756). Dropping the hull as a rest alone, (o), frees 49.
- **How often its verdicts change:** (i) changes 284, 111 and 104 times over a pivot run (22 to 28
  in a straight run); with the hull still, 59, 0 and 0; with the centre still, 188, 72 and 29. A
  build would read its own count against the build's line (hundreds at rest).
- **The ride:** the hull's rear settles lower into heaps while it drives and pivots, as the pieces
  under its stop give way and their piles follow, as NOTE §6.3 expected; the board on bricks does
  not drop. Unknown: what the pick would do with the 2,077 piece-steps it would judge and the
  shadow could not.

## 6. #446: a held piece's rest on a moving body

Counted at each held piece-step: each rest that carries load on a moving support (the hull always;
another piece or kinematic body moving faster than 1 mm/s). The slide is the tangential part of the
piece's committed motion less the support's at the rest; the ask is the tangential force that stops
it within the step through the piece's own mass and inertia; it counts when the ask passes μN, N the
rest's normal force from `answer` (worst rest per piece).

| run | held piece-steps | past μN | of them at a rest on the hull | largest ask / μN | largest slide (m/s) |
|---|---|---|---|---|---|
| pivot-0 | 10,117 | 49 | 41 | 26.3 | 3.81 |
| pivot-1 | 8,908 | 17 | 14 | 23.2 | 3.52 |
| pivot-2 | 12,838 | 28 | 18 | 110.7 | 2.29 |
| straight-0 to 2 | 1,590, 1,669, 1,634 | 8, 4, 2 | 6, 3, 2 | 110.7 | 3.81 |
| fixtures | 3,219 | 0 | 0 | — | — |

**108 of 39,975 held piece-steps (0.27 %), 84 of them at a rest on the hull** (MEASURED). The pick
takes the hull out of every rest, so those 84 go with it (DERIVED); the other 24 are rests on moving
pieces.

## 7. (a)'s frees at rest: the wrench's parts

(a) frees a piece held the step before 1, 0 and 11 times in the pivot runs with the hull still, 77,
38 and 86 times with the centre still, none in the straight runs at rest (MEASURED). With the
centre line: 126 of the 201 leave judgment altogether (no station bears on them and no held piece
presses them), 75 fail `answer`. Of those 75, the part that moved most from the step before is the
press passed from above in 33, the stations in 27, the momentum in 15. The trace does not separate
NOTE §6.4's second cycle (a resting piece the spring split cannot hold) from the stations' share.

## 8. What the shadow cannot see

- The pieces (a) leaves free that a tank's rigid collider presses: 2,077 heap piece-steps, plus 25
  in fixture 2. The pick would judge them; the shadow's ground is (a)'s.
- A build's own world: a piece freed moves, the hull sinks, the next step differs. The shadow reads
  each step of (a)'s world once.
- The balance's own motion, as a check: its predicted hull velocity after the step is 0.010 to
  0.013 m/s off the solver's at the pivot runs' still steps, 0.006 m/s on the parked loose stack
  (MEASURED). It reads no traction, by design.
- Cost: not timed.

## 9. Re-run

In a bay at `5866239df`: `git apply .agents/scratch/pinning-stop-press-probe-2026-12-16/shadow-probe.patch`,
then `OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1 scripts/serial-cargo test --lib
--features dev_ui,bitprobe -- --ignored --nocapture --exact
headless_test::track_scorecard::park_probe::park_probe headless_test::track_scorecard::park_probe::chunk_probe
headless_test::track_scorecard::park_probe::heap_probe > tmp/all.txt` (39 s after the build,
MEASURED), then `python3 .agents/scratch/pinning-stop-press-probe-2026-12-16/shadow_table.py
tmp/all.txt`. The lane's `park_table.py` reads the same output for (a)'s own parked readings.
