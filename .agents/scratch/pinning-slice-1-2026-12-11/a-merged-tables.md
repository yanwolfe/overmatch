# (a) on the merged tree: the tables (2026-12-16)

The game's track physics on loose building pieces, game state only. Read from the lane's tip after the revert of (b) (`5dfcb9ba6`), with `wire-probes.patch`. A1 is (a) as committed; A2 deletes the cold restart whole; A3 keeps it only on pairs with a tank's hull. Every number is MEASURED.

## A1: fixture 3, the heap (heap_table.py)

| run | steps | fastest piece (m/s, tick, phase), hull then | steps past hull + 1.25 m/s: count; verdicts; tank colliders touched | highest rise (m) | piece-steps freed | end: awake pieces, tank asleep | pin wall µs mean / p99 / max | pin CPU µs mean / p99 / max |
|---|---|---|---|---|---|---|---|---|
| pivot-0 | 576 | 5.64 (t171, rest), hull 0.18 | 75; freed 1, neither 74; bump stop 3, none 71, run face 3 | 0.205 | 1256 | 6, True | 168 / 304 / 341 | 171 / 306 / 351 |
| pivot-1 | 509 | 4.80 (t94, approach), hull 3.12 | 14; freed 1, neither 13; none 12, run face 2 | 0.170 | 1242 | 7, True | 163 / 355 / 427 | 166 / 357 / 428 |
| pivot-2 | 514 | 3.60 (t93, approach), hull 3.13 | 84; freed 5, neither 79; bump stop 1, none 79, run face 5 | 0.217 | 1061 | 7, True | 170 / 366 / 488 | 172 / 377 / 489 |
| straight-0 | 270 | 4.23 (t114, drive), hull 3.54 | 0; none; none | 0.229 | 492 | 63, True | 76 / 325 / 341 | 77 / 332 / 341 |
| straight-1 | 268 | 4.80 (t94, drive), hull 3.12 | 1; neither 1; run face 1 | 0.206 | 429 | 63, True | 76 / 373 / 425 | 77 / 374 / 444 |
| straight-2 | 272 | 3.70 (t146, drive), hull 4.11 | 0; none; none | 0.233 | 386 | 63, True | 84 / 397 / 486 | 86 / 399 / 488 |

| run | KL1: worst pinned point along; across (mm, tick) | travel (mm) | piece-steps over | KL5: steps with a change | largest kick there (N s, tick) | largest flipping piece's own step (N s) | largest kick at any step (N s, tick) |
|---|---|---|---|---|---|---|---|
| pivot-0 | 1.4555; 6.7896 (t160) | 6.9439 | 8750 | 114 | 21539 (t116) | 23387 | 28908 (t150) |
| pivot-1 | 0.7636; 0.7543 (t436) | 1.0733 | 8211 | 144 | 18719 (t111) | 9170 | 18719 (t111) |
| pivot-2 | 5.2516; 13.6246 (t152) | 14.6016 | 8245 | 153 | 38943 (t121) | 15394 | 38943 (t121) |
| straight-0 | 0.0000; 0.0019 (t138) | 0.0019 | 1519 | 80 | 39705 (t153) | 27297 | 39705 (t153) |
| straight-1 | 3.8613; 15.9289 (t160) | 16.3902 | 1399 | 65 | 18965 (t160) | 9170 | 18965 (t160) |
| straight-2 | 0.0003; 0.0020 (t151) | 0.0020 | 1680 | 81 | 38943 (t121) | 15394 | 38943 (t121) |

KL5 line: 388.0 N s.

| run | KL1 steps by worst travel: over 1 mm; over 10 mm | worst step's piece: support, verdict before, speed (m/s), tank colliders on it | KL2 at rest: steps; flips; freed | KL5 flips past the line, by direction | largest: tick, direction, before -> after (support, solver), tank rows (collider, overlap mm, N s) |
|---|---|---|---|---|---|
| pivot-0 | 2; 0 | pinned, P, 0.20, run face | 155; 25; 338 | ->P 6, F>P 34, P>- 2, P>F 31 | t149, F>P, (0, 118) -> (129, 23376), run face 52 0; bump stop 17 63937 |
| pivot-1 | 2; 0 | fixed, P, 0.02, run face | 79; 40; 136 | ->P 11, F>P 43, P>- 10, P>F 35 | t115, P>F, (191, 9414) -> (0, 435), run face 268 1010; bump stop -5 0 |
| pivot-2 | 25; 1 | pinned, P, 0.43, run face | 80; 106; 108 | ->P 11, F>P 45, P>- 3, P>F 44 | t115, F>P, (0, 498) -> (35, 15856), run face 152 0; bump stop -15 17675 |
| straight-0 | 0; 0 | pinned, F, 0.00, run face | 25; 0; 0 | ->P 4, F>P 30, P>- 2, P>F 31 | t153, P>F, (286, 27012) -> (0, 1), run face 93 29; bump stop -0 0 |
| straight-1 | 1; 1 | pinned, -, 0.48, run face, bump stop | 24; 0; 0 | ->P 3, F>P 25, P>- 4, P>F 17 | t115, P>F, (191, 9414) -> (0, 435), run face 268 1010; bump stop -5 0 |
| straight-2 | 0; 0 | pinned, F, 0.00, run face, bump stop | 25; 0; 0 | ->P 7, F>P 33, P>- 3, P>F 30 | t115, F>P, (0, 498) -> (35, 15856), run face 152 0; bump stop -15 17675 |

## A2: fixture 3, the heap (heap_table.py)

| run | steps | fastest piece (m/s, tick, phase), hull then | steps past hull + 1.25 m/s: count; verdicts; tank colliders touched | highest rise (m) | piece-steps freed | end: awake pieces, tank asleep | pin wall µs mean / p99 / max | pin CPU µs mean / p99 / max |
|---|---|---|---|---|---|---|---|---|
| pivot-0 | 985 | 8.50 (t126, approach), hull 3.78 | 49; freed 16, neither 33; bump stop 1, none 30, run face 19 | 0.220 | 3009 | 62, False | 195 / 341 / 518 | 197 / 343 / 517 |
| pivot-1 | 529 | 4.37 (t159, rest), hull 1.21 | 36; freed 4, neither 32; bump stop 2, none 31, run face 5 | 0.224 | 810 | 6, True | 138 / 232 / 284 | 140 / 235 / 285 |
| pivot-2 | 535 | 6.97 (t115, approach), hull 3.60 | 6; freed 5, neither 1; bump stop 3, run face 6 | 0.215 | 1139 | 6, True | 129 / 293 / 367 | 131 / 299 / 378 |
| straight-0 | 272 | 8.74 (t224, stop), hull 0.29 | 35; freed 2, neither 33; none 33, run face 2 | 0.230 | 436 | 63, True | 85 / 456 / 511 | 86 / 457 / 524 |
| straight-1 | 270 | 4.20 (t200, stop), hull 3.34 | 0; none; none | 0.235 | 491 | 63, True | 63 / 270 / 281 | 65 / 271 / 290 |
| straight-2 | 268 | 6.97 (t115, drive), hull 3.60 | 3; freed 2, neither 1; bump stop 2, run face 3 | 0.245 | 437 | 63, True | 67 / 311 / 370 | 68 / 313 / 370 |

| run | KL1: worst pinned point along; across (mm, tick) | travel (mm) | piece-steps over | KL5: steps with a change | largest kick there (N s, tick) | largest flipping piece's own step (N s) | largest kick at any step (N s, tick) |
|---|---|---|---|---|---|---|---|
| pivot-0 | 9.3492; 34.6328 (t143) | 35.8725 | 16240 | 225 | 32133 (t114) | 22590 | 32133 (t114) |
| pivot-1 | 0.0001; 0.0020 (t488) | 0.0020 | 7417 | 94 | 32934 (t121) | 8441 | 32934 (t121) |
| pivot-2 | 6.2620; 9.6997 (t122) | 11.5454 | 6776 | 102 | 27178 (t112) | 22529 | 27178 (t112) |
| straight-0 | 10.8147; 48.5062 (t142) | 49.6971 | 1523 | 77 | 32133 (t114) | 22590 | 32133 (t114) |
| straight-1 | 0.0000; 0.0020 (t143) | 0.0020 | 1224 | 69 | 32934 (t121) | 16461 | 32934 (t121) |
| straight-2 | 6.2620; 9.6997 (t122) | 11.5454 | 1371 | 63 | 27178 (t112) | 22529 | 27178 (t112) |

KL5 line: 388.0 N s.

| run | KL1 steps by worst travel: over 1 mm; over 10 mm | worst step's piece: support, verdict before, speed (m/s), tank colliders on it | KL2 at rest: steps; flips; freed | KL5 flips past the line, by direction | largest: tick, direction, before -> after (support, solver), tank rows (collider, overlap mm, N s) |
|---|---|---|---|---|---|
| pivot-0 | 14; 4 | pinned, P, 1.12, run face | 575; 144; 1578 | ->P 9, F>P 43, P>- 5, P>F 45 | t114, P>F, (861, 22254) -> (0, 525), run face 361 1356; bump stop -2 0 |
| pivot-1 | 0; 0 | pinned, F, 0.00, run face | 82; 1; 47 | ->P 4, F>P 34, P>- 1, P>F 34 | t141, F>P, (0, 1472) -> (3239, 6674), run face 317 0; bump stop -2 8220 |
| pivot-2 | 1; 1 | pinned, -, 0.29, run face | 107; 27; 152 | ->P 5, F>P 19, P>F 18 | t111, F>P, (0, 421) -> (40, 22910), run face 120 0; bump stop -0 39145 |
| straight-0 | 4; 4 | pinned, P, 1.53, run face | 27; 0; 0 | ->P 5, F>P 28, P>- 2, P>F 27 | t114, P>F, (861, 22254) -> (0, 525), run face 361 1356; bump stop -2 0 |
| straight-1 | 0; 0 | pinned, P, 0.00, run face | 26; 0; 0 | ->P 5, F>P 24, P>- 2, P>F 23 | t140, F>P, (0, 1926) -> (4362, 14024), run face 354 0; bump stop 0 26354 |
| straight-2 | 1; 1 | pinned, -, 0.29, run face | 25; 0; 0 | ->P 7, F>P 17, P>- 2, P>F 17 | t111, F>P, (0, 421) -> (40, 22910), run face 120 0; bump stop -0 39145 |

## A3: fixture 3, the heap (heap_table.py)

| run | steps | fastest piece (m/s, tick, phase), hull then | steps past hull + 1.25 m/s: count; verdicts; tank colliders touched | highest rise (m) | piece-steps freed | end: awake pieces, tank asleep | pin wall µs mean / p99 / max | pin CPU µs mean / p99 / max |
|---|---|---|---|---|---|---|---|---|
| pivot-0 | 950 | 5.03 (t164, rest), hull 1.70 | 11; neither 11; none 11 | 0.224 | 1374 | 61, False | 175 / 343 / 430 | 178 / 343 / 430 |
| pivot-1 | 500 | 3.62 (t202, rest), hull 0.00 | 23; neither 23; none 21, run face 2 | 0.208 | 1278 | 6, True | 170 / 309 / 359 | 172 / 328 / 365 |
| pivot-2 | 517 | 3.70 (t164, rest), hull 2.09 | 24; freed 3, neither 21; bump stop 1, none 19, run face 4 | 0.186 | 823 | 7, True | 142 / 314 / 417 | 145 / 323 / 424 |
| straight-0 | 271 | 3.46 (t105, drive), hull 3.32 | 0; none; none | 0.233 | 437 | 63, True | 90 / 401 / 420 | 92 / 401 / 422 |
| straight-1 | 271 | 2.93 (t101, drive), hull 3.23 | 0; none; none | 0.225 | 504 | 60, True | 71 / 321 / 404 | 72 / 323 / 406 |
| straight-2 | 270 | 3.52 (t109, drive), hull 3.47 | 0; none; none | 0.202 | 426 | 63, True | 77 / 339 / 424 | 79 / 349 / 424 |

| run | KL1: worst pinned point along; across (mm, tick) | travel (mm) | piece-steps over | KL5: steps with a change | largest kick there (N s, tick) | largest flipping piece's own step (N s) | largest kick at any step (N s, tick) |
|---|---|---|---|---|---|---|---|
| pivot-0 | 0.2423; 18.5004 (t141) | 18.5020 | 18294 | 166 | 26594 (t116) | 20897 | 26594 (t116) |
| pivot-1 | 0.1251; 4.6745 (t240) | 4.6762 | 7336 | 285 | 22453 (t115) | 20255 | 22453 (t115) |
| pivot-2 | 127.8872; 74.3770 (t124) | 147.9428 | 6658 | 121 | 24242 (t127) | 15415 | 24242 (t127) |
| straight-0 | 2.0711; 9.7266 (t122) | 9.9446 | 1914 | 73 | 26594 (t116) | 20897 | 26594 (t116) |
| straight-1 | 0.0001; 0.0019 (t148) | 0.0019 | 1338 | 78 | 23571 (t164) | 9898 | 23571 (t164) |
| straight-2 | 127.8872; 74.3770 (t124) | 147.9428 | 1769 | 72 | 24242 (t127) | 15415 | 24242 (t127) |

KL5 line: 388.0 N s.

| run | KL1 steps by worst travel: over 1 mm; over 10 mm | worst step's piece: support, verdict before, speed (m/s), tank colliders on it | KL2 at rest: steps; flips; freed | KL5 flips past the line, by direction | largest: tick, direction, before -> after (support, solver), tank rows (collider, overlap mm, N s) |
|---|---|---|---|---|---|
| pivot-0 | 76; 1 | pinned, -, 0.57, run face | 540; 21; 250 | ->P 9, F>P 28, P>- 7, P>F 27 | t115, F>P, (0, 770) -> (191, 21477), run face 195 0; bump stop -0 40254 |
| pivot-1 | 22; 0 | pinned, P, 0.17, run face, side plate, bump stop | 259; 745; 443 | ->P 32, F>P 90, P>- 19, P>F 76 | t469, F>P, (0, 0) -> (0, -20255), run face 1 0; bump stop 1 105122 |
| pivot-2 | 11; 11 | pinned, P, 1.76, run face, bump stop | 89; 16; 159 | ->P 6, F>P 25, P>- 5, P>F 22 | t120, F>P, (0, 377) -> (5345, 10447), run face 376 0; bump stop 4 22236 |
| straight-0 | 1; 0 | pinned, P, 0.31, run face | 27; 0; 0 | ->P 4, F>P 16, P>- 3, P>F 20 | t115, F>P, (0, 770) -> (191, 21477), run face 195 0; bump stop -0 40254 |
| straight-1 | 0; 0 | pinned, F, 0.00, run face | 27; 0; 0 | ->P 2, F>P 26, P>- 1, P>F 24 | t119, F>P, (0, 137) -> (7, 10029), run face 9 0; bump stop -0 22468 |
| straight-2 | 11; 11 | pinned, P, 1.76, run face, bump stop | 26; 0; 0 | ->P 4, F>P 16, P>- 2, P>F 15 | t120, F>P, (0, 377) -> (5345, 10447), run face 376 0; bump stop 4 22236 |

## A1: fixture 1 (park_table.py)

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
| on bricks +0.0 | 65, 222 | board 286/0/0; brick 1 286/0/0; brick 2 286/0/0 | board 0; brick 1 0; brick 2 0 | 0 | 0 |
| on bricks +0.5 | 65, 222 | board 286/0/0; brick 1 286/0/0; brick 2 286/0/0 | board 0; brick 1 0; brick 2 0 | 0 | 0 |
| on bricks -0.5 | 65, 222 | board 286/0/0; brick 1 286/0/0; brick 2 286/0/0 | board 0; brick 1 0; brick 2 0 | 0 | 0 |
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
| on bricks +0.0 | 0.0000; 0.0001 (t65) | 0.0001 | 858 of 858 | 0.0000 | 0.0000 | 1.2552 |
| on bricks +0.5 | 0.0000; 0.0002 (t65) | 0.0002 | 858 of 858 | 0.0000 | 0.0000 | 1.2559 |
| on bricks -0.5 | 0.0000; 0.0002 (t65) | 0.0002 | 858 of 858 | 0.0000 | 0.0000 | 1.2558 |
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
| on bricks +0.0 | 72.119 | 0.0082; 0.0228 | 0.2477 | 0.00235 | 2.5614 | no change | - | 4.8 |
| on bricks +0.5 | 72.104 | 0.0080; 0.0229 | 0.2461 | 0.00229 | 2.5613 | no change | - | 4.9 |
| on bricks -0.5 | 72.140 | 0.0082; 0.0234 | 0.2493 | 0.00238 | 2.5615 | no change | - | 5.0 |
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

## A1: fixture 2 (chunk_table.py)

| run | first touch (tick) | verdict steps from touch (pinned/freed/neither) | changes: tick, from-to, tilt (deg), KL5 kick (N s), the chunk's own step (N s) | KL1: worst pinned point along; across (mm), travel (mm), steps over | fastest (m/s) at tick, belt then | largest hull kick from touch (N s, tick) | end: verdict, tilt (deg), centre height (m) |
|---|---|---|---|---|---|---|---|
| chunk +0.0 | 96 | 209/0/239 | t140 --P 90 292 218; t349 P-- 90 2783 0 | 0.0000; 0.0000 (t140), 0.0000, 209 of 209 | 1.950 at t130, belt 0.596 (line 1.846) | 7757, t523 | -, 90.0, 0.129 |
| chunk +0.5 | 96 | 217/0/231 | t140 --P 90 296 225; t357 P-- 90 2576 0 | 0.0000; 0.0000 (t140), 0.0000, 217 of 217 | 1.769 at t129, belt 0.590 (line 1.840) | 7649, t522 | -, 90.0, 0.129 |
| chunk -0.5 | 96 | 218/0/230 | t140 --P 90 292 220; t358 P-- 90 2216 2263 | 0.0000; 0.0002 (t140), 0.0002, 218 of 218 | 1.930 at t130, belt 0.596 (line 1.846) | 7610, t522 | -, 90.0, 0.129 |
| chunk fixed +0.0 | 137 | 0/0/407 | none | never pinned on a support | 0.000 at t137, belt 0.646 (line 1.896) | 7760, t526 | -, 0.0, 0.130 |
| chunk fixed +0.5 | 137 | 0/0/407 | none | never pinned on a support | 0.000 at t137, belt 0.646 (line 1.896) | 7634, t526 | -, 0.0, 0.130 |
| chunk fixed -0.5 | 137 | 0/0/407 | none | never pinned on a support | 0.000 at t137, belt 0.646 (line 1.896) | 7763, t522 | -, 0.0, 0.130 |
