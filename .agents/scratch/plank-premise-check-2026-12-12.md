# Plank premise check: the landing's wait and the free board's strikes (#436), 2026-12-12

Subject: the game's building destruction model, game state only. This runs section 5 of
`plank-fracture-premise-2026-12-12.md` (PREMISE) on the plank lane as it stood at `2289601c2`,
with one addition: PREMISE's condition on the landing's failure loop, committed alone in
`20cf4cc8a`. Nothing else of PREMISE's pick is built. The cut, the second pricing and the trim
stand as they were on the lane.

## Verdict

**Not refuted.**

1. **Drops.** With the wait, no face-down landing from 3 m opens two cuts: 0 of 36, where 15 of 36
   did before. Nothing opens flat or end first: 0 of 324 (MEASURED).
2. **Strikes.** No board snaps at 10 km/h: the peak section stress is 16.3 to 20.7 MPa against
   graded spruce's 40.2. Every board snaps at 40 km/h: 65.2 to 82.9 MPa, 36 of 36 strikes
   (MEASURED).

## The change

`debris::crumble::crumble` still takes each pass's failures most overloaded first. Now it leaves
to the next solve any failure on a joint that shares a chunk with a bond the same pass has
cracked.

## Check 1: drops

**The harness.** This is round two's drops harness (the header of
`member-bending-slice-2026-12-12/drops.md`), unchanged:
- each of wall_boards' 12 baked boards is released alone;
- it lands on edge or face down across a plinth brick at its middle, flat on the ground, or end
  first;
- it falls from 1, 2 and 3 m;
- each case runs from three starts, the blow's point moved 0.5 mm either way.

The run before the change reproduced round two's table byte for byte. The peaks are unchanged:
they are read before the landing law runs.

| case | drop m | landings | one cut, before → after | two cuts, before → after | farthest cut from the blow m, before → after |
|---|---|---|---|---|---|
| face down, middle on brick | 3 | 36 | 21 → 36 | 15 → 0 | 1.10 → 1.00 |
| face down, middle on brick | 2 | 36 | 24 → 24 | 0 → 0 | 0.78 → 0.78 |
| face down, middle on brick | 1 | 36 | 0 → 0 | 0 → 0 | none |
| on edge, middle on brick | 3 | 36 | 27 → 27 | 0 → 0 | 0.78 → 0.78 |
| on edge, middle on brick | 2 | 36 | 3 → 3 | 0 → 0 | 0.18 → 0.18 |
| on edge, middle on brick | 1 | 36 | 0 → 0 | 0 → 0 | none |
| flat on the ground (edge or face), end first | 1, 2, 3 | 324 | 0 → 0 | 0 → 0 | none |

All MEASURED. Before the change, 5 boards opened both ends of their struck length, from every
start: 15 landings. Now they open only the nearer end, because the next solve, on a field that has
seen that cut, holds the far end. This is the outcome PREMISE's section 2 derived for "worst first,
solved again": one cut each at most, within 1.00 m (DERIVED there; MEASURED here, within 1.00 m).

**Masonry, one landing, as an observation (MEASURED).** The fixture is the shipped house's element
with the most bonds inside it: 7 chunks, 12 bonds, 1427 kg. It is released alone and lands flat on
the ground from 3 m (7.67 m/s, 41996 J).

| | cracked | parted | fragments | largest, singles | passes | J spent |
|---|---|---|---|---|---|---|
| before | 10 | 9 | 4 | 3 chunks, 2 | 5 | 31.2 |
| after | 10 | 8 | 3 | 3 chunks, 1 | 6 | 31.2 |

## Check 2: strikes

**The harness.**
- **Setup.** Each board is released alone, with every joint off it parted. It is struck at
  mid-length on its broad face by a rigid face (`Contactor::RIGID`, the hull's StandIn) closing at
  10, 20 and 40 km/h, from the same three starts.
- **Load.** Nothing presses on the board before the blow. The blow is the board's plastic stop,
  `J = m v` (17.9 kg), through its own compliance (`Blow::touch`).
- **Energy.** It is `½ m v²`, all of it the board's, since a rigid face takes none.
- **Peak section stress.** This is the largest normal traction any bond of the board carries
  under that force, in its free body's field, the field `Kernel::hold` judges. A board's section
  is asked only at its joints between lengths.
- **Cuts.** They are the landing law's (`crumble`).
- **What it leaves out.** The blow is one patch. PREMISE's hull-width spread is not exercised.

| km/h | strikes | peak force kN | peak section stress MPa | snapped | two cuts |
|---|---|---|---|---|---|
| 10 | 36 | 0.472 to 0.617 | 16.3 to 20.7 | 0 | 0 |
| 20 | 36 | 0.945 to 1.235 | 32.6 to 41.4 | 3 (board_9) | 0 |
| 40 | 36 | 1.890 to 2.470 | 65.2 to 82.9 | 36 | 3 (board_1) |

The table below is per board, from the centred start (MEASURED). The nudged starts agree to
0.1 MPa and open the same cuts.

| board | most stressed joint, m from the blow | MPa at 10 km/h | at 20 | at 40 | cut at 20, m from the blow | cuts at 40, m from the blow |
|---|---|---|---|---|---|---|
| board_0 | 0.66 | 18.3 | 36.7 | 73.3 | none | 0.66 |
| board_1 | 0.34 | 19.4 | 38.9 | 77.8 | none | 0.34, then 1.38 |
| board_2 | 1.00 | 16.7 | 33.4 | 66.7 | none | 1.00 |
| board_3 | 0.73 | 17.5 | 35.0 | 70.0 | none | 0.73 |
| board_4 | 0.78 | 18.0 | 36.1 | 72.2 | none | 0.78 |
| board_5 | 0.97 | 16.3 | 32.6 | 65.2 | none | 0.97 |
| board_6 | 0.73 | 18.2 | 36.5 | 73.0 | none | 0.73 |
| board_7 | 0.51 | 18.5 | 37.0 | 74.0 | none | 0.51 |
| board_8 | 0.81 | 17.0 | 33.9 | 67.8 | none | 0.81 |
| board_9 | 0.18 | 20.7 | 41.4 | 82.9 | 0.18 | 0.18 |
| board_10 | 0.72 | 18.4 | 36.8 | 73.6 | none | 0.72 |
| board_11 | 0.53 | 18.4 | 36.9 | 73.8 | none | 0.53 |

**Where cuts open.** The first cut opens at the most stressed joint every time. That joint is the
struck length's nearer end, 0.18 to 1.00 m from the blow (MEASURED).

At 40 km/h board_1 also opens the far end of its struck length, 1.38 m from the blow, on a later
solve. The wait does not forbid that cut. It only defers it to a field that has seen the first.

**Against PREMISE's expectation.**
- **Force.** The force per m/s of closing speed matches: 0.170 to 0.222 kN (MEASURED) against
  PREMISE's 0.169 to 0.223 (DERIVED).
- **Stress.** It comes out below PREMISE's 23 to 30, 45 to 60 and 90 to 119 MPa, because the game
  asks a board's section only at its joints, never at mid-length where the moment peaks.
  - For a uniform free board of length `L` struck at its middle, the stress at a joint `x` from
    the blow is `σ(x) = (P L / 8 W) (1 − 2x/L)²` (DERIVED, inertia relief).
  - This reproduces the table to 0.1 MPa. Board_9 at 10 km/h gives 22.7 × 0.912 = 20.7. Board_2
    gives 29.7 × 0.5625 = 16.7.
- **At 20 km/h.** Only the board whose joint sits 0.18 m off the blow opens, where PREMISE expected
  a cut within 0.2 to 0.7 m.
- **At 40 km/h.** Every board opens, 11 of 12 once.
