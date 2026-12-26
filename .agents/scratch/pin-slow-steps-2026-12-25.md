# Slow server steps with the pin removed: cause (2026-12-25, #463)

Subject: server time on loose rubble, game state only. Code: `b73468fc3`. Data: the hosted runs `pin-repair-b73468fc3`,
nine hall starts and six shuttle starts, three arms each, always written shipped / nopin / repair. "Slow" = over 31.25 ms.
**M** measured from `server.log`, **D** derived from it, **R** read in code or an earlier report.

## Answer
The extra slow steps are one stage, `bound`: the contact law pricing what a standing wall can return to loose pieces lying
on it. It is not the solver, and that code never asks whether a piece is pinned (R, `construction/breakage/bounded.rs`).
In both drives hall slabs came to rest on a wall that stayed up. The evidence points to how those two drives went, not to
the removal; six shuttle starts cannot exclude that the removal makes such heaps somewhat more frequent.

## 1. What the slow steps are made of
| run | slow steps (M) | still slow without `bound` (D) | mean slow step, ms (M) | `bound` in it, ms (M) | physics step in it, ms (M) |
|---|---|---|---|---|---|
| shuttle@2 | 66 / 127 / 143 | 6 / 6 / 4 | 37.9 / 38.6 / 39.0 | 17.4 / 24.2 / 23.2 | 7.4 / 7.1 / 7.8 |
| hall@-0.002 | 8 / 34 / 55 | 6 / 2 / 4 | 49.2 / 40.6 / 41.3 | 12.8 / 22.3 / 23.3 | 9.4 / 7.2 / 7.4 |
| all 6 shuttles | 94 / 214 / 183 | 27 / 68 / 23 | | | |
| all 9 halls | 36 / 53 / 70 | 19 / 9 / 13 | | | |

- By start (M). Shuttle 0 to 5: shipped 4 9 66 1 8 6, nopin 0 2 127 6 51 28, repair 3 4 143 16 11 6. Hall -0.004 to
  0.004: shipped 5 7 8 0 0 3 10 3 0, nopin 0 1 34 0 0 8 5 5 0, repair 1 2 55 0 0 0 10 2 0 (median 3 / 1 / 1).
- Without those two starts: shuttle 28 / 87 / 40, hall 28 / 19 / 15 (D). In those 39 runs the largest part of the 217 slow
  steps is `structure` 77 times, `crumble` 58, `bound` 47, the physics step 23, a phase waiting on the machine 12 (D).
  Press and belt contact never lead; sending runs outside the step.
- shuttle@2, when (M): to step 519 (the buildings first break) 65 / 11 / 35; to step 1000 1 / 28 / 2; after it 0 / 88 / 106,
  each time a tank is back at the hall and wakes the heap.
- hall@-0.002, when (M): all arms from step 566, as the hall comes down; shipped to 573, nopin to 587 and again 699 to 715,
  repair to 633 and again 672 to 690. In `shipped` a 228-chunk section left as one piece, so less wall was left to price
  (D). That kind of fall (509 colliders rehomed in one step) is in shipped -0.003, -0.002, 0.001 and repair 0.002 (M).

## 2. An event both arms have, or pieces the pin used to hold?
- `bound` follows the loose pieces' contact points on standing walls: r 0.92 to 0.97 in five of the six runs, 0.80 in the
  hall's `shipped` (M). The slow steps it fills have 226 to 1,157 such points and 103 to 374 priced units (M). The pieces
  awake in just those seconds are the hall's four-chunk slabs and one of 8 to 12 chunks (shuttle, r 0.85 to 0.99, M).
- `shipped` makes the same heap: shuttle@0 had 262 steps with 500 or more points, against 282 in shuttle@2 `repair` (M).
  They took 15 ms a step, on a faster processor (Intel, not AMD) and at 23 against 43 us of CPU a point (M).
- Wall points do not follow the arm: a step's mean is 38 / 45 / 44 in the hall and 53 / 44 / 40 in the shuttle; `repair` is
  above `shipped` in 4 of 9 and 2 of 6 starts (M). `bound` is higher in 5 of 9 and 4 of 6 (M; sign-flip p 0.6 each, D).
- Still open: starts with a step of 500 or more points after step 1000 are 1 / 3 / 3 of 6 (M); chance alone gives `repair`
  that lead or more about 1 time in 4 (D).
- The pin held few: mean 5.3 of 30 awake in the shuttle, 1.1 of 9 in the hall. Without it fewer are awake: 30.4 / 26.9 /
  21.4 and 9.0 / 8.5 / 8.2 (M).
- At equal awake counts, repair less shipped of the same start (D): solver +167 us in the shuttle (higher in 6 of 6), +48 us
  in the hall (7 of 9); track contact -431 and -443 us (lower in all 15). Over whole runs, everything but `bound` is cheaper
  by 713 us a step in the shuttle (5 of 6) and 222 us in the hall (7 of 9) (D).

## 3. The shared runner
- Not the cause (M): steal is 0 in both drives; the host probe reads 229 us in shuttle@2 `repair`'s slow seconds and 228 in
  the rest; small phases that cannot depend on rubble do not slow; `nopin` on the same machine agrees with `repair`.
- It moves the count: the same pricing (356 units, 46 to 48 ms of CPU) took 13.7, 31.2 and 47.8 ms within ten steps, by how
  many workers ran it (M). With two workers always, shuttle@2 would read 24 / 145 / 129 (D).
- These are dev builds, the game at opt-level 1 and Avian at 3 (R, `Cargo.toml`), which inflates `bound` and not the solver.
  A point costs 43 and 69 us of CPU in the two `repair` runs (M); a release build read 3.5 to 11.6 us (D from
  `capacity-rerun-2026-12-02.md`: other processor, walls and law version). Most of these steps may fit the budget there.

## 4. What the removal does cost, and the simplest answers
- **Landings.** A piece no longer held takes small blows under the belts, and each runs the breaking law (`debris/crumble.rs`).
  `crumble` averages 118 / 496 / 308 us a step in the shuttle; 5 of 6 `nopin` and 3 of 6 `repair` starts are above the highest
  `shipped` one (M). It adds no slow steps to `repair`: it leads 11 / 33 / 9 of them (M). Nearly every landing holds at the
  first pass (6,471 passes for 6,415 landings, shuttle@4 `repair`, M). Simplest: a cheap test, before the solve, that no
  joint can be reached.
- **Wall pricing**, in every arm: every unit is priced afresh each step (R), though the wall was re-solved in only 19 of
  shuttle@2 `repair`'s 106 late slow steps (M). Simplest: keep a unit's price while the wall's state, the pressed cells and
  the push are the same. How often a push repeats exactly is not measured.

## What would settle it
`shipped` and `repair` on a release build at 12 or more shuttle starts: steps after 1000 with 500 or more wall points, and
slow steps with and without `bound`. Decision taken here: the removal need not wait for it.
