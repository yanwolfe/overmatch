# The post frame on trial: what it did, and the three causes

The game's buildings, game state only. A frame of pegged wooden posts with clay between them was shot at and driven through under the game's present laws, before a clay hut is built on it. It takes rounds believably and drives not. This page holds the evidence for whoever mends the law; it proposes nothing.

**Reading the numbers.** MEASURED numbers carry a run: **P** 52203859245 (the trials), **L** 52210490079 (the same drives with a ledger of every price; its results equal P's drive for drive), **Y** 52203902927 and 52212344109 (12 priced drives in the yard), **T** 52211025817 (timber cut at 3.2 m). DERIVED numbers say from what. A tick is 1/32 s. Code lines are those of commit `320edc9b0` (branch `park/post-frame`); the trials ran on an earlier base with the same building laws.

**The frame.** Two rows of six posts, *a* and *b*, 4.0 m apart. In each row, from the ground up: brick strip, sill, posts with clay between, plate. Six ties lie across both plates and carry a deck of boards. "The roof" here is deck and ties, 3,056 kg. The plate's underside is at 3.2 m (high) or 2.1 m (low). "Pieces" are the parts a member is cut into: a post is two in the high frame, one in the low.

## 1. The trials

Three lines each, 0, 0.05 and 0.1 m aside. Drives: the 57 t tank at 20 km/h (5.6 m/s) on flat ground; across was driven twice a line, straight through and braking from first contact. MEASURED, P.

| Trial | High | Low | Verdict |
|---|---|---|---|
| One 7.9 mm round at a post | Nothing leaves | Nothing leaves; one clay joint cracks on one line | Believable |
| One 88 mm HE at a panel | 1, 2, 2 of the row's 29 clay pieces go | 2, 2, 10 of 19 go | Believable, roof stands |
| Across the rows | Roof loose from both rows at tick 223, the tick of contact; meets the ground 57 to 89 ticks later, on one braked run never. 83 to 98 pieces at the end | Tick 223 or 224; ground 33 to 44 later. 60 to 79 pieces | Not believable |
| Down row b | Roof loose at 214 to 216, contact at 213 or 214; ground 70 to 144 later. 8 to 10 of row a's 12 post pieces stand at the end. 56 to 66 pieces | Loose at 217 or 218; ground 40 to 47 later. Row a stands whole on line 0, falls whole on the other two. 40 to 71 pieces | Not believable; low, absurd |

At rest no peg carries a thousandth of its pull (MEASURED, P). No post stops the tank. **To repeat one:** the instrument is `tmp/orchestrator/frame/try/why/` (a test file, two files of the law with a ledger added, a workflow), also local commit `486bc4994`, which no branch holds. Add `mod post_frame;` to `src/headless_test.rs`, then `POST_FRAME=frame_low cargo test --lib --features dev_ui,bitprobe -- --ignored --nocapture post_frame_across` (or `_along`, `_rounds`). Newer main has no `bitprobe`; the instrument has not been tried there.

## 2. The causes

What freed the roof in the 18 drives (MEASURED, L; the sorting is mine): **cause 1 alone in the 12 across; cause 1 chose the way and cause 3 paid for it in the 3 down a row of the high frame; cause 2 in 2 down a row of the low frame (lines 0.05 and 0.1); cause 3 alone in the last (low, line 0).** So "15 of 18" is true of the way chosen, and in three of those the way was not paid for by work done along it.

### Cause 1: a level push may turn wholly upward

**Where:** `src/construction/fracture/bound.rs`. `sides` (657) offers every direction square to the push along a face of a pressed piece, straight up included. `holding` (520) prices each; the StandIn at 577 lets the whole push turn (κ = 1). `give_along` (734) takes the way of least **force**.

**One drive: low, across, line 0, tick 223** (MEASURED, L):
1. The hull, at 5.62 m/s, presses eight pieces of row a: two each of three clay panels, and the two middle posts. The contact is level.
2. The ways it could go:

| Way | Holds, N | Takes, J | Would move |
|---|---|---|---|
| Straight on | 740,489 | 5,868 | the eight |
| **Up** | **383,324** | **2,104** | the eight, the clay above them, all of plate a, all ties, all boards |
| Along the row, either way | 609,898 and 702,562 | 168,696 and 161,394 | the row from there to its end |
| Three slanting ways | 538,654 to 635,358 | 99,438 to 172,396 | parts of the row |

3. Down is shut by the ground. Up holds least and wins.
4. What up's force is made of (DERIVED from the baked joints and the rows): 7 pegged joints of the ties on the **far** plate 70,470 N; 4 of the other posts under plate a 56,376; 3 at the foot of the two pressed posts 28,188; clay sliding past posts 53,881; clay off the sill 6,187; clay parting in itself 117,612. Together 332,714 N; the other 50,610 is the weight on those joints and its friction (the part moved weighs 48,864 N). No joint on that boundary faces the push, so the friction factor `1 / (1 - μ)` adds nothing: on a frame, up costs what it would cost to something lifting from below.
5. The contact returns 374.3 N s at 5.63 m/s, 2,107 J of **level** work (DERIVED). The account reaches 2,104 J inside this tick: the hull need only go 5.5 mm, 1 ms (DERIVED, work over force, over speed).
6. 4,981 kg come loose as one piece: roof, plate a, two posts, ten clay pieces. Both rows have lost the roof. Four posts and eight clay pieces of row a, and all of row b, still stand.
7. High, line 0, the same: up 670,584 N and 13,625 J beats straight on, 896,885 N and 6,453 J (MEASURED, L). It wins on force though it takes twice the work.

**A real frame there** (judgement, no source read): the push bends the posts it meets and shoves out the clay between. Posts snap, or their tenons shear out of sill and plate; the plate is dragged after them. A level push does not draw the pegs of the other four posts upward, nor those on the far plate. The roof stays on what is left and sags or racks over the gap.

### Cause 2: 47 joints of the far row open in one step

**Where:** `src/construction/fracture/parts.rs`. `advance` (1399) solves once a tick (StandIn: one support stage a tick, #430). `bonds` (1763) judges every joint face on that one solve, and a face that fails cracks whole (1789).

**One drive: low, down row b, line 0.05, tick 217** (MEASURED, L):
1. The hull presses the row's end post and one clay piece straight along the row: 663,837 N, 271,249 J. That is paid, and all of row b's posts and clay leave as one piece, 3,358 kg.
2. The roof with plate b, 3,167 kg, now hangs from row a alone. Its middle is 2.0 m from that row, plate b 4.0 m: 64 kN m (DERIVED).
3. That bending runs down row a through six kinds of joint, one below another. The row is 0.18 m deep, the strip 0.25, so none has a lever arm.

| From the top down | Joints | Load over strength, MEASURED | By hand, DERIVED |
|---|---|---|---|
| Tie on plate a, pegged | 7 | 30.0 | 30 |
| Plate on posts, pegged | 7 | 25.0 | 25 |
| Clay on sill | 10 | 143.6 to 144.2 | 155 |
| Posts on sill, pegged (beside the clay) | 7 | 4.4 | 3.6 |
| Sill on strip, mortar | 10 | 2.2 | 2.2 |
| Strip on ground, mortar | 6 | 1.1 | 1.2 |

4. All are over their strength in the same solve, in pull, under the load at rest and not a blow. All 47 open at once. The solve that would show the rest relieved, once the ties had let go, never comes.
5. Next tick the roof leaves at a price of 0 J. Row a stands with nothing joined: a piece takes its plate at tick 221 for 98 J, posts go at 222 and 232, the rest at 233 as one piece of 3,418 kg. Line 0.1 gives the same ratios at tick 216; the last of its row leaves at 270.

**A real frame there** (judgement): a roof held by one thin row does come down. The joint that is weakest for its load goes first, by these numbers the tie pegs; the roof then swings or drops, and what is under that joint carries only itself. It may be dragged along or left standing. It does not come apart down to the ground first.

### Cause 3: work done one way pays for another

**Where:** `bound.rs`, `taken` (272): the account is one number of joules a piece, whoever did the work and in whichever direction. Its comment states this as an accepted simplification. `src/construction/breakage/bounded.rs`, `settle` (761): a block leaves when its account reaches the cheapest way of **this** tick, "and on nothing else".

**One drive: high, down row b, line 0** (MEASURED, L):
1. Tick 213: the hull presses the end post. Sideways out of the row, 323,215 N and 1,607 J, beats up, 560,372 N and 1,638 J. The post goes.
2. Tick 214: it presses the first clay panel, which leaves by the way up: 171,709 N, 591 J.
3. Tick 216: a loose piece presses plate b and the next post. **All six of its pushes return 0.0 N s in this tick**, yet the account of those pieces stands at 113,597 J.
4. The ways now priced: up 516,992 N and **1,072 J**; four other pushes, priced upward too, 1,139 to 2,162 J; down 118,892 J. The account passes the cheapest a hundred times over, and the roof is loose.
5. The ledger does not name the direction of that work. But a block leaves as soon as its account reaches its cheapest way, and these stood at tick 215. So the work was done while every way open cost more, or by another body in tick 216 (DERIVED from the rule).
6. The yard's twin of this drive logs each step (MEASURED, Y, `frame-high-along-0.0`): a block of 8 pieces pressed straight on, 596,523 N and 324,214 J, its account 18,243, 29,445, 29,567, 29,620 J over ticks 619 to 622. At 623 a block of 6 is priced sideways, 700,826 N and 16,478 J; its account is 22,932, nothing is returned, it leaves. That log gives counts, not names of pieces.

**Alone, without κ: low, down row b, line 0, tick 217** (MEASURED, L). Four loose pieces press plate b straight up. Up costs 157,919 N and 846 J, which is 4 pegged post joints, 376 J, and 7 of the ties on the far plate, 470 J (DERIVED). The account holds 1,560 J. At the speeds those pieces had when the tick began, their upward pushes make 659 J (DERIVED); where the other 901 came from is not logged. This is the weakest of the three proofs.

**A real frame there** (judgement): pushing a post along its row racks the row and bruises its joints, and a bruised peg may hold less in pull. It does not do the work of drawing the plate off its pegs, or the ties off the far plate.

## 3. The logs

All under `tmp/orchestrator/frame/runs/` (not in git).
- **Cause 1:** `why-486bc4994/why-frame_low/across.log`, line 23, and `why-frame_high/across.log`, line 23. `WAY it could go` lists every way with its price, `->` marks the one that parted, `leave:` says what went.
- **Cause 2:** `why-486bc4994/why-frame_low/along.log`, lines 191 and 394: `ONE SUPPORT STEP opens`.
- **Cause 3:** `why-486bc4994/why-frame_high/along.log`, lines 57 and 257, and `why-frame_low/along.log`, line 55: `work done` against the price at `->`, and `returned Some(0.0)`. Step by step: `price2-db9f48546/price-along/frame-high-along-0.0/result.json`, `ticks[].hull.blocks` with `taken_j`, `work_j`, `returned_ns`.
- **Rounds and joints at rest:** `probe-a7688f13e/probe-frame_{high,low}/rounds.log`, `CRACK` and `at rest`. **Timber at 3.2 m:** `long-cbc4f3662/long/`.

## 4. Corrections to `houses-design-2026-12-28.md`, and the rows
- **Places.** x -25 and -50, z -50 slope by 0.59 and 0.60 m under a frame. Used: (-90, -70) high, (-75, -30) low, 0.025 and 0.035 m (DERIVED from the height map).
- **"Nothing changes in `src/`"**: one view file does, `construction/view/crumbs/matter.rs`. It refused a surface worn by two substances, and clay wears brick's. No law changed.
- **"19 joints"** mixes two sets. The 15 like joints of two pegs give the values below.

| Row | Paper | On the commit |
|---|---|---|
| `pegged` pull; opening work | 4.4e5 Pa; 3,100 J/m² | 4.35e5; 2,900, a low bound (table 2-1) |
| `pegged` slope, normal; shear | 1.3e9; 1.7e8 N/m³ | 1.31e9; 2.85e8 (table 2-5) |
| `pegged` shear; sliding work | 1.2e6 Pa; Unknown | 1.24e6; 17,800 J/m², a low bound (table 2-5, two joints) |
| `Clay` pull | 1.7e5 Pa | 1.75e5 |
| `clay_on_frame` | 1.0e4 Pa pull, 5 and 28 J/m² | the same, all three Unknown |

All were chosen before a trial ran. **Unknown still:** clay's pull on wood and both its works; clay's friction; every section of the frame (no survey of a farm building read). Clay's opening and sliding works are brick's, as StandIns.

## 5. What not to conclude
- **That the far row falls in a believable drive across.** Braked, the tank stops with its middle 1.0 to 1.6 m short of the frame's middle (MEASURED, P), its nose about at the far row, after pushing pieces into it. The rows stand closer than the tank is long, so "the other row stands" cannot be judged here. Nor does it fall untouched down a row, as I first reported: its joints open with nothing pressing it, but a loose piece takes its plate before it falls.
- **That the roof is thrown up, or what a turret does to a plate.** "Loose" means the joints are gone; the logs give no heights. The plate was always gone before a turret could meet it.
- **That another way would look right once up is closed.** In cause 1's drive the next to win is a slanting way at 538,654 N, not straight on. Nothing here tried it.
- **That the clay's hold is right because HE looks right.** The blast cracks all 10 or 11 clay joints along the far row's sill at once, at 16 to 17 times (low) and 33 to 37 times (high) a strength that is Unknown (MEASURED, P); no far panel leaves.
- **Anything about corners, slanting approaches, other speeds or tanks.** Every drive was square, at one speed, by one tank, meeting the same two middle posts across, on flat ground.
- **Causes in the yard.** Its 12 drives were priced, not sorted by cause: their log names no pieces. Worst tick 7.4 to 14.2 ms on a GitHub machine (MEASURED, Y), not the game's host.
- **That coarser timber helps.** Cut at 3.2 m the roof comes loose at tick 216, 217 or 223 (MEASURED, T). Down a row, row a then keeps 4 or 5 of 6 posts in all six drives; why was not looked into.
