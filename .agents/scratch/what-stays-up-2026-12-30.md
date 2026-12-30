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
| Cracked through (119.2) | 3.8 | 1.35 | **14.5 t** | 1.14 | **11.1 t** | **16.6 t** | **16.6 t** |

Every answer in bold names the same blocks by both schedules. One cell did not agree: the end wall gone at 0.042 / 0.077 (section 6, point 4).

**Is "weak both ways" a mortar?** As asked (columns 2 and 3: slide a quarter of the pull, today's proportion), no. In both sources read the slide is at or above the pull; today's row has it the other way round.

- READ, EN 1996-1-1:2005 (Table 3.4; the NOTE to 3.6.3): clay brick in M1 to M2 mortar, slide under no load 0.10 MPa, pull across the bed joints 0.10. Characteristic values for new work.
- READ, Almesfer, Dizhur, Lumantarna and Ingham 2014 (Bull. NZ Soc. Earthquake Eng. 47(2)): 98 brick buildings of 1881 to the 1940s in lime mortar, means. Pull 0.031 times the mortar's crushing strength; slide 0.055 times it, on triplets in the laboratory. Slide tested in the wall ran higher and scattered: the authors call the triplet figures potentially too low and propose 0.1 MPa for mortar that crushes under 1 MPa, 0.3 for 1 to 2. A fifth of 357 samples crush at 1.0 MPa or under, half under 2 (READ off its figure 14).

**A row a village house of 1900 to 1940 could have**: the second source's two relations at one crushing strength, columns 5 and 6. That such a house is like New Zealand's town buildings is ASSUMED. #413's lime row lies in that source's band for slide tested in the wall.

**For the owner** (`after-the-tank.png`: today against the measured row at 1.0 MPa).

- A corner clipped brings nothing down in any column (the weakest bears 1.8 times its weight), nor does the corner as today's game takes it (8.3 t).
- Today's mortar holds a gable over nothing: 2.7 times its weight over a missing end wall, 3.8 over a cross wall driven away. Only the two stacks come down, their feet taken (10.5 t, every column).
- In the measured row at 1.0 MPa the house does what the eye expects. End wall gone: its gable follows, 11.2 t, the roof stays. Driven through side to side: the cross gable, the rest of the cross wall and the blocks over both holes, 18.3 t.
- What hangs a gable over a gap is the slide: at 0.10 MPa or more it hangs at either pull asked. The end wall's gable gives way between 0.90 and 0.95 times its weight at 1.0 MPa and between 1.05 and 1.10 at 1.4, so it falls by itself under about 1.2 MPa (DERIVED): inside the source's range, and Yan's to choose.
- The cracked house loses 11 to 17 t in four columns: the gable over the corner, a chimney top, roof boards (`mortars.png`).

Today's check at the same states brings down 62 t driven through side to side and 49 t cracked through in the game's mortar, where the question holds both at 3.8 times their weight.

## 4. Cost

Counted, not timed (`cost.py`); milliseconds at the design's 2 M operations a ms (its section 7, DERIVED there).

| | Unknowns | One step | Steps to an answer |
|---|---|---|---|
| Today's pass between parts | 1,002 | 1.8 M, 0.9 ms | 1 to 3 passes |
| The question among every block, a new factor each step | 2,976; 16,013 bounded forces | 12 M, 6 ms | from the last answer: median 15 to 25, most 69 (2 of 388 not within 600) |
| The question between rigid parts (the cut today's field makes) | 1,002; 11,124 | 2.4 M, 1.2 ms | from nothing: median 17 to 25, most 48 |

- **Among every block it does not fit**: one house is answered in 0.5 to 0.8 s at a step a tick, but five houses cost 15 ms a core against a mean bar of 18.75 ms for everything. One factor kept (0.6 ms a step) takes 5 to 685 steps by state.
- **Between rigid parts it fits**: five houses at a step a tick cost 6 ms over two cores, and an answer takes 0.5 to 0.8 s, 1.5 s at most. It is exact where it says "must move" and no proof where it says "holds": a part cannot break inside. In the game's mortar it named the same blocks as the question among every block at all 199 recorded states, 14 moments and the cases of play. In the weak columns it names what comes down whole (the stacks; the cross gable, within 0.2 t) and holds both falls that need a part to break: the gable over a missing end wall and the cracked house.

Untried: splitting into its blocks only the part asked hardest.

## 5. The approved design

- **Section 1, Carry's row.** "`spent`, worst joint first, one stage a tick" becomes *the parts that must move are let go, `spent` on every bond they held, and the rest is asked again*. "In balance" now means: forces exist, each within what its joint bears.
- **Section 4, Carry.** "Among joints over their strength, one opens only if no worse one shares a part with it" goes. New Resolution: the edges of the friction pyramid; the acceleration that counts as none.
- **Section 6, landing 1** becomes *Carry asks, between rigid parts, whether the joints can hold them, and hears held forces*. "Gable and roof over a lost corner come down in a second or two" and "absurd, nothing above the lost corner comes down" go: a corner gone brings nothing down in any mortar asked.
- **Section 6, landing 4.** "A lost corner costs the gable, the roof to the next gable, half a ton of ceiling" holds only for a house cracked through as well, in a weak mortar.
- **The mortar's row** is a decision the design does not hold. Today's keeps every gable up; the measured row at about 1 MPa gives the falls the eye expects, and needs Carry to see inside a part.
- **Section 7.** Carry's "0.6 to 1.2 ms" becomes 1.2 ms a step, 17 to 48 steps a changed house.
- **Code** (READ, nothing built): the trial's branch does not land. Carry's verdicts on springs go (lift, tip, slip, crack); `bondsolve::Patch`'s rim reading, `loose_groups` and the solver form of `src/debris/crumble/stop.rs` stay.

## 6. Least sure

1. **The measured row's slide** is the laboratory's. At the authors' own figure for slide in the wall (0.1 MPa) the end wall's gable would hang (DERIVED from the columns asked, not run).
2. **The cracked house is the trial's making**: no drive under the new question has made such a state. Friction is kind there: a joint given as cracked holds on any squeeze, so its tons are a floor.
3. **The box** is the sheet's, 2.3 m high; the turret roof is nearer 2.9 m (DERIVED from the collision model). *Clipped* is one cut of many.
4. **Within about 5 % of a limit the answer hangs on the acceleration that counts as none**, 1e-6 of g here. Just under a limit three schedules leave the gable's blocks 1e-7 to 8e-6 of g; 5 % more weight moves them at 0.03 to 0.05. At 0.042 / 0.077 one schedule let a block go at 1.09e-6 and the gable followed; the other held. A Resolution number between the bands (1e-4, ASSUMED) settles it.
5. **What is let go** no longer weighs on what stands; in the game its press returns through contact. **Milliseconds** rest on the design's rate, not a timed run.

**What proves me wrong:** a reference with every block a live body that, under own weight alone, brings down a gable the question holds or holds one it lets go.
