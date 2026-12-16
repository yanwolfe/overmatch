# After the lens round: the tables (2026-12-16)

The game's track physics on loose building pieces, game state only. Read from the lane's tip after
the lens round (`001d2d8c3`), with `wire-probes.patch`. Every number is MEASURED. The section
"After the lens round" of `../pinning-slice-1-2026-12-11.md` reads them against (a)'s.

## Fixture 3, the heap (heap_table.py)

| run | steps | fastest piece (m/s, tick, phase), hull then | steps past hull + 1.25 m/s: count; verdicts; tank colliders touched | highest rise (m) | piece-steps freed | end: awake pieces, tank asleep | pin wall µs mean / p99 / max | pin CPU µs mean / p99 / max |
|---|---|---|---|---|---|---|---|---|
| pivot-0 | 583 | 6.93 (t157, approach), hull 0.23 | 37; freed 3, neither 34; none 34, run face 3 | 0.303 | 1623 | 10, True | 326 / 535 / 560 | 358 / 567 / 611 |
| pivot-1 | 489 | 3.65 (t102, approach), hull 3.43 | 0; none; none | 0.237 | 770 | 6, True | 281 / 549 / 669 | 320 / 565 / 681 |
| pivot-2 | 533 | 2.64 (t107, approach), hull 3.61 | 0; none; none | 0.305 | 1453 | 7, True | 304 / 555 / 712 | 346 / 603 / 716 |
| straight-0 | 262 | 2.68 (t99, drive), hull 3.41 | 0; none; none | 0.275 | 373 | 63, True | 107 / 491 / 557 | 122 / 522 / 562 |
| straight-1 | 264 | 3.65 (t102, drive), hull 3.43 | 0; none; none | 0.243 | 388 | 63, True | 115 / 580 / 661 | 124 / 608 / 670 |
| straight-2 | 264 | 2.64 (t107, drive), hull 3.61 | 0; none; none | 0.310 | 389 | 63, True | 108 / 613 / 681 | 123 / 627 / 688 |

| run | KL1: worst pinned point along; across (mm, tick) | travel (mm) | piece-steps over | KL5: steps with a change | largest kick there (N s, tick) | largest flipping piece's own step (N s) | largest kick at any step (N s, tick) |
|---|---|---|---|---|---|---|---|
| pivot-0 | 0.2786; 33.5606 (t126) | 33.5618 | 13086 | 175 | 20987 (t140) | 11201 | 20987 (t140) |
| pivot-1 | 7.0926; 34.3125 (t124) | 35.0379 | 11871 | 90 | 19891 (t127) | 10360 | 19891 (t127) |
| pivot-2 | 3.6434; 36.3510 (t121) | 36.5331 | 12997 | 179 | 22272 (t156) | 11266 | 22272 (t156) |
| straight-0 | 0.3996; 46.5227 (t137) | 46.5244 | 1701 | 88 | 18882 (t154) | 17688 | 18882 (t154) |
| straight-1 | 7.0926; 34.3125 (t124) | 35.0379 | 1617 | 74 | 19891 (t127) | 10360 | 19891 (t127) |
| straight-2 | 3.6434; 36.3510 (t121) | 36.5331 | 1683 | 78 | 23684 (t161) | 6310 | 23684 (t161) |

KL5 line: 388.0 N s.

| run | KL1 steps by worst travel: over 1 mm; over 10 mm | worst step's piece: support, verdict before, speed (m/s), tank colliders on it | KL2 at rest: steps; flips; freed | KL5 flips past the line, by direction | largest: tick, direction, before -> after (support, solver), tank rows (collider, overlap mm, N s) |
|---|---|---|---|---|---|
| pivot-0 | 30; 8 | pinned, P, 1.05, run face | 357; 298; 991 | ->P 1, F>P 72, P>- 2, P>F 73 | t454, P>F, (5866, 6252) -> (0, 917), run face 370 1756; bump stop -1 36 |
| pivot-1 | 2; 2 | pinned, P, 1.08, run face, bump stop | 304; 39; 300 | F>P 48, P>- 2, P>F 46 | t112, F>P, (0, 51) -> (171, 10240), run face 198 0; bump stop -6 11879 |
| pivot-2 | 16; 5 | pinned, P, 1.12, run face, side plate, bump stop | 187; 66; 399 | ->P 2, F>P 65, P>- 5, P>F 65 | t430, P>F, (5905, 6122) -> (0, 761), run face 370 1507; bump stop -1 5 |
| straight-0 | 8; 8 | pinned, -, 1.50, hull proxy Hull_Collider | 27; 0; 0 | ->P 1, F>P 34, P>- 4, P>F 35 | t154, F>P, (0, 8) -> (151, 17544), run face 39 0; bump stop -3 21661 |
| straight-1 | 2; 2 | pinned, P, 1.08, run face, bump stop | 28; 0; 0 | ->P 1, F>P 42, P>- 3, P>F 41 | t112, F>P, (0, 51) -> (171, 10240), run face 198 0; bump stop -6 11879 |
| straight-2 | 4; 4 | pinned, P, 1.12, run face, side plate, bump stop | 25; 0; 0 | F>P 28, P>- 5, P>F 27 | t108, F>P, (0, 109) -> (0, 6419), run face 3 0; bump stop -0 12870 |

| run | hull proxies' share of the weight: largest (tick, phase) | steps past half | mean over the last 32 steps |
|---|---|---|---|
| pivot-0 | 0.147 (t131, approach) | 0 | 0.000 |
| pivot-1 | 0.049 (t476, stop) | 0 | 0.012 |
| pivot-2 | 0.027 (t71, approach) | 0 | 0.000 |
| straight-0 | 0.605 (t161, drive) | 1 | 0.000 |
| straight-1 | 0.101 (t179, drive) | 0 | 0.000 |
| straight-2 | 1.251 (t160, drive) | 1 | 0.000 |

## Fixture 3, the gate print (piece-steps; "rest" is the hull under 0.05 m/s)

```
FREES (piece-steps)
   ('moving', 'answer', 'kept') 3907
   ('moving', 'answer', 'lost') 1288
   ('moving', 'fit', 'kept') 28
   ('moving', 'fit', 'lost') 85
   ('rest', 'answer', 'kept') 2773
   ('rest', 'answer', 'lost') 893
   ('rest', 'fit', 'kept') 39
   ('rest', 'fit', 'lost') 57
HELD -> FREED
   ('moving', 'answer', 'a rest dropped', 'kept') 51
   ('moving', 'answer', 'a rest dropped', 'lost') 218
   ('moving', 'answer', 'no rest dropped', 'kept') 273
   ('moving', 'answer', 'no rest dropped', 'lost') 38
   ('moving', 'fit', 'a rest dropped', 'lost') 10
   ('rest', 'answer', 'a rest dropped', 'kept') 5
   ('rest', 'answer', 'a rest dropped', 'lost') 45
   ('rest', 'answer', 'no rest dropped', 'kept') 26
   ('rest', 'answer', 'no rest dropped', 'lost') 12
   ('rest', 'fit', 'a rest dropped', 'lost') 1
LEFT THE JUDGED SET (piece-steps)
   ('moving', 'a held piece above freed') 600
   ('moving', 'a held piece above stopped pressing') 107
   ('moving', 'its station press ended') 79
   ('rest', 'a held piece above freed') 60
   ('rest', 'a held piece above stopped pressing') 16
   ('rest', 'its station press ended') 11
AT-REST CHAIN EVENTS
   ('pivot-0', 186, 4, 'a held piece above freed', [])
   ('pivot-0', 209, 3, 'a held piece above stopped pressing', [])
   ('pivot-0', 216, 3, 'a held piece above stopped pressing', [])
   ('pivot-0', 217, 1, 'its station press ended', [8.192])
   ('pivot-0', 223, 5, 'a held piece above freed', [])
   ('pivot-0', 227, 5, 'a held piece above freed', [])
   ('pivot-0', 229, 2, 'a held piece above stopped pressing', [])
   ('pivot-0', 232, 3, 'a held piece above freed', [])
   ('pivot-0', 235, 2, 'a held piece above freed', [])
   ('pivot-0', 238, 2, 'a held piece above freed', [])
   ('pivot-0', 241, 4, 'a held piece above freed', [])
   ('pivot-0', 243, 4, 'a held piece above freed', [])
   ('pivot-0', 250, 3, 'a held piece above freed', [])
   ('pivot-0', 254, 1, 'a held piece above freed', [])
   ('pivot-0', 258, 1, 'a held piece above freed', [])
   ('pivot-0', 260, 8, 'a held piece above freed', [])
   ('pivot-0', 264, 1, 'a held piece above freed', [])
   ('pivot-0', 307, 1, 'a held piece above stopped pressing', [])
   ('pivot-0', 327, 2, 'a held piece above freed', [])
   ('pivot-0', 336, 5, 'a held piece above stopped pressing', [])
   ('pivot-0', 340, 10, 'its station press ended', [0.009])
   ('pivot-0', 345, 1, 'a held piece above freed', [])
   ('pivot-0', 395, 1, 'a held piece above freed', [])
   ('pivot-1', 237, 4, 'a held piece above freed', [])
   ('pivot-2', 178, 7, 'a held piece above freed', [])
   ('pivot-2', 179, 1, 'a held piece above stopped pressing', [])
   ('pivot-2', 200, 1, 'a held piece above freed', [])
   ('pivot-2', 225, 1, 'a held piece above stopped pressing', [])
   ('pivot-2', 446, 1, 'a held piece above freed', [])
```

## Fixture 3, each term restored alone (probe builds, never landed)

Each arm restores one term of (a) on the probe build: the old clamp (each station's spring and
damper on its deepest row, every row of the station in it, lateral rows too); the piece's own
reading at Settle (no held motion, its own mobility); (a)'s push into a dynamic body (the held
piece's momentum change alone, by its share); the order by height alone. Changes and frees are
split into the pivot's at-rest steps and those of the rest before it and the stop after.

| run | released (6) | rise (6) | KL4 pivot | KL4 straight | changes in pivot / rest+stop | freed in pivot / rest+stop | asleep pivot (s) | pivot drift median (m/s) | held per pivot step | KL1>1mm (6), max |
|---|---|---|---|---|---|---|---|---|---|---|
| (a) | 2.57-3.43 | 0.170-0.233 | 75/14/84 | 0/1/0 | 1/24, 37/3, 6/100 | 48/290, 61/75, 23/85 | 2.81/0.66/0.66 | 0.143/0.115/0.167 | 18.7/20.2/20.3 | 30, 16.4 mm |
| the lens round | 1.89-2.39 | 0.237-0.310 | 37/0/0 | 0/0/0 | 277/21, 34/5, 29/37 | 631/360, 276/24, 149/250 | 3.78/0.66/1.84 | 0.039/0.001/0.052 | 26.4/33.3/33.0 | 62, 46.5 mm |
| the old clamp | 1.98-3.76 | 0.218-0.300 | 15/9/76 | 1/4/14 | 43/1, 30/223, 121/43 | 200/214, 5/214, 217/1009 | 2.31/awake/awake | 0.058/0.167/0.068 | 25.5/29.6/34.0 | 176, 53.0 mm |
| the piece's own reading | 1.44-3.37 | 0.197-0.274 | 11/3/2 | 1/0/0 | 22/223, 7/30, 15/243 | 9/396, 15/34, 48/113 | awake/0.66/awake | 0.132/0.126/0.125 | 19.4/20.6/17.3 | 87, 57.7 mm |
| (a)'s push into a body | 1.89-4.44 | 0.256-0.302 | 1/3/4 | 0/0/4 | 149/56, 155/468, 38/78 | 256/42, 149/1018, 70/136 | awake/11.19/2.62 | 0.036/0.068/0.076 | 34.8/35.8/36.5 | 82, 44.4 mm |
| the order by height | 2.00-3.59 | 0.204-0.305 | 1/3/0 | 0/0/0 | 24/10, 37/0, 52/35 | 251/764, 188/186, 459/153 | 5.47/5.06/0.97 | 0.032/0.056/0.041 | 31.6/32.1/30.6 | 68, 48.1 mm |

## Fixture 3, the pin's stage by part (µs a step, one job at a time, chains in series)

Read by timers inside the stage, in a probe build.

| run | stage mean (µs) | stations | gather | order | groups and chains | commit | cold restart |
|---|---|---|---|---|---|---|---|
| pivot-0 | 330 | 14 | 44 | 12 | 239 | 5 | 2 |
| pivot-1 | 286 | 12 | 46 | 12 | 197 | 5 | 2 |
| pivot-2 | 313 | 16 | 46 | 12 | 217 | 5 | 2 |
| straight-0 | 108 | 5 | 17 | 5 | 71 | 2 | 2 |
| straight-1 | 111 | 5 | 16 | 4 | 75 | 2 | 1 |
| straight-2 | 109 | 6 | 16 | 4 | 73 | 2 | 1 |

The routing of `001d2d8c3` is in these runs. Before it the chains cost 383 to 465 µs in the pivot
runs (the same build, one job at a time). Before it too, three jobs at once with the chains on the
compute pool read the stage 0 to 8 % below one job at a time with the chains in series.

## Fixture 1 (park_table.py)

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
| on bricks +0.0 | 65, 222 | board 285/1/0; brick 1 286/0/0; brick 2 286/0/0 | board 2; brick 1 0; brick 2 0 | 0 | 0 |
| on bricks +0.5 | 65, 222 | board 285/1/0; brick 1 286/0/0; brick 2 286/0/0 | board 2; brick 1 0; brick 2 0 | 0 | 0 |
| on bricks -0.5 | 65, 222 | board 285/1/0; brick 1 286/0/0; brick 2 286/0/0 | board 2; brick 1 0; brick 2 0 | 0 | 0 |
| quarter +0.0 | 70, 165 | board 224/0/0 | board 0 | 0 | 0 |
| quarter +0.5 | 70, 165 | board 224/0/0 | board 0 | 0 | 0 |
| quarter -0.5 | 70, 165 | board 224/0/0 | board 0 | 0 | 0 |

| run | KL1: worst pinned point's travel past its support, along; across the normal (mm, step) | travel (mm) | pinned steps over | KL4: fastest piece from touch (m/s) | belt (m/s) | fastest before touch (m/s) |
|---|---|---|---|---|---|---|
| board +0.0 | 0.0000; 0.0000 (t70) | 0.0000 | 0 of 224 | 0.0000 | 0.0000 | 0.0004 |
| board +0.5 | 0.0000; 0.0000 (t70) | 0.0000 | 0 of 224 | 0.0000 | 0.0000 | 0.0004 |
| board -0.5 | 0.0000; 0.0000 (t70) | 0.0000 | 224 of 224 | 0.0000 | 0.0000 | 0.0004 |
| bricks fixed +0.0 | never pinned | |  | 0.0000 | 0.0000 | 0.0000 |
| bricks fixed +0.5 | never pinned | |  | 0.0000 | 0.0000 | 0.0000 |
| bricks fixed -0.5 | never pinned | |  | 0.0000 | 0.0000 | 0.0000 |
| eighth +0.0 | 0.0000; 0.0001 (t70) | 0.0001 | 224 of 224 | 0.0000 | 0.0000 | 0.0001 |
| eighth +0.5 | 0.0000; 0.0001 (t70) | 0.0001 | 224 of 224 | 0.0000 | 0.0000 | 0.0001 |
| eighth -0.5 | 0.0000; 0.0001 (t70) | 0.0001 | 224 of 224 | 0.0000 | 0.0000 | 0.0001 |
| fixed +0.0 | never pinned | |  | 0.0000 | 0.0000 | 0.0000 |
| fixed +0.5 | never pinned | |  | 0.0000 | 0.0000 | 0.0000 |
| fixed -0.5 | never pinned | |  | 0.0000 | 0.0000 | 0.0000 |
| half +0.0 | 0.0000; 0.0000 (t70) | 0.0000 | 0 of 224 | 0.0000 | 0.0000 | 0.0000 |
| half +0.5 | 0.0000; 0.0000 (t70) | 0.0000 | 224 of 224 | 0.0000 | 0.0000 | 0.0000 |
| half -0.5 | 0.0000; 0.0000 (t70) | 0.0000 | 0 of 224 | 0.0000 | 0.0000 | 0.0000 |
| on bricks +0.0 | 0.0000; 0.0002 (t180) | 0.0002 | 857 of 857 | 0.2678 | 0.0000 | 1.2552 |
| on bricks +0.5 | 0.0001; 0.0002 (t179) | 0.0002 | 857 of 857 | 0.2702 | 0.0000 | 1.2559 |
| on bricks -0.5 | 0.0000; 0.0005 (t180) | 0.0005 | 857 of 857 | 0.2679 | 0.0000 | 1.2558 |
| quarter +0.0 | 0.0000; 0.0002 (t70) | 0.0002 | 224 of 224 | 0.0000 | 0.0000 | 0.0000 |
| quarter +0.5 | 0.0000; 0.0002 (t70) | 0.0002 | 224 of 224 | 0.0000 | 0.0000 | 0.0000 |
| quarter -0.5 | 0.0000; 0.0002 (t70) | 0.0002 | 224 of 224 | 0.0000 | 0.0000 | 0.0000 |

| run | parked height (mm over rest) | jitter (sd; largest step, mm) | parked pitch (deg) | sd (deg) | parked roll (deg) | KL5: kicks at changes after release (N s) | the flipping piece's own step there (N s) | largest parked kick (N s) |
|---|---|---|---|---|---|---|---|---|
| board +0.0 | 0.622 | 0.0050; 0.0028 | 0.3053 | 0.00463 | 0.0282 | no change | - | 0.5 |
| board +0.5 | 0.621 | 0.0050; 0.0028 | 0.3053 | 0.00463 | 0.0281 | no change | - | 0.5 |
| board -0.5 | 0.623 | 0.0050; 0.0028 | 0.3053 | 0.00463 | 0.0282 | no change | - | 0.5 |
| bricks fixed +0.0 | 60.590 | 0.0113; 0.0225 | 0.3086 | 0.00409 | 2.2333 | no change | - | 5.9 |
| bricks fixed +0.5 | 60.584 | 0.0010; 0.0005 | 0.3073 | 0.00408 | 2.2340 | no change | - | 0.1 |
| bricks fixed -0.5 | 60.245 | 0.0008; 0.0005 | 0.3090 | 0.00406 | 2.2468 | no change | - | 0.1 |
| eighth +0.0 | 0.621 | 0.0050; 0.0028 | 0.3053 | 0.00463 | 0.0281 | no change | - | 0.5 |
| eighth +0.5 | 0.621 | 0.0050; 0.0028 | 0.3053 | 0.00463 | 0.0281 | no change | - | 0.5 |
| eighth -0.5 | 0.622 | 0.0050; 0.0028 | 0.3053 | 0.00463 | 0.0282 | no change | - | 0.5 |
| fixed +0.0 | 0.622 | 0.0050; 0.0028 | 0.3053 | 0.00463 | 0.0282 | no change | - | 0.5 |
| fixed +0.5 | 0.621 | 0.0050; 0.0028 | 0.3053 | 0.00463 | 0.0282 | no change | - | 0.5 |
| fixed -0.5 | 0.623 | 0.0050; 0.0028 | 0.3053 | 0.00463 | 0.0282 | no change | - | 0.5 |
| half +0.0 | 0.622 | 0.0050; 0.0028 | 0.3053 | 0.00463 | 0.0282 | no change | - | 0.5 |
| half +0.5 | 0.621 | 0.0050; 0.0028 | 0.3053 | 0.00463 | 0.0281 | no change | - | 0.5 |
| half -0.5 | 0.623 | 0.0050; 0.0028 | 0.3053 | 0.00463 | 0.0282 | no change | - | 0.5 |
| on bricks +0.0 | 69.827 | 0.0043; 0.0105 | 0.2982 | 0.00487 | 2.5495 | no change | - | 4.3 |
| on bricks +0.5 | 69.815 | 0.0010; 0.0008 | 0.2964 | 0.00485 | 2.5496 | no change | - | 0.2 |
| on bricks -0.5 | 69.849 | 0.0050; 0.0112 | 0.2997 | 0.00487 | 2.5495 | no change | - | 1.8 |
| quarter +0.0 | 0.622 | 0.0050; 0.0028 | 0.3053 | 0.00463 | 0.0282 | no change | - | 0.5 |
| quarter +0.5 | 0.621 | 0.0050; 0.0028 | 0.3053 | 0.00463 | 0.0281 | no change | - | 0.5 |
| quarter -0.5 | 0.623 | 0.0050; 0.0028 | 0.3053 | 0.00463 | 0.0282 | no change | - | 0.5 |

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

## Fixture 2 (chunk_table.py)

| run | first touch (tick) | verdict steps from touch (pinned/freed/neither) | changes: tick, from-to, tilt (deg), KL5 kick (N s), the chunk's own step (N s) | KL1: worst pinned point along; across (mm), travel (mm), steps over | fastest (m/s) at tick, belt then | largest hull kick from touch (N s, tick) | end: verdict, tilt (deg), centre height (m) |
|---|---|---|---|---|---|---|---|
| chunk +0.0 | 96 | 216/0/232 | t140 --P 90 18 0; t356 P-- 90 2168 2196 | 0.0000; 0.0000 (t140), 0.0000, 216 of 216 | 1.789 at t129, belt 0.590 (line 1.840) | 7707, t525 | -, 90.0, 0.129 |
| chunk +0.5 | 96 | 215/0/233 | t140 --P 90 18 0; t355 P-- 90 2767 0 | 0.0000; 0.0000 (t140), 0.0000, 215 of 215 | 1.788 at t129, belt 0.590 (line 1.840) | 7547, t526 | -, 90.0, 0.129 |
| chunk -0.5 | 96 | 217/0/231 | t140 --P 90 18 0; t357 P-- 90 2580 0 | 0.0000; 0.0000 (t140), 0.0000, 217 of 217 | 1.778 at t129, belt 0.590 (line 1.840) | 7612, t526 | -, 90.0, 0.129 |
| chunk fixed +0.0 | 137 | 0/0/407 | none | never pinned on a support | 0.000 at t137, belt 0.646 (line 1.896) | 7760, t526 | -, 0.0, 0.130 |
| chunk fixed +0.5 | 137 | 0/0/407 | none | never pinned on a support | 0.000 at t137, belt 0.646 (line 1.896) | 7634, t526 | -, 0.0, 0.130 |
| chunk fixed -0.5 | 137 | 0/0/407 | none | never pinned on a support | 0.000 at t137, belt 0.646 (line 1.896) | 7763, t522 | -, 0.0, 0.130 |

## Fixtures 1 and 2 with a term restored alone

| arm | the stack, +0.0: verdicts from touch; parked height (mm), roll (deg) | the chunk's kick at the pin; the step after (N s, three starts) |
|---|---|---|
| (a), merged tree | board 286/0/0; 72.119, 2.5614 | 292, 296, 292; 369, 430, 449 |
| the lens round | board 285/1/0; 69.827, 2.5495 | 18, 18, 18; 22, 23, 22 |
| the old clamp | board 286/0/0; 70.408, 2.5686 | 292, 296, 292; 369, 430, 449 |
| the piece's own reading | board 286/0/0; 72.403, 2.5707 | 18, 18, 18; 23, 23, 22 |
| the order by height | the lens round's, to the step | the lens round's, to the step |

(a)'s push into a body was read on the heap alone.
