# A crushed heap still carries the tank: the pour (2026-12-27)

Subject: the game's rubble, game state only. READ: in source. MEASURED: from game runs or assets. DERIVED: arithmetic.
"Desk": a small model of flat square slabs, not the game. "Page": the owner's page, `tmp/art/heap/index.html`, run without drawing at 8 km/h from three nudged starts unless a line says otherwise; its pieces are real bodies, but its tank and its breaking rule are its own, not the game's. GUESS: neither. Nothing here has been built in the game or timed.

## For the owner

1. Crushing stops being a disappearance: the piece turns into its own broken brick, which takes about 1.4 times the room, lies where it broke, and carries the tracks.
2. It is your sim and view split: the server keeps one plain surface, and each player's machine lays real bricks on it.
3. On the first pass a wall piece lying on the ground lets the track down from 25 cm to 17 cm, not to the floor. On the page a 1.5 m heap leaves the track about 100 cm up on the first pass; today's rule leaves about 70, and on the second pass almost nothing.
4. The second pass takes about 30 cm more. After that it stays a firm mound of 55 to 85 cm that you still climb, ten passes on.
5. It should usually cost the server under a tenth of its free time, and a player's machine a little more than today's loose bricks.
6. The biggest doubt: high in a heap the bricks fall into the gaps below, so each breaking piece still drops the track by about its own thickness (page: 28 cm, against 44 today), though not to the floor.
7. At first only the tracks feel the brick, so the hull may dip up to about 10 cm into a mound it straddles. On the page, straight over the middle at 8 and 20 km/h, it did so by at most 3 cm, for under 0.3 s in ten passes.
8. Between the whole pieces and the brick lie half-size pieces, each player's own: the tank knocks them about, and they never hold it. About 90 lie on the page's heap.
9. We can measure both doubts from one run before building anything.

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

Without the brick kept at each node, a piece that worked its way out of the brick left a hollow nobody owed: the page's heap grew by 8 to 17 %. With it, the sum is right within 3 % (page).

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
| Heap 1.5 m high, its middle (page) | 150 | 98–103 | 64–78 | 56–75 | 66–75, then 0–21, then 0 |

- From the second pass to the tenth the page's heap stays between 56 and 83 cm: a whole piece working up or breaking still moves it by about 10 cm.
- The desk said 55 to 85 cm after one pass. It has the press take nearly every chunk at once; on the page about 20 of the 50 that break do so before the track first reaches the middle.
- The answer is not sensitive: `k` from 1.33 to 1.67 moves the 0.5 m row from 25 to 29 cm, `s` from 0.4 to 0.6 from 24 to 28 cm (DERIVED).
- **The weak spot:** inside the heap the typical drop at one crush is 28 cm, against 44 today; one in ten is over 56 cm, against 75 (page). On the ground it is 21 cm, against 25, but only 6 pieces broke there. The desk gave 26 against 27, so the pour helps here more than it said, but large drops stay.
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

- `present_record` applies the entry at the shared cursor: the chunk's mesh goes, its bricks fall and the surface rises in one frame.
- Drawn belts and wheels, loose bricks, the free camera's ground stop and the aim ray read ground plus fill through the same functions.
- Bricks lie with their tops at the carrying surface; under them one skin a tile, a brick lower. Nothing but pieces and bricks is drawn above what carries.
- **Cost:** today's bricks (at most 8,192) and one mesh a tile, rebuilt only on a crush: 0.1 to 0.2 ms on a GTX 1650 (GUESS).

## The middle layer: half-size pieces

Two to four from one whole piece, made on each player's machine when it breaks. They stand where the game's loose bricks stand today: no collider, nothing on the server, and no two players need see the same one. Built and measured on the page only.

**Laws**

1. **One way.** They read what is drawn: the brick's surface, the whole pieces, the belts, the hull. Nothing reads them, so they cannot carry, lift, stop or slow a tank or change the surface.
2. **Born** from `Event::Crushed`, where the whole piece was and moving as it moved. The cuts are made before play. No brick is drawn where one lies.
3. **Knocked.** Each is a small rigid body. What it is found inside puts it out, and drags it along by friction. The soles and side edges of the shoes are tried against its faces as well as its corners against the tank: a flat face has no corner to be caught by, and without this the track cut through them. It leaves no faster than what struck it, but for the bounce; a whole piece shoves it no harder than the tank goes.
4. **Under a track** it goes down into the brick or is squeezed out sideways, as loose bricks are today (READ: `crumbs/motion.rs`). With no way out for 0.08 s it breaks into bricks; pinned under a whole piece, after 1.6 s.
5. **On brick.** Brick running out of a breaking piece takes along what lies on it. Brick rising round one leaves it where it is, and brick rising over one hides it.
6. **No wall.** They find no hold on each other, so one on top slides off. One that still stands higher over what carries than its own size sinks slowly in between the others.
7. **Still at rest.** It is held exactly as it lies until the tank reaches it, a neighbour is pushed into it, or what it lies on moves. On one whole piece alone it rides with it (as `Place::On`, READ).
8. **Drawn smoothly.** A whole piece is drawn a little behind the simulation, mostly under 2 cm and at worst 12 for a moment (MEASURED), a half-size one by up to 0.7 cm. What only shakes is so drawn still. The half-size pieces meet the whole ones where they are drawn; the tank feels the simulation, never the drawing.

**How many: a reason, not a budget.** Rubble takes `k` = 1.4 times its wall's room here and at most 1.67 lying loose. So what stands on top of the surface may add at most 0.27 times the wall that was crushed. A part beyond that is never made, and stays brick. On the page that is 79 to 94 after two to five passes, about 12 for each cubic metre crushed (DERIVED).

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

**What it does** (all MEASURED on the page: five passes, three starts, against the drawn track, wheels and hull)

- The tank and the whole pieces move the same with it and without it, to the last digit, at 8 and 20 km/h.
- 142 to 158 are made and 53 to 66 break.
- All lie still within 2.2 s of the tank's last touch; once in 15 times not before the next pass, while a whole piece among them still crept. At rest none moves at all.
- Trembling (five turns of over 3 mm in half a second): 5 % of the time they are awake, nine tenths of it within half a second of the tank's touch.
- Nothing flies: up to 7.6 m/s, for moments, where a whole piece falls on one; none rises over 55 cm.
- One lies over 3 cm inside the drawn track for 3 piece-seconds in all fifteen passes, never longer than 0.17 s. The worst, 12 cm, is where a wall piece breaks with the track already in it. Wheels: up to 12 cm, never over 3 cm for longer than 0.1 s. Hull: up to 9 cm, for at most 0.4 s.
- At rest one can lie up to 10 cm inside another, half-size or whole: cheap contact, and it shows close by.
- At most 1.5 % of the time one stands higher than its own size, by up to 23 %; with the ground under it read more strictly, 3 to 9 % of the time.
- All that is drawn takes 1.62 to 1.64 times the room of the wall that broke.

**Cost** (MEASURED on the page, one heap, headless, on a Mac busy with other work): 0.27 to 0.80 ms a step at 120 steps a second, one step in ten over 0.6 to 2.0 ms, with 5 to 17 moving on average and 71 at most. The page held 56 to 60 frames a second. What costs is what moves; a heap at rest costs only its drawing, about 1,050 triangles a piece. In the game: 0.15 to 0.5 ms a frame while a tank works a heap (GUESS: compiled code at a third to a tenth of the page's time).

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
2. **Wire, drawn belts and wheels, loose bricks.** The owner drives it here, on a plain skin.
3. **Pieces, rounds, camera and aim;** then the look.
4. **The half-size pieces,** once the surface, the belts and the bricks are drawn from it. Refuted by over 0.5 ms a frame at one heap on a GTX 1650's machine (GUESS), or by the owner's eye.

Tests, each naming what a mutant breaks: a pour adds exactly `k·V` of free room; no node rises above the chunk's top; no side exceeds `s`; two orders of the same entries give one surface; a late joiner's surface equals the server's; a resting tank wakes when its ground rises.

## Where it may be wrong

- **High in a heap** (the weak spot above). Real bricks would partly stay on the slab below; a height map cannot hold them there.
- **It may be no calmer than today where the tank comes down off the far side.** Peaks of 14 to 25 m/s², against 24 to 30 today (page): three starts are too few to call it better. Step 1 measures it in the game.
- **It never gives.** No rut, no berm, nothing scraped by a pivot.
- **The hull passes through it:** straddling a 57 cm lane at 47 cm of clearance overlaps 10 cm (DERIVED; the clearance is draft 3's).
- **Matter pushed out of the fill** leaves a hollow until the next pour near it. Brick poured beside a standing wall can reach about 10 cm past it.
- **Ground steeper than 27°** gives a pour no foot. I did not check whether any building stands on such ground.
- **Rounds and bursts** neither move fill nor feed it: `Event::Dust` still leaves nothing.
- **The desk heap** has no tilted pieces, no sliding and no real press law. Read it as a direction and a rough size.

## Rejected

- ~~Ground flat: after many passes the heap packs down and spreads.~~ The owner chose the firm mound (2026-12-27).
