| run | steps | fastest piece (m/s, tick, phase), hull then | steps past hull + 1.25 m/s: count; verdicts; tank colliders touched | highest rise (m) | piece-steps freed | end: awake pieces, tank asleep | pin wall µs mean / p99 / max | pin CPU µs mean / p99 / max |
|---|---|---|---|---|---|---|---|---|
| pivot-0 | 1002 | 5.05 (t114, approach), hull 3.50 | 54; freed 12, neither 42; bump stop 3, none 39, run face 15 | 0.256 | 2238 | 53, False | 143 / 302 / 363 | 146 / 303 / 373 |
| pivot-1 | 957 | 3.12 (t78, approach), hull 3.23 | 3; freed 2, neither 1; bump stop 1, none 1, run face 2 | 0.228 | 1650 | 61, False | 168 / 324 / 553 | 170 / 334 / 488 |
| pivot-2 | 585 | 7.07 (t163, rest), hull 1.26 | 23; neither 23; bump stop 2, none 21, run face 1 | 0.198 | 1398 | 7, True | 209 / 543 / 937 | 213 / 554 / 943 |
| straight-0 | 269 | 5.05 (t114, drive), hull 3.50 | 2; freed 2; run face 2 | 0.262 | 614 | 63, True | 75 / 339 / 376 | 76 / 341 / 386 |
| straight-1 | 270 | 3.12 (t78, drive), hull 3.23 | 0; none; none | 0.257 | 501 | 63, True | 76 / 338 / 367 | 77 / 343 / 369 |
| straight-2 | 268 | 3.70 (t92, drive), hull 3.10 | 0; none; none | 0.188 | 386 | 63, True | 83 / 443 / 463 | 85 / 446 / 472 |

| run | KL1: worst pinned point along; across (mm, tick) | allowance (mm) | excess (mm) | piece-steps over | KL5: steps with a change | largest kick there (N s, tick) | largest flipping piece's own step (N s) | largest kick at any step (N s, tick) |
|---|---|---|---|---|---|---|---|---|
| pivot-0 | 30.5446; 1.3157 (t132) | 0.6668 | +29.9061 | 9266 | 770 | 44408 (t209) | 36784 | 44408 (t209) |
| pivot-1 | 23.1818; 0.9024 (t117) | 4.3694 | +18.8299 | 11251 | 473 | 45485 (t113) | 28087 | 45485 (t113) |
| pivot-2 | 20.7463; 1.7812 (t119) | 2.8274 | +17.9951 | 6891 | 286 | 26507 (t117) | 19073 | 26507 (t117) |
| straight-0 | 30.5446; 1.3157 (t132) | 0.6668 | +29.9061 | 1116 | 72 | 31600 (t163) | 18440 | 31600 (t163) |
| straight-1 | 2.9030; 132.2070 (t171) | 0.0015 | +132.2374 | 1075 | 79 | 45485 (t113) | 28087 | 45485 (t113) |
| straight-2 | 20.7463; 1.7812 (t119) | 2.8274 | +17.9951 | 1132 | 73 | 26507 (t117) | 19073 | 26507 (t117) |

KL5 line: 388.0 N s.

| run | KL1 steps by worst excess: over 1 mm; over 10 mm | worst step's piece: support, verdict before, speed (m/s), tank colliders on it | KL2 at rest: steps; flips; freed | KL5 flips past the line, by direction | largest: tick, direction, before -> after (support, solver), tank rows (collider, overlap mm, N s) |
|---|---|---|---|---|---|
| pivot-0 | 506; 159 | pinned, P, 0.22, run face | 414; 2326; 634 | ->P 31, F>P 340, P>- 13, P>F 385 | t209, F>P, (0, 463) -> (1611, 35636), run face 344 0; bump stop -8 38180 |
| pivot-1 | 100; 10 | pinned, F, 0.09, run face | 527; 632; 659 | ->P 9, F>P 203, P>- 2, P>F 204 | t113, P>F, (108, 28217) -> (0, 238), run face 181 502; bump stop -3 0 |
| pivot-2 | 101; 8 | pinned, P, 0.30, run face | 162; 182; 182 | ->P 6, F>P 77, P>- 1, P>F 81 | t130, P>F, (1965, 17465) -> (0, 357), run face 360 677; bump stop -1 24 |
| straight-0 | 53; 26 | pinned, P, 0.22, run face | 27; 0; 0 | ->P 3, F>P 47, P>- 1, P>F 43 | t163, P>F, (2057, 16429) -> (0, 46), run face 347 55; bump stop -1 39 |
| straight-1 | 48; 12 | fixed, P, 0.10, none | 25; 0; 0 | ->P 5, F>P 36, P>- 1, P>F 37 | t113, P>F, (108, 28217) -> (0, 238), run face 181 502; bump stop -3 0 |
| straight-2 | 45; 7 | pinned, P, 0.30, run face | 28; 0; 0 | ->P 7, F>P 39, P>- 1, P>F 44 | t130, P>F, (1965, 17465) -> (0, 357), run face 360 677; bump stop -1 24 |
