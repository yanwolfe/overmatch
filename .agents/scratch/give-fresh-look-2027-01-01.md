# Before a fourth try at Give: read this page

Game state only: blocks, joints, tons of a building in the video game. **Give stays as main has it.** Three laws and one separating measurement were driven beside main. Numbers are MEASURED on hosted drives unless marked.

|Tried|Commit|What the drives showed|
|---|---|---|
|1. The cheapest cut through the joints, by force|`18fe2e3d3`, mended `d475a2bc1`|The whole roof left in 15 of 15 drives. Mended so that a squeeze pays nothing, the tank stood at 2 of 3 corners and the wall's roof still left|
|2. An account of work by joint, and only a body pressing past what the block holds pays into it|`bf07a48ce`|The town house's holes shrank and its roof stayed. The tank stood for good at all three town corners, pushing 320 kN against 550 kN|
|3. The same, and what parts takes its momentum from the body that broke it loose|`5eac6d404`|Better, and still a stand of 25 s at one corner and of 1.5 s where the hall's walls meet|
|The account by joint alone, paid by every body as on main|`a3707f87e`|No roof off the town house, no hole past main's. But under 0.3 m/s for 2.0 s at one of three corners and for 1.2 s at one of three junctions, where main never is; 1.2 to 1.4 s later through each corner; the T-34-85 leaves 36 of the village house's blocks out, main 66 to 76|

The last row splits the second. "Only a body pressing past what holds pays" is what made the tank stand for good; the account by joint alone costs it seconds. Neither law is main's with a better ledger: main gets the tank through by two credits.

## What main's law credits that nature has no name for

1. **Blocks squeezed between the tank and a block that holds.** The solver works them against the faces of their sockets, and main books that as work towards parting the block that holds: on the town house's cross wall such a block is paid 5, then 28 kJ in 14 s while the tank is at rest. With payments counted once (the last row's law, three town corners, first 2 s) such pieces pay 302 of 506 kJ, the hull 154; main's recordings give only bounds for the whole, 220 to 1,249 kJ. Take them out and the tank stands for good (row 2). In nature a block that holds and does not move takes no work.
2. **The same joule, for every way and every block that shares a cell** (READ, `bounded.rs` on main). Main keeps work by cell: a push reads the full account of the cells it finds, whichever joints the work went to and whichever way the block would leave. By joint a joule counts once, for the ways that need that joint. That is all the last row takes away, and it costs the seconds and the stands above.

An earlier report gave the first credit as 1,922 of 3,043 kJ. That figure adds up main's running account tick after tick; it is no amount of work and is not to be quoted.

## What the credits stand in for

A real wall struck at a corner does not wait for one block to leave its socket: several blocks turn and slide together, each joint giving a little (READ: limit analysis over all blocks, 20 to 145 ms, too slow as a law). Main moves one block or one plug at a time, along the push or straight out at a side; where that one motion is dear, the credits pay for it. So:

- A more honest ledger alone makes the tank stand. Do not start there.
- A fourth try names first the motion by which the tank gets round a corner without these credits, and its price on the recorded corner and junction drives, before any code.
- The bar it has to pass: the fifteen drives, three to a place; no hole past main's spread, no roof off the town house whole, no stand longer than main's.

What follows is the paper the second and third try were built from.

# Give: is "the cheapest body" the right question? A fresh look (2027-01-01)

Game state only: blocks, joints, tons of a building in the video game. Read for it: both designs, the lane at 18fe2e3d3 and its mend a3f50d183, the 30 drives in `tmp/orchestrator/out/look-give-{town6,hall6}/` (`passed` is Give, `before` is main), and the mend's 12 town drives in `look-give-town7/`, which arrived while this was written; its hall drives had not. The scripts lie beside this paper; each runs in under a minute. Numbers are MEASURED (the recordings), DERIVED (worked here), READ (design or code) or GUESS.

## The answer

1. **Cause.** A still block presses with the hull's own momentum, one tick late. The hull pays a cut in joules, keeps its pace, and runs 9 to 17 cm into the blocks it freed, which were left at rest in their sockets. The solver pushes the two apart through every face of the socket. That is a squeeze: nothing moves along those faces, and nothing is brought against them.
2. **The question is the wrong one for a house.** One body moving along the push has no local way where a joint is pressed shut ahead of it: up a stack, along a course, at a corner. There the cut has two answers, the far body or none. When a squeeze pays, the roof leaves (15 of 15 drives). When it is refused, the tank stands: under the mend, at 2 of 3 corners, held by one block priced 7 to 19 MN against 240 to 282 kN of thrust, while the wall's roof still leaves in 3 of 3.
3. **The smallest change** closes the first answer only. "A cut is overcome by what is brought against it": of the 45 big cuts, 0 remain. It would hold the tank at least as often as the mend does (argued in section 3, not driven).
4. **Recommendation.** Keep the law on main and take over the account by joint. Main's body is what is pressed and what lies behind it, through the wall or shed sideways: the local way the cut lacks. The cut leaves houses; it is the right question for one member free to move, a trunk or a post.
5. **Proved wrong if**, with the account in, main's holes grow past their spread (14 to 28 blocks in the first second at the town house), a roof leaves the town house whole, or the tank stands.

## 1 Where the force comes from

Three of the 45 cuts, tick by tick (MEASURED `follow.py`, `touch.py`; +n is ticks after first contact; "held by" is READ from the poses; the last row's second figure is DERIVED).

| |wall-a +1 (wall-b and wall-c the same)|corner-c +1|corner-b +58|
|---|---|---|---|
|Who presses|2 blocks, 1.18 t, a column 0 to 2.95 m, freed a tick before by the hull's own cut|2 blocks, 0.83 t, freed a tick before by the hull's own cut|a wall panel, 21 blocks, 10.4 t, freed a tick before by a cut returned 1 % of its bound|
|The hull that tick|5.39 m/s, 17 cm further in|5.42 m/s, 17 cm|2.91 m/s, 9 cm|
|The face|the bed of the block above, 0.153 m², looking up|the end of the next block along the wall, 0.475 m²|one of seven faces it presses|
|Pace along the face|0.0000007 m/s|0.000 m/s|0.003 m/s|
|Returned before it parted|16.2 kN·s: 519 kN mean, 92 % of the bound|18.9 kN·s: 606 kN, 81 %|9.1 kN·s: 290 kN, 65 %|
|What parted|188 blocks, 16.7 t: the whole roof, plates, a ceiling; 566 kN, 597 J|82 blocks, 11.2 t: the east wall's end, its plate, one roof slope; 748 kN, 2388 J|160 blocks, 10.9 t: the other slope, ceilings, plates; 442 kN, 500 J|
|Held on the other side by|the ground under the column|the hull|the hull and the wall's ends|
|The hull lost; bringing the freed matter to its pace asks|62.2 kN·s; 13.8|32.9 kN·s; 4.5|202.6 kN·s (2.91 to -0.61 m/s); 30|

The chain, each link MEASURED:

- **The hull's cut is paid in joules only.** At wall-a +0 the hull pays 12 J for 5 blocks and is returned 7 N·s: it loses 0.002 m/s. Over all drives its 110 cuts were priced 535 kN·s of haste and returned it 1.8 kN·s (`haste.py`). What parts leaves at rest (READ `depart`).
- **So the hull meets its own debris, confined.** The 45 cuts fall in 17 ticks. In 17 of 17 a piece that touches the matter that left lies within 10 cm of where it was built; in 16 it was freed in the last two ticks; in 15 the hull touches it (`cuts45.py`).
- **The solver pushes them apart through every face.** 40 of the 45 cuts were read at under 0.5 m/s, most at 0.00. None is the hull's.
- **Each face gets the cheapest body, and the far one is cheapest.** Ahead of a push up a stack or along a course every joint is pressed shut, priced at the brick's 36.5 MPa (READ `crushing_toward`, a StandIn): at corner-c +1 one block alone costs 14.8 and 15.8 MN beside 82 blocks at 748 kN.

**Squeeze or load.** The load on that bed is the weight resting there, a share of that 16.7 t body's 164 kN (DERIVED). Momentum along the face: none. The 519 kN is a pair of equal pushes, up into the roof and down into the ground, that no body brings: a squeeze. Could a real block hand it on? Its face could: 0.15 to 0.48 m² at the wall's 11 MPa (READ design) bears 1.7 to 5.2 MN (DERIVED). But a real block has nothing to hand on, and a real two-block column folds at its own bed at 0.4 kN·m (DERIVED: 0.03 MPa × 0.57 m × 0.38² m² ÷ 6). Whether the model's column locks by rocking or by the solver's choice of normal is GUESS; the reading does not depend on it.

Main has the same squeeze, and more of it: in the first two seconds the hull loses 107 to 320 kN·s to its own debris on main (`held.py`, 10 drives). There it pays for plugs, 4 to 14 blocks in the town house's worst tick. That is what an intruder does in nature: what is in its way gives.

## 2 What keeps a break local, and the price table

|In nature|In the table|Verdict|
|---|---|---|
|Inertia: far matter cannot be brought to pace|haste|**There, read wrongly.** It keeps the hull's cuts local at pace. For a piece at rest it reads 0.00, so it vanishes exactly where the squeeze is. At a creep it is gone for the hull too: 121 blocks at 0.30 m/s (the mend's corner-c)|
|A pusher hands on only what it has|nothing: the solver's need stands in for it|**Missing.** A squeeze has need without momentum|
|The give a joint must do before it parts|work|**There, never binds.** The whole roof owes 597 J, 1.05 mm at 566 kN (DERIVED); the hull carries 828 kJ (DERIVED). Mortar gives 0.3 mm, nails 19 to 27 mm (READ design)|
|Strength of the small face|pressed shut|**Does not bind.** The faces are whole beds, since the piece has not moved: 1.7 to 5.2 MN against cuts of 442 to 748 kN. At the mortar's own 1.0 MPa, 153 to 475 kN: a coin toss on one number. The builder's guess is not borne out|
|Time for a push to travel|nothing|**No help at this resolution.** 12 m of brick in about 4 ms (GUESS 3 km/s), under one substep of 5.2 ms|
|Matter gives before it parts: a bed squeezes, a plate bends|nothing, and blocks cannot have it|**Missing.** It is what takes up a rocking block's 2 to 5 cm of rise (DERIVED: diagonal less height)|
|A block in the way goes sideways, or turns; a plate snaps, a course buckles|one body, one motion along the push (READ `give`: `Motion::along(push.along)`)|**Missing, and it decides.** Ahead of the push a pressed-shut joint leaves two ways: take everything behind it along, or crush it|

The last row is the premise. Both laws cut short the true one, limit analysis over all blocks (READ design: 20 to 145 ms). The cut keeps one body and one motion; where that has no local way it errs large, or gives nothing. Main's plug keeps what is pressed and what lies behind it within 45 degrees, through the wall or shed through its least side (READ main's `bound.rs`: `walk`, `shed`); it errs small. The bar forgives only the second.

The mend's drives show both answers at once (MEASURED `pages.py`, `roofcuts.py`, `held.py` on `look-give-town7`):

|Town house, the mend|Blocks left of 503|Roof left of 120|Largest body|The tank|
|---|---|---|---|---|
|wall a, b, c|363 to 394|120, 120, 120|188 blocks at +1, its cut returned 91 to 92 % (predicted here before the drives came)|through, least 0.69 to 2.37 m/s|
|corner-a|57|28|28 blocks|at rest 0.8 s after contact, for the 7.5 s left of the drive|
|corner-b|301|120|93 blocks, 8.3 t|through, pushed back to -0.66 m/s on the way|
|corner-c|272|120|121 blocks, 29.5 t, by the hull itself at 0.30 m/s for 669 kN|stands 29.4 s|
|Main, the same six drives|31 to 78|0, 0, 0, 16, 0, 4|4 to 14 blocks|through, least 0.55 to 2.37 m/s|

At corner-a the hull's own asks go unpaid from 1.46 m/s on: one block priced 19.2 MN. At rest, tracks at full drive, it pushes 240 kN against a cheapest ask of 6.7 to 8.7 MN for one block; at corner-c 282 kN against 11.5 MN. Standing matter took 153 and 1079 kN·s of the hull's momentum there; on main, 10 to 29. No crushing number cures it: 19.2 MN is 0.53 m² at 36.5 MPa; at the mortar's 1.0 MPa it is still 530 kN, twice the thrust. In nature that block slides out sideways for about 30 kN (DERIVED: 0.055 MPa × 0.2 m² + 0.65 × a GUESS of 30 kN resting on it). The design's searched motion (READ: two starts, 4 rounds) might find that way where the hull's face is oblique; it is not built, and it costs a cut a round on a stage already at 15 to 39 ms.

## 3 The smallest change, and why it is not enough

**A cut is overcome by what is brought against it, never by what the solver needs.** Base truth: impulse and momentum (Newton's second law). Over a step a body hands on at most its momentum along the push, plus the impulse of the forces behind it: its weight, the tracks' drive, and what a driver shares with it. Carry's design already has the sentence ("the squeeze is nobody's"), and the breaking design turned down a contact's held force as a load (READ its section 8: 420 to 450 kN for one tick). Give lacks it.

**Form.** As built, a cut parts when its points were short. New: and when `comes × pace + behind × substep > most ÷ substeps`. `comes` and `pace` are what `driven` returns today; `behind` is the weight and drive of the same chain along the push, by the same shares. The first term is today's `blow`. No new number; GUESS 40 to 80 lines in `bounded.rs`.

|Hand case|Brought along the push|The cut's bound|Parts|
|---|---|---|---|
|A still column under a bed (wall-a +1)|0; its weight points away|566 kN ÷ 32 = 17.7 kN·s|no|
|The hull closing on a wall at 3.82 m/s (corner-c +0)|57 t × 3.82 = 218 kN·s|183 kN ÷ 32 + 3.2 = 8.9 kN·s|yes|
|The hull at rest, tracks pushing 240 kN|7.5 kN·s a tick|17.7 kN·s for a 566 kN cut|stalls|

**On the recordings** (`test45.py`): what is brought is taken at its most: the hull and a 3 t piece at the pace the row was read at, the piece's weight, the tracks' 503 kN (DERIVED: 0.9 × 57 t × g) by the share of the hull's pace that reached the face. Of the 45 cuts, **0** could be brought their bound. Blocks in the paid cuts of the first second (`gate.py`; sums over cuts, so a block in two cuts counts twice):

|Drives of town6 and hall6|Main, left|Give, left|Mend alone|Mend and brought|The hull's own cuts|
|---|---|---|---|---|---|
|wall a, b, c|14 to 16|196 to 208|334 to 348|10 to 13|11 to 16|
|corner a, b, c|21 to 27|63 to 412|9 to 109|9 to 40|9 to 29|
|junction a, b, c|46 to 52|557 to 577|13 to 28|4 to 10|7 to 15|
|village house a, b, c|33 to 55|78 to 89|47 to 59|26 to 32|26 to 32|
|village house, the second tank (its 32 t is a GUESS)|25 to 37|83 to 92|47 to 58|8 to 19|8|

**Why it is not enough.** It refuses payments and adds no way to give. The mend refused the cuts that were a budget's artefact, and the tank stood at two corners. This would refuse the nine that truly were short as well, the wall's roof cut among them: the roof stays, and the column that pressed it holds the hull at up to 566 kN a face. Something local must give to a squeeze, as on main. That is a second body or a second motion: the part the cut does not have.

## 4 The ways compared

|Way|Of the 45 big cuts|The tank|In the tick|In lines|Trees|
|---|---|---|---|---|---|
|The cut with contact strength|all stay: no face is near its strength|as Give|as Give: mean 3.6 to 9.6 ms, cut stage worst 15.1 to 39.3 (MEASURED, town house and junction)|GUESS +30 to 60|the turned cut as planned|
|The cut, paid only by what is brought|0 stay|held: the mend already holds it at 2 of 3 corners|as Give by the ask, 0.76 ms (DERIVED: 26.7 ms ÷ 35 asks in a tick where nothing parted)|GUESS +40 to 80|as planned|
|No Give, the solver's loads decide|worse: a still block's face reads 519 to 606 kN|through|no cut stage; loads by joint over all blocks are Carry's price, 20 to 145 ms (READ)|about -2000 (GUESS)|a pushed trunk has no law|
|**Main's law with the account by joint**|**none: largest body 4 to 32 blocks in 21 drives; a whole roof in 2, both the village house**|**through in 21 of 21, one stand of 0.1 s**|mean 2.3 to 4.4 ms, cut stage worst 13.4 to 36.0: over 15 at the junction too (MEASURED)|main's `bound.rs` 777 against the lane's 254 + 748; the account GUESS 150 to 300|Carry and `spent` by joint, which the trees' first two commits stand on, stay; the turned cut comes with the trunk, its first user|

## 5 Recommendation, and what would prove it wrong

**Keep the law on main; take over the account by joint; leave the cut out of houses.** The body that gives is main's plug. Its joints are priced at strength × √(1 − spent) and paid by joint, so Give, Carry and the rest share one account, which was the design's aim. From the lane stay: `Spent` and the account, Carry, the mend's "short by strength", the hand cases that are about one member. `cut.rs` waits for the trees or goes: a trunk is one body with a free way to turn, which is where "the cheapest body" is the right question.

It is wrong, in the first hour of building, if on the six town drives:

- **main's holes grow**: blocks left in the first second leave main's 14 to 28 (MEASURED, 12 drives) by more than that spread. Then one shared account lets a joint spent by one plug or by Carry start the next, and the cascade is back by another door;
- **a roof leaves the town house whole**, which main did in 0 of 12;
- **the tank stands** longer than main's 0.1 s.

**Still unsure.**

- The port is not driven; only main as it is.
- Main's own faults stay: its debris brakes the hull (least 0.55 to 2.55 m/s, one stand of 0.1 s); the cut stage passes 15 ms at the junction; the village house lost its whole roof in 2 of 6.
- The launch the design left out is the cure for the first of those, on either law: the hull owes its cuts 535 kN·s and pays 1.8, then loses 2 to 7 times what the debris' inertia asks a tick later (DERIVED, three drives). No recording can test it.
- Where the turned cut lives for a trunk, beside a plug for walls, is a decision for the trees' landing.
- What the owner held against main beyond its accounts and its hand-made list was not in what I read.

Scripts: `follow.py`, `touch.py` (one cut tick by tick; `ROUND=7` for the mend's drives), `cuts45.py` (who touched what left), `haste.py` (haste priced and returned), `held.py` (what took the hull's momentum), `test45.py`, `gate.py`, `true_pushes.py` (the gate on the recordings), `lib.py` (readers).
