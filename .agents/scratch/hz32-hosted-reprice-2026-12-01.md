# The 32 Hz step and the lower-hull contact reduction, priced on the hosted server

This report prices the game server's physics tick while scripted tanks drive through buildings.
Its subject is game state only: building chunks, loose pieces, contacts. It ran as one hosted
session on the two-core host (c7a.large server, c7a.large client machine, ap-southeast-1): three
arms, two workloads, four rounds, one drive after another. That is 24 drives, all VALID, with no
panic and no piece retired below the floor.

- **A** `68fc73ce`: 64 Hz, six substeps, before the step switch (budget 15.625 ms).
- **B** `ec6dceba`: 32 Hz, six substeps, the old contact-reduction rule (budget 31.25 ms).
- **C** `3d2e8e27` (main): 32 Hz, six substeps, the lower hull of the gaps (budget 31.25 ms).

## The answer

1. **C fits the tick target in house-and-hall, not in the junction rubble (MEASURED).** Over the
   loaded window (9 to 30 simulated seconds), C's mean tick is 13.65 ms (44 % of budget) in
   house-and-hall and 25.67 ms (82 %) in the junction rubble. Over the whole observation the means
   are 18 % and 74 % of budget. Late ticks are 2.2 % and 12.1 % of the window, and 0.5 % and 19.1 %
   of the observation.
2. **Lateness in ticks (DERIVED from the tick rows' wall stamps).** In house-and-hall, C's world
   falls up to 166 to 183 ms (5.3 to 5.9 ticks) behind the wall clock as the hall comes down
   (from 21.5 s). It is back within 3 ms by the end. B's worst is 93 to 108 ms (3.0 to 3.5 ticks).
   In the junction rubble the load never lets up: C ends 0.86 to 1.11 s behind, B 2.2 to 2.5 s,
   A 21 s. Both 32 Hz arms fall more than two ticks behind in both workloads.
3. **Cost per simulated second (MEASURED, 9 to 30 s).** This is the tick mean times the ticks per
   simulated second:

   | workload | A 64 Hz | B 32 Hz old rule | C 32 Hz lower hull |
   |---|---|---|---|
   | house-and-hall | 1288 ms | 457 ms | 437 ms |
   | junction rubble | 1715 ms | 967 ms | 822 ms |

   Above 1000 ms the server cannot keep its world at real time. A holds 38.9 of 64 Hz in the
   junction rubble, so its world runs at 0.61 of real time; in house-and-hall it holds 57.6 Hz
   (0.90).
4. **C against B, junction rubble (MEASURED; paired per round, 95 % t over this session's four
   rounds).** C's tick is 15.0 % cheaper (−4.55 ms, −4.73 to −4.36). Its pile has 20.5 % fewer
   awake pieces with as many chunks fallen (958 against 960). Per awake piece C is 6.9 % dearer
   (6.1 to 7.6): its solver costs 6.0 % more per manifold and its narrow phase 4.4 % less per pair.
5. **C against B, house-and-hall (MEASURED; same pairing).** C's tick is 4.4 % cheaper (−0.64 ms,
   −1.19 to −0.08) with 22 % fewer awake pieces, although its hall lost more chunks (293 against
   B's 186). Per awake piece C is 22.8 % dearer, because each awake piece carries 15.6 % more
   manifolds (3.77 against 3.27). The solver's price per manifold is unchanged (+0.4 %, −4.6 to
   5.4).
6. **C keeps fewer pieces awake for the same destruction (MEASURED, an observation).** Awake pieces
   per chunk fallen in the window:

   | workload | A | B | C |
   |---|---|---|---|
   | junction rubble | 0.58 | 0.60 | 0.48 |
   | house-and-hall | 0.46 | 0.36 (0.28 on its fourth drive) | 0.24 |

   B's fourth drive stepped another world (see "What looked wrong"), and its hall came down like
   C's: 304 chunks against 293. On that drive B and C cost alike, 450 against 437 ms per simulated
   second.
7. **Where C's tick goes (MEASURED, 9 to 30 s).** The contact solver takes 21.0 % of the tick in
   house-and-hall and 27.8 % in the junction rubble; the narrow phase takes 16.1 % and 23.7 %.
8. **The reduction pass (DERIVED).** It has no timer of its own. It runs inside the physics step
   after Avian's narrow-phase timer stops, so it falls within the step's wall time that no Avian
   timer covers, alongside the game's other passes in the step. That share is 1.15 ms (8.4 %) and
   2.31 ms (9.0 %) per tick in C, against B's 1.10 ms (7.7 %) and 2.21 ms (7.3 %): +0.05 and
   +0.10 ms per tick, on smaller awake piles.
9. **Capacity at budget (DERIVED, linear in awake pieces, each arm on its own pile).** In awake
   pieces, at budget and in brackets at 60 % of budget:

   | workload | A | B | C |
   |---|---|---|---|
   | house-and-hall | 255 (144) | 505 (293) | 413 (240) |
   | junction rubble | 301 (170) | 596 (347) | 563 (327) |

   C's figure is lower because it costs more per awake piece. Since it keeps fewer pieces awake per
   chunk fallen (6), capacity counted in awake pieces understates it.
10. **Reduction counters (MEASURED, per tick, 9 to 30 s; house-and-hall, then junction rubble).**
    C offers 37.8 and 77.9 body-pair groups, keeps 0.6 and 3.1 points by relief, removes 4.8 and
    16.2 warm points and keeps 129 and 180 cold ones. B's old rule kept 52 and 87 cold points.
    No arm left any group whole for the normal ceiling.

**What would change my mind.**

- **Another host session.** A C−B difference outside this session's intervals would change it:
  those intervals say how well one host pair repeats, not how hosts vary.
- **A pile that stays awake.** In a workload where C keeps as many pieces awake as B, C's +7 to
  +23 % per awake piece would show in the tick instead of hiding behind the smaller pile.
- **A timer on the reduction pass.** If the pass turned out to be most of the untimed step
  remainder, it would be the place to cut C's junction tick.

## Tables

All MEASURED, except the columns this section marks DERIVED. Brackets give the lowest to highest
drive. "Manifolds" are the solver's contact constraints, one per awake touching manifold;
"points" are the points of awake touching pairs.

The DERIVED columns:

- **World behind the wall clock:** each tick row's wall stamp since admission, minus its simulated
  time since the first row.
- **Untimed step:** the physics-step phase's wall time minus the sum of Avian's timers.
- **Capacity.**

### house-and-hall: every drive

"Hz held" to "world behind wall clock" read the whole observation (the harness's population: every
tick, idle included); the last five columns read 9 to 30 simulated seconds, ticks with an awake
piece.

| drive | round | Hz held | sim s reached | mean / p50 / p99 ms | late % | longest late run | ms per sim s | world behind wall clock, max / end, ms | 9-30 s: mean / p50 / p99 ms | late % | ms per sim s | awake / tick | ms per awake piece per sim s |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| a-1 | 1 | 57.78 | 54.2 | 7.58 / 4.45 / 29.79 | 19.7 | 659 | 485 | 6084 / 5830 | 19.94 / 21.03 / 33.48 | 76.5 | 1276 | 336 | 3.80 |
| a-2 | 2 | 57.70 | 54.1 | 7.61 / 4.43 / 29.62 | 19.8 | 658 | 487 | 6148 / 5902 | 20.06 / 21.11 / 34.20 | 76.8 | 1284 | 336 | 3.82 |
| a-3 | 3 | 57.64 | 54.0 | 7.64 / 4.45 / 29.16 | 19.7 | 659 | 489 | 6217 / 5959 | 20.14 / 21.39 / 33.38 | 76.6 | 1289 | 336 | 3.84 |
| a-4 | 4 | 57.40 | 53.8 | 7.71 / 4.45 / 30.28 | 19.7 | 660 | 493 | 6436 / 6187 | 20.36 / 21.38 / 32.78 | 76.1 | 1303 | 336 | 3.88 |
| b-1 | 1 | 32.00 | 60.0 | 5.56 / 3.71 / 26.16 | 0.4 | 4 | 178 | 93 / 2 | 14.18 / 14.64 / 35.10 | 1.6 | 454 | 222 | 2.04 |
| b-2 | 2 | 32.00 | 60.0 | 5.65 / 3.66 / 27.18 | 0.5 | 8 | 181 | 108 / 2 | 14.72 / 15.13 / 37.37 | 2.0 | 471 | 222 | 2.12 |
| b-3 | 3 | 32.00 | 60.0 | 5.56 / 3.71 / 26.69 | 0.4 | 8 | 178 | 95 / 2 | 14.18 / 14.44 / 36.16 | 1.8 | 454 | 222 | 2.04 |
| b-4 | 4 | 32.00 | 60.0 | 5.85 / 4.34 / 26.83 | 0.5 | 5 | 187 | 93 / 3 | 14.08 / 12.96 / 35.18 | 2.2 | 450 | 203 | 2.22 |
| c-1 | 1 | 32.00 | 60.0 | 5.49 / 3.81 / 28.47 | 0.4 | 8 | 176 | 166 / 3 | 13.61 / 14.56 / 41.88 | 1.8 | 435 | 169 | 2.57 |
| c-2 | 2 | 32.00 | 60.0 | 5.48 / 3.82 / 28.06 | 0.6 | 8 | 175 | 174 / 3 | 13.59 / 14.39 / 43.01 | 2.5 | 435 | 169 | 2.57 |
| c-3 | 3 | 32.00 | 60.0 | 5.48 / 3.77 / 27.91 | 0.5 | 8 | 175 | 183 / 2 | 13.68 / 14.52 / 44.43 | 2.2 | 438 | 169 | 2.59 |
| c-4 | 4 | 32.00 | 60.0 | 5.53 / 3.83 / 28.49 | 0.5 | 8 | 177 | 183 / 2 | 13.74 / 14.46 / 44.68 | 2.2 | 440 | 169 | 2.60 |

### house-and-hall: the world in every drive

| drive | same world as its arm (first differing tick) | chunks fallen, house / hall | peak awake | awake at 10 / 20 / 30 / 40 / 50 sim s | at the end: awake / live / sleeping / frozen | 9-30 s: points / tick | manifolds / tick | reduction groups / tick | relief kept / tick | retired below the floor | panics |
|---|---|---|---|---|---|---|---|---|---|---|---|
| a-1 | yes | 412 / 315 | 516 | 0 / 423 / 125 / 89 / 88 | 88 / 88 / 0 / 540 | 4224 | 1260 | 91.6 | - | 0 | 0 |
| a-2 | yes | 412 / 315 | 516 | 0 / 423 / 125 / 89 / 88 | 88 / 88 / 0 / 540 | 4224 | 1260 | 91.6 | - | 0 | 0 |
| a-3 | yes | 412 / 315 | 516 | 0 / 423 / 125 / 89 / 88 | 88 / 88 / 0 / 540 | 4224 | 1260 | 91.6 | - | 0 | 0 |
| a-4 | yes | 412 / 315 | 516 | 0 / 423 / 125 / 89 / 88 | 88 / 88 / 0 / 540 | 4224 | 1260 | 91.6 | - | 0 | 0 |
| b-1 | yes | 423 / 186 | 340 | 0 / 259 / 66 / 62 / 58 | 57 / 57 / 0 / 450 | 2441 | 733 | 31.4 | - | 0 | 0 |
| b-2 | yes | 423 / 186 | 340 | 0 / 259 / 66 / 62 / 58 | 57 / 57 / 0 / 450 | 2441 | 733 | 31.4 | - | 0 | 0 |
| b-3 | yes | 423 / 186 | 340 | 0 / 259 / 66 / 62 / 58 | 57 / 57 / 0 / 450 | 2441 | 733 | 31.4 | - | 0 | 0 |
| b-4 | NO (521) | 412 / 304 | 326 | 0 / 273 / 84 / 81 / 81 | 81 / 81 / 0 / 454 | 2134 | 642 | 30.3 | - | 0 | 0 |
| c-1 | yes | 412 / 293 | 311 | 0 / 222 / 65 / 53 / 53 | 53 / 53 / 0 / 441 | 2097 | 638 | 37.8 | 0.6 | 0 | 0 |
| c-2 | yes | 412 / 293 | 311 | 0 / 222 / 65 / 53 / 53 | 53 / 53 / 0 / 441 | 2097 | 638 | 37.8 | 0.6 | 0 | 0 |
| c-3 | yes | 412 / 293 | 311 | 0 / 222 / 65 / 53 / 53 | 53 / 53 / 0 / 441 | 2097 | 638 | 37.8 | 0.6 | 0 | 0 |
| c-4 | yes | 412 / 293 | 311 | 0 / 222 / 65 / 53 / 53 | 53 / 53 / 0 / 441 | 2097 | 638 | 37.8 | 0.6 | 0 | 0 |

### house-and-hall: per arm, 9 to 30 simulated seconds

| arm | budget ms | tick ms | p99 ms | mean / budget | late % | ms per sim s | awake / tick | µs / awake piece | ms per awake piece per sim s | manifolds / awake piece | points / manifold | solver µs / manifold | narrow phase µs / pair | solver % | narrow % | untimed step ms (%) | cores in late ticks | idle tick ms | capacity at budget | at 60 % |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| A 64 Hz | 15.625 | 20.13 (19.94 to 20.36) | 33.46 (32.78 to 34.20) | 129 % | 76.5 (76.1 to 76.8) | 1288 (1276 to 1303) | 336 | 59.9 (59.4 to 60.6) | 3.84 (3.80 to 3.88) | 3.75 | 3.35 | 4.05 (4.01 to 4.07) | 0.716 (0.708 to 0.727) | 25.3 (25.1 to 25.5) | 21.7 (21.5 to 21.8) | 1.69 (8.4) | 1.35 | 1.33 (1.33 to 1.34) | 255 (252 to 258) | 144 (142 to 145) |
| B 32 Hz old rule | 31.250 | 14.29 (14.08 to 14.72) | 35.95 (35.10 to 37.37) | 46 % | 1.9 (1.6 to 2.2) | 457 (450 to 471) | 217 (203 to 222) | 65.8 (63.8 to 69.4) | 2.11 (2.04 to 2.22) | 3.27 (3.16 to 3.30) | 3.33 (3.32 to 3.33) | 4.47 (4.38 to 4.68) | 0.877 (0.816 to 1.021) | 22.2 (21.3 to 22.7) | 18.2 (17.0 to 18.7) | 1.10 (7.7) | 1.16 (1.15 to 1.17) | 1.44 (1.43 to 1.45) | 505 (479 to 520) | 293 (278 to 302) |
| C 32 Hz lower hull | 31.250 | 13.65 (13.59 to 13.74) | 43.50 (41.88 to 44.68) | 44 % | 2.2 (1.8 to 2.5) | 437 (435 to 440) | 169 | 80.7 (80.3 to 81.2) | 2.58 (2.57 to 2.60) | 3.77 | 3.29 | 4.48 (4.47 to 4.50) | 0.893 (0.877 to 0.912) | 21.0 (20.8 to 21.0) | 16.1 (15.9 to 16.3) | 1.15 (8.4) | 1.13 (1.12 to 1.14) | 1.44 (1.43 to 1.44) | 413 (410 to 415) | 240 (238 to 241) |

### house-and-hall: per arm, whole observation

| arm | Hz held of nominal | sim s reached | mean ms | mean / budget | p50 ms | p99 ms | late % | ms per sim s |
|---|---|---|---|---|---|---|---|---|
| A 64 Hz | 57.63 (57.40 to 57.78) of 64 | 54.0 (53.8 to 54.2) | 7.63 (7.58 to 7.71) | 49 % | 4.44 (4.43 to 4.45) | 29.71 (29.16 to 30.28) | 19.7 (19.7 to 19.8) | 489 (485 to 493) |
| B 32 Hz old rule | 32.00 of 32 | 60.0 | 5.65 (5.56 to 5.85) | 18 % | 3.85 (3.66 to 4.34) | 26.72 (26.16 to 27.18) | 0.4 (0.4 to 0.5) | 181 (178 to 187) |
| C 32 Hz lower hull | 32.00 of 32 | 60.0 | 5.50 (5.48 to 5.53) | 18 % | 3.81 (3.77 to 3.83) | 28.23 (27.91 to 28.49) | 0.5 (0.4 to 0.6) | 176 (175 to 177) |

### house-and-hall: reduction counters per tick, 9 to 30 simulated seconds

| arm | groups | landing whole | ceiling whole | overlap whole | relief kept | warm points removed | cold points kept |
|---|---|---|---|---|---|---|---|
| A 64 Hz | 91.6 | 2.1 | 0.0 | 0.0 | n/a | 11.4 | 134.8 |
| B 32 Hz old rule | 31.1 (30.3 to 31.4) | 1.0 (0.7 to 1.0) | 0.0 | 0.0 | n/a | 4.4 (4.0 to 4.6) | 52.0 (51.4 to 53.6) |
| C 32 Hz lower hull | 37.8 | 0.8 | 0.0 | n/a | 0.6 | 4.8 | 129.1 |

### house-and-hall: paired, per round, 9 to 30 simulated seconds

Difference (95 % t interval over this session's four rounds); relative difference.

| metric | C minus B | C minus A | B minus A |
|---|---|---|---|
| tick ms | -0.637 (-1.191 to -0.083); -4.4 % | -6.475 (-6.661 to -6.288); -32.2 % | -5.838 (-6.469 to -5.207); -29.0 % |
| late, points | 0.280 (-0.061 to 0.622); 15.4 % | -74.299 (-74.812 to -73.787); -97.1 % | -74.580 (-75.328 to -73.832); -97.5 % |
| ms per sim s | -20.384 (-38.111 to -2.657); -4.4 % | -851.252 (-866.075 to -836.429); -66.1 % | -830.868 (-858.284 to -803.453); -64.5 % |
| awake / tick | -48.330 (-63.747 to -32.912); -22.1 % | -166.710 (-166.710 to -166.710); -49.6 % | -118.380 (-133.798 to -102.962); -35.3 % |
| ms per awake piece per sim s | 0.478 (0.354 to 0.602); 22.8 % | -1.252 (-1.288 to -1.217); -32.6 % | -1.730 (-1.826 to -1.635); -45.1 % |
| manifolds / awake piece | 0.508 (0.400 to 0.615); 15.6 % | 0.022 (0.022 to 0.022); 0.6 % | -0.485 (-0.593 to -0.378); -12.9 % |
| points / manifold | -0.040 (-0.044 to -0.037); -1.2 % | -0.066 (-0.066 to -0.066); -2.0 % | -0.026 (-0.029 to -0.022); -0.8 % |
| solver µs / manifold | 0.013 (-0.215 to 0.241); 0.4 % | 0.434 (0.393 to 0.476); 10.7 % | 0.421 (0.206 to 0.637); 10.4 % |
| narrow phase µs / pair | 0.016 (-0.120 to 0.152); 2.6 % | 0.177 (0.165 to 0.189); 24.7 % | 0.161 (0.017 to 0.304); 22.4 % |

### junction-and-house-rubble: every drive

"Hz held" to "world behind wall clock" read the whole observation (the harness's population: every
tick, idle included); the last five columns read 9 to 30 simulated seconds, ticks with an awake
piece.

| drive | round | Hz held | sim s reached | mean / p50 / p99 ms | late % | longest late run | ms per sim s | world behind wall clock, max / end, ms | 9-30 s: mean / p50 / p99 ms | late % | ms per sim s | awake / tick | ms per awake piece per sim s |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| a-1 | 1 | 39.17 | 33.7 | 20.54 / 24.79 / 38.39 | 75.5 | 1627 | 1314 | 21337 / 21337 | 26.53 / 26.58 / 39.54 | 100.0 | 1698 | 534 | 3.18 |
| a-2 | 2 | 38.96 | 33.5 | 20.64 / 24.89 / 39.00 | 75.4 | 1615 | 1321 | 21509 / 21509 | 26.73 / 26.93 / 39.77 | 100.0 | 1711 | 534 | 3.20 |
| a-3 | 3 | 38.58 | 33.2 | 20.85 / 25.49 / 38.52 | 75.2 | 1595 | 1335 | 21843 / 21843 | 27.09 / 27.17 / 39.57 | 100.0 | 1734 | 534 | 3.24 |
| a-4 | 4 | 38.86 | 33.4 | 20.70 / 24.94 / 38.43 | 75.3 | 1610 | 1325 | 21602 / 21602 | 26.81 / 26.95 / 39.15 | 100.0 | 1716 | 534 | 3.21 |
| b-1 | 1 | 30.70 | 52.8 | 23.87 / 28.54 / 41.16 | 29.0 | 127 | 764 | 2225 / 2225 | 30.14 / 30.16 / 43.94 | 39.0 | 964 | 575 | 1.68 |
| b-2 | 2 | 30.54 | 52.5 | 24.00 / 28.62 / 41.25 | 31.8 | 130 | 768 | 2501 / 2501 | 30.25 / 30.10 / 42.58 | 42.3 | 968 | 575 | 1.68 |
| b-3 | 3 | 30.60 | 52.6 | 23.95 / 28.49 / 41.62 | 30.5 | 125 | 766 | 2402 / 2402 | 30.20 / 30.07 / 44.68 | 41.2 | 966 | 575 | 1.68 |
| b-4 | 4 | 30.60 | 52.6 | 23.97 / 28.52 / 41.90 | 29.5 | 133 | 767 | 2404 / 2404 | 30.30 / 30.23 / 43.18 | 41.1 | 970 | 575 | 1.69 |
| c-1 | 1 | 31.50 | 54.2 | 23.15 / 26.08 / 38.43 | 18.3 | 82 | 741 | 862 / 862 | 25.60 / 25.97 / 38.47 | 11.5 | 819 | 457 | 1.79 |
| c-2 | 2 | 31.35 | 53.9 | 23.40 / 26.48 / 39.84 | 19.9 | 85 | 749 | 1109 / 1109 | 25.82 / 26.18 / 39.00 | 13.2 | 826 | 457 | 1.81 |
| c-3 | 3 | 31.47 | 54.1 | 23.14 / 26.08 / 38.80 | 18.2 | 87 | 741 | 904 / 904 | 25.49 / 25.87 / 36.71 | 11.2 | 816 | 457 | 1.78 |
| c-4 | 4 | 31.39 | 54.0 | 23.34 / 26.14 / 39.24 | 19.9 | 85 | 747 | 1050 / 1050 | 25.78 / 26.04 / 37.14 | 12.4 | 825 | 457 | 1.80 |

### junction-and-house-rubble: the world in every drive

| drive | same world as its arm (first differing tick) | chunks fallen, house / hall | peak awake | awake at 10 / 20 / 30 / 40 / 50 sim s | at the end: awake / live / sleeping / frozen | 9-30 s: points / tick | manifolds / tick | reduction groups / tick | relief kept / tick | retired below the floor | panics |
|---|---|---|---|---|---|---|---|---|---|---|---|
| a-1 | yes | 491 / 437 | 736 | 533 / 579 / 652 / - / - | 735 / 459 / 89 / 315 | 6207 | 1906 | 63.0 | - | 0 | 0 |
| a-2 | yes | 491 / 437 | 734 | 533 / 579 / 652 / - / - | 734 / 460 / 88 / 315 | 6207 | 1906 | 63.0 | - | 0 | 0 |
| a-3 | yes | 491 / 437 | 700 | 533 / 579 / 652 / - / - | 461 / 641 / 129 / 93 | 6207 | 1906 | 63.0 | - | 0 | 0 |
| a-4 | yes | 491 / 437 | 700 | 533 / 579 / 652 / - / - | 489 / 462 / 92 / 309 | 6207 | 1906 | 63.0 | - | 0 | 0 |
| b-1 | yes | 456 / 504 | 752 | 479 / 691 / 329 / 657 / 702 | 744 / 747 / 109 / 28 | 6835 | 2075 | 68.8 | - | 0 | 0 |
| b-2 | yes | 456 / 504 | 752 | 479 / 691 / 329 / 657 / 702 | 745 / 716 / 100 / 68 | 6835 | 2075 | 68.8 | - | 0 | 0 |
| b-3 | yes | 456 / 504 | 752 | 479 / 691 / 329 / 657 / 702 | 747 / 747 / 109 / 28 | 6835 | 2075 | 68.8 | - | 0 | 0 |
| b-4 | yes | 456 / 504 | 752 | 479 / 691 / 329 / 657 / 702 | 747 / 749 / 105 / 30 | 6835 | 2075 | 68.8 | - | 0 | 0 |
| c-1 | yes | 458 / 500 | 727 | 459 / 515 / 588 / 543 / 640 | 680 / 682 / 115 / 50 | 5440 | 1678 | 77.9 | 3.1 | 0 | 0 |
| c-2 | yes | 458 / 500 | 727 | 459 / 515 / 588 / 543 / 640 | 691 / 693 / 106 / 48 | 5440 | 1678 | 77.9 | 3.1 | 0 | 0 |
| c-3 | yes | 458 / 500 | 727 | 459 / 515 / 588 / 543 / 640 | 680 / 693 / 106 / 48 | 5440 | 1678 | 77.9 | 3.1 | 0 | 0 |
| c-4 | yes | 458 / 496 | 727 | 459 / 515 / 588 / 543 / 640 | 680 / 646 / 145 / 51 | 5440 | 1678 | 77.9 | 3.1 | 0 | 0 |

### junction-and-house-rubble: per arm, 9 to 30 simulated seconds

| arm | budget ms | tick ms | p99 ms | mean / budget | late % | ms per sim s | awake / tick | µs / awake piece | ms per awake piece per sim s | manifolds / awake piece | points / manifold | solver µs / manifold | narrow phase µs / pair | solver % | narrow % | untimed step ms (%) | cores in late ticks | idle tick ms | capacity at budget | at 60 % |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| A 64 Hz | 15.625 | 26.79 (26.53 to 27.09) | 39.51 (39.15 to 39.77) | 171 % | 100.0 | 1715 (1698 to 1734) | 534 | 50.1 (49.6 to 50.7) | 3.21 (3.18 to 3.24) | 3.57 | 3.26 | 4.14 (4.12 to 4.16) | 0.933 (0.922 to 0.944) | 29.4 (29.3 to 29.7) | 26.8 (26.7 to 27.0) | 1.79 (6.7) | 1.39 (1.38 to 1.39) | 1.27 (1.26 to 1.28) | 301 (297 to 304) | 170 (168 to 172) |
| B 32 Hz old rule | 31.250 | 30.22 (30.14 to 30.30) | 43.60 (42.58 to 44.68) | 97 % | 40.9 (39.0 to 42.3) | 967 (964 to 970) | 575 | 52.5 (52.4 to 52.7) | 1.68 (1.68 to 1.69) | 3.61 | 3.29 | 4.02 (4.01 to 4.02) | 0.926 (0.921 to 0.933) | 27.6 (27.5 to 27.7) | 25.3 (25.2 to 25.5) | 2.21 (7.3) | 1.38 | 1.37 (1.36 to 1.38) | 596 (594 to 598) | 347 (346 to 348) |
| C 32 Hz lower hull | 31.250 | 25.67 (25.49 to 25.82) | 37.83 (36.71 to 39.00) | 82 % | 12.1 (11.2 to 13.2) | 822 (816 to 826) | 457 | 56.1 (55.7 to 56.4) | 1.80 (1.78 to 1.81) | 3.67 | 3.24 | 4.26 (4.25 to 4.28) | 0.885 (0.878 to 0.893) | 27.8 (27.7 to 28.0) | 23.7 (23.5 to 23.8) | 2.31 (9.0) | 1.30 (1.30 to 1.31) | 1.38 (1.37 to 1.38) | 563 (559 to 567) | 327 (325 to 330) |

### junction-and-house-rubble: per arm, whole observation

| arm | Hz held of nominal | sim s reached | mean ms | mean / budget | p50 ms | p99 ms | late % | ms per sim s |
|---|---|---|---|---|---|---|---|---|
| A 64 Hz | 38.89 (38.58 to 39.17) of 64 | 33.4 (33.2 to 33.7) | 20.69 (20.54 to 20.85) | 132 % | 25.03 (24.79 to 25.49) | 38.58 (38.39 to 39.00) | 75.3 (75.2 to 75.5) | 1324 (1314 to 1335) |
| B 32 Hz old rule | 30.61 (30.54 to 30.70) of 32 | 52.6 (52.5 to 52.8) | 23.95 (23.87 to 24.00) | 77 % | 28.54 (28.49 to 28.62) | 41.48 (41.16 to 41.90) | 30.2 (29.0 to 31.8) | 766 (764 to 768) |
| C 32 Hz lower hull | 31.43 (31.35 to 31.50) of 32 | 54.0 (53.9 to 54.2) | 23.26 (23.14 to 23.40) | 74 % | 26.19 (26.08 to 26.48) | 39.08 (38.43 to 39.84) | 19.1 (18.2 to 19.9) | 744 (741 to 749) |

### junction-and-house-rubble: reduction counters per tick, 9 to 30 simulated seconds

| arm | groups | landing whole | ceiling whole | overlap whole | relief kept | warm points removed | cold points kept |
|---|---|---|---|---|---|---|---|
| A 64 Hz | 63.0 | 2.0 | 0.0 | 0.0 | n/a | 7.8 | 103.4 |
| B 32 Hz old rule | 68.8 | 3.5 | 0.0 | 0.0 | n/a | 10.9 | 87.3 |
| C 32 Hz lower hull | 77.9 | 2.4 | 0.0 | n/a | 3.1 | 16.2 | 180.0 |

### junction-and-house-rubble: paired, per round, 9 to 30 simulated seconds

Difference (95 % t interval over this session's four rounds); relative difference.

| metric | C minus B | C minus A | B minus A |
|---|---|---|---|
| tick ms | -4.547 (-4.732 to -4.362); -15.0 % | -1.118 (-1.638 to -0.598); -4.2 % | 3.429 (3.074 to 3.783); 12.8 % |
| late, points | -28.832 (-30.488 to -27.176); -70.5 % | -87.946 (-89.444 to -86.449); -87.9 % | -59.115 (-61.296 to -56.933); -59.1 % |
| ms per sim s | -145.496 (-151.421 to -139.571); -15.0 % | -893.102 (-920.938 to -865.266); -52.1 % | -747.606 (-770.578 to -724.633); -43.6 % |
| awake / tick | -117.930 (-117.930 to -117.930); -20.5 % | -76.894 (-76.894 to -76.894); -14.4 % | 41.036 (41.036 to 41.036); 7.7 % |
| ms per awake piece per sim s | 0.115 (0.102 to 0.129); 6.9 % | -1.413 (-1.467 to -1.359); -44.0 % | -1.528 (-1.571 to -1.485); -47.6 % |
| manifolds / awake piece | 0.062 (0.062 to 0.062); 1.7 % | 0.100 (0.100 to 0.100); 2.8 % | 0.038 (0.038 to 0.038); 1.1 % |
| points / manifold | -0.052 (-0.052 to -0.052); -1.6 % | -0.014 (-0.014 to -0.014); -0.4 % | 0.038 (0.038 to 0.038); 1.2 % |
| solver µs / manifold | 0.241 (0.220 to 0.263); 6.0 % | 0.124 (0.083 to 0.166); 3.0 % | -0.117 (-0.144 to -0.090); -2.8 % |
| narrow phase µs / pair | -0.041 (-0.048 to -0.034); -4.4 % | -0.048 (-0.070 to -0.026); -5.2 % | -0.007 (-0.027 to 0.013); -0.8 % |

## Method

The method is the earlier hosted reports' method, unchanged: `hz32s8-hosted-2026-12-01.md` and
`hz32-passes-hosted-2026-12-01.md` have the details. This section names only what differs.

- **Builds.** Each arm's commit was checked out detached in this bay and built by `harness.py
  build` on a c7a.xlarge (exit 0 each, 2153 to 2193 s). Each build record names its commit.
- **Session.** `harness.py session` ran from main's tip with arms `a`, `b` and `c`, the workloads
  `junction-and-house-rubble` and `house-and-hall`, and `--rounds 4`. The arm order turns each
  round and each workload.
- **One script reads every arm.** `harness.py` and the workloads are the same files in all three
  trees. `drive_price.py` differs only in the stats-period validity bound, which the 32 Hz switch
  rewrote. Every drive here passes both bounds: the old one (at least `observe_s − 2` whole
  periods) and the new one. So no arm's verdict depends on which script read it, and C's script
  read A's and B's records inside the session.
- **Estimators.** The window, the per-drive sums over sums across ticks with an awake piece, the
  mean of the drives with its spread, and the capacity formula are the earlier reports'. They add
  the whole observation, which is the harness's own population: every tick, idle included.
  Retirements and panics are counted in each drive's full server journal.
- **No behaviour probe.** The earlier sessions' probe build is not in these trees, so overlap depth
  and hull bounce were not read.
- **Against the earlier sessions.**
  - A reproduces the earlier 64 Hz base per awake piece: 50.1 against 49.5 µs in the junction
    rubble, 59.9 against 63.1 µs in house-and-hall. Its hall falls alike (315 chunks against 319).
  - B's junction price per awake piece per simulated second is 1.68 ms, against the six-substep
    experiment's 1.66 ms.

## What looked wrong

- **B's fourth house-and-hall drive stepped another world from tick 521 (16.3 s).** Its hall lost
  304 chunks, not 186, from the same archive and the same script. The other 23 drives repeat their
  arm's world tick for tick. B's row and the C−B pairs include this drive; its 14.08 ms tick lies
  within B's other drives. The cause was not chased.
- **The three arms bring down different halls:** A 315 chunks, B 186 (304 once), C 293. So
  house-and-hall compares per awake piece and per manifold, never by tick ms.
- **C's hall p99 is higher than B's though its mean is lower.** Over the loaded hall window C's p99
  is 43.5 ms against B's 36.0 ms: C's late ticks cluster at the hall's fall.
- **End readings differ within one world.** Awake, live, sleeping and frozen counts at the end are
  read at the observation's wall-clock end. That falls at a different simulated time in each
  drive, most of all for A (33.2 to 33.7 s in the junction rubble). So a-3 ends with 461 awake
  pieces against a-1's 735, in one world.
- **A's whole-observation figures span fewer simulated seconds** than B's and C's. The window
  figures are the comparable ones.
- **One warning in every server journal.** It appears once per drive, at start:
  `bevy_extract::extract_resource: Sub app did not exist ...`. There is nothing else.
- **The first session attempt never started.** EC2 had no c7a.large capacity in ap-southeast-1a
  (the harness takes the first zone that offers both types). Nothing was launched. The retry ten
  minutes later, in the same zone, ran every drive.

## Hosted runs and teardown

Everything ran in region ap-southeast-1 with profile `overmatch`, one run after another:

- three builds (exit 0 each);
- the session attempt EC2 refused (exit 1: two security groups were created and deleted, no
  machine);
- the session (24 drives, exit 0);
- a final `harness.py teardown`.

Each of the six ended with the harness's region-wide proof:

`proof, region-wide, tagged Purpose=harness: instances 0, volumes 0, network interfaces 0, security groups 0, key pairs 0, live instances, any tag 0, volumes, any tag 0`

## Not verified

- **Other hosts.** One host pair and one session: the intervals are within-session only.
- **What the reduction pass costs on its own**, and why C keeps fewer pieces awake per chunk
  fallen.
- **Why B's fourth hall drive left its arm's world.**
- **What clients see of the hall-fall lag.** Remote view buffers, interpolation and input latency
  were not exercised, and no round is fired in these workloads.
- **Linearity up to the capacity figures,** which extrapolate from piles of 170 to 580 awake
  pieces.
- **Local checks.** Nothing was compiled locally and no source was changed.

The raw drives, the build and session logs, and the analysis scripts (`analyze3.py`,
`report_tables.py`) are in this lane's session scratchpad, which is not kept:
`/private/tmp/claude-502/-Users-Yan-github-yanwolfe-overmatch/13e20afd-7b0e-4ad2-9b6e-b78f39af0d6c/scratchpad/reprice/`.
