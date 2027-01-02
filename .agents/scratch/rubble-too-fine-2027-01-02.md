# A house grinds itself too fine: who does it, and the smallest law that stops it (#431, #650)

Game state only: the blocks, rubble and small broken bricks of a building in the video game. Written on main `af46c0095`. Numbers are MEASURED (hosted drives of the real server on two cores), DERIVED (worked here), READ (code or a source), ASSUMED or GUESS. Sections 1 to 4 were written before the law was built; section 5 is the law as built, with its own measurements, and where the two differ section 5 holds. Probes and readers: `tmp/orchestrator/rubble-fine/`; recordings: `tmp/orchestrator/out/look-rubfine-{2,3,8,11,12,15,16,17}/`.

## The answer

1. **A house that comes down grinds itself.** With no tank near, 202 of its 303 chunks go to bricks, 70 % of its brick, pressed by nothing but other pieces. Driven through, half of the crushing is pieces on pieces too, 86 to 97 % of it under the hull or within a metre of it.
2. **Cause: a cracked piece is ten times weaker than the rubble it turns into.** Past the strength of one section it returns what that section holds, a median 3.4 kN, until 59 J are spent. Its rubble bears 41 kN on the same outline. Nothing that cracks can stay.
3. **The law: a cracked piece never returns less than its own rubble would bear under it**, the rubble row's `bears_pa` times the piece's outline seen from above. It is crushed only by a press past that.
4. **What it gives, built** (section 5). In the fall 22 chunks a house go to rubble instead of 198; driven through twice, 39 instead of 56. Beside a tank much stays as it was, because the presses there really are that hard.
5. **Price.** More than twice the bodies for a fallen house, and a cheaper tick: with three houses down at once about half of main's. That comes from a second mend, which lets pieces on rubble rest.
6. **The mends 1c3d61262 change none of it** (READ): they touch where rubble pours, where tanks spawn and what rides on a deck. One adds a little: a crushed piece now also leaves when it lies on an upper floor.

## 1 Who grinds the house

The town house at -506, 4.5: 303 chunks, 75 m³ of brick. "Mid" aims at its middle, "side" 3 m beside it; three starts each, 2 cm apart; out, then back through the heap. "Fell": three houses brought down at 3 s, the tank idle; read on the middle one, one trajectory. MEASURED; means of three, range in brackets.

| |Stands|Whole pieces|Rubble|Rubble, of what came loose|
|---|---|---|---|---|
|Mid, pass 1 (the tank stands at the cross wall 13 to 15 m out)|87 % (83–89)|5 %, 19 pieces|8 % (7–11), 28 chunks|64 %|
|Mid, end|87 %|5 %, 18|9 % (7–12), 29|65 %|
|Side, pass 1|80 % (80–81)|4 %, 16|16 % (15–18), 45|80 %|
|Side, pass 2|78 % (75–80)|4 %, 15|19 % (18–20), 52|84 %|
|Fell, no tank|0 %|10 %, 27|70 %, 202|88 %|

The fell house's other 20 % is what the release itself takes out. Whole pieces left there: 4.7 m³ over 0.3 m³ each, 2.4 m³ of 0.15 to 0.3, 0.4 m³ smaller.

What pressed the chunks that were crushed, by volume (MEASURED):

| |Mid, 87 chunks|Side, 169|Fell, 202|
|---|---|---|---|
|A tank on it, or on what lies on it|49 %|51 %|0|
|Pieces only, resting (closing under 1 m/s)|31 %|36 %|81 %|
|Pieces only, falling|20 %|13 %|19 %|
|Load when it gave, median; over its strength|16.5 kN; 3.7|9.8 kN; 2.1|9.2 kN; 1.9|
|Parted by bending|86 %|91 %|86 %|
|Too much for it under its own weight alone|56 %|43 %|32 %|
|Under the hull; within 1 m; farther|51; 46; 3 %|50; 36; 14 %|none near|
|Never in a track's path|20 %|23 %|all|

In the fall 3 pieces lie on a chunk when it gives; it is crushed 4 ticks later (0.13 s), having sunk some 6 mm (DERIVED, 59 J over the load). Half the crushing was over 1.2 s after the release, nine tenths after 1.9 s.

**Not reproduced:** these drives leave three quarters of the house standing after two passes. "Practically disintegrates" is what the fell house shows, so Yan's house most likely came down in part (GUESS).

### The two readings: both right

|Arm|Fell: rubble|Load when it gives|Over its strength|Mid: tank gets|
|---|---|---|---|---|
|Main|70 %, 202 chunks|9 kN|1.9|13 to 15 m|
|Loose pieces asked by the strengths before #637|24 %, 74|39 kN|1.2|through, 50 m, 3 of 3|
|Whole row as before #637|not run| | |12 to 20 m|
|No loose piece gives|0| | |14 to 18 m|

The lost strength makes two thirds of it (46 of 70 points). The rest is the missing step between whole and bricks: in mortar 23 times as strong a piece asked a fifth too much is still bricks 2 ticks later, for 51 J.

Worth knowing for the cross wall: where loose pieces kept their old strength, the tank broke through in all three mid drives; with main's weak pieces, in none. Not looked into.

## 2 What real houses of that mortar do

- **They fall to single bricks, from the fall.** "In most cases the fallen debris had collapsed into individual bricks, rather than as larger chunks of masonry debris and the mortar readily crumbled when subjected to finger pressure"; parapets in better mortar stayed whole ([Griffith, Ingham and others 2010](http://aees.org.au/wp-content/uploads/2013/11/55-Griffith.pdf)). Lime mortar of six damaged buildings: 1.1 to 5.9 MPa in compression ([Dizhur and others](https://bulletin.nzsee.org.nz/article/download/261/247)).
- **Lying, they do not go on to fines.** In a photographed heap that nothing drove over, whole bricks and halves are about 70 % of what one sees, lumps in mortar 8 % beside several slabs of a metre, small bits and fines 10 % (COUNTED, `tmp/art/heap/mix/photos/SOURCES.txt`).
- No survey of debris sizes of collapsed brick houses was found.

So weak lime mortar really gives single bricks, and the blow of landing does it. The game has it the other way round: landing breaks nothing (`press.rs`, StandIn: "a lone chunk has no law for a blow"), lying breaks nearly all. By the row's own numbers a fall of 1.4 cm holds the energy to open every joint (DERIVED, 250 J/m³ over 1,845 kg/m³), so a true law of landing in this mortar would take the house to bricks again. **Big pieces that survive a fall are a choice for a better mortar, or for the game; that choice is the owner's.**

## 3 The law

Today, in `read` (`src/debris/press.rs`): past a section's strength a chunk is `Yielding` for good and returns `share × pressed`. Change that one line:

```rust
// A cracked chunk bears at least what its own rubble would: destroying matter does not strengthen it.
let bears = units.rubble.bears * outline(block, body.rotation) * transfers.dt();
yielding.most = (share × pressed, or nothing where its own weight already asks too much).max(bears);
```

- `outline` is the area of the chunk seen from above, by `fracture::convex_hull`, which the rubble already uses. Yielding, counting work and leaving stay as they are.
- **No new number.** `bears_pa`, 89.5 kPa, is in the row (Derived): what a track has pressed it bears again. No rule by who presses, no count, no timer.
- **What follows from it.** A neighbour's 3 to 10 kN rests on the piece. A track does not: a flush piece takes about the bearing, a proud one several times that. A 400 kg piece that lands flat on another crushes it from about 3 m/s (DERIVED, stopped within one step). A second pass grinds where it drives.
- **StandIns.** A cracked piece over a gap keeps its shape instead of folding in two. Its bearing is taken over the whole outline, however it lies. A blow is read as a press over one step, so its force depends on the tick, as now.

### What it would do (from the arm where nothing gives)

There each piece's hardest press was recorded against its own rubble's bearing. Where pieces may give, the others are pressed less, so these are ceilings, save that a stuck tank pushes on for a minute.

| |Crushed on main|Pressed past their bearing if nothing gives|Of main's crushed, past it already|
|---|---|---|---|
|Fell|202 chunks, 52.1 m³|66, 16.5 m³ (22 % of the house)|13 %|
|Side, three drives|169, 43.2 m³|117, 28.9 m³|18 %|
|Mid, three drives|87, 19.1 m³|199, 48.0 m³ (the tank stuck and pushing)|31 %|

So the fall is settled. For a driven house the gain lies between a third and four fifths on the side line, and is not bounded on the mid line: only the built law can say.

### Price

|Three houses down at once|Bodies a house|Awake, 20 to 44 s|Tick then|Tick at the end|
|---|---|---|---|---|
|Main|126|344|47 ms|29 ms|
|Old strength for loose pieces: nearly the law's heap|223|520|60 ms|29 ms|
|Nothing gives|290|493|30 ms|3 ms, all asleep|

MEASURED. The law's own heap: at least 224 bodies a house (DERIVED, 290 less 66). Budget 31.25 ms, target 18.75: main is already past it in this test. One driven house: 8.7 ms on main's side line, 8.5 with the old strength, 8.7 where nothing gives.

**The bodies are not what costs; rubble under them is.** An awake piece costs 126 µs on main and 52 µs where there is no rubble (DERIVED from the table, 3.7 ms of empty tick taken off), and pieces lying on rubble do not fall asleep: 212 are awake 70 s after the fall. Why was not looked into. It is the next thing to mend, law or no law, and would pay for the bodies.

For clients: a chunk kept whole saves its 90 small bricks (DERIVED, 27,341 over 303). More bodies on the wire: not measured, the drives had no client.

Lines (GUESS): +15 in `press.rs`, −5 (the case "no bound"), +45 of tests.

### It is wrong if

- a house down with no tank still goes to rubble by more than a third;
- the tank stands or climbs where main's gets out of the house (side line, 3 of 3). Where nothing gives it stuck in 5 of 6, but on pieces pressed with a median 3 to 4 times their bearing, which the law lets go;
- pieces are seen sinking into each other.

### Rejected

|Way|Why not|
|---|---|
|Give loose pieces the old strength|Two strengths for one mortar, and still 24 % rubble, whole to bricks in 2 ticks|
|Part at the failed section, halves as server bodies|The truest answer to bending. But one cut each is up to 229 more bodies a house, 12 to 29 ms awake (DERIVED): what the 0.8 m choice of December saved. A client may draw the crack instead|
|Only raise the work, by the bricks' friction|The right size is some 8.5 kJ, not 59 J (DERIVED: the bearing times the 1.4 bulking's growth of 0.24 m³). But at 3.4 kN returned, neighbours would sink 2.5 m into the piece to pay it|
|Tanks crush, pieces do not|A rule by who presses|
|Crush by bearing alone, and delete `sections.rs`|Some 700 lines less (GUESS), and the same answer in 359 of 382 cases (MEASURED, 94 %). But then the mortar no longer decides how a loose piece breaks. Take it up once the owner has settled the mortar|

## 4 How the small pieces come loose

**Why it looks scripted (READ).** `Rubble::strew` deals units evenly over the cells that rose, in two box sizes, and `Scene::run` plays each one: a straight line eased at the end, a parabola for height, a turn to lie flat, all begun in the same instant. None has a speed of its own, a spin, a contact or a bounce. The approved page plays its small bits too; only its lumps are bodies.

**The new way**, on `tmp/art/heap/scatter/index.html`, beside today's:
- What squeezes drives out what is free at the sides, at the speed the gap closes times width over height; what is underneath stays. Each bit draws its share from the exponential spread measured in packed grains ([Mueth and others 1998](https://arxiv.org/pdf/cond-mat/9902282)), heavy ones slower.
- The push acts off centre and gives the spin. Bits tumble, land on an edge, tip and rock to rest.
- Lumps, halves, whole bricks, bats, shards, chips and crumbs, each with its own mass and shape. Lumps and halves break again on a hard landing and shed chips.
- No film of close masonry breaking was found under a free licence, so it is judged against photographs and by eye.

|Per crushed chunk (MEASURED on the page)|Today|New, HIGH|New, LOW|
|---|---|---|---|
|Rigid bodies, most|20 to 36|39 to 56, cap 56|16, cap 16|
|Light bits, own small solver, most|0, and 37 to 41 played|148 to 220, cap 220|56, cap 56|
|Bits drawn|52 to 94|480 to 600|390 to 410|
|Triangles|2,800 to 4,900|24,000 to 28,000|21,000|

Solver, JavaScript on a hosted Mac, worst step: 4 to 9 ms on HIGH, 1 to 3 ms on LOW. Native cost and a real GTX 1650: not measured. The caps must hold for a client, not for each chunk: at 500 true shapes a chunk the 8,192 bits of today's limit last for 16 chunks, and older ones have to go into the rubble's surface.

**Would anybody call it scripted?** Not the track and the blow: bricks leave at different speeds, turn, and land differently. **Still weak:** in the 3 m fall the lowest bricks stay stacked in their courses and the top lumps ride or roll off them for about 0.3 s; in the blow the far part stays standing in tidy courses; on LOW bits sink into each other. Bounce, breaking speed of lumps and the chance of chips are ASSUMED.

## 5 As built

### The law

As in section 3, with one term more. With 59 J as the whole price 54 to 62 % of a fallen house still went to rubble (MEASURED): one step past the bearing does some 600 J. So a press now also pays for the room the rubble takes beyond the piece, against the bearing: 0.4 of its volume times 89.5 kPa, 8.5 to 9 kJ a piece (DERIVED; both numbers stood in the row). In section 3's table of rejected ways that term alone had failed; with the floor it holds.

The module says what it does not know: a lone piece has no law for a blow, its own landing included, so big pieces outlasting a fall is the owner's wish and no fact about that mortar.

MEASURED on the same drives. Means, range in brackets.

| |Main|Built|
|---|---|---|
|Fell, no tank: rubble (five starts; ten)|70 % (69–72), 198 chunks (193–204)|6 % (4–8), 22 (16–27)|
|Whole pieces left there|10 %, 31|74 %, 207|
|Side, end, out and back (three starts each): stands, pieces, rubble|77, 4, 19 %, 56 chunks|70, 15, 14 %, 39 (29–55)|
|Side: the tank gets out of the house|5 of 6|3 of 3|
|Mid: the tank gets through|1 of 6, then 48 % rubble|1 of 3, then 22 %|
|Fell: awake 73 s on|0 to 339, mean 175, of 370 pieces|nine starts 0, one 210, of 820|
|Fell: pairs more than 20 cm into each other at the end|0 to 1|0 to 1|

The tick with three houses down at once was never measured for main and the final form on one machine, so in two steps, each on the same starts and machines:

|Three houses down at once|20 to 30 s on|The last 10 s|
|---|---|---|
|Main, five starts|45 ms (31–58)|30 ms (4–56)|
|The form before the last cut|25 ms (18–34)|14 ms (6–20)|
|That form again, ten other starts, a faster machine|22 ms (15–40)|8 ms (5–17)|
|The final form beside it|18 ms (6–31)|6 ms (4–16)|

An awake piece costs 36 µs where main's costs 112 (the form before, same machine).

The bar of section 3 holds: the fall leaves 6 % rubble where a third was the limit, the tank gets out on the side line, no piece ends inside another (the count at the run's end). Section 1 had one start for the fall and section 3 "at most 66 chunks" for the law; these stand in their place.

**A flat piece on the ground does not stand rigid either.** A slab 2 m wide and 0.2 m thick, flat on the ground under a plate of 1.1 to 3 times what its rubble bears, is crushed within 6 to 10 steps (MEASURED, a test rig): the solver puts the plate's weight on two or three of its corners, another two each step, and that bends the slab past what its sections hold. So one rule has no test through the solver: that the sections are asked in every step past the bearing. A law that asks them only after a step in which the bound fell short passes them all.

### How deep a track goes in

The price is paid by going in: 0.4 of the piece's volume over its outline, some 22 cm for the mean piece (DERIVED), where main's track went in 1 cm. MEASURED on a piece of half a ton in the left track's way at 3 m/s, main 171f82c3d merged in: lying flat (0.38 m high) it is crushed 0.2 s after the track meets it, on edge (0.68 m) it is first pushed over and some 0.5 m along, and crushed after 0.4 s. At the last step the belt's rest face stands 25 and 17 cm in the piece. That counts the give of the belt's own springs, which takes no work from the piece: the track goes in 4 to 5 cm a step while the count stands still.

**Seen from the side it does not stand in the block**: the drawn belt bends up over the piece and lies on its top edge, then the loose bricks take its place (`pictures/m-flat.jpg`, `m-edge.jpg`, `m-close.jpg`, every 0.05 s).

### Why pieces on rubble never fell asleep

**Each step stood them on other points.** Avian keeps the contact points of two bodies while they hardly move on each other, and takes only their depth anew (`vendor/avian3d-0.8.0-overmatch/src/collision/narrow_phase/system_param.rs`, `'recycle`, its own words: "This has a huge impact on the performance and stability of stacks and resting bodies"). The game had switched that off (`avian_ext/narrow_phase.rs`, `recycle_distance: 0.0`), for the belts' sake. So every step found new points under a still piece, and the heap crept: real slow motion, median 4 to 23 mm in 20 s, a tenth of the pieces 8 to 13 cm (MEASURED). With the law alone 500 to 770 of some 800 pieces were awake at the end, 47 to 68 ms a tick, three starts of three.

**The mend** is Avian's own setting back, and the rule of which pairs may use it, for Avian looks only at the two bodies' motion:
- pieces among each other, on rubble and on ground may; a tank may not (its turret turns on a hull at rest), nor a pair whose hook reads this step's state (the belts');
- a bed of rubble that rises forgets what lay on it, and so does a building that loses a chunk: its centre of mass moves, and the kept points are measured from there;
- two bodies that land on each other are met anew, whole, for the law of landing reads every point;
- a kept point's place and closing speed are read anew, for the laws of landing and pressing.

No damping, no count of time, no threshold, no rule by kind of body, no line in the engine.

**How sure.** A house counts as at rest when no sixty of its pieces are awake together. That this is the cause: on the same three starts 1 of 9 houses was at rest after 70 s without kept contacts, and 9 of 9 with Avian's setting. What the rule's details add is not settled, and most likely nothing: sixteen forms were tried over six runs, three to ten starts each, and every one rests 80 to 100 % of the houses. Twice a detail looked decisive and more starts took it back:
- a kept point's place left as Avian found it: 66 of 66 houses at rest, then 26 of 30, the same as with the place read anew;
- kept pairs left out of the reduction of contacts, so that their points do not wear away: first thought the cure, then 26 of 30 against 30 of 30 without it. So its rule was written down before one more run on ten unused starts: it goes unless it rests more houses. 28 of 30 with it, 29 of 30 without, the tick no dearer without. It went.

**After two readers** (MEASURED, ten starts an arm): with landing pairs met anew 29 of 30 houses come to rest, without 27, the tick the same or cheaper, so that stays. The moved centre of mass was a real fault (pieces on a part that stays were pushed by up to 1.1 m, DERIVED by the reader) and is mended, but it is not what keeps a house awake: three starts with the mend and without it gave every crack and every crushing bit for bit alike.

**Looked at and not it** (MEASURED, each its own arm): asking a cracked piece's sections in every step, and not only past its rubble's bearing, which would spare one step of yielding where they hold more than the rubble (some 250 more pieces awake 20 to 30 s on, 41 ms a tick where the form as built had taken 18 on a faster machine); how the last step's push is handed from old points to new (handing over what vanished points held made it 4 to 10 times worse), how many points a piece has on rubble (fewer make it cheaper, not calmer), and how a cracked piece shares its bound.

Rubble beds now take part in the reduction of contacts too: an awake piece costs 15 to 20 % less for it (36 µs for 42, 44 for 56, two machines).

The reduction's hull tolerance, whose 10 mm had no recorded reason, was swept at 2, 5 and 20 mm on three starts each, in the form before the last cut: 8 of 9 houses at rest at each, and the same price.

### Still weak

- **One house in some thirty still stays awake** on one or two rattling pieces, 15 ms a tick instead of 4. Why is not known; the moved centre of mass and the landing rule are not it.
- **The seconds of the fall itself** stay over the budget of 31 ms: the worst hundredth of ticks takes 38 to 53 ms, main's 54 to 72.
- **A lone piece has no law for a blow**, its own landing included.
- **The fallen heap looks clean**: big blocks and the roof nearly whole, hardly a loose brick between them. Main's has too many, this has too few.
- **More than twice the bodies** of a fallen house go to the clients; what that costs on the wire was not measured.
- On the mid line the tank still mostly stops at the cross wall, as on main. In the three mid drives where loose pieces kept their old strength it broke through each time (section 3, rejected for other reasons): a lead for the cross wall's own question (#653).

## 6 For the owner

1. Settled: the mortar stays the old weak lime (31 December), and a house must not grind itself fine. That big pieces outlast their own fall is that wish, not a fact about the mortar.
2. Open: whether the page's way of coming loose is the one to build.
