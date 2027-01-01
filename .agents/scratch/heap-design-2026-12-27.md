# A crushed heap still carries the tank: the pour (2026-12-27)

Subject: the game's rubble, game state only. READ: in source. MEASURED: from game runs or assets. DERIVED: arithmetic.
"Desk": a small model of flat square slabs, not the game. "Page": the owner's page, `tmp/art/heap/index.html`, run without drawing at 8 km/h from three nudged starts unless a line says otherwise; its pieces and its running gear are real bodies in one contact solver, but its tank and its breaking rule are its own, not the game's. GUESS: neither. Nothing here has been built in the game or timed.

## For the owner

1. Crushing stops being a disappearance: the piece turns into its own broken brick, which takes about 1.4 times the room, lies where it broke, and carries the tracks.
2. It is your sim and view split: the server keeps one plain surface, and each player's machine lays real bricks on it.
3. On the first pass a wall piece lying on the ground lets the track down from 25 cm to 17 cm, not to the floor. On the page a 1.5 m heap leaves the track about 70 cm up on the first pass; today's rule leaves about 40, and from the second pass on nothing.
4. From the second pass on it is a firm mound of about 60 cm that you still climb, the same ten passes on.
5. It should usually cost the server under a tenth of its free time, and a player's machine a little more than today's loose bricks.
6. The biggest doubt: high in a heap the bricks fall into the gaps below, so a breaking piece still lets a wheel down by about 16 cm (page; 20 today), though not to the floor.
7. At first only the tracks feel the brick, so the hull may dip up to about 10 cm into a mound it straddles. On the page, straight over the middle, it did so by at most 6 cm, for 0.6 s in ten passes.
8. Between the whole pieces and the brick lie half-size pieces, each player's own: the tank knocks them about, and they never hold it. About 90 lie on the page's heap.
9. A wheel weighs what it weighs and pushes a piece as hard as the piece pushes it, so a piece shoved into the track is pressed down or aside instead of throwing the wheel up. The game's drawn wheels have a milder form of that leap; its driving does not.
10. A wall piece comes apart along its mortar: it cracks under the load, clumps of bricks fall and collide, and bricks, halves, shards and chips run out under them, with fine brick in the gaps.
11. We can measure both doubts from one run before building anything.

## The choice

The pour (draft 3), with two repairs: the cap from draft 1, and room for the pieces already there.

| | Trodden fill (1) | The chunk stays (2) | **The pour (3, repaired)** |
|---|---|---|---|
| Tank stays up, low rubble | yes | yes | yes |
| Tank stays up, high in a heap | drops onto the next piece | **best: the chunk is still there** | drops onto the next piece |
| Heavy and calm | belts on a sampled surface | rigid bodies until they lie still | belts on a sampled surface |
| Belly | needs a new force map | may hang: the chunk no longer goes away | cannot hang on brick; may overlap it |
| New laws | packing, loaded slope, flow, belly force | packing, squeezing out, shape change, load export | one: pour and keep |
| Sent | changed nodes, 240 B a crush (GUESS) | a shape, then each lowering | one height, 2 to 3 B a crush |
| November's faults that could return | flow, wakes, cost | jolts from rigid contact | the hull inside the fill |

- **Draft 1's own table argues against its extra laws:** its lone panel stands at 0.26 / 0.26 / 0.26 m after 1, 2 and 5 passes on one line. Packing and flow buy nothing the owner would see.
- **Draft 2 is truest high in a heap**, but it swaps a collider under load, adds bodies, and puts back what the crush was added to remove: a belly held up by a chunk. Its core is the fallback (step 0).

### Attacking the pour: three weak claims, checked

1. **"The lift is only a few centimetres."** Not as drafted: crushed in a lane already filled, a chunk's brick could rise above the chunk's own top, under a standing track. **Repaired** by the cap. What is left is soft: the springs already sag 17 cm at rest (READ: 173 mm of droop at 1.2 Hz), so 8 cm more under one wheel adds about 46 % to that wheel's load (DERIVED), well inside the 0.2 m stop. A belt still finds a surface up to 0.5 m inside it (READ: `PROBE_REACH`).
2. **"The end wheels meet nothing."** Half true. The belts skip only links with no spring band (READ: `StationLink::sprung`), those beyond the end wheels' centres; the approach runs do carry. Against a full 27° bank the front wheel leads by 6 cm, the rear idler by 13 cm (DERIVED, Tiger geometry as the fixture).
3. **"A slab lying flat is spared, so few chunks go."** Contradicted: flat chunks went in about 1 s, and 8 to 10 of the yard heap's 12 in one crossing (MEASURED, `pin-need-verdict-2026-12-25.md`). So the figures below assume the press takes nearly all it touches.

Also corrected: draft 3 let brick and pieces share the same space, which loses matter. Counting the pieces' room leaves a heap about 10 cm higher (desk).

## The law

Crushing changes the form of matter, never its amount. When a chunk of solid volume `V` is crushed at its recorded lay:

- `h(n)` is the carrying surface at grid node `n`, `d(n)` the plan distance to the chunk's outline (zero inside), `T` the chunk's highest point.
- **Pour.** The brick takes the shape `y(n) = min(T, a − s·d(n))`: a flat top over the chunk, sides at slope `s`. Find the one height `a` at which the free room between `h` and `y` holds `k·V`. Free room is what neither a piece, standing matter nor brick takes, below `h` as well as above it: each node also keeps the brick it holds, so a hollow is filled before the surface rises, the crushed chunk's own first.
- **Keep.** `h(n) ← max(h(n), y(n))`.

Without the brick kept at each node, a piece that worked its way out of the brick left a hollow nobody owed: the page's heap grew by 8 to 17 %. With it, the sum is right within 2 % (page).

What follows: no brick rises above the piece it came from, so no crush throws a tank. No side is steeper than `s`, so nothing slumps or flows afterwards. A heap fills from the bottom up among its surviving pieces. Order and repetition cannot make two machines differ.

| Number | Value | Job and source |
|---|---|---|
| `k`, bulking | 1.4 | Derived: rubble masonry takes 1.33 times its wall volume packed, 1.67 loose (draft 3's table, not re-read here) |
| `s`, slope | 0.5 (27°) | Derived from a textbook bearing form for both tanks' ground pressure, on deep level fill: weak |
| Grip, rolling | the gravel row (0.712) | StandIn: broken brick has no row of its own |
| Node spacing | 0.25 m | Resolution |

`k` and `s` live on the material beside `units`; a material with units and no `k` or `s` is refused at load. Wood has no units, so nothing changes for it.

### What it leaves

| Height under the track, cm | Start | Pass 1 | 2 | 5 | Today |
|---|---|---|---|---|---|
| Wall piece 0.25 m thick, on the ground (DERIVED) | 25 | 17 | 17 | 17 | 0 |
| Wall piece 0.5 m thick, on the ground (DERIVED) | 50 | 26 | 26 | 26 | 0 |
| Heap 1.5 m high, its middle (page) | 150 | 66–75 | 60–64 | 61–64 | 40–45, then 0 |

- From the second pass to the tenth the page's heap stands at 61 to 64 cm in each start, the same to the centimetre; at 20 km/h at 58 to 63 (five passes).
- The desk said 55 to 85 cm after one pass. It has the press take nearly every chunk at once; on the page 22 to 24 of the 50 to 55 that break do so before the track first reaches the middle.
- The answer is not sensitive: `k` from 1.33 to 1.67 moves the 0.5 m row from 25 to 29 cm, `s` from 0.4 to 0.6 from 24 to 28 cm (DERIVED).
- **The weak spot:** when a piece breaks inside the heap, a wheel over it goes down 16 cm within 0.3 s, against 20 today; one in ten over 32 cm, against 33 (page). On the ground 13 cm, against 18. So the pour takes little off a single drop; what it changes is where the drops end.
- All brick chunks today are 0.25 m thick (MEASURED, `house_1` and `hall_1`). Lying flat within 2 m of its walls (GUESS), a house's brick makes 0.6 of one layer, a hall's 0.9 (DERIVED), so most crushes should happen on or near the ground, where the pour is strong.

## Server

- **`src/fill.rs`, resource `Fill`:** sparse 4 m tiles of node heights, present only where something was crushed. It offers `pour`, `keep`, `facet`, `height_at`, `cast_ray` and nothing else.
- **One writer:** the commit in `debris::retire`, in entity order, where `Event::Crushed` is written. Reading the pieces' room runs in parallel; the solves follow one another, since each reads the last one's surface. The chunk goes and its brick arrives in the same step.
- **Record:** `Event::Crushed(chunk, lay)` gains `a`, in mm from the lay. The free-room count and the brick each node holds stay on the server; a peer needs only `a`. No tiles or snapshots are sent; a late joiner folds the ledger it already gets, and `Record.generation` clears it. `PROTOCOL_REV` moves.
- **Belts:** `ColumnOracle` takes the higher of the terrain facet and the fill facet; `ground_at` returns the fill's row where fill stands; the slope bound in `profile_may_hit` includes `s`. A pour wakes a resting tank whose belts stand over it: `Rest::support_changed` finds tanks by collider, and this ground has none (READ).
- **Pieces:** a tile collider on a new `Layer::Fill` meets only `Debris`. A contact already deeper than 5 cm is dropped (Resolution): what falls on brick is held, and a piece it rises round stays bedded instead of being thrown out.
- **Rounds:** the march takes the nearer of `HeightGrid::cast_ray` and `Fill::cast_ray`.
- **Hull, stops and side plates** do not meet fill at first. A rigid fill was November's source of jolts: 54 to 180 m/s² from the solver against 7 to 13 from the belts (MEASURED).
- **Cost:** about 290 lookups a tank a step, 10 to 15 µs (DERIVED from a GUESS of 30 to 50 ns); about 0.1 ms a crush (GUESS), at about one crush in two seconds a tank. No body is added, and fill at rest costs nothing.

## Client

- `present_record` applies the entry at the shared cursor: the chunk's mesh gives way to its clumps and half-size pieces, its small brick falls and the surface rises in one frame.
- Drawn belts and wheels, loose bricks, the free camera's ground stop and the aim ray read ground plus fill through the same functions.
- The small brick is cut out of a block settled before play ("How a piece comes apart", 6): a bit stands out of the carrying surface by at most 1.5 cm and 0.42 of its own radius. The fine stuff is one skin a tile, 8 to 16 cm lower, 4.5 cm where a track has rolled (GUESS, by eye).
- **Cost:** the bits as instances of 93 shapes, 6,600 on the page's heap after one pass and 9,900 after three, a quarter of them crumbs (MEASURED; today's bricks: at most 8,192), and one mesh a tile, rebuilt only on a crush: 0.1 to 0.2 ms on a GTX 1650 (GUESS).

## How the running gear meets pieces and brick

The law of the page. A wheel has a weight, a spring and a face, and goes where the pushes on it send it. Nothing places it.

1. **Pieces.** Eight road wheels a side, the belt over the drive wheel and the idler, and the belt's two straight runs between them are round bodies as wide as the belt, each hung on the hull by its own spring. They meet the wall pieces in the same contact solver as the pieces meet each other: equal and opposite pushes, friction, and the piece's own mass and support decide who moves.
2. **Ground and brick** hold a wheel up from below, read off the one height surface over the wheel's whole arc. Brick poured round a wheel does not lift it; it climbs out as it rolls, no steeper than brick stands.
3. **What the hull feels** is the springs. What presses on a piece, and through it on the pour, is at most the wheel's spring and weight: a blow is over when it has struck.
4. **The belt** is drawn round where the wheels are. It is never a surface that places them.

**What lost:** a wheel put, every step, on the highest thing under it. The piece never felt the wheel, so one that slid, tipped or was pushed under the track lifted the wheel at any speed. Easing or limiting that rise would only have drawn the same fault more slowly.

| MEASURED on the page, three starts, five passes | 8 km/h, placed | 8 km/h, this law | 20 km/h, placed | 20 km/h, this law |
|---|---|---|---|---|
| Quick rises of a wheel not explained by the hull or the slope, over 1 cm | 529 | 94 | 589 | 113 |
| Over 10 cm | 156 | 4 | 138 | 14 |
| Over 20 cm | 52 | 0 | 43 | 3 |
| Fastest | 26 m/s | 3.4 m/s | 27 m/s | 3.0 m/s |
| Hull's worst upward jolt | 14–25 m/s² | 14–15 m/s² | 20–25 m/s² | 15–18 m/s² |

- Most of what is left is a hanging wheel that goes up with the hull. The largest rise that shows is a middle wheel climbing the upright edge of a 284 kg piece, about 20 cm in 0.15 s, in every first pass at 8 km/h: a real step.
- Tank stopped on the heap: no wheel comes up more than 5 cm, and none without a piece breaking under the tank just then; placed, up to 39 cm, and without a cause (nine stops each).
- A whole piece still lies over 3 cm inside the drawn belt for 2.5 to 4.6 piece-seconds a run, at most 12 cm deep; placed, 8 to 10 piece-seconds.

GUESS: the springs and dampers of the two end wheels and the two runs, and the most each bears. The road wheels' spring and load are the game's (MEASURED).

### Does the game have the leap?

READ, not seen in play. **The driving: no.** A loose piece meets one belt face a side as a contact; the rows that carry a body share the support's load, and a row gives a body its overlap speed and no more (`src/track/contact/run_face.rs:9-17`). No wheel is a body, so none can be thrown.

**The drawn wheel: a milder form, yes.** `wheel_lift_target` (`src/track/wheels.rs:181`) puts it at the highest height that anything under its arc forbids, loose pieces as drawn included (`OnPieces`, `src/track/view.rs:165-178`), and nothing pushes the piece back there. `wheel_lift_step` (`wheels.rs:232`) then eases the rise at 45/s, settling in about 0.1 s. A piece that comes 20 cm under a wheel draws it up at 3.3 m/s, 30 cm at 5 m/s (DERIVED: rate × height / e). The game would need the drawn wheel to follow what the belt bears on there, which the support already knows link by link, instead of the highest thing drawn. Not designed further.

## How a piece comes apart

Drawn on each player's machine from `Event::Crushed` and the surface. Nothing here is on the server or felt by the tank.

**What a wall piece is:** bricks in a bond, held by mortar that is weaker than they are. So it parts along the joints, most clumps keep one to seven bricks, and about a third of the bricks at a crack break across (GUESS).

1. **Before it breaks** a piece under load is drawn as its clumps, their joints opening from where the track presses, up to 7 mm (GUESS). It breaks along the cracks one has seen.
2. **It breaks.** Two to four parts stay whole as half-size pieces (below). The rest falls as clumps, moving as the piece moved. Dust comes out of the joints.
3. **Clumps** are small rigid bodies with real contact with each other, the pieces, the drawn belts and the hull. They push nothing but each other. One that gets nowhere for a quarter second is at rest and costs nothing until something moves it.
4. **Loose brick holds a clump up to what it bears, and does not spring back:** what is pressed in stays in.
5. **Caught, it is crushed.** A clump the running gear closes on by 5 cm for 0.08 s, or a wall piece or half-size piece by 4 cm for 1.6 s, is brick from then on: the half-size pieces' law and numbers.
6. **The small brick** is cut out of one block, 2.25 m square and 86 cm deep, of broken brick of every size at once, settled with real contact before play and repeated over the heap. The carrying surface cuts through the block, and what reaches it is drawn where it lay. So bits lie on each other and not through each other, on a slope and at the foot too, and one that stays in sight as the brick rises has not moved. In play a bit only falls from the broken piece to its place, in the time a fall and a run-out over brick take.
7. **The fine stuff** fills the gaps, gathers in patches, runs out thin at the foot, and comes to a place only after the brick has. A track presses bits level by up to 2 cm; what stands out further is broken and gone.

**Known before play:** the cuts of each piece into clumps and half-size parts, and the settled block. **Live:** the clumps, for a second or two after each break, and only near the tank.

| Seen between the wall pieces, clumps and half-size pieces | Thin patch (what lost) | Every size (chosen) | More fine brick (offered) |
|---|---|---|---|
| Bare fine stuff, by the track / from the side / 18 m | 52 / 42 / 49 % | 29 / 22 / 33 % | 49 / 43 / 47 % |
| By the track: whole bricks and clumps, halves, shards, chips, crumbs | 8, 9, 19, 9, 4 % | 10, 17, 15, 25, 4 % | 5, 12, 10, 19, 4 % |
| Bits over 2 cm inside something else, after one pass / three | 5.8 / 3.0 % | 2.3 / 1.7 % | 2.4 / 1.7 % |
| Different shapes in sight | 37 | 89 | 89 |
| Longest side, smallest tenth / middle / largest tenth | 3.5, 6, 14 cm | 2.7, 6, 11 cm | 2.5, 6, 11 cm |
| Triangles a frame, mean over three passes by the track | 0.85 million | 1.51 million | not timed |
| A frame: middle, one in ten over | 10.3, 12 ms | 11.1, 13 ms | not timed |

All MEASURED on the page, one heap, first pass unless said. Shares are counted pixel by pixel. As shares of everything in sight, wall pieces included, the fine stuff is 11 / 7 / 12 % in the thin patch and 8 / 5 / 10 % now. The aim came from photographs of pulled-down brick houses (counted under a grid of about 50 points): over 12 cm 20 to 27 %, 6 to 12 cm about 20 %, 2 to 6 cm 30 to 40 %, finer 10 to 28 %.

- 85 pieces make 1,560 clumps, 18 a piece, 0.3 to 34 kg, mean 14. At most 166 lie on the heap and 154 move at once, 34 on average.
- Eight seconds after the tank has stopped beyond the heap, 3 or 4 of about 145 clumps still shake by over a centimetre a second. After 12 s 2 to 3 are still awake.
- A clump passes through the belt or a wheel for moments: about 3 clump-seconds a pass over 5 cm deep in a wheel, none over 0.3 s, on the hidden inner side.
- Nothing at rest hangs in the air, and nothing is drawn that the page does not own (counted after one, three and five passes, three starts). Up to three clumps rest with their middle 4 to 14 cm outside the corners they stand on.

**What lost.** The page offers the chosen mix, one with more fine brick, and the thin patch.

- *A thin patch of settled bits laid over the mound* (the owner: "it turned to soup"): one layer, bent to the slope. Large bits do not bend, so they were left out on the sides and at the foot, and the smooth skin under them was most of what one saw.
- *Single bricks at once:* perfect boxes that lie through each other (4,462 of 4,722 by more than 2 cm), since a brick placed on a height surface knows no neighbour.
- *All of it played back:* the clumps' fall worked out before play for a piece lying flat. Cheapest, and true on flat ground, but in a heap a piece lies at any angle on others: 421 of its 1,573 bits end more than 2 cm inside something.
- *Clumps over painted brick:* the clumps fall well, but between them the brick is a picture on a slope, and shows it close by.

**The game would need:** the clump cuts beside the half-size cuts, and one settled block a material (12,156 bits, 0.35 MB on the page), both from the asset build; the clumps in the same small solver as the half-size pieces rather than a second one (the page uses a full physics world for them); a cap on how many move, and coarser clumps further off. In the game: 0.2 to 1 ms a frame while a tank works a heap (GUESS).

## The middle layer: half-size pieces

Two to four from one whole piece, made on each player's machine when it breaks. They stand where the game's loose bricks stand today: no collider, nothing on the server, and no two players need see the same one. Built and measured on the page only.

**Laws**

1. **One way.** They read what is drawn: the brick's surface, the whole pieces, the belts, the hull. Nothing reads them, so they cannot carry, lift, stop or slow a tank or change the surface.
2. **Born** from `Event::Crushed`, where the whole piece was and moving as it moved. The cuts are made before play. No small brick is drawn where one lies.
3. **Knocked.** Each is a small rigid body. What it is found inside puts it out, and drags it along by friction. The soles and side edges of the shoes are tried against its faces as well as its corners against the tank: a flat face has no corner to be caught by, and without this the track cut through them. It leaves no faster than what struck it, but for the bounce; a whole piece shoves it no harder than the tank goes.
4. **Under a track** it goes down into the brick or is squeezed out sideways, as loose bricks are today (READ: `crumbs/motion.rs`). With no way out for 0.08 s it breaks into brick; pinned under a whole piece, after 1.6 s.
5. **On brick.** Brick running out of a breaking piece takes along what lies on it. Brick rising round one leaves it where it is, and brick rising over one hides it.
6. **No wall.** They find no hold on each other, so one on top slides off. One that still stands higher over what carries than its own size sinks slowly in between the others.
7. **Still at rest.** It is held exactly as it lies until the tank reaches it, a neighbour is pushed into it, or what it lies on moves. On one whole piece alone it rides with it (as `Place::On`, READ).
8. **Drawn smoothly.** A whole piece is drawn a little behind the simulation, mostly under 1 cm and at worst 7 for a moment (MEASURED), a half-size one by up to 0.7 cm. What only shakes is so drawn still. The half-size pieces meet the whole ones where they are drawn; the tank feels the simulation, never the drawing.

**How many: a reason, not a budget.** Rubble takes `k` = 1.4 times its wall's room here and at most 1.67 lying loose. So what stands on top of the surface may add at most 0.27 times the wall that was crushed. A part beyond that is never made, and stays brick. On the page that is 79 to 98 after five passes, about 12 for each cubic metre crushed (DERIVED).

| Number | Value | Source |
|---|---|---|
| Size, longest way | 37 to 56 cm, mean 47 | MEASURED on the page's cuts |
| Mass | 24 to 64 kg, mean 45 | DERIVED: volume at 1,800 kg/m³. A 0.25 m wall with broken corners gives no heavier at this size |
| Friction | 0.65 | READ: `materials.ron`, brick; a claim there, not a measurement |
| Restitution | 0.2 on ground and whole pieces, none on loose brick | READ: `crumbs.ron`, assumed there; none on brick is a GUESS |
| Give of loose brick under one | 3 cm | GUESS |
| Wait before it breaks | 0.08 s, under a whole piece 1.6 s | GUESS |
| Speed one is put out at, above the speed it came in | 1 m/s by the tank and whole pieces, 0.35 by the rest | GUESS |
| Friction of a shoe's edge on it | 0.3 | GUESS; at 0.65 the rising track carried one 1.4 m up |

**What it does** (all MEASURED on the page: five passes, three starts, 8 and 20 km/h, against the drawn track and hull)

- The tank and the whole pieces move the same with it and without it, to the last digit, at 8 and 20 km/h.
- 150 to 178 are made and 64 to 81 break.
- All lie still within 2.6 s of the tank's last touch at 8 km/h; at 20 km/h three times in 13 not before its next one. At rest none moves at all.
- Awake, one shakes (five turns of over 3 mm in half a second) 12 % of the time at 8 km/h; what shakes by less than 7 mm is drawn still.
- Nothing flies: up to 7.9 m/s, for moments; none rises over 66 cm at 8 km/h, 86 at 20.
- One lies over 3 cm inside the drawn track for 2.8 piece-seconds in all thirty passes, never longer than 0.28 s; the worst, 16 cm, where a wall piece breaks with the track already in it. Under the belly, out of sight, over 3 cm inside the hull for 2 to 3 piece-seconds in five passes, at worst 37 cm.
- At rest one can lie up to 10 cm inside another, half-size or whole, nine in ten under 4: cheap contact, and it shows close by.

**Cost** (MEASURED on the page, one heap, headless, on a Mac busy with other work): 0.27 to 0.80 ms a step at 120 steps a second, one step in ten over 0.6 to 2.0 ms, with 9 to 15 moving on average and 67 at most. What costs is what moves; a heap at rest costs only its drawing, about 1,050 triangles a piece. In the game: 0.15 to 0.5 ms a frame while a tank works a heap (GUESS: compiled code at a third to a tenth of the page's time).

**The game would need:** the cuts, made by the asset build from each brick chunk; this small solver beside `crumbs/motion.rs`; the drawn belt's outline and the hull's underside as planes, from the tank's data; and coarser meshes further off.

**Left out:** tracks shoving whole pieces aside. Those are the server's, so it would change what carries every tank; it does not come free with this. Until then a whole piece lies up to 12 cm inside the drawn track (MEASURED, page).

## What goes from today's code

- `press.rs`: the StandIn "crushed matter bears nothing".
- `crumbs.rs`: `Rubble::crush`'s random scatter and "the rest … never drawn". Bricks are laid on the pour instead.
- `crumbs/motion.rs`: its direct `HeightGrid` reads.
- Not brought back from November: the matter classes, flow, bearing law, tile messages and the choice of beds.

## Order of work, cheapest refutation first

0. **One hosted run, logging only.** For each crush: its lay, the free room under it, whether it lies on another piece, every tank's pose. The heap crossing, the hall ram, the two-tank shuttle; three nudged starts each. Fold the pours offline. The lines below are GUESSES.
   - Over a third of the crushed volume would still drop the track 15 cm or more: the pour does not answer the owner in heaps. Fallback: a crushed chunk stays a body while it lies on pieces, and pours when it reaches ground or fill.
   - Under 5 cm of mean height in the lanes after the first crossing: not worth building.
   - Hull or end wheels over 11 cm inside the fill (what November's best arm left) for over half a second: the hull's force comes before step 2. It is November's bounded pressure, `F = A · min(k_f·e + c·v, p_y)`, never a rigid contact. The recorded tank did not ride the brick, so a fail here is confirmed in step 1.
1. **Server arm:** the pour and the belts, no wire or drawing. Five passes, three nudged starts, against today. Refuted by: a drop over 15 cm at a flat 0.25 m chunk; upward peaks above today's; a tank standing at throttle over 4 s; a mean tick 0.3 ms worse.
2. **The clients, in six parts.** The owner drives after part 2; until then nothing of it lands.
   1. **The wire and the shown surface.** The record tells each crush's level, and every machine keeps the surface with the server's own function. Drawn belts and wheels, loose bricks and the free camera meet it.
   2. **The surface drawn,** with today's loose bricks laid on it. Stand-in for part 3.
   3. **The settled block of broken brick** shown over the surface. The strewn bricks go.
   4. **The half-size pieces,** on each client.
   5. **The clumps,** in the solver of part 4. Both refuted by over 0.5 ms a frame at one heap on a GTX 1650's machine (GUESS), or by the owner's eye.
   6. **The drawn wheel** follows what the belt bears on, not the highest piece under it.
3. **Rounds and the aim ray, together:** the ray finds what a round meets, and rounds pass through rubble until this step.

Tests, each naming what a mutant breaks: a pour adds exactly `k·V` of free room; no node rises above the chunk's top; no side exceeds `s`; two orders of the same entries give one surface; a late joiner's surface equals the server's; a resting tank wakes when its ground rises.

## Where it may be wrong

- **High in a heap** (the weak spot above). Real bricks would partly stay on the slab below; a height map cannot hold them there.
- **It is less calm than today**, since the heap is still there to climb: the hull's worst upward jolt is 14 to 15 m/s² against 6 to 13 with today's rule and the same wheels (page, 8 km/h, three starts). Step 1 measures it in the game.
- **The small brick seen close.** The block repeats every 2.25 m; half-size and wall pieces hide that on the page, a bare mound might show it. The fine stuff is a painted surface with some real grit on it.
- **Clumps through the track.** Belts and wheels push the clumps, but one caught between them and a wall piece passes through for up to 0.3 s before it is crushed.
- **The page's running gear is not the game's.** The game carries a tank on its belts' sampled surface and has no wheel bodies, so the page's wheel numbers say how the law behaves, not what the game will measure.
- **It never gives.** No rut, no berm, nothing scraped by a pivot.
- **The hull passes through it:** straddling a 57 cm lane at 47 cm of clearance overlaps 10 cm (DERIVED; the clearance is draft 3's).
- **Matter pushed out of the fill** leaves a hollow until the next pour near it. Brick poured beside a standing wall can reach about 10 cm past it.
- **Ground steeper than 27°** holds no rubble, and what goes over its brink is gone. A ditch beside a wall therefore stays empty unless one chunk's rubble fills it: in nature it would fill a little with each. Keeping what runs down would need a second level a pour, on the wire. The worst bank falls just as rubble stands: with 10 m of it below an ordinary chunk one pour reads 1,954 nodes, and 190 on level ground, in 1.2 and 0.12 ms (MEASURED, a test build on a hosted machine); a little steeper and it is 390. Round the two houses of the valley that stand by a bank of 1 in 1.8, no place within 16 m reads more than 504 for the largest chunk, where level ground takes 336. Looking for room all round would read over 20,000 (DERIVED).
- **Rounds and bursts** neither move fill nor feed it: `Event::Dust` still leaves nothing.
- **The desk heap** has no tilted pieces, no sliding and no real press law. Read it as a direction and a rough size.

## Rejected

- ~~Ground flat: after many passes the heap packs down and spreads.~~ The owner chose the firm mound (2026-12-27).
