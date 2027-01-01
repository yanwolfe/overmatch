# Give by the cheapest cut: the search, the replay, the plan (2027-01-02)

**Built and turned down for houses on 2027-01-01:** the whole roof left in 15 of 15 drives. Why, and what is built instead: `give-fresh-look-2027-01-01.md`. The cut is kept for a member with a free way to turn (trees).

Landing 2 of #637; game state only: blocks, joints, tons. Answers section 9 of `breaking-one-design-2026-12-30.md`: how the cheapest cut is found, how a turn is priced. Program, tables, picture: `tmp/orchestrator/breaking/give/`.

## The law

What gives moves as **one body**; the rest stands. For one motion of that body a joint's price depends on the joint alone, so the cheapest body is a **minimum cut** of the joint graph between the pressed blocks and the ground: exact, and unique by its smallest source side, so no order enters. The motion is searched; every candidate is a true mechanism, so a poorer search prices too high, never too low.

|Per unit of the pressed point's advance|Price|
|---|---|
|Opening|tensile strength × area × √(1 − spent), at the rim drawn in to ⅓ × bending ÷ tensile strength: one joint turned on its edge pays bending strength × section modulus|
|Sliding|cohesion × area × √(1 − spent) + friction × the joint's **present press**, at the rim drawn in to 1/√3 (Carry's twist)|
|Pressed shut|crushing strength × area; priced, owes no work|
|Rising|weight × rise|
|Haste|each block's mass × its speed² × the pusher's closing speed ÷ the substep: what brings the body to the pusher's pace|

⅓ and 1/√3 are exact for a rectangle. The cut is the least of price plus haste; the contact returns that sum. Two mechanisms compete with it: a **link** (a timber's section gives by the length across it turning about its far end) and a **snap** (a pressed block breaks across itself where it is pressed, by its own bending strength × section modulus).

A pusher is asked for all it presses together and for each pressed block alone; each answer bounds its own contact points as a group (`Bounds::group`). At a creep haste vanishes, so a tank may stall on the price; at pace a stub returns price and haste only over its give.

**Work.** A cut's joint owes area × energy × (1 − spent), opening and sliding by their shares of its price. The solver's count at the group's points (`Bounds::work`) is shared by what each joint still owes, so they are spent together; then the cut parts. A turned cut owes only what opens. The give is 0.3 mm in mortar, 19 to 27 mm nailed (DERIVED: energy ÷ strength).

## The ways looked at

|Way|What it gets wrong|
|---|---|
|Minimum cut, one motion a cut ([Boykov, Kolmogorov 2004](https://www.csd.uwo.ca/~yboykov/Papers/pami04.pdf))|**taken**: one body; the motion is searched|
|"Turned ÷ distance from the push's line", summed by joint|no bound: a wall turns for 2 to 3 kN (DERIVED), its weight and hinge line missing|
|Limit analysis over all blocks (Livesley 1978, Int. J. Numer. Meth. Eng. 12; [Gilbert 2006](https://www.sciencedirect.com/science/article/abs/pii/S0045794906000356); [Portioli 2014](https://www.sciencedirect.com/science/article/abs/pii/S0045794914001540); [Ahmed](https://etheses.whiterose.ac.uk/id/eprint/14871/1/419278.pdf))|the truth, at Carry's price (20 to 145 ms, READ); the cut is its exact answer for one body|
|Cuts grown from the pressed cells|the order grown in decides|
|Masonry's macro-blocks ([Casapulla](https://www.researchgate.net/publication/349490864); [Mendes](https://repositorium.uminho.pt/server/api/core/bitstreams/ac772022-b93f-45e4-a6a4-12b9124c0ba9/content))|a hand-made list, as today; gave the two starts|
|Stress on a bond graph ([Blast](https://docs.omniverse.nvidia.com/kit/docs/blast-sdk/latest/docs/api/extensions/ext_stress.html))|elastic, iterated; breaks the most stressed bond|
|Several bodies by expansion moves ([Boykov 2001](https://www.csd.uwo.ca/~yboykov/Papers/pami01.pdf))|many cuts an answer; left out|

**The search.** Two starts: the push's line, and a turn about the level line across the push through the footing nearest under the pressed point. Each is followed down, at most 4 rounds: the best motion of this body (Newton, 5 unknowns), then the cheapest body under it. **Not the cheapest:** a plate free to hinge anywhere goes at 122 kN; it hinges only where lengths meet and is found at 172 (DERIVED). A wall bowing at mid-height is two bodies and is not found.

**`Resolution` numbers, and no others:** the substep in haste (when the solver brings a loose block to pace); 4 rounds and Newton's 8 steps at 4 roundings (more only lower a price); cosine 0.99 for a kept answer (it is priced again each tick).

## By hand against the solver

kN; by hand DERIVED from the rows, solver MEASURED.

|Case|By hand|Solver|
|---|---|---|
|Plate, one length, neighbours bending|172|172.5; under the hall's roof 407 to 411, one length|
|Post snapped at the ground|5.36|5.36|
|Trunk turned at its foot / snapped at the butt|210 to 350 (READ) / 1330|no tree is recorded|
|Fence board, three hinges|6.70|10.6 to 12.8 with its nails; one board leaves|
|Pier under a house: top half slides / one block out|81.2 / 97.9|81.19 creeping / 97.88 at 5.6 m/s|
|Pier alone, tipped at its foot|0.660|0.661|
|Gable top block pushed level|17.6 slid|16.1 inward; 10.8 outward, tipping|
|Hall roof pushed at its eave|166: roof and ridge slide off the plates|221 level, 238 blocks; 157 pressed up on a rafter|
|Slab pushed off centre|50.1 straight, 24.1 turning|20.1 turning (slide points were at ½)|

## The recordings replayed

Each logged press is held as logged: **a direction, never a forecast**. A press ends once today's game removed its block; a joint's press is a load path from above; haste ran over a quarter tick. What a heap of pieces lets through is the solver's, so two readings bound it: *low*, a piece presses with its logged force; *high*, the tank's whole momentum comes through every piece it pushes.

Blocks that left; roof blocks among them (town house 120, hall 228, village house 28); largest cut, for today the most in one tick. MEASURED.

|Drive|Today|Low|High|
|---|---|---|---|
|corner-a, b, c|36, 34, 31; 0; 7|14, 15, 14; 0; 2|177, 110, 187; 120, 60, 120; 146|
|wall-a, b, c|92, 68, 42; 8, 5, 0; 14|56, 46, 44; 12, 9, 0; 5|336, 239, 79; 120, 120, 0; 130|
|junction-a, b, c|223, 124, 125; 116, 4, 15; 122|45, 27, 35; 0, 0, 2; 7|360, 405, 349; 228 each; 261|
|face-a, b, c|76, 73, 69; 28 each; 32|24, 27, 27; 0, 0, 8; 6|70, 66, 78; 28 each; 17|

- Where today's price takes sheets the cut takes blocks: 122 in one tick against 7.
- **A roof is the cheapest surface once a push can move all of it**: whole in 10 of 12 drives of the high reading, none of the low. The joints say so, not the search: the hall's 6.9 t of roof hold by 33 rafter feet and the ridge's beds, 129 kN, and 37 kN of friction (DERIVED).
- The turn won 7 to 25 of 13 to 76 cuts a drive (five drives): it belongs to this landing.

`three-drives.png`: three drives, today beside both readings.

## Time

One thread, x86-64-v3, hosted; ms at the median, nine in ten, most; ranges over the drives; MEASURED.

||Town house, 503 blocks|Hall, 639|Village house, 98|
|---|---|---|---|
|One cut, links and snap|0.43–0.55, 0.73–1.30, 1.4–1.8|0.65–0.66, 0.90–1.22, 1.7–2.1|0.05–0.06, 0.08–0.10, 0.15|
|With each block alone|0.45–0.90, 2.5–5.1, 6.9–17.6|0.68–1.10, 3.9–5.4, 21.7–24.0|0.05–0.07, 0.21–0.23, 0.9–1.2|
|Turning search|1.4–2.4, 5.1–9.1, 12.7–19.4|1.6–2.7, 4.5–7.6, 23.3–26.6|0.5–0.7, 1.3–1.5, 2.7–3.5|
|A tick's one cuts, all pushers: mean, nine in ten, most|0.9–3.7, 1.5–5.8, 3.4–8.7|2.2–4.8, 3.7–6.2, 7.0–13.1|0.2–0.3, 0.3–0.7, 0.6–0.9|
|Same, answers kept while nothing changes|0.7–2.3, 1.5–5.0, 3.4–8.1|0.9–1.5, 2.4–3.3, 7.0–12.0|0.1–0.2, 0.3–0.6, 0.6–0.8|

Each block alone reaches 49 ms in one tick: it goes beside. Pieces make 98 % of asks; 55 to 64 % come from pushers under 0.05 m/s (two drives).

## The plan

**Reads:** `Built` and its joints; standing, `spent`; the gravity field's press by joint (`Standing::preload`); the pusher's points, speed and persisting force (`Touch`, `Push`); a joint's rim as Carry reads it (`bondsolve::Patch`); each block's own strength and energy.

**Adds to an owner:** `spent` by joint, replacing `work` by chunk; kept answers by pusher (blocks, motion, joints), unreplicated.

**Deletes** in `fracture/bound.rs` (777 lines, line counts MEASURED): `BEHIND`, `SAME_SIDE`, `Plug`, `Scratch`, `Way`, `taken` and 13 methods of `Standing`, `joins` to `give_along`: about 470 lines (DERIVED from its outline). Also the (block, push) units and per-face pushes of `breakage/bounded.rs`, `Way` in `net/ram.rs`, and the tests that name plugs and ways (`bound/tests.rs`, 800 lines, and part of `bounded/tests.rs`, 1,053).

**Leaves:** `Price`, `reaction`, `crosses`, `give_to_belt`, `Bounds`, `settle`, `release`, `depart`.

**One push a pusher:** the pressed faces' normals weighted by closing speed; at rest, by the persisting force. The replay used the pusher's travel.

**In the tick** (`bound_contacts`): a kept answer is priced again from `spent` while pusher, pressed blocks and push stay (cosine 0.99); a new press gets one cut. **Beside the tick**, on Carry's thread: each block alone, then the turning search; an answer replaces the kept one where cheaper. Then the step, the account in `release`, Take, Carry, Part as designed.

**What leaves** is the cut's side, one body where its own joints hold, at rest. **Ties** come with the trees: no house joint gives over more than 27 mm. **The wire** sees what it sees today: cells that leave.

**Commits:** 1 the account by joint; 2 the cut, a pure module with its hand cases; 3 Give asks it, plugs and ways go; 4 kept answers and the asks beside the tick; 5 wood's crushing strength along the grain, brick's in a wall.

|Test: invariant|Mutant caught|
|---|---|
|The hand cases, to 1 %|friction from the cut's own weight; rim undrawn; link dropped|
|Blocks and joints renumbered: same body, same price|first cut found; ties by index|
|No subset is cheaper under the answer's motion (every subset, 12 blocks)|an arc turned round|
|Paying the answer's joints returns the same body, cheaper|`spent` on friction or crushing|
|A faster pusher's body lies inside a slower one's|haste on joints; pace's sign|
|A level push: no block of the cut rises, weight adds nothing|rise read from a tilted normal|
|What the joints owe sums to the work; one pressed shut owes none|equal shares; crushing charged|
|Each alone ≤ all together ≤ their sum|sources mixed|

**Measured after building,** as observations: the twelve drives and the design's 35 in the game; whether a roof leaves whole, by eye; the largest cut; the tick's mean and worst; how late an answer enters; tanks held by a paid block.

**Risks, worst first.**
1. Roofs still leave whole. What changes that is data (what holds a roof to its plate), loose bodies judged again, or several bodies in one mechanism; none is in this landing.
2. One body only: joints pressed shut make the local way dear (a board edge-on in its deck, 1,185 kN, MEASURED) and a large body cheap; a deck cannot buckle.
3. Haste reads the substep, a `Resolution` number, and it decides between cuts from 1 to 5 m/s (DERIVED): the drives at 4 and at 6 substeps must name the same cuts.
4. The worst tick: 13 ms of cuts on one thread, before owners run side by side; today's mean tick is 3 to 4 ms (READ).
5. The push by normals is unrun.

**How long:** two bay-days and two review rounds (GUESS): Carry is a day of commits and 2,830 added lines, unlanded; the wall release took a day and six days of fix rounds (READ, `git log`).

## The design's words that change

|Design|Becomes|
|---|---|
|"friction × the weight on it … what weight the cut leaves on it"|the joint's present press, a fact of the state|
|"Turned: bending strength × section modulus ÷ the distance from the push's line"|a joint pays by how its faces move; that formula is one joint on its edge|
|"no plain smallest cut in a graph"|it is one, for each motion|
|"The block returns that force"|price plus haste; haste also chooses the cut|
|"everything on the pusher's side is loose where it stands"|the cut's side parts, one body where its joints hold|
|Landing 2: "no roof shoved off in one piece"|a roof leaves whole only to a push that moves all of it: 157 to 230 kN on the hall (MEASURED) and 7 t brought to pace|
|Numbers: "none new"|wood has no crushing strength along the grain: with its 5.6 MPa across, a post gives at 1.09 kN where 5.36 is right (MEASURED); the replay used its bending strength|

**Left out without debt:** ties; several bodies; the program over all blocks; a launch speed for what leaves.
