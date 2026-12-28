# Step 0 of the heap design: the pours, folded from hosted logs (2026-12-28)

Rubble in the game, game state only. For `heap-design-2026-12-27.md`, "Order of work", step 0 (#431).

## Verdict

**Go on with the pour as step 1 on the server; the fallback is not needed for the drops under a track.** Two of the three lines hold.
The third is crossed: **the tank that breaches a house stands with its hull 36 to 47 cm deep in the brick**, in all six starts. So the
hull's bounded pressure comes before step 2, and step 1 confirms it, as the design says. Two holes to close before step 1 is written:
the law does not say what happens to a chunk crushed **on a tank's deck**, nor that a tank takes room.

A pass on line 1 is weaker than it looks: the recorded pieces did not feel the brick (see "What the log cannot tell").

## The three lines

Lays, volumes and poses are MEASURED (24 hosted starts, 956 crushes, 168 m3). Everything about brick is DERIVED from them by the law.
The lines themselves are the design's GUESSES.

| | House heap, 3 passes | Hall ram, 20 km/h | Two-tank shuttle, 150 s |
|---|---|---|---|
| Starts; crushes; volume | 12; 254; 45.6 m3 | 6; 141; 24.1 m3 | 6; 561; 98.8 m3 |
| **1.** Crushed volume still dropping the track 15 cm or more (line: a third) | **0.01** | **0.01** | **0.00** |
| the same by start | 0 to 0.08 | 0 to 0.05 | 0 to 0.02 |
| the same with today's rule | 0.26 | 0.34 | 0.06 |
| of the volume crushed under a track: poured / today | 0.01 / 0.39 | 0.02 / 0.76 | 0.03 / 0.54 |
| mean drop under a track: poured / today, cm | 2.9 / 11.1 | 4.8 / 19.1 | 3.4 / 14.7 |
| **2.** Mean brick in the lanes after the first crossing, cm (line: 5) | **18.1** | **18.5** | **18.0** |
| over the whole stretch, gaps included, cm | 13.0 | 6.9 | 11.1 |
| **3.** Hull over 11 cm deep for over 0.5 s, starts | 0 of 12 | 0 of 6 | **6 of 6** |
| hull: deepest; longest time | 3 cm; 0 s | 0 cm; 0 s | **47 cm; 21.5 s** |
| End wheels the same, starts | **11 of 12** | 0 of 6 | **6 of 6** |
| end wheels: deepest; longest time | 28 cm; 1.3 s | 30 cm; 0.5 s | 51 cm; 13.0 s |

- **Line 1: not crossed**, in no scene and no start. The page's own drop (no wheel) says the same: 0.01, 0.00, 0.00.
- **Line 2: not crossed.** 28 of 29 first crossings left over 5 cm; the other left 2.9 cm, on six nodes.
- **Line 3: crossed.** With the hull lifted by the brick under its soles (DERIVED, no pitch), the end wheels in the house heap drop to 1 of
  12 starts, but the hull in the shuttle stays at 6 of 6: 22 to 31 cm deep, 2.6 to 11.8 s. It is the breaching tank each time (the
  T-34-85 in four starts, the Tiger in two): the wall comes down at its nose, and it stands there again at every turn.

## Where the lines are ill-posed (not moved)

1. **"The crushed volume"** counts what no track drops off. In the shuttle 88 % is crushed under no track, so the line could not be crossed
   there. It should have asked for the share of the volume crushed **under a track**: 0.01, 0.02, 0.03.
2. **"In the lanes"** names no length. I took the nodes where loose rubble stood when the belt reached them; the whole stretch is above.
3. **"Hull or end wheels"** joins two things: a belt runs round the end wheels, the hull has nothing. The hull alone decides here.

## What the crushed chunks lay on

| Share of crushed volume | Heap | Ram | Shuttle |
|---|---|---|---|
| on the ground | 0.82 | 0.67 | 0.41 |
| on another piece | 0.18 | 0.21 | 0.32 |
| on standing matter / no contact felt in the last step | 0 / 0.01 | 0.05 / 0.04 | 0.05 / 0.05 |
| on a tank's hull (counted by place, lying on a tank) | 0 | 0.02 (0.04) | 0.18 (0.19) |
| half or more of it where earlier brick would stand (cuts across the rows above) | 0.57 | 0.34 | 0.36 |

- **The design's weak spot hardly occurs under a track.** Chunks with their underside over 10 cm up are 2 %, 0 and 0 % of the volume
  crushed under one. These heaps are low: in the one start I looked at, the highest loose single chunk lay 0.4 m up; the page's was 1.5 m.
- **A chunk crushed on a deck** pours to the ground through the tank. In the shuttle it raised the brick by 17 cm (median), 39 at most, in one tick,
  so "no crush throws a tank" does not hold there. Without those pours the hull is still too deep in 6 of 6 starts (up to 15.8 s).

## What the log cannot tell

- **The recorded tank did not ride the brick, and the pieces did not lie on it.** A chunk where brick already stood reads too small a drop.
  - Only the crushes with no earlier brick over them (0.38, 0.66, 0.54 of the volume) are free of this: 0.02, 0.01, 0.00 drop 15 cm.
  - Bound, every such chunk lifted onto the brick: 0.13, 0.13, 0.07 of all volume, but **0.20, 0.29, 0.55 of the volume under a track**
    (today's rule at those lays: 0.52, 0.77, 0.84). Only step 1 can say where between the two the game lands.
- It cannot tell jolts, sinking, grip, whether the tank still crosses, or which chunks would break at all once brick carries it.

## What I would measure first in step 1

The shuttle's house breach, not the heap crossing: hull depth and time in the brick with the tank riding it, and the rise of the brick
under a sole in one tick beside the hull's upward peak. Then line 1's drop under a track, where the bound leaves it open.
To decide before that: a crushed chunk could stay a body until it lies on ground or fill, whatever carries it. That is the design's
fallback, worded for decks and stacks alike and with no rule for one kind of object. A suggestion, not tested.

## How

- Probe: local branch `park/heap-pours` (log only, on by `HEAP_LOG`; one headless scene). Plan, fold, tests, results:
  `tmp/orchestrator/heap-pours/` (`plan.txt`, `fold.py`, `test_fold.py`, `judge.py`, `sum.py`). `try/heap-pours` is deleted.
- Starts were fixed before any run: 12, 6 and 6, since this week's heaps spread widely between starts. Starts 0 to 2 alone read the same.
- The fold's cases hold: exactly `k·V` of room added, none above the chunk's top, no side over the slope, any order of entries one surface.
  A lone flat chunk leaves 16.7 cm, a 0.5 m one 25.8 (design: 17 and 26). Hull volumes match the game's within 0.2 %.
- After a scout and before the full run I corrected my own measure: chunks on a deck no longer count as under a track. I also added the
  lifted bound and the page's drop then. All three are dated in `plan.txt`.
- Slip: two local folds ran for about two minutes while `HOLD` stood. The shuttle was then folded on a hosted machine.
