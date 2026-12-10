# Wall release, the build and its probe (2026-12-10)

Subject: the game's environment destruction model, game state only: how a rammed masonry wall's
cells come free and how the freed blocks first move, built to
`wall-release-build-design-2026-12-10.md` (main at `26963eb80`; its section numbers). Labels:
MEASURED (this lane's runs: perf build, 32 Hz, `house_0026` rammed by the six starts of
`wall-ram-spring-2026-12-09/`, one run a start and arm), DERIVED (inputs named), READ (code or a
file). Files, `wall-release-build-2026-12-10/`: the ported probe (`wall_ram_probe.<arm>.rs`,
`hooks.txt`), runners, readers, tables. Probe branches deleted.

## Verdict

Kill line 1, a first-step launch, is seen on the build at the shipped 0.21 m bake, in all six
starts: 25 pieces over it (MEASURED). Kill lines 2, 3 and 4 are not seen. By the design's rule ("one
seen ends the build; no fix round") the probe stopped there and nothing was patched: the build did
not run on the 0.5 m and 0.8 m bakes, where stock ran (18 runs in all) and the build's census did.
What the line caught is mostly not the launch the design aimed at: stock's end-on plug no longer
gains from the hull, and stock meets the same reading at a like rate (30 pieces).

## The commits, and commit 2's two findings (kept)

`4457510b5` (two asserts), `4d83f2dce` (the relax solve, the spent budget), `b12bbb65b` (shared
tables; the sites' digest hash is unchanged, MEASURED, `cost.txt`) and `83527d839` (the soil;
`PROTOCOL_REV` 109 to 110, with `net::protocol`'s tests).

- The spent-budget gap: the design held that the next biased solve cuts a spent budget's points
  with no new code. It does not: a point whose found impulse does negative work (an overlap pushed
  out) is never cut, and the relax solve keeps it as a hold doing positive work: a spent budget
  could return impulse all step. `limit` now cuts all points of a budget opening a substep empty.
- The light/heavy test's premise was false: it allowed the pair 48 J past the count for the run,
  but the first step, where no cut acts, lost 55.1 J past it (MEASURED), hidden by the take-back.
  Its replacement holds an identity: the pair's loss is the count plus the work at the contact
  between the boxes, to 0.016 J of 1,096 J (MEASURED).

Spawn cost (MEASURED, the server alone, medians of 3, 6 and 3 runs; `cost.txt`) before commit 3,
after it and after commit 4: constructions 330.5, 328.5 and 588.4 ms; resident memory 888.6,
822.15 and 915.4 MB; sites solving their own 79, 79 and 244 of 717. Commit 3 saves 66 MB (DERIVED):
rows the design bounded at 47.0 MB (DERIVED there) and patches it left unsized. Commit 4 adds 260 ms
to each peer's spawn and 93 MB (DERIVED): the design sized classes and parts at 25.4 MB at most
(DERIVED there), not the rest state of 165 more solving sites; the timing does not part that solve
from the parts' hulls. The library's load holds (492 to 651 ms over all 24 loads).

## Decisions

- Kill line 1's reading, fixed on stock's runs before any build run: a released piece (no parent)
  is judged at its first step; a split's child, carrying its parent's motion, only at its hull step
  (the first a hull or run contact lists it). V is the greater of its pusher's point speeds at the
  step's start and end (a pusher released at rest the step before carries the hull's push from no
  speed), else the hull's. Over is a fastest chunk past 2V + g·dt (g 9.81 m/s², READ, Avian's
  `Gravity`; g·dt 0.31 m/s at 32 Hz, DERIVED): under a near-still pusher a step of gravity read as a
  launch. The design's count, 2V at the step's start, sees the line in every build start too (11 to
  46 pieces a start, MEASURED).
- A reader fault found after the build ran, fixed before the verdict: it skipped a step whose
  pusher stood still at the step's start. The fix only adds pieces (two on the build, one on stock);
  before it the line was seen in five of six build starts.
- `Footing`'s doc states the soil's grip as a stand-in with no number, without the design's cite of
  backlog destruction-20, whose subject is a light piece's transmission. No row names a soil
  strength law; filing one is the orchestrator's call.
- This commit adds only this file and its folder: commit 4's gates cover the same source tree.

## Section 6 readings (MEASURED; medians of a pose's three starts, "sum" over them; `readings.txt`)

| arm, bake, pose | hull +0.25 s, +1 s, m/s | cells freed by 1 s | first/hull-step pieces over the line, sum; highest multiple | over 2V alone, sum | later piece-steps over 2× pusher + g·dt, sum; highest | overlap at birth in the terrain, median, deepest, m | in the hull, m | law stage, µs a tick | largest overdraw, J |
|---|---|---|---|---|---|---|---|---|---|
| build 0.21 end | 4.70, 3.73 | 305 | 7; 3.79 | 63 | 1,529; 19.45 | 0.000, 0.018 | 0.054, 0.204 | 1,267 | 627.0 |
| stock 0.21 end | 4.59, 3.34 | 280 | 10; 2.02 | 51 | 1,671; 22.27 | 0.095, 0.209 | 0.028, 0.235 | 1,307 | 3,235.7 |
| build 0.21 face | 2.46, 1.88 | 270 | 18; 5.09 | 98 | 2,940; 24.14 | 0.000, 0.019 | 0.060, 0.118 | 1,382 | 3,360.3 |
| stock 0.21 face | 2.84, 2.43 | 312 | 20; 2.74 | 82 | 3,116; 13.88 | 0.060, 0.227 | 0.027, 0.113 | 1,369 | 1,785.9 |
| stock 0.5 end | 4.06, 3.02 | 99 | 7; 1.92 | 42 | 1,216; 14.43 | 0.096, 0.384 | 0.021, 0.137 | 321 | 660.2 |
| stock 0.5 face | 1.40, 2.11 | 78 | 9; 1.35 | 72 | 1,616; 39.19 | 0.151, 0.563 | 0.018, 0.110 | 297 | 2,523.7 |
| stock 0.8 end | 3.28, 3.47 | 43 | 3; 2.45 | 52 | 929; 18.18 | 0.386, 0.570 | 0.194, 0.511 | 214 | 606.2 |
| stock 0.8 face | 1.44, 1.21 | 54 | 2; 1.83 | 25 | 1,117; 12.03 | 0.386, 0.575 | 0.019, 0.110 | 203 | 545.7 |

Law stage: structure, bound and release totals over the stats lines with chunks departed, over
their ticks (DERIVED); overdraw, the largest of three starts. Kill line 2: half stock's median at
+0.25 s is 2.30 m/s end-on and 1.42 face-on (DERIVED), the build's slowest starts 4.64 and 2.10.
Kill line 3: the build's deepest first-step overlap in the terrain, 0.019 m, is under the ground
line alone, 0.020 m (READ). Kill line 4: no panic in either peer's log, no freed cell unheld.

## Kill line 1: what it caught (MEASURED; `kill-line-1.txt`, `releases.txt`)

| arm, shipped bake | carried: over the line the step before the hull's touch | gained at the touch | a split's child born on the hull | released over the line |
|---|---|---|---|---|
| build, 25 | 17: 4 to 34 kg, 0.70 to 8.03 m/s | 5: 1.01 to 1.14 times the line | 1: 27 kg at 6.27 m/s, split from the 1,398 kg face-on release (6.71 m/s the step before), 0.111 m inside the hull with no hull impulse, its pusher a piece at 0.46 m/s: 5.09 times | 2: 3 kg at 1.84 m/s, its pusher a piece at 0.09 m/s, the piece contacts giving the pair +7.8 J (3.79 times); 6 kg at 1.91 m/s, 21 mm into a piece at 0.77 m/s, +11.8 J (1.03 times) |
| stock, 30 | 18 | 6 | 1 | 5: 85 to 328 kg at 7.20 to 26.88 m/s, 1.06 to 2.02 times |

End-on, the plug the hull frees at first touch (9 to 14 cells, 210 to 328 kg) leaves stock at 14.1
to 26.9 m/s (1.06 to 2.02 times the line, its hull contacts giving the pair +3.9 to +20.0 kJ) and
the build at 12.4 to 13.1 m/s (0.93 to 0.99 times, its hull contacts taking 2.1 to 17.1 kJ). Stock's
coarse bakes meet the line with 16 pieces (0.5 m) and 5 (0.8 m). Residual 3 reopens on the two light
releases (the release trace, `cb4ebbfa4`, would show any gain at warm starts); residual 2 does not
(no piece over the line has only the hull as pusher; the deepest hull overlap at birth, 0.204 m, a
180 kg plug's at +0.63 s, leaves under it, short of stock's 0.235 m). Residual 1 is only reported.

## Census (MEASURED, all 717 placements; `census.txt`; shares DERIVED)

| bake | house_1 ×74, chunks under the ground: clear, buried, footed | footed on anchors, on a seam foot; anchored-seat share | joints born separated | anchored seat under the ground, median, max, m | seam foot area over the joints born under its cut, median (p10, p90); with none | house_0026: clear, buried, footed (anchored, seam) |
|---|---|---|---|---|---|---|
| 0.21 | 463, 7,985, 6,721 | 903, 5,818; 0.134 | 10,773 | 0.223, 0.578 | 0.878 (0.298, 2.047); 775 | 6, 108, 87 (4, 83) |
| 0.5 | 83, 628, 2,935 | 1,699, 1,236; 0.579 | 1,684 | 0.401, 0.967 | 0.925 (0.575, 2.449); 487 | 2, 7, 40 (25, 15) |
| 0.8 | 25, 101, 1,917 | 1,647, 270; 0.859 | 253 | 0.439, 1.216 | 0.951 (0.836, 1.009); 214 | 0, 1, 27 (23, 4) |

Map-wide at 0.21 m: 7,534 footed, 1,364 on anchors (0.181), the 369 footed fir chunks all on
anchors. Every footed part's deepest corner is within the ground line, 0.020 m. The greatest change
of slope under a house: median 0.033, max 0.260; under `house_0026`, 0.0097. The house share at
0.21 m, 13.4 %, is inside the design's 3 % to 53 %. Residual 6's census half: anchored seats lie a
median 0.22 to 0.44 m under the ground, 2.08 to 0.57 times their part's height over it; its probe
half was not read. No level site was read (each house, the ram's too, has its own footings).

## Backlog and pre-existing findings

No row closed. Left, on files the lane edits: view-26 (its FORMAT bump and re-bake are another
lane's; the lane touched `view.rs`'s derive call and a test picker); destruction-02, -47 and -49
(`parts.rs`, changed only by commit 3 with no behaviour change; law or asset questions); -13 (a
hosted price); -19 (restitution, which the design does not touch); -20 (its own lane); -21 (a
missing material fact) and -22 (waits on it); sim-step-04 (a test the lane does not edit). Commit 1
cut destruction-26's clause. Logged and left: `bounded.rs` cites backlog destruction-07 four times
and `bounded/tests.rs` destruction-24, rows gone from the backlog (destruction-07 to issue I8 of
`track-contact-build-design-2026-12-04.md`), in items the lane does not edit.
