# A shell leaves a mark with depth (#593): the design

28 December 2026. The game's damage model, its visual layer only; the simulation reads none of it. Code read at 3f5d45612, shapes tried in a copy of the surface mock-up page on both tanks. M = MEASURED, D = DERIVED, A = ASSUMED. Nothing was timed.

**Settled by the owner on 28 December: "Yes, into the game"**, for marks by shell type, stuck shells and lost outside parts.

## The landings

Each stands alone. **a is on main** (fa48aa3fc). **c waits** for one check: whether loose parts can use the damage model's own march and materials instead of a table of boxes beside it.

| | What lands | What goes | On the wire |
|---|---|---|---|
| **a** | Marks in the tank's shader, by cells, for the three outcomes | The flat pictures, their painter, their memory | Nothing |
| **b** | Stuck shells; what the round is in place of its calibre, with the traits our own shells have: core and carrier, a charge that bursts on the face | The calibre and the colours in the record | Protocol 130, next section |
| **c** | Outside parts: lost, cut, holed | | A record of its own, below |

HEAT, HESH and APFSDS stay on the page until a tank brings them.

**The wire, c:** beside the marks, a bit for each loose thing, the cuts (4 bytes each) and the holes in sheet (12 each, at most 32). It can wait for its own release.

## Landing b: stuck shells, and marks by what the round is

30 December 2026, read against main at fa48aa3fc. Not built, nothing timed. Protocol 130.

**What the record says.** A mark names the *body* that made it and the *material* it was made in, each by its row, in place of a calibre and ten bytes of colour. Both ends hold the same rows: the handshake already compares the rounds and the materials files.

- **A body, not a round:** an APCR that has gone through one plate meets the next as its bare core, and a burst shell's nose flies on alone. So the rows are every body the shipped rounds can fly as: whole, core, nose piece. Width, carrier and charge are read from the row, on both ends.
- **Two new kinds.** *Stuck*, with one signed byte: how far the base stands out of the face, in 32nds of the body's width (2.8 mm for an 88), below zero when it is sunk in the hole. *Burst*: a charge that went off on the face.
- **The face's normal** becomes two 16-bit numbers on an octahedron, written as four plain bytes: off by at most 0.004 degrees, not 0.4. The far end of a flat gouge's thrown metal is then 0.03 mm out, not 3 mm, and its flecks no longer thin out.

| Bytes of one mark (D) | Now | b |
|---|---|---|
| Material | 10 | 1 |
| Kind; how far a stuck one stands out | 1 | 1; +1 |
| Part, place, direction, seed | 13 | 13 |
| Normal | 3 | 4 |
| Calibre, or the body's row | 4 | 1 |
| **Together** | **31** | **20; 21 stuck** |

**When a round sticks.** The walk through the armour knows what the round spent and what the whole crossing would have cost. The round sticks when it lacked no more than `stuck_margin` of that, 0.1, a `Taste` in `assets/vfx/hull_marks.ron` that the server alone reads. No chance roll. Base out = the body's length less the depth it reached; the length is derived from its mass, width, density and hit nose, no new number (88 mm AP: 0.25 m; the model drawn in flight, with its cap, has 0.263). Everything else that stops leaves its bowl as now, also:

- a round whose fuze was armed by an earlier plate: it bursts where it lies, so nothing stays;
- a round held by a face it never entered.

**A burst on the face leaves nothing today:** the march ends such a round before any strike is told, so a tank hit by high explosive stays clean. b tells that strike too, with the struck part, which the burst's own message lacks.

**How it is drawn**

| | In the tank's shader | Beside it |
|---|---|---|
| Stuck | A hole 1.10 wide, lip .13, paint 1.5; a steel floor where the base is sunk | The body itself, a mesh, wherever the base stands out |
| Core with a carrier | A shallow bowl of the carrier's width round the core's mark, as deep as the carrier's share of the mass | |
| Burst | Bare steel, then soot fading out, scratched by fragments; all in radii of the charge as a ball (88 mm HE: 5 cm; soot to 25 cm) | |

The shader only cuts inward, so what stands out is a turned steel shape, one mesh for each body row: a hollow base and, on a whole round, two copper bands. With more than 2.6 widths outside it has broken off to a stub (page, `Taste`). It is made from the record alone and hangs under the drawn node of the struck part, so it turns with the turret, takes the tank's visibility (X, the sight) and shadow, and is there for who joins late. It is the record's second reader: mark dropped, body gone. The warm-up draws it first.

**What it costs** (D, but for A = assumed)

| | |
|---|---|
| Server | One sum, one division and one comparison for each round that stops |
| Wire | 11 bytes a mark less; a full record about 1,050 bytes, now 1,600 |
| Card memory | A mark's row 112 to 128 bytes: 51 KB for all tanks. Meshes under 0.2 MB |
| Shader | Nothing without marks. A mark with a carrier costs up to half as much again (A): fifty of them 0.36 to about 0.5 ms on the GTX 1650, LOW |
| Bodies | About 580 triangles each, one batch a body row. 2 to 9 % of stopped rounds: one to four on a tank whose record is full; 30 such tanks, 70,000 triangles at most |

**When its part comes off**

| | The stuck body |
|---|---|
| Turret thrown off | Goes with it: it hangs under the turret's node |
| Tank out of action, left standing (#631) | Stays as long as the tank does; the record lives with the tank |
| New life | A new tank, a clean record |
| An outside part over the hole (landing c) | Nothing sticks in an outside part: the round goes through it or takes it off. The body sits in the armour behind and is measured from there, so the part can go and the body stays |
| Track links | Never: the belt is no part of the record and takes no marks |

**Checked by:** a round 9 % short stays and one 11 % short leaves a bowl; an armed one never stays; both ends read every body's row alike and drop the same mark; a body goes with its mark, and off with the turret. Pictures: every round of ours by every outcome, a stub, a sunk base, a turret on the ground, on both tanks. **Hosted fights:** the scripted battle counts stopped and stuck rounds. Period reports have 2 to 9 % staying in the plate; far outside that, look at the penetration law first and at the margin second.

**Beside others:** the soot lies over the paint's layers, so b comes after them in `tank_surface.wesl`. In `src/ballistics` it changes the walk, the resolver and the strike, not `ProjectileMarchWorld`.

**For the owner:** nothing to choose. The margin and the width of the soot are tastes to settle on the pictures.

## The two points that could have broken it

**Do two more tables fit one shader?** Yes. A tank's pixel binds 10 tables today (7 of the engine's, 1 of the material's, 2 of ours) and 12 after (D, counted in the bind groups).

| | Limit for one stage | Used after |
|---|---|---|
| Windows, DirectX 12, the oldest class of card | 16 tables | 12 |
| Windows and Linux, Vulkan; a GTX 1650 under either | Thousands | 12 |
| Apple | 29 buffers of every kind | 22 |

The engine asks each card for its own full limits, not for the web's 8 (`WgpuSettingsPriority::Functionality`), and the game leaves that as it is. A setting that asked for the web's limits would already refuse today's shader.

**Do the cells follow merged parts (#158)?** They never knew parts. A cell is a place on the tank at rest, and merging moves no place. What must be told apart is what moves apart: at rest the turret's floor and the hull's roof share a cell. So a mark carries the number of the moving node it sits on, and a row of the rest table says the same for what is drawn. Merging changes which row a mesh has, not what a row says. **For #158:** a loose thing must still be left out once it is one mesh with its neighbours, so its number stands at each corner of its triangles (2 bytes). Until then a mesh counts its own things from 0 and the part's row gives the first number, so nodes that share a mesh (18 grousers on the T-34-85) are things of their own.

## Outside parts in the models

**A thing is the closed shells of one part that touch**, found by the asset compiler and numbered there; no name is read. Tried on 50 parts of both tanks (M, by their boxes, within 3 mm): Jack 20 shells, one thing; Shovel 3, one; Shovel_Clips 2, two; Track_Cable_Clips 15, ten; Hull_Stern_Bolts 27, twenty-seven. **Wrong in one place:** the T-34-85's Spare_Shoes, 25 shells, come out as one thing.

**Which parts are loose** is a list in the tank's own file: a part is wholly loose or wholly fixed. How a thing goes (lost, cut, holed) follows from its shape against what hit it.

**A round meets none of them today:** skirts and fittings are only drawn. The server tests a round's path against the things' boxes, a table by kind that the compiler writes; nothing of the round changes.

**What the models must hold to**, both tanks:

1. A thing that can come off is closed shells of its own and shares no corner with what stays.
2. What goes together touches; what goes apart stands at least 1 cm apart or is a part of its own. Each spare track shoe is a part of its own.
3. No part holds both: not a weld seam or an armour plate with something loose.
4. What lies under it is whole: no missing face behind a fitting.
5. The holder is a part apart from what it holds, as `Shovel` and `Shovel_Clips` are.

## Today

- **Recorded for each hit** (`src/hull_marks.rs`): part, place, the shot's direction, the face's normal, the calibre of what marked the face, what the round did, the bare material's colour, a seed. The server keeps up to 50 a tank, sent to everyone; when full, the oldest of the smallest goes.
- **Drawn** before landing a (`src/vfx/hull_marks.rs`, gone with it): a translucent square with a painted picture, two entities a mark. Nine sets of pictures made at start, 10.2 MB (D). It lies on top of paint, number and dust, knows none of them, and is lit by its own flat normal.

## The design

The tank's own shader works the mark out where the paint is decided. **The record already holds all it needs: nothing changes on the wire.**

| What shows | Comes from |
|---|---|
| Size | Half the calibre; the lengths below are counted in it |
| Direction, and length along the shot | The angle: 1/cos of it, capped at 4 as today |
| *Went in* | A tube along the shot's path, one calibre wide, black inside, a thin bright rim |
| *Stopped* | A bowl .55 deep, a lip all round, a broad ring of broken paint |
| *Bounced* | A trough .42 deep, shallower the flatter the hit; lip and thrown steel lie ahead of the shot |
| Where the paint is broken | 1.4, 1.7 or 1.3 times the mark's own width, plus 5 mm whatever the round: paint is a film and breaks by its own thickness |
| Colour inside; uneven outline | The struck material; the seed |

The depths, widths and the 5 mm are taste: one short table in data, in place of the 94 values the pictures are painted from.

**The mock-up had one crater for every outcome and found it in 26 steps along the view.** The copy has three shapes, each met with one square root: a bowl is a paraboloid, a hole is a tube. Where marks overlap the deepest wins, so they cut each other. Seen: the three can be told apart at ten metres in a 900-line picture; sizes from 8 to 122 mm follow one rule; a mark runs on across a weld.

**Finding the marks near a pixel.** The tank is cut into cells of 25 cm, in the frame of whatever moves together (hull, turret, gun). A table of 1,024 slots a tank says in 8 bytes which of its 50 marks reach a cell, written when a mark arrives. A pixel works out its cell, reads one slot and looks at those marks alone. Two cells that share a slot cost a look too many, never a wrong picture. A mark runs on across a weld by itself. A table by part, as first planned here, fails on a big part: the T-34-85's cast turret is one part, so every pixel of it would look at every mark on it.

## The price

M = measured, D = derived, A = assumed. Drawing: the smallest card, GTX 1650, on LOW (1440 x 810 drawn for a 1080p screen), at a quarter of its rated speed (A). **Nothing here was timed.**

**How many a tank keeps: 50, as now.** When full, the oldest of the smallest goes, so machine-gun marks push each other out and the big ones stay. One machine gun at 640 a minute fills the record in about five seconds (D). With the cells, the number hardly touches the price of drawing.

**To send** (D from the code, unless marked)

| | Bytes |
|---|---|
| One mark | 30, and about 10 round it |
| Until a client confirms it, it goes out again each step: at 50 ms there and back, two or three times | 80 to 120 a client |
| A full record, sent once to who joins late | 1,500 a tank, 45,000 for 30 tanks |

Today each hit sends the whole record: **271 of the 457 kB/s** one client received with 30 tanks firing (M). Sending only the new marks (`park/round-cost`) already gives this design all it needs on the wire: **7 to 30 kB/s** in the same fight (D; its load run is on its way). Landing b makes a mark a third smaller.

**To draw, on top of the wear** (D)

| One side or the turret fills the picture | By part, as first planned | By cell |
|---|---|---|
| No marks there | One read | 0.08 ms |
| Ten 88 mm marks | 0.8 ms | **0.14 ms** |
| A machine gun's 50 in one place | 3.4 ms | **0.15 ms** |
| Fifty 88 mm marks | 3.4 ms | 0.36 ms |
| The eye half a metre from that machine-gun burst | 3.4 ms | 1.1 ms |

- **Correction.** This note said 0.1 ms with ten marks and under 0.2 with fifty. That left out reading the marks, and the case that they all sit on one part.
- **The wear adds nothing to a mark's price, nor a mark to the wear's.** The function that turns "how far gone" into colour and gloss runs at most once a pixel; a mark on a worn place only gives it a larger number, and on an unworn one pays for the call itself.
- **Memory:** 0.9 MB for 64 tanks (112 bytes a mark, 8 KB of cells a tank), against 10.2 MB of pictures today.
- **What goes:** the squares, each of which lights its pixels a second time.
- A mark fades into its pixel's average as it nears a pixel's size: no preset, no distance of its own.

**To measure**, in the wear's price test on the rented card: 0, 10 and 50 marks on every tank, and the last row of the table. If that row is too dear, a cap on the marks in one cell bounds it.

## Beside the wear and the ground

- **One number is shared with the wear (#222): how far the surface is gone here**, from paint through primer to steel. Edges and marks each give theirs, the larger counts, and one function turns it into colour, gloss and metal. The wear brings that function and the primer's colour; the marks only call it:
  - `stripped(painted, under, gone, soft)` in `assets/shaders/tank_stripped.wesl` (on main since #222). `gone`: up to 0.5 the paint is rubbed, from there primer, from 0.75 bare steel; `soft` is how far a step blends. `worn_off` in `tank_wear.wesl` gives the wear's own `gone`.
  - Its call in `tank_surface.wesl` stands inside `if paint` and `if used > 0.0`. The marks move it out of the second, so a mark shows on an unworn place. On what has no paint (belts, bare steel) only the inside of the mark is drawn.
  - Bindings taken there: 100 to 109, 120, 150 to 153.
  - `the_laws_of_dirt_and_wear_are_valid` (`src/tank_dirt.rs`) compiles these modules without a card; the marks' module joins its list.
- **A mark is never kept by its row in the rest table.** Since #222 each shape of each primitive has a row of its own, the far shapes included. The moving node's number, which landing a adds to the row, says what a mark belongs to; the rest frame is the same for all of them.
- **Order in the shader:** paint and number, how far gone, the inside of the mark, then dust and mud, which a mark sweeps off round itself (`dirtied` runs after `stripped`: raise `Lies::rubbed` there, or thin the coat). #222's line "hit marks stay on top of the dirt" goes.
- **Files:** new `assets/shaders/tank_hits.wesl` and `src/tank_surface/hits.rs`, two calls in `tank_surface.wesl`. The record stays where it is.
- **The ground** shares only the colour of dust and mud (`ground_types.ron`). A shell's hole in the ground stays the ground's.
- **Goes in the same change:** `src/vfx/hull_marks.rs` and its painter (1,165 lines, tests included), the 94 values, their material and warm-up specimens, the decal arm of `terrain_shadowed.wesl`.

## Open, with what I would take

1. **#538 first?** Yes, on its own: on a moving tank the server puts a mark up to 0.3 m off (D), and depth makes that easier to see. It goes with the next server release.
2. **Does dust come back over a mark?** No. That needs a memory for each mark, which a late joiner lacks.
3. **How many marks?** 50, dropped as now.
4. **Does a deeper bowl say how nearly the round went in?** No. A stuck round says it, in a coarser form (settled, above).
5. **Glowing when fresh, as on the page?** Left out: the record holds no time.
6. **Seeing through a hole in thin sheet?** Yes, by the last section: a black hole in a fender reads as paint. It needs a second kind of drawing, in the shadows too.
7. **Soot of a high-explosive burst, a round stuck in the plate:** by the last section. The belt has its own shader and gets no marks.

**Not checked:** bowls on strongly curved parts in the game, where the struck shape and the drawn one differ a little.

**Landing a is done when a hosted picture shows the three apart at ten metres on both tanks and the price of 0, 10 and 50 marks is read.**

## Shell types, stuck shells and lost parts (added 28 December, tried on the page)

A mock-up of the game's visual layer; none of it is in the game. Penetration, slip angles and two lengths in its table are stand-ins.

**A type is a row**: calibre; what meets the steel (width, length); the soft carrier round it; the charge that bursts on the face, how far off it goes, and whether it spreads flat first; fins. No type is named in the code. Five traits, each read from the row, need a line there:

| Trait | What it changes | Who has it |
|---|---|---|
| No body, only a jet | It cannot glance or stay; the hole is far smaller than the shell | HEAT |
| Longer than 8 widths | It wears away: a hole wider than itself, narrow and deep even when stopped; what sticks out breaks to a stub | APFSDS |
| A carrier over 3 mm wider than the core | A shallow bowl of its own round the core's hole | APCR, APDS |
| The charge spreads flat | A wide shallow dish, bare steel, a ring of soot, no hole | HESH |
| Fins | Their print, where the rod goes in within about 50° | APFSDS |

**Parts outside** go by size against what hits: small ones are lost, long ones lose the length that was hit, sheet is holed. A rod whose clamp is lost falls, a cable sags from the next one. A cable is cut in every run that lies in the way.

**What the record would need for c** (D):

| | Bytes |
|---|---|
| A lost part: a bit each, apart from the marks | about 80 a tank on the Tiger, 68 on the T-34-85 (640 and 540 loose pieces, M) |
| A length cut from a long part | 4 |
| A hole in sheet, apart from the marks, at most 32 a tank | 12 |

Lost parts, cuts and holes live outside the 50 marks: a part must not come back when its mark is dropped.

**Seen** at 1, 10 and 30 m: at ten the types can be told apart, APDS, APFSDS and 20 mm by size alone; at thirty only soot, a dish and a bright bowl still show. **Not checked:** what cutting pieces out costs.
