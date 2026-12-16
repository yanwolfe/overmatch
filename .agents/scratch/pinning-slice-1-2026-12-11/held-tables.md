# Held means held (b): the tables (2026-12-16)

The game's track physics on loose building pieces, game state only. Read from the (b) tree (`643cbab73`) with `wire-probes.patch`. Every number is MEASURED.

## Fixture 3, the heap: held_table.py

| run | steps | stop to end (s); asleep: tank, pieces awake | at rest: changes; freed | freed at rest by gate | fastest released (m/s) | stop: piece-steps judged; freed | held by the cones | pin µs mean / p99 / max | µs per judged piece-step |
|---|---|---|---|---|---|---|---|---|---|
| pivot-0 | 543 | 2.00; True, 6 | 219; 631 | fit 11, load 276, passed 117, stop 226 | 5.44 | 3706; 1368 | 209 | 615 / 1974 / 3160 | 36.1 |
| pivot-1 | 972 | 15.03; False, 61 | 162; 2086 | fit 14, load 1095, passed 606, stop 370 | 4.60 | 6707; 1926 | 309 | 568 / 1560 / 2089 | 31.1 |
| pivot-2 | 662 | 5.69; True, 8 | 126; 1245 | fit 3, load 702, passed 149, stop 390 | 3.63 | 4145; 1173 | 413 | 565 / 2653 / 4822 | 32.6 |
| straight-0 | 267 | 2.47; True, 63 | 0; 0 | none | 5.44 | 421; 141 | 46 | 319 / 1905 / 7138 | 47.9 |
| straight-1 | 265 | 2.47; True, 63 | 0; 0 | none | 4.60 | 567; 170 | 75 | 284 / 1670 / 2695 | 39.4 |
| straight-2 | 266 | 2.47; True, 62 | 0; 0 | none | 3.63 | 558; 180 | 92 | 380 / 4030 / 4836 | 51.1 |

## Fixture 3, the heap: heap_table.py

| run | steps | fastest piece (m/s, tick, phase), hull then | steps past hull + 1.25 m/s: count; verdicts; tank colliders touched | highest rise (m) | piece-steps freed | end: awake pieces, tank asleep | pin wall µs mean / p99 / max | pin CPU µs mean / p99 / max |
|---|---|---|---|---|---|---|---|---|
| pivot-0 | 543 | 5.44 (t104, approach), hull 3.50 | 31; freed 3, neither 28; bump stop 1, none 28, run face 3 | 0.176 | 2451 | 6, True | 615 / 1974 / 3160 | 614 / 1874 / 3162 |
| pivot-1 | 972 | 6.69 (t96, approach), hull 3.30 | 66; freed 5, neither 61; bump stop 4, hull proxy Hull_Collider 14, none 47, run face 5, side plate 1 | 0.155 | 3524 | 61, False | 568 / 1560 / 2089 | 571 / 1562 / 2090 |
| pivot-2 | 662 | 3.78 (t100, approach), hull 3.35 | 5; neither 5; none 5 | 0.140 | 3007 | 8, True | 565 / 2653 / 4822 | 567 / 2687 / 4830 |
| straight-0 | 267 | 5.44 (t104, drive), hull 3.50 | 1; freed 1; run face 1 | 0.176 | 671 | 63, True | 319 / 1905 / 7138 | 293 / 1739 / 1876 |
| straight-1 | 265 | 6.69 (t96, drive), hull 3.30 | 3; freed 3; bump stop 2, run face 3 | 0.155 | 719 | 63, True | 284 / 1670 / 2695 | 285 / 1685 / 2739 |
| straight-2 | 266 | 3.78 (t100, drive), hull 3.35 | 0; none; none | 0.168 | 726 | 62, True | 380 / 4030 / 4836 | 382 / 4032 / 4841 |

| run | KL1: worst pinned point along; across (mm, tick) | travel (mm) | piece-steps over | KL5: steps with a change | largest kick there (N s, tick) | largest flipping piece's own step (N s) | largest kick at any step (N s, tick) |
|---|---|---|---|---|---|---|---|
| pivot-0 | 197.1180; 13.1476 (t68) | 197.5559 | 4272 | 289 | 8842 (t153) | 7083 | 8842 (t153) |
| pivot-1 | 196.8479; 13.0729 (t68) | 197.2815 | 8167 | 200 | 19359 (t137) | 7001 | 19359 (t137) |
| pivot-2 | 197.1182; 13.1477 (t68) | 197.5562 | 4765 | 212 | 8146 (t164) | 7458 | 8146 (t164) |
| straight-0 | 197.1180; 13.1476 (t68) | 197.5559 | 826 | 81 | 8476 (t133) | 7083 | 9509 (t178) |
| straight-1 | 196.8479; 13.0729 (t68) | 197.2815 | 830 | 82 | 12821 (t128) | 10518 | 12821 (t128) |
| straight-2 | 197.1182; 13.1477 (t68) | 197.5562 | 925 | 75 | 10177 (t146) | 4984 | 10177 (t146) |

KL5 line: 388.0 N s.

| run | KL1 steps by worst travel: over 1 mm; over 10 mm | worst step's piece: support, verdict before, speed (m/s), tank colliders on it | KL2 at rest: steps; flips; freed | KL5 flips past the line, by direction | largest: tick, direction, before -> after (support, solver), tank rows (collider, overlap mm, N s) |
|---|---|---|---|---|---|
| pivot-0 | 3; 2 | fixed, P, 2.17, run face | 170; 219; 631 | ->P 5, F>P 155, P>- 3, P>F 159 | t116, P>F, (497, 7334) -> (0, 747), run face 377 1472; bump stop 6 29 |
| pivot-1 | 19; 4 | fixed, P, 2.16, run face | 687; 162; 2086 | ->P 2, F>P 107, P>- 2, P>F 108 | t210, P>F, (153, 6970) -> (0, 121), run face 145 734; bump stop 7 456 |
| pivot-2 | 14; 4 | fixed, P, 2.17, run face | 308; 126; 1245 | ->P 2, F>P 81, P>- 1, P>F 82 | t164, P>F, (57, 7405) -> (0, 4), run face 177 1021; bump stop -9 0; hull proxy Hull_Collider -0 4 |
| straight-0 | 4; 4 | fixed, P, 2.17, run face | 28; 0; 0 | ->P 3, F>P 37, P>- 1, P>F 39 | t116, P>F, (497, 7334) -> (0, 747), run face 377 1472; bump stop 6 29 |
| straight-1 | 4; 4 | fixed, P, 2.16, run face | 25; 0; 0 | ->P 2, F>P 49, P>- 3, P>F 45 | t143, P>F, (814, 9717) -> (0, 13), run face 129 87; bump stop 6 47 |
| straight-2 | 3; 3 | fixed, P, 2.17, run face | 26; 0; 0 | ->P 2, F>P 36, P>- 2, P>F 37 | t127, F>P, (0, 555) -> (44, 5495), run face 147 0; bump stop 9 18694 |

## Fixture 1: park_table.py

| run | touch, release (tick) | verdicts from touch, per piece (pinned/freed/neither steps) | changes from touch | changes parked | freed steps parked |
|---|---|---|---|---|---|
| board +0.0 | 70, 165 | board 224/0/0 | board 0 | 0 | 0 |
| board +0.5 | 70, 165 | board 224/0/0 | board 0 | 0 | 0 |
| board -0.5 | 70, 165 | board 224/0/0 | board 0 | 0 | 0 |
| bricks fixed +0.0 | 70, 226 | board 0/0/285; brick 1 0/0/285; brick 2 0/0/285 | board 0; brick 1 0; brick 2 0 | 0 | 0 |
| bricks fixed +0.5 | 70, 226 | board 0/0/285; brick 1 0/0/285; brick 2 0/0/285 | board 0; brick 1 0; brick 2 0 | 0 | 0 |
| bricks fixed -0.5 | 70, 226 | board 0/0/285; brick 1 0/0/285; brick 2 0/0/285 | board 0; brick 1 0; brick 2 0 | 0 | 0 |
| eighth +0.0 | 70, 165 | board 224/0/0 | board 0 | 0 | 0 |
| eighth +0.5 | 70, 165 | board 224/0/0 | board 0 | 0 | 0 |
| eighth -0.5 | 70, 165 | board 224/0/0 | board 0 | 0 | 0 |
| fixed +0.0 | 70, 165 | board 0/0/224 | board 0 | 0 | 0 |
| fixed +0.5 | 70, 165 | board 0/0/224 | board 0 | 0 | 0 |
| fixed -0.5 | 70, 165 | board 0/0/224 | board 0 | 0 | 0 |
| half +0.0 | 70, 165 | board 224/0/0 | board 0 | 0 | 0 |
| half +0.5 | 70, 165 | board 224/0/0 | board 0 | 0 | 0 |
| half -0.5 | 70, 165 | board 224/0/0 | board 0 | 0 | 0 |
| on bricks +0.0 | 65, 221 | board 285/0/0; brick 1 285/0/0; brick 2 116/169/0 | board 0; brick 1 0; brick 2 1 | 0 | 64 |
| on bricks +0.5 | 65, 221 | board 284/1/0; brick 1 285/0/0; brick 2 118/167/0 | board 2; brick 1 0; brick 2 5 | 6 | 63 |
| on bricks -0.5 | 65, 221 | board 285/0/0; brick 1 285/0/0; brick 2 116/169/0 | board 0; brick 1 0; brick 2 1 | 0 | 64 |
| quarter +0.0 | 70, 165 | board 224/0/0 | board 0 | 0 | 0 |
| quarter +0.5 | 70, 165 | board 224/0/0 | board 0 | 0 | 0 |
| quarter -0.5 | 70, 165 | board 224/0/0 | board 0 | 0 | 0 |

| run | KL1: worst pinned point's travel past its support, along; across the normal (mm, step) | travel (mm) | pinned steps over | KL4: fastest piece from touch (m/s) | belt (m/s) | fastest before touch (m/s) |
|---|---|---|---|---|---|---|
| board +0.0 | 0.0000; 0.0002 (t70) | 0.0002 | 224 of 224 | 0.0000 | 0.0000 | 0.0241 |
| board +0.5 | 0.0000; 0.0000 (t70) | 0.0000 | 224 of 224 | 0.0000 | 0.0000 | 0.0242 |
| board -0.5 | 0.0000; 0.0000 (t70) | 0.0000 | 224 of 224 | 0.0000 | 0.0000 | 0.0239 |
| bricks fixed +0.0 | never pinned | |  | 0.0000 | 0.0000 | 0.0000 |
| bricks fixed +0.5 | never pinned | |  | 0.0000 | 0.0000 | 0.0000 |
| bricks fixed -0.5 | never pinned | |  | 0.0000 | 0.0000 | 0.0000 |
| eighth +0.0 | 0.0000; 0.0001 (t70) | 0.0001 | 224 of 224 | 0.0000 | 0.0000 | 0.0039 |
| eighth +0.5 | 0.0000; 0.0001 (t70) | 0.0001 | 224 of 224 | 0.0000 | 0.0000 | 0.0039 |
| eighth -0.5 | 0.0000; 0.0001 (t70) | 0.0001 | 224 of 224 | 0.0000 | 0.0000 | 0.0038 |
| fixed +0.0 | never pinned | |  | 0.0000 | 0.0000 | 0.0000 |
| fixed +0.5 | never pinned | |  | 0.0000 | 0.0000 | 0.0000 |
| fixed -0.5 | never pinned | |  | 0.0000 | 0.0000 | 0.0000 |
| half +0.0 | 0.0000; 0.0000 (t70) | 0.0000 | 224 of 224 | 0.0000 | 0.0000 | 0.0123 |
| half +0.5 | 0.0000; 0.0000 (t70) | 0.0000 | 224 of 224 | 0.0000 | 0.0000 | 0.0123 |
| half -0.5 | 0.0000; 0.0000 (t70) | 0.0000 | 0 of 224 | 0.0000 | 0.0000 | 0.0117 |
| on bricks +0.0 | 0.0000; 0.0001 (t65) | 0.0001 | 348 of 686 | 0.0790 | 0.0000 | 1.2552 |
| on bricks +0.5 | 0.0000; 0.0002 (t65) | 0.0002 | 513 of 682 | 0.3589 | 0.0000 | 1.2559 |
| on bricks -0.5 | 0.0000; 0.0002 (t65) | 0.0002 | 686 of 686 | 0.1152 | 0.0000 | 1.2558 |
| quarter +0.0 | 0.0000; 0.0002 (t70) | 0.0002 | 224 of 224 | 0.0000 | 0.0000 | 0.0077 |
| quarter +0.5 | 0.0000; 0.0002 (t70) | 0.0002 | 224 of 224 | 0.0000 | 0.0000 | 0.0077 |
| quarter -0.5 | 0.0000; 0.0002 (t70) | 0.0002 | 224 of 224 | 0.0000 | 0.0000 | 0.0077 |

| run | parked height (mm over rest) | jitter (sd; largest step, mm) | parked pitch (deg) | sd (deg) | parked roll (deg) | KL5: kicks at changes after release (N s) | the flipping piece's own step there (N s) | largest parked kick (N s) |
|---|---|---|---|---|---|---|---|---|
| board +0.0 | 0.623 | 0.0050; 0.0028 | 0.3054 | 0.00460 | 0.0281 | no change | - | 0.5 |
| board +0.5 | 0.622 | 0.0050; 0.0028 | 0.3054 | 0.00460 | 0.0281 | no change | - | 0.5 |
| board -0.5 | 0.623 | 0.0050; 0.0028 | 0.3054 | 0.00460 | 0.0282 | no change | - | 0.5 |
| bricks fixed +0.0 | 60.590 | 0.0113; 0.0225 | 0.3086 | 0.00409 | 2.2333 | no change | - | 5.9 |
| bricks fixed +0.5 | 60.584 | 0.0010; 0.0005 | 0.3073 | 0.00408 | 2.2340 | no change | - | 0.1 |
| bricks fixed -0.5 | 60.245 | 0.0008; 0.0005 | 0.3090 | 0.00406 | 2.2468 | no change | - | 0.1 |
| eighth +0.0 | 0.622 | 0.0050; 0.0028 | 0.3054 | 0.00460 | 0.0281 | no change | - | 0.5 |
| eighth +0.5 | 0.621 | 0.0050; 0.0028 | 0.3054 | 0.00460 | 0.0281 | no change | - | 0.5 |
| eighth -0.5 | 0.622 | 0.0050; 0.0028 | 0.3054 | 0.00460 | 0.0281 | no change | - | 0.5 |
| fixed +0.0 | 0.622 | 0.0050; 0.0028 | 0.3053 | 0.00463 | 0.0282 | no change | - | 0.5 |
| fixed +0.5 | 0.621 | 0.0050; 0.0028 | 0.3053 | 0.00463 | 0.0282 | no change | - | 0.5 |
| fixed -0.5 | 0.623 | 0.0050; 0.0028 | 0.3053 | 0.00463 | 0.0282 | no change | - | 0.5 |
| half +0.0 | 0.623 | 0.0050; 0.0028 | 0.3054 | 0.00460 | 0.0281 | no change | - | 0.5 |
| half +0.5 | 0.622 | 0.0050; 0.0028 | 0.3054 | 0.00460 | 0.0281 | no change | - | 0.5 |
| half -0.5 | 0.623 | 0.0050; 0.0028 | 0.3054 | 0.00460 | 0.0282 | no change | - | 0.5 |
| on bricks +0.0 | 73.186 | 0.0565; 0.0378 | 0.2034 | 0.00306 | 2.5197 | no change | - | 74.1 |
| on bricks +0.5 | 72.645 | 1.5692; 2.3018 | 0.2055 | 0.00302 | 2.5113 | 6743, 10594, 2626, 981 | 6917, 9649, 170, 165 | 10594.1 |
| on bricks -0.5 | 73.192 | 0.0669; 0.0775 | 0.2028 | 0.00174 | 2.5204 | no change | - | 76.6 |
| quarter +0.0 | 0.622 | 0.0050; 0.0028 | 0.3054 | 0.00460 | 0.0281 | no change | - | 0.5 |
| quarter +0.5 | 0.621 | 0.0050; 0.0028 | 0.3054 | 0.00460 | 0.0281 | no change | - | 0.5 |
| quarter -0.5 | 0.623 | 0.0050; 0.0028 | 0.3054 | 0.00460 | 0.0281 | no change | - | 0.5 |

| run | piece (m) | mass (kg) | top (m) | droop travel (m) |
|---|---|---|---|---|
| board +0.0 | 6.600 x 0.050 x 0.200 | 29.57 | 0.050 | 0.1726 |
| board +0.5 | 6.600 x 0.050 x 0.200 | 29.57 | 0.050 | 0.1726 |
| board -0.5 | 6.600 x 0.050 x 0.200 | 29.57 | 0.050 | 0.1726 |
| bricks fixed +0.0 | 6.600 x 0.050 x 0.200 | 29.57 | 0.301 | 0.1726 |
| bricks fixed +0.5 | 6.600 x 0.050 x 0.200 | 29.57 | 0.301 | 0.1726 |
| bricks fixed -0.5 | 6.600 x 0.050 x 0.200 | 29.57 | 0.301 | 0.1726 |
| eighth +0.0 | 0.825 x 0.050 x 0.200 | 3.70 | 0.050 | 0.1726 |
| eighth +0.5 | 0.825 x 0.050 x 0.200 | 3.70 | 0.050 | 0.1726 |
| eighth -0.5 | 0.825 x 0.050 x 0.200 | 3.70 | 0.050 | 0.1726 |
| fixed +0.0 | 6.600 x 0.050 x 0.200 | 29.57 | 0.050 | 0.1726 |
| fixed +0.5 | 6.600 x 0.050 x 0.200 | 29.57 | 0.050 | 0.1726 |
| fixed -0.5 | 6.600 x 0.050 x 0.200 | 29.57 | 0.050 | 0.1726 |
| half +0.0 | 3.300 x 0.050 x 0.200 | 14.78 | 0.050 | 0.1726 |
| half +0.5 | 3.300 x 0.050 x 0.200 | 14.78 | 0.050 | 0.1726 |
| half -0.5 | 3.300 x 0.050 x 0.200 | 14.78 | 0.050 | 0.1726 |
| on bricks +0.0 | 6.600 x 0.050 x 0.200 | 29.57 | 0.301 | 0.1726 |
| on bricks +0.5 | 6.600 x 0.050 x 0.200 | 29.57 | 0.301 | 0.1726 |
| on bricks -0.5 | 6.600 x 0.050 x 0.200 | 29.57 | 0.301 | 0.1726 |
| quarter +0.0 | 1.650 x 0.050 x 0.200 | 7.39 | 0.050 | 0.1726 |
| quarter +0.5 | 1.650 x 0.050 x 0.200 | 7.39 | 0.050 | 0.1726 |
| quarter -0.5 | 1.650 x 0.050 x 0.200 | 7.39 | 0.050 | 0.1726 |

KL5 line: 388.0 N s; KL4 line: belt + 1.25 m/s.

## Fixture 2: chunk_table.py

| run | first touch (tick) | verdict steps from touch (pinned/freed/neither) | changes: tick, from-to, tilt (deg), KL5 kick (N s), the chunk's own step (N s) | KL1: worst pinned point along; across (mm), travel (mm), steps over | fastest (m/s) at tick, belt then | largest hull kick from touch (N s, tick) | end: verdict, tilt (deg), centre height (m) |
|---|---|---|---|---|---|---|---|
| chunk +0.0 | 96 | 53/161/234 | t140 --P 90 292 218; t160 P-F 90 442 307; t161 F-P 90 850 727; t167 P-F 90 346 94; t168 F-P 90 544 321; t170 P-F 90 540 214; t172 F-P 90 260 156; t173 P-F 90 281 24; t176 F-P 90 1448 1300; t197 P-F 90 228 163; t204 F-P 90 1228 1228; t205 P-F 90 1877 899; ... 17 in all | 0.0000; 0.0000 (t140), 0.0000, 53 of 53 | 1.950 at t130, belt 0.596 (line 1.846) | 7681, t504 | -, 90.0, 0.129 |
| chunk +0.5 | 96 | 41/182/225 | t140 --P 90 296 225; t155 P-F 90 423 246; t156 F-P 90 769 602; t167 P-F 90 342 87; t168 F-P 90 558 367; t172 P-F 90 1733 553; t178 F-P 89 2056 1565; t183 P-F 90 1288 1027; t187 F-P 90 1807 1496; t188 P-F 90 2128 904; t191 F-P 90 1642 1363; t193 P-F 90 1326 886; ... 19 in all | 0.0000; 0.0000 (t156), 0.0000, 41 of 41 | 1.769 at t129, belt 0.590 (line 1.840) | 7797, t500 | -, 90.1, 0.129 |
| chunk -0.5 | 96 | 43/202/203 | t140 --P 90 292 220; t146 P-F 90 493 428; t152 F-P 90 786 659; t154 P-F 90 822 594; t159 F-P 90 1851 1507; t161 P-F 90 1337 722; t171 F-P 90 1535 997; t172 P-F 90 1619 833; t180 F-P 90 839 772; t184 P-F 90 309 302; t187 F-P 89 1843 1704; t202 P-F 90 217 243; ... 25 in all | 0.0000; 0.0002 (t140), 0.0002, 43 of 43 | 1.930 at t130, belt 0.596 (line 1.846) | 7482, t499 | -, 90.0, 0.129 |
| chunk fixed +0.0 | 137 | 0/0/407 | none | never pinned on a support | 0.000 at t137, belt 0.646 (line 1.896) | 7760, t526 | -, 0.0, 0.130 |
| chunk fixed +0.5 | 137 | 0/0/407 | none | never pinned on a support | 0.000 at t137, belt 0.646 (line 1.896) | 7634, t526 | -, 0.0, 0.130 |
| chunk fixed -0.5 | 137 | 0/0/407 | none | never pinned on a support | 0.000 at t137, belt 0.646 (line 1.896) | 7763, t522 | -, 0.0, 0.130 |
