# What stays up: a fresh look at the support check

31 December 2026. Game state only: blocks, joints, tons. Scripts and pictures: `tmp/orchestrator/breaking/fresh/`. Numbers are MEASURED by those scripts on the town house (503 blocks, 1,647 joints) unless labelled.

## 1. What goes wrong

In the trial's corner-a drive the roof's last rafter rests on the north gable, 14 m from the corner the tank took (`cause.png`). The check read its press as 4,647 N untouched, 2,003 N thirteen ticks after its first opening and a pull of 358 N at fifteen: 0.03 % of the weight standing. A face lifts at any pull past 1.4 mN (DERIVED from `IDLE`, READ) and never bears again. The pull was the springs' own: the check had opened the south gable's seams one by one, hanging that gable on the roof and tipping it like a beam. Forces exist at that state, each within what its joint bears, that hold all 133.5 t with this face pressing.

Three faults: springs pick one set of forces among many; an opened face is gone for good; a joint over its strength hands on its whole load. So one state gives 10, 87 or 33 t by the order of opening (`ways.py`).

## 2. The question

**Can the joints, each within what it bears, hold the blocks?** Blocks take the motion nearest free fall that the bounds allow. What must move is let go, its bonds spent, and the rest is asked again until nothing must move. No stiffness enters. Set aside: ties only (blind to a gable hung by one joint); weight handed down by a rule (blind to arching); every block a live body (the solver squeezes, #413); a spent bond bearing on as a dry face within the same answer (friction then holds what the whole bond could not: two chimney stacks, their feet gone, stood).

Checked by hand, by two step schedules that share no step (`selfcheck.py`): a wall 12 m by 3.2 m hung between smooth ledges comes down at 1.137 times its weight, as beam bending says; held at one end at 1.651, two joints sharing; bonded at both ends at 1.404, where by hand its end joints slide. The north gable with the wall under it gone (`gable.py`) moves a first block at 2.70 times its weight; beam bending by hand allows 2.9 to 3.6, and springs have a first joint at its strength at 1.05.

## 3. What the mortar changes

Own weight alone, after what a tank does. **The tank's box** is 3.5 m wide and 2.3 m high (READ: `inertia_extents` of the wider tank's sheet), level, straight on; a block more than half inside goes (`cuts.png`). *Clipped*: the box at 45° through the corner, 3.9 t. *End to end*: through both gable walls along the middle, 16.7 t, both chimney stacks' feet among them: the stacks fall in every column, 10.5 t, so the table leaves it out. *Side to side*: through both long walls where the cross wall stands, 18.8 t. *Cracked through*: the trial's corner drive 34 ticks after its first far opening, 890 of 1,593 bonds whole (the game's mortar's state, ASSUMED in another).

A column: pull across a joint / slide along it, MPa. A cell: tons that come down, or the multiple of its weight at which a first block moves (±3 %).

| After (t standing) | Today 0.69 / 0.165 | EN 1996 0.10 / 0.10 | Measured at 1.4: 0.042 / 0.077 | Measured at 1.0: 0.03 / 0.055 | #413 lime 0.05 / 0.167 |
|---|---|---|---|---|---|
| Untouched (144.9) | 12.4 | 7.2 | 5.2 | 3.8 | 11.1 |
| Corner clipped (141.0) | 12.4 | 7.2 | 4.4 | 3.2 | 8.0 |
| End wall gone (130.3) | 2.7 | 1.28 | 1.05 to 1.10 | **11.2 t** | 1.35 |
| Driven through, side to side (126.2) | 3.8 | 1.28 | **18.3 t** | **18.3 t** | 1.35 |
| Cracked through (119.2) | 3.8 | 1.14 | **11.1 t** | **16.6 t** | 1.8 t, then 1.01 to 1.05 |

Every answer in bold names the same blocks by both schedules.

**Is "weak both ways" a mortar?** Not as asked (slide a quarter of the pull, today's proportion; 0.2 / 0.048 and 0.1 / 0.024): in both sources read the slide is at or above the pull.

- READ, EN 1996-1-1:2005 (Table 3.4; the NOTE to 3.6.3): clay brick in M1 to M2 mortar, new work: slide under no load 0.10 MPa, pull across the bed joints 0.10.
- READ, Almesfer, Dizhur, Lumantarna and Ingham 2014 (Bull. NZ Soc. Earthquake Eng. 47(2)): 98 brick buildings of 1881 to the 1940s in lime mortar. Pull 0.031 times the mortar's crushing strength; slide 0.055 times it on laboratory triplets. In the wall slide ran higher and scattered: the authors propose 0.1 MPa for mortar that crushes under 1 MPa, 0.3 for 1 to 2. A fifth of 357 samples crush at 1.0 MPa or under, half under 2 (its figure 14).

**A row a village house of 1900 to 1940 could have**: the second source's two relations at one crushing strength, columns 3 and 4. That such a house is like New Zealand's town buildings is ASSUMED. #413's lime row lies in that source's band for slide tested in the wall.

**For the owner** (`after-the-tank.png`: today against the measured row at 1.0 MPa).

- A corner clipped brings nothing down in any mortar asked (the weakest, 0.1 / 0.024, bears 1.8 times its weight), nor does the corner as today's game takes it (8.3 t).
- Today's mortar holds a gable over nothing: 2.7 times its weight over a missing end wall, 3.8 over a cross wall driven away.
- In the measured row at 1.0 MPa the house does what the eye expects. End wall gone: its gable follows, 11.2 t, the roof stays. Driven through side to side: the cross gable, the rest of the cross wall and the blocks over both holes, 18.3 t.
- What hangs a gable over a gap is the slide: at 0.10 MPa or more it hangs at either pull asked. The end wall's gable falls by itself under about 1.2 MPa (DERIVED from the two measured rows): inside the source's range, Yan's to choose.
- The cracked house loses 11 to 17 t in the measured rows: the gable over the corner, a chimney top, roof boards (`mortars.png`). In lime it loses 1.8 t.

Today's check at the same states brings down 62 t driven through side to side and 49 t cracked through in the game's mortar, where the question holds both at 3.8 times their weight.

## 4. Cost

Timed: `rate/`, a Rust crate (release for AVX2, one thread, hosted runners; `rate.py` reads the runs), among every block: 2,976 unknowns, 16,013 forces. The factor is by 6 by 6 blocks in a least-fill order found once a house (nested dissection by position: a quarter slower). An answer: every round until nothing must move, each recorded state from its drive's last answer. Ranges: EPYC 9V45 to 7763.

- A step: 1.0 to 1.8 ms; with faer's sparse Cholesky 1.6 to 3.2. The factor does 15 to 9 M multiply-adds a ms, not the design's 2 M.
- An answer, measured row: median 26 to 46 ms, nine in ten 61 to 105, most 1.4 to 2.5 s. Nine in ten in today's mortar 40 to 70, in lime 46 to 81. Without AVX2: 1.3 to 1.5 times slower.
- A pass asked at once, same row: 39 to 68 ms clipped, 490 to 828 side to side.
- The blocks are the Python's at all 203 states in the measured row and lime, with faer too. f32 refined once is out: one state names 65 other blocks.

**Slow solves.** All 229 of the measured row end; 14 need over 60 steps from the last forces, two of them 740 to 750. Six of the eight that hold stand within 10 % of the weight that brings them down; at the first weight asked past it, 5 of 2,754 askings never end. The rule: an unended solve is *open*: nothing is let go, the server logs it, the solve goes on. Late, never a guess.

**Beside the tick** (half a core, so an answer comes after twice its ms; measured row): 9 to 5 changed houses a second. One house hears after 2 to 3 ticks at the median, 4 to 7 at nine in ten; the last of five at once after 11 to 18 ticks, at nine in ten 1.1 to 1.7 s.

**Over 100 ms at nine in ten?** At the line; a pass asked at once is over. Unbuilt, I would try:

1. The interior point carried to 1e-4 g (it ends within 97 steps but leaves 3.7e-3 g on held blocks): Newton's finish is the slow tail.
2. Factoring again only the columns a changed force touches.
3. No asking where the last forces, less the joints gone, still hold every block.
4. The line search by sorted breakpoints (a quarter of an answer).
5. A coarser net for this question alone, walls' blocks merged to about 150: exact on "must move", no proof of "holds"; it errs as the split did.

**The split** is dropped: more code for a factor of 2.7, and in lime it named 15 t of other blocks where the house rests within 5 % of its limit.

## 5. The approved design

- **Section 1, Carry's row.** "`spent`, worst joint first, one stage a tick" becomes *the blocks that must move are let go, `spent` on every bond they held, and the rest is asked again*. "In balance" now means: forces exist, each within what its joint bears.
- **Section 4, Carry.** "Among joints over their strength, one opens only if no worse one shares a part with it" goes. New Resolution: the edges of the friction pyramid; the acceleration that counts as none.
- **Section 6, landing 1** becomes *Carry asks, among every block, whether the joints can hold them, and hears held forces*. "Gable and roof over a lost corner come down in a second or two" and "absurd, nothing above the lost corner comes down" go: a corner gone brings nothing down in any mortar asked.
- **Section 6, landing 4.** "A lost corner costs the gable, the roof to the next gable, half a ton of ceiling" holds only for a house cracked through as well, in a weak mortar.
- **The mortar's row** is a decision the design lacks. Today's keeps every gable up; the measured row at about 1 MPa gives the falls the eye expects.
- **Section 7.** Carry's "0.6 to 1.2 ms" becomes 26 to 46 ms a changed house at the median, beside the tick (section 4).
- **Code** (READ, nothing built): the trial's branch does not land. Carry's verdicts on springs go (lift, tip, slip, crack); `bondsolve::Patch`'s rim reading, `loose_groups` and the solver form of `src/debris/crumble/stop.rs` stay.

## 6. Least sure

1. **The measured row's slide** is the laboratory's. At the authors' own figure for slide in the wall (0.1 MPa) the end wall's gable would hang (DERIVED from the columns asked, not run).
2. **The cracked house is the trial's making**: no drive under the new question has made such a state. Friction is kind there: a joint given as cracked holds on any squeeze, so its tons are a floor.
3. **The box** is the sheet's, 2.3 m high; the turret roof is nearer 2.9 m (DERIVED from the collision model). *Clipped* is one cut of many.
4. **The acceleration that counts as none** is 1e-4 of g (Resolution): five times over what ended solves leave on held blocks, fifty under the motion within 5 % past a limit. Two cells hang on it: at 1e-6 the end wall's gable goes at 0.042 / 0.077 and lime's cracked house loses 14.8 t more.
5. **What is let go** no longer weighs on what stands; in the game its press returns through contact. Laid on the case of play in the measured row (`lean.py`), pieces the tank touches bring down 0.2 t more of a clipped corner, 25.6 t more side to side. **Milliseconds** are hosted runners', not the game's host's.

**What proves me wrong:** a reference with every block a live body that, under own weight alone, brings down a gable the question holds or holds one it lets go.
