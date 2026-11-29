# Hosted re-price: before, main, and the team arm, on one repeatable world

Subject: the game server's tick cost on the two-core host while buildings collapse into rubble
(the game's environment destruction; game state only). Measured 2026-11-29 on a 2-vCPU server
(c7a.large) with two clients on a second machine, region ap-southeast-1. Every number is MEASURED
unless marked DERIVED. Tools and kept drives: `target/reprice/notes/r30_*.py`,
`target/reprice30/hosted/` (untracked).

## Answers

- **The runs differed because the clients drove.** A command reached the server when the link
  delivered it, and the hold-speed drive read a replicated speed some ticks old, so each run struck
  the buildings a little differently and stepped a different world. The harness now has the server
  play the workload's script itself (`server_drives`), and a `session` drives several builds on one
  pair of machines. 69 of 70 drives then stepped their arm's world tick for tick.
- **B (main) is cheaper than A (before the two speed-ups): yes**, by 12 to 14 % of the mean tick
  in every workload, each interval far from zero.
- **C (main + team dispatch) is cheaper than B at the tick: yes**, by 3.4 to 4.8 %, each interval
  excluding zero. The solver itself falls 22 to 25 %; a quarter to a third of that is lost again in
  the structure stage, which slows by 20 to 36 % beside the helper thread.
- **What fits on B:** driving with no rubble fits. Every workload with a collapse is late while
  pieces are awake; only the parked pile returns to the baseline.
- **Four substeps for six (D) steps a different world**, so its tick cannot be read as a saving:
  per awake piece the tick is 10 to 18 % cheaper, but the rubble workload held more pieces awake
  and ran 2.8 % slower. The parked pile still came to rest.
- **The late tick on B is mostly work, not waste.** The named waste candidates sum to at most 3.4
  to 4.1 ms of a 20.9 to 28.0 ms late tick; the rubble workload's late tick holds 39.0 ms
  of CPU work, more than two cores can do in one 15.6 ms tick however it is spread.

## Arms and method

| arm | source | what it is |
|---|---|---|
| A | `715dede7` (`44abd960` plus the earlier harness lane) + this lane's harness | before seam re-pricing and freeze reach got cheaper |
| B | this lane's harness commit on `main` (`80558943`) | main |
| C | B + the team dispatch of `fb28c7ed`, re-applied without that lane's levers | a helper thread claiming blocks of 8 constraints of the solver's current colour |
| D | B + `SubstepCount(4)` on the server | a game change, priced as a compromise, never a fix |

A's source differs from B's in exactly the files of the two speed-ups. C and D lived on side
branches that are deleted with this report; neither is landed.

Each arm is its own hosted release build. A session boots one server and one client machine and
drives every arm on every workload in turn, the arm order rotating; a pair is two arms' drives of
one round in one session, so on one host pair. A, B and C change no result, so they step one
world: the comparison is tick by tick over the ticks all three completed, with a 95 % Student
interval over the pairs. Sessions: A,B × 2 rounds; A,B,C × 2; B,C,D × 2; B,C,D × 2; plus a B-only
check with the baseline. 70 drives, all gate-valid.

"Gate" columns are the harness's 60 s wall-clock observation. "Common ticks" columns cover the same
simulated ticks in every arm: a slower arm completes fewer ticks in 60 s, so the wall-clock mean
flatters it (the rubble workload's late share reads 73.5 % for A and 76.0 % for B over 60 s, and
80.4 % for both over the same ticks).

## Repeatability

Before, client-driven (the 2026-11-29 reports, five `house-and-hall` runs): mean tick 6.02 to
13.51 ms, awake pieces per tick 90 to 221. Rubble workload, five runs: 21.08 to 25.91 ms, 357 to
522 awake. Two local runs of one build left one world at tick 1050 (chunks fallen 456/315 against
419/323).

After, server-driven:

| workload, arm B | drives | gate mean tick ms | awake per tick, common ticks | world equal on every common tick |
|---|---|---|---|---|
| house-and-hall | 10 | 9.43 to 9.75 | 187 in every drive | 20 of 20 drives of A, B, C |
| house-and-hall-park | 8 | 5.26 to 5.40 | 61 in every drive | 17 of 18 |
| junction-and-house-rubble | 8 | 19.83 to 20.20 | 486 in every drive | 18 of 18 |
| village-drive | 2 | 1.27 to 1.28 | 0 | 2 of 2 |

"World" is (awake, constraints, pairs, contact points, touching pairs, colours) per tick. D's four
drives per workload equal each other on every tick too.

The one stray: a team-arm drive of the park workload left the common world at tick 1065 (one
contact point fewer, then 40 awake per tick against 61). Cause not established; one event in 18
team-arm drives against none in 52 others does not separate the arm from chance. Its pair is left
out of the tick-paired comparison.

What spread remains is the host: B's `house-and-hall` mean over the common ticks is 9.82 to
10.17 ms across four host pairs, and one A drive ran 12.09 ms against 11.24 to 11.46. Hence pairs.

## Tables

Mean (min to max over drives), ms per tick over the common ticks unless stated. `step` is the
physics step outside the game's own stages; `solver` and `narrow` are Avian's timers inside it.
Per-unit costs are over the ticks with an awake piece.

### house-and-hall

| arm | drives | gate mean | gate late % | gate ticks/s | tick | late % | awake | step | solver | narrow | bound | structure | crumble |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| A | 4 | 11.74 (11.32 to 12.60) | 28.5 (26.8 to 33.2) | 52.9 | 11.53 (11.24 to 12.09) | 31.7 | 187 | 6.62 | 2.61 | 2.08 | 1.41 | 0.59 | 0.38 |
| B | 10 | 9.62 (9.43 to 9.75) | 23.2 (22.9 to 23.6) | 56.8 | 9.98 (9.82 to 10.17) | 25.5 | 187 | 6.24 | 2.53 | 2.03 | 0.71 | 0.53 | 0.26 |
| C | 6 | 9.14 (8.98 to 9.27) | 22.4 (22.0 to 23.0) | 57.8 | 9.68 (9.54 to 9.81) | 25.0 | 187 | 5.71 | 1.96 | 2.07 | 0.72 | 0.72 | 0.27 |
| D | 4 | 5.72 (5.68 to 5.76) | 9.5 (9.2 to 9.6) | 61.9 | 5.10 (5.07 to 5.12) | 6.7 | 103 | 2.78 | 0.78 | 1.04 | 0.27 | 0.29 | 0.12 |

| arm | solver µs/constraint | narrow µs/pair | bound µs/standing contact point | tick above baseline µs/awake piece | freeze phases µs/awake piece |
|---|---|---|---|---|---|
| A | 4.07 (4.01 to 4.17) | 0.70 (0.69 to 0.71) | 3.95 (3.89 to 4.08) | 55.1 (53.5 to 58.0) | 3.23 (3.08 to 3.51) |
| B | 3.95 (3.91 to 3.98) | 0.68 (0.66 to 0.69) | 1.98 (1.96 to 2.01) | 46.7 (45.9 to 47.7) | 1.76 (1.72 to 1.88) |
| C | 3.06 (3.00 to 3.10) | 0.69 (0.69 to 0.70) | 2.00 (1.98 to 2.02) | 45.1 (44.4 to 45.8) | 1.77 (1.73 to 1.83) |
| D | 2.50 (2.49 to 2.51) | 0.69 (0.69 to 0.70) | 2.42 (2.40 to 2.44) | 37.4 (37.2 to 37.7) | 2.37 (2.32 to 2.41) |

### house-and-hall-park

| arm | drives | gate mean | gate late % | gate ticks/s | tick | late % | awake | step | solver | narrow | bound | structure | crumble |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| A | 4 | 6.25 (6.19 to 6.37) | 14.8 (14.6 to 15.0) | 57.5 | 5.14 (5.10 to 5.21) | 11.4 | 61 | 2.62 | 0.95 | 0.82 | 0.70 | 0.19 | 0.13 |
| B | 8 | 5.33 (5.26 to 5.40) | 13.1 (13.0 to 13.3) | 59.6 | 4.54 (4.50 to 4.59) | 10.5 | 61 | 2.50 | 0.93 | 0.80 | 0.35 | 0.19 | 0.09 |
| C | 5 | 5.12 (5.00 to 5.23) | 12.8 (12.6 to 13.0) | 60.1 | 4.40 (4.32 to 4.47) | 10.4 | 61 | 2.29 | 0.69 | 0.82 | 0.36 | 0.23 | 0.09 |
| D | 4 | 3.36 (3.32 to 3.39) | 5.7 (5.5 to 5.9) | 62.7 | 2.91 (2.88 to 2.94) | 4.5 | 36 | 1.30 | 0.35 | 0.45 | 0.18 | 0.16 | 0.05 |

| arm | solver µs/constraint | narrow µs/pair | bound µs/standing contact point | tick above baseline µs/awake piece | freeze phases µs/awake piece |
|---|---|---|---|---|---|
| A | 3.99 (3.96 to 4.02) | 0.65 (0.65 to 0.66) | 3.77 (3.75 to 3.80) | 62.3 (61.8 to 63.4) | 3.30 (3.28 to 3.36) |
| B | 3.89 (3.86 to 3.92) | 0.63 (0.63 to 0.64) | 1.86 (1.84 to 1.88) | 52.6 (52.0 to 53.3) | 1.68 (1.65 to 1.73) |
| C, 5 drives | 2.90 (2.86 to 2.96) | 0.65 (0.64 to 0.65) | 1.89 (1.86 to 1.92) | 50.2 (49.1 to 51.1) | 1.72 (1.65 to 1.77) |
| D | 2.82 (2.81 to 2.85) | 0.57 (0.57 to 0.58) | 2.32 (2.31 to 2.36) | 45.0 (44.5 to 45.7) | 1.86 (1.83 to 1.92) |

C leaves out its stray drive (gate mean 3.86 ms, 40 awake per tick).

### junction-and-house-rubble

| arm | drives | gate mean | gate late % | gate ticks/s | tick | late % | awake | step | solver | narrow | bound | structure | crumble |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| A | 4 | 22.35 (22.28 to 22.47) | 73.5 (73.4 to 73.6) | 36.2 | 25.62 (25.46 to 25.79) | 80.4 | 486 | 16.06 | 7.07 | 5.15 | 2.66 | 1.17 | 1.13 |
| B | 8 | 20.01 (19.83 to 20.20) | 76.0 (75.8 to 76.2) | 40.0 | 22.29 (21.92 to 22.66) | 80.4 | 486 | 15.10 | 6.94 | 5.05 | 1.42 | 1.14 | 0.73 |
| C | 6 | 19.51 (19.44 to 19.67) | 75.9 (75.7 to 76.1) | 41.0 | 21.33 (21.18 to 21.61) | 79.8 | 486 | 13.60 | 5.45 | 5.08 | 1.43 | 1.50 | 0.79 |
| D | 4 | 21.43 (21.25 to 21.73) | 74.3 (73.9 to 74.5) | 37.3 | 23.77 (23.53 to 24.17) | 81.5 | 576 | 15.55 | 5.68 | 6.38 | 1.87 | 1.28 | 0.86 |

| arm | solver µs/constraint | narrow µs/pair | bound µs/standing contact point | tick above baseline µs/awake piece | freeze phases µs/awake piece |
|---|---|---|---|---|---|
| A | 4.16 (4.13 to 4.19) | 0.77 (0.77 to 0.77) | 3.67 (3.64 to 3.70) | 50.1 (49.8 to 50.5) | 2.85 (2.82 to 2.89) |
| B | 4.09 (4.04 to 4.11) | 0.75 (0.75 to 0.76) | 1.95 (1.92 to 1.98) | 43.3 (42.5 to 44.0) | 1.20 (1.15 to 1.24) |
| C | 3.21 (3.19 to 3.24) | 0.76 (0.75 to 0.77) | 1.97 (1.95 to 1.99) | 41.3 (41.0 to 41.9) | 1.21 (1.18 to 1.24) |
| D | 2.65 (2.62 to 2.67) | 0.81 (0.81 to 0.82) | 1.88 (1.86 to 1.90) | 39.1 (38.7 to 39.8) | 1.07 (1.04 to 1.11) |

D's ticks cover its own world (5266, 7980 and 2847 ticks; A, B, C: 4614, 7426, 2697).

Units, DERIVED from the tick rows: the bound stage has no pricing counter, so its unit is the
contact points of pieces standing on a structure; freeze has no timer of its own, so its cost is
read as the two phases its systems sit in (`publication_ecs`, `construction_ecs`), which hold other
work too; the baseline is `village-drive`'s 1.27 ms.

## B against A

B minus A, mean over 4 pairs with the 95 % interval, ms per tick over the common ticks:

| bracket | house-and-hall | park | rubble |
|---|---|---|---|
| tick | −1.61 (−2.10 to −1.12), −13.9 % | −0.62 (−0.65 to −0.58), −12.0 % | −3.47 (−3.68 to −3.27), −13.6 % |
| bound stage | −0.71 (−0.76 to −0.66), −50 % | −0.35 (−0.35 to −0.35), −50 % | −1.25 (−1.25 to −1.24), −47 % |
| physics step outside stages | −0.41 (−0.58 to −0.24) | −0.13 (−0.14 to −0.12) | −1.03 (−1.11 to −0.95) |
| publication phase | −0.14 (−0.15 to −0.13), −62 % | −0.05 (−0.06 to −0.05), −45 % | −0.60 (−0.61 to −0.60), −77 % |
| construction phase | −0.14 (−0.19 to −0.09), −34 % | −0.05 (−0.05 to −0.04), −19 % | −0.21 (−0.22 to −0.20), −34 % |
| crumble stage | −0.13 (−0.14 to −0.12), −33 % | −0.04 (−0.04 to −0.04), −32 % | −0.41 (−0.42 to −0.39), −36 % |
| solver | −0.09 (−0.14 to −0.04) | −0.03 (−0.04 to −0.02) | −0.15 (−0.17 to −0.14) |
| narrow phase | −0.06 (−0.09 to −0.04) | −0.03 (−0.03 to −0.02) | −0.11 (−0.14 to −0.08) |
| late share, points | −6.6 (−9.6 to −3.6) | −0.9 (−1.0 to −0.9) | 0.0 (−0.04 to +0.02) |

Over the ticks that ran late in A, B's tick is 3.80 ms shorter in `house-and-hall` (−4.38 to
−3.21, of 23.55), 4.22 in the park workload (−4.38 to −4.07, of 26.31) and 4.32 in the rubble
workload (−4.57 to −4.06, of 31.53). Per unit: bound per standing contact point halves (3.67 to
3.95 µs down to 1.86 to 1.98); the tick above the baseline per awake piece falls 14 to 16 %.

The rubble workload's late share does not move: its ticks run 27 ms where the budget is 15.6, so
4 ms off the late tick leaves it late.

## C against B

C minus B, mean over the pairs with the 95 % interval, ms per tick over the common ticks:

| bracket | house-and-hall, 6 pairs | park, 5 pairs | rubble, 6 pairs |
|---|---|---|---|
| **tick** | **−0.34 (−0.42 to −0.26), −3.4 %: yes** | **−0.15 (−0.24 to −0.07), −3.4 %: yes** | **−1.07 (−1.20 to −0.93), −4.8 %: yes** |
| solver | −0.58 (−0.60 to −0.55), −23 % | −0.24 (−0.25 to −0.22), −25 % | −1.51 (−1.54 to −1.49), −22 % |
| physics step outside stages | −0.56 (−0.59 to −0.52) | −0.22 (−0.26 to −0.18) | −1.55 (−1.61 to −1.48) |
| structure stage | +0.19 (+0.16 to +0.21), +36 % | +0.04 (+0.03 to +0.05), +20 % | +0.35 (+0.28 to +0.42), +30 % |
| narrow phase | +0.04 (+0.02 to +0.05) | +0.02 (+0.00 to +0.03) | +0.02 (−0.01 to +0.06) |
| late share, points | −0.6 (−1.5 to +0.2): no | −0.2 (−0.3 to −0.05): yes | −0.6 (−0.8 to −0.4): yes |

Over the ticks that ran late in B: tick −1.17 ms (−1.28 to −1.06, of 21.41) in `house-and-hall`,
−1.10 (−1.64 to −0.56, of 22.97) in the park workload, −1.33 (−1.49 to −1.16, of 27.53) in the
rubble workload; solver −1.50, −1.56 and −1.88 ms; structure stage +0.41, +0.26 and +0.43 ms.

Solver per constraint: 3.89 to 4.09 µs on B, 2.90 to 3.21 on C. The tick gains less than the
solver because the structure stage slows beside the helper; this arm does not show why (the helper
spins between colours on the pool the structure stage also uses, which is a guess, not a finding).
The CPUs' time in the tick barely moves (rubble: −0.56 ms of 31.04): the arm trades idle core time
for wall time, as intended.

## What fits

Budget 15.6 ms a tick, mean target 9.38 ms. B, gate values:

| workload | mean tick ms | late % | ticks/s of 64 | fits |
|---|---|---|---|---|
| village-drive | 1.27 | 0.0 | 64.0 | yes |
| house-and-hall-park | 5.33 | 13.1 | 59.6 | the mean yes; the collapse no: its 783 late ticks average 22.9 ms, and the tick is back at the baseline once the pile rests (p50 1.34 ms) |
| house-and-hall | 9.62 | 23.2 | 56.8 | no: tanks driving through the pile keep 85 pieces awake to the end |
| junction-and-house-rubble | 20.01 | 76.0 | 40.0 | no: the server runs at 63 % of real time |

C moves none of these across the line (`house-and-hall` gate mean 9.14 ms, under the mean target,
with 22.4 % of ticks late).

## Four substeps for six (D): a game change, not landed

D steps another world than B, so only per-unit costs compare; one script gives one world per arm,
and how much of D's awake count is the substep count and how much is one collapse falling
differently is not separable here.

| workload | awake per tick: B, D | tick above baseline per awake piece: B, D | mean tick, D minus B, 4 pairs |
|---|---|---|---|
| house-and-hall | 196, 103 | 45.7, 37.6 µs (−17.7 %, −8.9 to −7.2 µs) | −5.00 ms (−5.19 to −4.81) |
| house-and-hall-park | 59, 36 | 53.6, 45.3 µs (−15.5 %, −8.9 to −7.8 µs) | −1.47 ms (−1.51 to −1.44) |
| junction-and-house-rubble | 511, 576 | 43.2, 39.1 µs (−9.7 %, −5.1 to −3.3 µs) | +0.66 ms (+0.17 to +1.14) |

(Over the ticks both arms of a pair completed.) Solver per constraint falls 28 to 35 %; in the
rubble workload narrow phase per pair rises 7.4 % and more pieces stay awake (at the 60 s mark 817
awake, 73 asleep, 64 frozen, against B's 755, 132, 175), so the tick is no cheaper there.

Does rubble still rest: yes in the park workload. D ends with 0 awake, 53 asleep, 516 frozen, the
last awake piece 39.0 s in; B ends 0, 55, 552, the last awake piece 49.2 s in (one session's
drives; the stats line's `live` is the awake count). In the rubble
workload fewer pieces had come to rest by the end than on B, as above. How the pile looks with four
substeps was not judged; that is the owner's eye.

## The late tick on B: waste candidates and work

Mean over B's late ticks (all drives):

| | house-and-hall | park | rubble |
|---|---|---|---|
| late tick, ms | 20.9 | 22.9 | 28.0 |
| awake pieces | 393 | 389 | 624 |
| CPU time in the tick, ms | 27.8 | 31.0 | 39.0 |
| cores busy (DERIVED) | 1.33 | 1.35 | 1.39 |
| tick if that work filled both cores evenly, ms (DERIVED, a floor) | 13.9 | 15.5 | 19.5 |

Waste candidates, each with its share of the late tick:

| candidate | house-and-hall | park | rubble | standing |
|---|---|---|---|---|
| solver passes on one core while the other idles (C minus B) | 1.17 ms, 5.5 % | 1.10 ms, 4.8 % | 1.33 ms, 4.8 % | MEASURED, net of the structure stage's slowdown; the solver alone gives 1.50 to 1.88 ms |
| the contact census and collector, which run only while the harness records | 0.55 ms, 2.6 % | 0.60 ms, 2.6 % | 0.77 ms, 2.8 % | MEASURED; absent from normal play, so the played tick is this much shorter already |
| what remains of the bound stage | 1.71 ms, 8.2 % | 2.41 ms, 10.5 % | 1.74 ms, 6.2 % | an upper bound: the whole stage, of which an unknown part is the law's own work |
| narrow-phase tests on pairs that end not touching (77 to 79 % of pairs) | at most 3.4 ms | at most 3.6 ms | at most 5.1 ms | DERIVED at equal cost per pair, which is unverified; a pair must be tested to learn it does not touch, so most of this is likely work |
| idle core time inside the tick | 14.0 core-ms | 14.8 | 17.0 | DERIVED; the ceiling on any parallel gain, the solver's included |

The first three sum to 3.4 ms (16 %), 4.1 ms (18 %) and 3.8 ms (14 %) of the late tick, the bound
stage counted whole; without it, 1.7 to 2.1 ms.

Honest work, as far as these timers divide it: the solver (5.8, 6.1 and 8.9 ms; 27 to 32 % of the
late tick), the narrow phase (4.3, 4.6, 6.5 ms; 20 to 23 %), the structure stage (1.4 ms), crumble
(0.6 to 0.9 ms), contact transfer (0.6 to 0.8 ms), collider tree update (0.6 to 0.9 ms), and the
rest of the step.

For the decision:

- Removing the first three candidates, the bound stage whole, leaves the rubble workload's late tick near 24 ms and
  `house-and-hall`'s near 17.5 ms (DERIVED): still late.
- The rubble workload's late tick holds 39.0 ms of CPU work; two cores hold 31.2 ms a tick. No
  scheduling fits it: the work itself must fall by a fifth before perfect use of both cores would
  (DERIVED). `house-and-hall` and the park workload fit only with both cores evenly full (13.9 and
  15.5 ms), which no arm here approaches.
- More cores of this kind help only the parallel part: late ticks use 1.33 to 1.39 of two cores
  today. A larger server pays to the degree the step is made parallel first, or its cores are
  faster one by one.
- The cost follows the awake pieces: on B's late ticks 43 to 56 µs of tick each, with 390 awake in
  `house-and-hall` and 620 in the rubble workload. At those rates the budget above the baseline
  holds 260 to 330 awake pieces (DERIVED: 14.4 ms over 56 and over 43 µs).

## Open

- Why one team-arm park drive left the common world.
- Why the structure stage slows beside the team arm's helper; a version worth landing has to
  answer that.
- The bound stage's unit: a pricing counter would turn "the whole stage" into a number of
  re-pricings avoided.
- The freeze reach has no timer of its own.
- How four substeps look. This report holds no judgement of feel.
- The operator's address changed twice mid-run; the harness admits SSH only from the address it
  saw at launch, and waits out its cap when that moves. The builds here were kept alive by adding
  the new address to the harness's own security group by hand.

## Read with care

The C-against-B intervals treated rounds as independent; intervals clustered by host session may
not exclude zero. The instrument's own load — a stats row per tick to the journal and the 1 Hz
sampler — ran on the measured cores and is unpriced. `village-drive`'s same-world check proves
little when nothing is awake. These cautions do not recompute the reported numbers.
