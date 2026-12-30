# What stays up: a fresh look at the support check

31 December 2026. Game state only: blocks, joints, tons. Scripts, tables, pictures: `tmp/orchestrator/breaking/fresh/`. Numbers are MEASURED by those scripts on the town house (503 blocks, 1,647 joints) unless labelled.

## 1. What goes wrong

In the trial's corner-a drive the roof's last rafter rests on the north gable, 14 m from the corner the tank took (`cause.png`). The check read its press as 4,647 N untouched, 2,003 N thirteen ticks after its first opening and a pull of 358 N at fifteen: 0.03 % of the weight standing. A face lifts at any pull past 1.4 mN (DERIVED from `IDLE`, READ) and never bears again. The pull was the springs' own: the check had opened the south gable's seams one by one, which hung that gable on the roof and tipped the roof like a beam. At that state forces exist, each within what its joint bears, that hold all 133.5 t with this face pressing.

Three faults: springs pick one set of forces among many; an opened face is gone for good; a joint over its strength hands on its whole load. So one state gives 10, 87 or 33 t by the order of opening (`ways.py`).

## 2. The question

**Can the joints, each within what it bears, hold the blocks?** Blocks take the motion nearest free fall that the bounds allow. What must move is let go, its bonds spent, and the rest is asked again until nothing must move. No stiffness enters. Set aside: ties only (blind to a gable hung by one joint); weight handed down by a rule (blind to arching); every block a live body (the solver squeezes, #413); a spent bond bearing on as a dry face within the same answer (friction on any squeeze then holds what the whole bond could not: two chimney stacks with their feet gone, 10.5 t, stood).

Checked by hand, two step schedules that share no step giving the same digits (`selfcheck.py`): a wall 12 m by 3.2 m hung between smooth ledges comes down at 1.137 times its weight, and beam bending says 1.137. Held at one end, 1.651, because two joints share (the first is at its strength at 1.133). Bonded at both ends it comes down at 1.404, where by hand its end joints slide. The north gable with the wall under it gone (`gable.py`) moves a first block at 2.70 times its weight; beam bending by hand allows 2.9 to 3.6, and springs have a first joint at its strength at 1.05.

## 3. What the mortar changes

Own weight alone, after what a tank does. **The tank's box** is 3.5 m wide and 2.3 m high (READ: `inertia_extents` of the wider tank's sheet, the only width and height a sheet states), level with the ground, straight on; a block more than half inside goes (`cuts.png`). *Clipped*: the box at 45°, its middle line through the corner, 3.9 t. *End to end*: through both gable walls along the middle, 16.7 t, the feet of both chimney stacks among them. *Side to side*: through both long walls along the middle, where the cross wall stands, 18.8 t. *Cracked through*: the trial's corner drive 34 ticks after its first far opening, 890 of 1,593 bonds whole (a state of the game's mortar, ASSUMED in another).

A column: pull across a joint / slide along it, MPa. A cell: tons that come down, or else the multiple of its own weight at which a first block moves (±3 %).

| After (t standing) | Today 0.69 / 0.165 | 0.2 / 0.048 | 0.1 / 0.024 | EN 1996 0.10 / 0.10 | Measured at 1.4: 0.042 / 0.077 | Measured at 1.0: 0.03 / 0.055 | #413 lime 0.05 / 0.167 |
|---|---|---|---|---|---|---|---|
| Untouched (144.9) | 12.4 | 3.6 | 1.8 | 7.2 | 5.2 | 3.8 | 11.1 |
| Corner clipped (141.0) | 12.4 | 3.6 | 1.8 | 7.2 | 4.4 | 3.2 | 8.0 |
| End wall gone (130.3) | 2.7 | 1.2 | **11.2 t** | 1.28 | 1.05 to 1.10 | **11.2 t** | 1.35 |
| Driven through, end to end (128.2) | **10.5 t** | **10.5 t** | **10.5 t** | **10.5 t** | **10.5 t** | **10.5 t** | **10.5 t** |
| Driven through, side to side (126.2) | 3.8 | 1.35 | **18.3 t** | 1.28 | **18.3 t** | **18.3 t** | 1.35 |
| Cracked through (119.2) | 3.8 | 1.35 | **14.5 t** | 1.14 | **11.1 t** | **16.6 t** | 1.8 t, then 1.01 to 1.05 |

Every answer in bold names the same blocks by both schedules. Two cells hung on the acceleration that counts as none: the end wall gone at 0.042 / 0.077, and the cracked house in lime (section 6, point 4).

**Is "weak both ways" a mortar?** As asked (columns 2 and 3: slide a quarter of the pull, today's proportion), no. In both sources read the slide is at or above the pull; today's row has it the other way round.

- READ, EN 1996-1-1:2005 (Table 3.4; the NOTE to 3.6.3): clay brick in M1 to M2 mortar, slide under no load 0.10 MPa, pull across the bed joints 0.10. Characteristic values for new work.
- READ, Almesfer, Dizhur, Lumantarna and Ingham 2014 (Bull. NZ Soc. Earthquake Eng. 47(2)): 98 brick buildings of 1881 to the 1940s in lime mortar, means. Pull 0.031 times the mortar's crushing strength; slide 0.055 times it, on triplets in the laboratory. Slide tested in the wall ran higher and scattered: the authors call the triplet figures potentially too low and propose 0.1 MPa for mortar that crushes under 1 MPa, 0.3 for 1 to 2. A fifth of 357 samples crush at 1.0 MPa or under, half under 2 (READ off its figure 14).

**A row a village house of 1900 to 1940 could have**: the second source's two relations at one crushing strength, columns 5 and 6. That such a house is like New Zealand's town buildings is ASSUMED. #413's lime row lies in that source's band for slide tested in the wall.

**For the owner** (`after-the-tank.png`: today against the measured row at 1.0 MPa).

- A corner clipped brings nothing down in any column (the weakest bears 1.8 times its weight), nor does the corner as today's game takes it (8.3 t).
- Today's mortar holds a gable over nothing: 2.7 times its weight over a missing end wall, 3.8 over a cross wall driven away. Only the two stacks come down, their feet taken (10.5 t, every column).
- In the measured row at 1.0 MPa the house does what the eye expects. End wall gone: its gable follows, 11.2 t, the roof stays. Driven through side to side: the cross gable, the rest of the cross wall and the blocks over both holes, 18.3 t.
- What hangs a gable over a gap is the slide: at 0.10 MPa or more it hangs at either pull asked. The end wall's gable gives way between 0.90 and 0.95 times its weight at 1.0 MPa and between 1.05 and 1.10 at 1.4, so it falls by itself under about 1.2 MPa (DERIVED): inside the source's range, and Yan's to choose.
- The cracked house loses 11 to 17 t in three columns: the gable over the corner, a chimney top, roof boards (`mortars.png`). In lime it loses 1.8 t.

Today's check at the same states brings down 62 t driven through side to side and 49 t cracked through in the game's mortar, where the question holds both at 3.8 times their weight.

## 4. Cost

Counted, not timed (`split.py`, `tally.py`): multiply-adds; ms at the design's 2 M a ms (DERIVED there). 203 states a mortar (4 cases of play, 81 of today's drives, 118 of the trial's), each asked from nothing. **A tick's share**: 6 ms, 12 M, the least today's check costs in the town house's worst tick (MEASURED in the design).

| Median, nine in ten under, most | Measured at 1.0 | Lime |
|---|---|---|
| Among every block (51, 46 steps; 2,976 unknowns at most) | 527 M (44 ticks), 626 M, 6.8 G | 490 M (41 ticks), 557 M, 1.5 G |
| Split (151, 116 steps; 2,592) | 195 M (16 ticks), 324 M, 13.4 G | 136 M (11 ticks), 282 M, 5.4 G |

On that share the split answers two changed houses a second (three in lime), the whole question 0.7 (0.8). A case of play: 434 M split, 1,121 M whole. The dearest state, the trial's house cracking through: 35 s of the share split, 18 s whole.

**The split.** Between rigid parts first (1,002 unknowns, 2.4 M a step; exact on "must move", no proof of "holds"). A part that must move is split into blocks and asked again before a block is let go. Where nothing moves, each part's inside is asked alone under its weight and the outer forces found, and parts not held inside are split. "Holds" then is proven: no block faster than 1.9e-5 of g at 372 states. Splitting only the worst part, as planned, took 14 rounds and 1,064 M to prove the clipped corner stands; all at once is the second and last attempt.

**The same blocks?** Measured row: at all 203 states, both falls the rigid cut misses among them (end wall gone 11.2 t, cracked through 16.6 t). Lime: not at the trial's ticks 650 and 651: 16.8 t against 1.8 t (15.0 t named differently; a solve never ended, 2,788 steps in all) and 9.6 t against 1.9 t (7.7 t; every solve ended). That house rests within 5 % of its limit, and blocks were let go while unsplit parts held their neighbours rigid: at 651 the first round let go 1 block, the whole question 23 (READ from the logs; cause not tested). The work stopped there, as ordered. Untried: each part's inside asked before any block is let go.

**The tank's press** (`lean.py`; measured row). The trial recorded where loose pieces pressed on standing blocks, how hard, and the share that held; not the tank's own touch on a standing block, and its pieces fell in today's mortar. That press, tick by tick, on the case of play after the weight's share (more tons; ticks with a press; largest):

| | Weight alone | Pieces the tank touches that tick | Every loose piece |
|---|---|---|---|
| Corner clipped | 0 | 0.2 t; 8; 109 kN | 84.2 t; 112; 430 kN (3.6 t of it before the trial's first far opening) |
| Side to side | 18.3 t | 25.6 t; 8; 320 kN | 55.6 t; 173; 322 kN |

The high end is the trial's fall landing on a weaker house, no forecast. What settles it: a drive in this mortar recording the tank's contacts with standing blocks.

## 5. The approved design

- **Section 1, Carry's row.** "`spent`, worst joint first, one stage a tick" becomes *the parts that must move are let go, `spent` on every bond they held, and the rest is asked again*. "In balance" now means: forces exist, each within what its joint bears.
- **Section 4, Carry.** "Among joints over their strength, one opens only if no worse one shares a part with it" goes. New Resolution: the edges of the friction pyramid; the acceleration that counts as none.
- **Section 6, landing 1** becomes *Carry asks, between rigid parts, whether the joints can hold them, and hears held forces*. "Gable and roof over a lost corner come down in a second or two" and "absurd, nothing above the lost corner comes down" go: a corner gone brings nothing down in any mortar asked.
- **Section 6, landing 4.** "A lost corner costs the gable, the roof to the next gable, half a ton of ceiling" holds only for a house cracked through as well, in a weak mortar.
- **The mortar's row** is a decision the design does not hold. Today's keeps every gable up; the measured row at about 1 MPa gives the falls the eye expects, and needs Carry to see inside a part.
- **Section 7.** Carry's "0.6 to 1.2 ms" becomes 1.2 ms a step, 17 to 48 steps a changed house between rigid parts; where a part may break inside, 140 to 530 M a changed house (section 4).
- **Code** (READ, nothing built): the trial's branch does not land. Carry's verdicts on springs go (lift, tip, slip, crack); `bondsolve::Patch`'s rim reading, `loose_groups` and the solver form of `src/debris/crumble/stop.rs` stay.

## 6. Least sure

1. **The measured row's slide** is the laboratory's. At the authors' own figure for slide in the wall (0.1 MPa) the end wall's gable would hang (DERIVED from the columns asked, not run).
2. **The cracked house is the trial's making**: no drive under the new question has made such a state. Friction is kind there: a joint given as cracked holds on any squeeze, so its tons are a floor.
3. **The box** is the sheet's, 2.3 m high; the turret roof is nearer 2.9 m (DERIVED from the collision model). *Clipped* is one cut of many.
4. **The acceleration that counts as none** is 1e-4 of g (Resolution; the table was made at 1e-6): five times over what ended solves leave on held blocks (up to 1.9e-5), fifty under the motion within 5 % past a limit (0.005 to 0.05). At 1e-6 the residue let a gable go at 0.042 / 0.077 and 14.8 t more in lime's cracked house, which bears 1.01 to 1.05 times its weight once 1.8 t are gone (one schedule; the rest holds by both). Columns 3 and 5 to 7 asked again: no other cell moved.
5. **What is let go** no longer weighs on what stands; in the game its press returns through contact (section 4, last table). **Milliseconds** rest on the design's rate.

**What proves me wrong:** a reference with every block a live body that, under own weight alone, brings down a gable the question holds or holds one it lets go.
