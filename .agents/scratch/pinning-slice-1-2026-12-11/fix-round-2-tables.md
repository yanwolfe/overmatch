# Fix round 2's tables (2026-12-16)

Subject: the game's track physics on loose building pieces, game state only. All MEASURED.

## Fixture 3, the house heap, after the order fix (before the wake fix)

| run | steps | fastest piece (m/s, tick, phase), hull then | steps past hull + 1.25 m/s: count; verdicts; tank colliders touched | highest rise (m) | piece-steps freed | end: awake pieces, tank asleep | pin wall µs mean / p99 / max | pin CPU µs mean / p99 / max |
|---|---|---|---|---|---|---|---|---|
| pivot-0 | 506 | 2.72 (t111, approach), hull 3.75 | 0; none; none | 0.321 | 873 | 7, True | 349 / 555 / 880 | 389 / 598 / 909 |
| pivot-1 | 477 | 3.65 (t102, approach), hull 3.43 | 0; none; none | 0.228 | 684 | 7, True | 348 / 765 / 1189 | 369 / 747 / 1140 |
| pivot-2 | 492 | 2.64 (t107, approach), hull 3.61 | 0; none; none | 0.319 | 1125 | 7, True | 314 / 638 / 737 | 382 / 658 / 752 |
| straight-0 | 262 | 2.72 (t111, drive), hull 3.75 | 0; none; none | 0.270 | 349 | 63, True | 130 / 718 / 1211 | 153 / 744 / 1245 |
| straight-1 | 264 | 3.65 (t102, drive), hull 3.43 | 0; none; none | 0.240 | 366 | 63, True | 144 / 845 / 908 | 150 / 878 / 919 |
| straight-2 | 264 | 2.91 (t155, drive), hull 5.06 | 0; none; none | 0.270 | 445 | 63, True | 129 / 663 / 722 | 142 / 669 / 732 |

| run | KL1: worst pinned point along; across (mm, tick) | travel (mm) | piece-steps over | KL5: steps with a change | largest kick there (N s, tick) | largest flipping piece's own step (N s) | largest kick at any step (N s, tick) |
|---|---|---|---|---|---|---|---|
| pivot-0 | 0.6398; 65.0080 (t127) | 65.0112 | 12892 | 183 | 22249 (t124) | 11706 | 22249 (t124) |
| pivot-1 | 2.7944; 48.1140 (t121) | 48.1950 | 13665 | 151 | 31079 (t140) | 16248 | 31079 (t140) |
| pivot-2 | 3.7421; 36.6477 (t122) | 36.8382 | 11638 | 203 | 18473 (t152) | 8791 | 18473 (t152) |
| straight-0 | 0.6398; 65.0080 (t127) | 65.0112 | 1726 | 84 | 22249 (t124) | 11706 | 22249 (t124) |
| straight-1 | 2.7944; 48.1140 (t121) | 48.1950 | 1924 | 75 | 19992 (t123) | 12530 | 19992 (t123) |
| straight-2 | 3.7421; 36.6477 (t122) | 36.8382 | 1846 | 80 | 30129 (t157) | 11444 | 30129 (t157) |

KL5 line: 388.0 N s.

| run | KL1 steps by worst travel: over 1 mm; over 10 mm | worst step's piece: support, verdict before, speed (m/s), tank colliders on it | KL2 at rest: steps; flips; freed | KL5 flips past the line, by direction | largest: tick, direction, before -> after (support, solver), tank rows (collider, overlap mm, N s) |
|---|---|---|---|---|---|
| pivot-0 | 57; 6 | pinned, -, 2.08, hull proxy Hull_Collider | 245; 198; 330 | F>P 40, P>- 1, P>F 38 | t124, F>P, (0, 294) -> (1952, 10049), run face 353 0; bump stop -5 11531 |
| pivot-1 | 8; 6 | pinned, P, 1.51, run face, side plate, bump stop | 76; 11; 42 | ->P 2, F>P 48, P>- 4, P>F 42 | t140, F>P, (0, 2) -> (1687, 14563), run face 256 0; bump stop -4 17217 |
| pivot-2 | 18; 7 | pinned, P, 1.11, run face, side plate, bump stop | 89; 79; 154 | ->P 6, F>P 54, P>- 4, P>F 51 | t127, ->P, (0, 0) -> (0, 8791), run face 18 0; bump stop -9 11344 |
| straight-0 | 8; 8 | pinned, -, 2.08, hull proxy Hull_Collider | 27; 0; 0 | F>P 37, P>- 3, P>F 39 | t124, F>P, (0, 294) -> (1952, 10049), run face 353 0; bump stop -5 11531 |
| straight-1 | 7; 7 | pinned, P, 1.51, run face, side plate, bump stop | 26; 0; 0 | ->P 2, F>P 44, P>- 3, P>F 38 | t109, F>P, (0, 35) -> (35, 12529), run face 74 0; bump stop 0 22747 |
| straight-2 | 7; 7 | pinned, P, 1.11, run face, side plate, bump stop | 27; 0; 0 | ->P 1, F>P 31, P>- 4, P>F 34 | t174, P>-, (2, 11442) -> (0, 0), run face -18 0 |

| run | hull proxies' share of the weight: largest (tick, phase) | steps past half | mean over the last 32 steps |
|---|---|---|---|
| pivot-0 | 0.300 (t317, drive) | 0 | 0.000 |
| pivot-1 | 0.027 (t71, approach) | 0 | 0.008 |
| pivot-2 | 0.027 (t71, approach) | 0 | 0.000 |
| straight-0 | 0.399 (t161, drive) | 0 | 0.000 |
| straight-1 | 0.123 (t178, drive) | 0 | 0.000 |
| straight-2 | 0.074 (t179, drive) | 0 | 0.000 |

## Fixture 3 after the wake fix (`08c576dbd`)

| run | steps | fastest piece (m/s, tick, phase), hull then | steps past hull + 1.25 m/s: count; verdicts; tank colliders touched | highest rise (m) | piece-steps freed | end: awake pieces, tank asleep | pin wall µs mean / p99 / max | pin CPU µs mean / p99 / max |
|---|---|---|---|---|---|---|---|---|
| pivot-0 | 512 | 2.33 (t148, approach), hull 1.68 | 8; freed 1, neither 7; none 7, run face 1 | 0.286 | 1369 | 6, True | 297 / 633 / 645 | 332 / 651 / 718 |
| pivot-1 | 485 | 3.00 (t101, approach), hull 3.33 | 0; none; none | 0.257 | 529 | 7, True | 353 / 713 / 785 | 363 / 728 / 790 |
| pivot-2 | 533 | 3.18 (t183, rest), hull 0.10 | 11; neither 11; none 11 | 0.287 | 1043 | 6, True | 318 / 647 / 689 | 354 / 680 / 732 |
| straight-0 | 265 | 2.60 (t146, drive), hull 4.57 | 0; none; none | 0.280 | 401 | 57, True | 105 / 477 / 693 | 133 / 596 / 712 |
| straight-1 | 268 | 3.00 (t101, drive), hull 3.33 | 0; none; none | 0.215 | 374 | 63, True | 154 / 741 / 792 | 161 / 753 / 807 |
| straight-2 | 264 | 2.89 (t180, drive), hull 5.24 | 0; none; none | 0.277 | 395 | 63, True | 94 / 412 / 468 | 118 / 484 / 542 |

| run | KL1: worst pinned point along; across (mm, tick) | travel (mm) | piece-steps over | KL5: steps with a change | largest kick there (N s, tick) | largest flipping piece's own step (N s) | largest kick at any step (N s, tick) |
|---|---|---|---|---|---|---|---|
| pivot-0 | 0.4559; 55.6794 (t126) | 55.6813 | 10537 | 175 | 28095 (t127) | 14657 | 28095 (t127) |
| pivot-1 | 7.7062; 44.5590 (t132) | 45.2204 | 13683 | 121 | 14928 (t118) | 7966 | 14928 (t118) |
| pivot-2 | 0.6712; 55.7259 (t129) | 55.7299 | 13398 | 147 | 13984 (t491) | 9094 | 13984 (t491) |
| straight-0 | 0.4559; 55.6794 (t126) | 55.6813 | 1670 | 75 | 28095 (t127) | 14657 | 28095 (t127) |
| straight-1 | 2.6144; 45.3911 (t151) | 45.4663 | 2258 | 85 | 14928 (t118) | 8246 | 14928 (t118) |
| straight-2 | 0.6712; 55.7259 (t129) | 55.7299 | 1599 | 82 | 18079 (t156) | 15091 | 18079 (t156) |

KL5 line: 388.0 N s.

| run | KL1 steps by worst travel: over 1 mm; over 10 mm | worst step's piece: support, verdict before, speed (m/s), tank colliders on it | KL2 at rest: steps; flips; freed | KL5 flips past the line, by direction | largest: tick, direction, before -> after (support, solver), tank rows (collider, overlap mm, N s) |
|---|---|---|---|---|---|
| pivot-0 | 24; 4 | pinned, -, 1.78, hull proxy Hull_Collider | 116; 57; 162 | ->P 5, F>P 58, P>- 4, P>F 52 | t111, F>P, (0, 321) -> (3373, 11605), run face 354 0; bump stop -19 13866 |
| pivot-1 | 38; 17 | pinned, P, 1.41, run face, bump stop | 133; 97; 174 | ->P 1, F>P 38, P>- 4, P>F 33 | t141, F>P, (0, 862) -> (2224, 6605), run face 363 0; bump stop 5 15530 |
| pivot-2 | 9; 7 | pinned, -, 1.79, hull proxy Hull_Collider | 212; 144; 237 | ->P 2, F>P 52, P>- 3, P>F 49 | t314, F>P, (0, 619) -> (2039, 7674), run face 338 0; bump stop -8 8363 |
| straight-0 | 3; 3 | pinned, -, 1.78, hull proxy Hull_Collider | 26; 0; 0 | ->P 1, F>P 33, P>- 2, P>F 31 | t111, F>P, (0, 321) -> (3373, 11605), run face 354 0; bump stop -19 13866 |
| straight-1 | 22; 22 | pinned, P, 1.46, run face | 27; 0; 0 | F>P 39, P>- 4, P>F 32 | t137, F>P, (0, 314) -> (2071, 6489), run face 342 0; bump stop -7 6524 |
| straight-2 | 8; 8 | pinned, -, 1.79, hull proxy Hull_Collider | 26; 0; 0 | ->P 1, F>P 32, P>- 3, P>F 32 | t156, F>P, (0, 105) -> (112, 15084), run face 31 0; bump stop -3 18441 |

| run | hull proxies' share of the weight: largest (tick, phase) | steps past half | mean over the last 32 steps |
|---|---|---|---|
| pivot-0 | 0.184 (t231, drive) | 0 | 0.000 |
| pivot-1 | 0.027 (t71, approach) | 0 | 0.000 |
| pivot-2 | 0.254 (t130, approach) | 0 | 0.000 |
| straight-0 | 1.038 (t159, drive) | 1 | 0.000 |
| straight-1 | 0.056 (t184, drive) | 0 | 0.000 |
| straight-2 | 0.313 (t180, drive) | 0 | 0.000 |

## Fixture 4, the wake on the heap, before the wake fix

| run | wake step: hull vy (m/s); support, run face, bump stop (kN up); clamp (kN) | then: lowest vy (m/s), sink (cm), largest bump stop (kN) | fastest piece after (m/s) | pinned, freed the step after |
|---|---|---|---|---|
| wake-pivot-0 | +0.048; -0, 644, -0; - | -0.618, 8.8, 680 | 1.36 | 22, 9 |
| wake-pivot-1 | +0.201; 0, 925, 0; - | -0.522, 6.1, 541 | 1.28 | 29, 6 |
| wake-pivot-2 | +0.114; -0, 761, -0; - | -0.536, 8.2, 819 | 0.85 | 28, 5 |

Hull weight 559 kN; box 196 N.

## Fixture 4 after the wake fix (`08c576dbd`)

| run | wake step: hull vy (m/s); support, run face, bump stop (kN up); clamp (kN) | then: lowest vy (m/s), sink (cm), largest bump stop (kN) | fastest piece after (m/s) | pinned, freed the step after |
|---|---|---|---|---|
| wake-pivot-0 | -0.167; -0, 248, 0; 411 | -0.205, 1.5, 335 | 1.51 | 22, 5 |
| wake-pivot-1 | -0.124; -0, 338, 0; 593 | -0.124, 2.4, 0 | 0.52 | 36, 3 |
| wake-pivot-2 | -0.204; -0, 185, 0; 320 | -0.300, 2.5, 602 | 1.35 | 35, 3 |

Hull weight 559 kN; box 196 N.
