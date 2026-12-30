# Tank surfaces: materials, visuals and the livery

**Status:** built: the shared visual library, the material table's visual column, the livery data, one
generic tank surface material (epic #177), what each part wears (#525), paints to pick from with a
number on every turret (#562, #553), and what driving, use, sun and rain leave on it (#222). Later stages are
listed at the end. Labels: **MEASURED**, **DERIVED**, **ASSUMED**, **CLAIMED**. Research behind this doc:
`.agents/scratch/tank-texturing/scout-2026-10-30.md` (survey, pipeline constraints) and
`.agents/scratch/tank-texturing/tiger-materials-2026-10-30.md` (what the fixture tank's parts were).

## 1. The model (owner's decisions, 2026-10-30)

- **A material is the one property a face wears in Blender** — the material slot. There is one
  material per distinct ballistic behaviour: Rolled Armour, Cast Armour, Mild Sheet, Cast Mild, Gun
  Steel, Track Steel, Rubber, Wood and so on. Its numbers live in
  `assets/materials/materials.ron`; the material's name is the join key (design doc
  `armor-penetration-and-damage.md` §12: membership is the material, identity is never parsed).
- **A material that differs from another only to the eye is a look**: a `materials.ron` row that names
  the matter it is made of and a visual of its own. Blued machine-gun steel is gun steel to a round.
  A look may have no matter (a wire rope, a pane of glass): then it is ordinary art to the simulation.
- **Each material points to one visual** from a shared library (`visual: "<key>"`), and many
  materials share a visual: Cast Armour and Cast Mild both look like cast steel.
- **Whether a surface takes paint belongs to the visual**, not to the material: the plate and gun
  steels take paint; every other visual keeps its own look. (This replaces the old per-substance
  `paintable` flag, which nothing read.)
- **The look stacks at runtime, bottom up:**
  1. the material's visual surface;
  2. Zimmerit, an optional coating layer;
  3. paint: one colour and a sheen;
  4. camouflage: one shared pattern plus a palette;
  5. markings: the number on the turret;
  6. weather, wear, dirt and what is kept bright, in this order.

  Everything above the visual is data. Blender sets only the materials and, later, an unwrap.
- **Era-agnostic.** The library and the material list serve any era and any tank. The Tiger is the
  worked example (§4), never the spec (ADR-0034).

## 2. The material table

The era-agnostic list. "Key" is the `materials.ron` key, which existing data already uses (renames
are out of scope). Physical values and their provenance live in `materials.ron` beside each row;
the column here says where they come from.

| Material | Key | Visual | Takes paint | Physical values |
|---|---|---|---|---|
| Rolled Armour | `RHA` | `rolled_steel` | yes | the reference steel: an RHA-class datasheet (SSAB Armox 370T), MEASURED |
| Cast Armour | `Cast` | `cast_steel` | yes | factor DERIVED (cast armour ~5–15 % below rolled); no facts row |
| Mild Sheet | `MildSteel` | `rolled_steel` | yes | 1020 analogue (MakeItFrom), factor TUNED at ~0.8× RHA |
| Cast Mild | `CastMild` | `cast_steel` | yes | ASTM A27 grade 65-35, normalized (MakeItFrom, read 2026-10-30); factor TUNED at Mild Sheet's class |
| Gun Steel | `GunSteel` | `machined_steel` | yes | 4340 Q&T analogue (MakeItFrom) |
| Track Steel | `TrackSteel` | `track_steel` | no | Hadfield austenitic manganese, ASTM A128 class (Total Materia, Columbia alloy paper, via search summaries: CLAIMED); factor UNKNOWN |
| Rubber | `Rubber` | `rubber` | no | none sourced |
| Wood | `Wood` | `dark_planks` | no | USDA FPL Wood Handbook |
| Engine block (interior) | `EngineBlock` | `cast_steel` | yes | grey cast iron × fill, DERIVED |
| Stowed rounds (interior) | `Ammunition` | `machined_steel` | yes | unknown |
| Penetrator core (worn by no tank) | `TungstenCarbide` | `machined_steel` | yes | CoorsTek datasheet |
| Masonry (constructions) | `Brick` | `brick` | no | BIA Technical Note 3A |

Looks, each a name of its own in the material slot:

| Look | Matter | Visual | Worn by |
|---|---|---|---|
| `BluedSteel` | `GunSteel` | `blued_steel` | machine guns |
| `BurntSteel` | `MildSteel` | `burnt_steel` | exhaust pipes |
| `CoatedSteel` | `MildSteel` | `coated_steel` | the heads of tow cables |
| `ToolSteel` | `MildSteel` | `tool_steel` | tools |
| `BareWood` | `Wood` | `bare_wood` | handles, blocks, rods |
| `DarkenedSteel` | none | `darkened_steel` | the main gun's bore |
| `WireRope` | none | `wire_rope` | tow and track cables |
| `RubberedCloth` | none | `rubbered_cloth` | air hoses |
| `Glass` | none | `glass` | lamps, periscopes, sights |
| `DarkOpening` | none | `dark_opening` | a hole the model closes with a plate |

Every `Hard` row names a visual; the parser refuses one that does not. A `Witness` (crew, `Flesh`) is
not matter and names none: crew boxes keep the glb's flat legibility colour. An `Unworn` row (a burst
core) is worn by nothing and names none.

The two interior rows take paint because their visual does. Nothing draws them through a closed hull,
so the livery reaches them only in principle. If an interior ever shows (a launched turret's open
ring), the honest fix is an interior livery, not a second copy of a visual.

**Cast Mild is worn by no mesh yet, Track Steel by spare shoes and the belts.** Each carries its handbook
facts; neither factor is a tuned fit. Cast Mild's factor is Mild Sheet's declared 800 on purpose: the
machinery castings this row will take over (sprockets, idlers) are in `MildSteel` today, so moving
them changes nothing ballistic until a law reads the facts (`balance-lives-in-data`: a declared factor
far from its facts' strength ratio, ≈ 385 DERIVED here, is a missing factor of the law, not a number
to tune). Track Steel's factor is UNKNOWN, carried at the same 800, and it is what a round pays in a
track.

## 3. The visual library

`assets/materials/visuals.ron`, view-only (the dedicated server never reads it). Maps live in
`assets/materials/visuals/<visual>/<visual>_{nor_gl,diff,arm}.ktx2`, of which a visual that takes paint has
the first alone; 1024², UASTC 4×4 + zstd with a full mip chain, cut by `scripts/encode-visuals-ktx2.sh` (the terrain's codec policy; loose KTX2
outside the glb, the terrain's way, because the glb door accepts no texture outside the glTF slots,
scout §1.4). Each folder's `cc.txt` names the source.

| Visual | Source | Licence | Repeat | Takes paint |
|---|---|---|---|---|
| `rolled_steel` | ambientCG Metal046A | CC0 | 1.0 m ASSUMED | yes |
| `cast_steel` | ambientCG Metal052C | CC0 | 0.5 m ASSUMED | yes |
| `machined_steel` | ambientCG Metal009 | CC0 | 0.5 m ASSUMED | yes |
| `track_steel`, `rubber` and every look's visual | a finish: no picture (below) | — | — | no |

The library also states what the constructions wear, each a `Layer` of arrays of their own
(`construction_surface`), and no tank may wear one.

**A finish** has no picture: a colour and two factors, and over them a grain, a second colour on a
share of the surface and a relief, drawn from one noise texture that repeats in three directions
(`assets/materials/surface_noise.ktx2`, 128³, `scripts/visuals/surface_noise.py`). The noise is read
at the point itself, so nothing is unwrapped and nothing shows a seam. Bare wood has growth rings
instead of patches, round a pith beside the piece, its fibres along the piece's longest side.

ambientCG publishes no real-world size, so those repeats are ASSUMED. Memory, DERIVED: a 1024² map
transcodes to 1 B/texel (BC7 or ASTC 4×4), +⅓ for mips ≈ 1.33 MiB, paid once per map in use,
whatever the number of tanks. A visual that takes paint is its normal map (≈ 1.3 MiB), for paint covers the
rest of it (§7); one that does not has all three (≈ 4 MiB). The fixture tank wears three painted visuals
(rolled, cast, machined): ≈ 4 MiB. The marks (§5) are four
layers, ≈ 5.3 MiB, and the noise ≈ 9.1 MiB, each once for every tank.

## 4. Worked example: the Tiger I

The fixture tank's view glb wears these materials (MEASURED, parsing `assets/tiger_1/tiger_1.glb`'s
JSON, 2026-12-27).

| Part (primitives) | Material | Visual | The research's verdict |
|---|---|---|---|
| hull and turret plates, deck panels and grilles, cupola, hatches (42) | `RHA` | rolled | rolled plate (A/B) |
| gun mantlet and shield, hull MG ball, mantlet and seat, deck caps, covers and hoods (21) | `Cast` | cast | mantlet cast: "robust cast steel mantlet", the British report on the captured tank (1943), with Tank Encyclopedia (B). MG ball and the small covers: no source (GAP) |
| main gun's barrel and breech (2) | `GunSteel` | machined | forged and machined (B/C) |
| machine guns' barrels and bodies (4) | `BluedSteel`, of gun steel | blued steel | GAP: judged by eye |
| inside of the main gun's barrel (1) | `DarkenedSteel` | darkened steel | GAP: judged by eye |
| road-wheel discs, sprockets, idlers, arms, final drives, smoke launchers, fenders, skirts, bin, tools and fittings, the steel behind the vision slits, sight and gun, engine bulkhead (127) | `MildSteel` | rolled | discs pressed or welded (C). **Sprocket and idler: unverified** (C: cast or forged) — `CastMild` once a source settles it |
| road-wheel tyres (16) | `Rubber` | rubber | solid rubber tyre (B) |
| engine, transmission (2) | `EngineBlock` | cast | interior |
| stowed shells (one a place, from the sheet) | `Ammunition` | machined | interior |
| crew stations (5) | `Flesh` (witness) | none | — |
| track link | `TrackSteel`, by the sheet (`track.substance`) | track steel | **unverified** (C: cast steel; pins forged). The link's own `Mat_Track_Link` is drawn nowhere |
| exhaust pipes (2) | `BurntSteel`, of mild steel | burnt steel | GAP: judged by eye |
| shovel's blade, cleaning rods (3) | `ToolSteel`, of mild steel | tool steel | GAP: judged by eye |
| wooden handles, the jack's block (4) | `BareWood`, of wood | bare wood | GAP: judged by eye |
| cables and their heads (3 and 3) | `WireRope`, and `CoatedSteel` of mild steel | wire rope, coated steel | GAP: judged by eye |
| air hoses (2) | `RubberedCloth` | rubbered cloth | GAP: judged by eye |
| glass (8), dark openings (4) | `Glass`, `DarkOpening` | glass, dark opening | — |

The early drum cupola was rolled, the later one cast (B); the model's cupola wears `RHA`.

Its paints (`assets/tiger_1/tiger_1.livery.ron`): the factory's two-colour coat of 1942, Gelbbraun
(RAL 8000) matte with patches of Graugrün (RAL 7008), about two parts to one; and the stripes the units
sprayed from February 1943, Olivgrün and Rotbraun over Dunkelgelb. Each colour is CLAIMED with its
source in the file: published approximations, not wartime samples.

## 5. What a tank wears: its paint and its number

`assets/<tank>/<tank>.livery.ron`, one for all the years of a tank and part of its kind. It is built
into the program beside the sheet and folded into the kinds' digest, since two peers must hold one
list: a pick rides the wire as a place in it. The server counts the paints and reads nothing else of
the file, so no paint and no number reaches the simulation.

- `paints`, the player's choice in the Garage's order; the first is worn where nobody picked. Each has
  a name, a line that says when it was worn, a colour and a sheen (perceptual roughness is 1 − sheen),
  and an optional camouflage: a pattern, the metres one repeat spans and up to three colours. Any year
  of a tank may wear any of them. Another paint is a data edit: no code and no asset change.
- `unpatterned`, the parts of this tank no pattern is sprayed on, whatever the paint.
- `number`, where the number stands on both sides of the turret, in whose hand and which colours.
- `weathered`, how much sun and rain have left on its paint, 0 new to 1 all there is.
- `worn`, how worn its paint is where hands and boots go, 0 new to 1 years in the field, and `primer`, the
  colour under it.
- `dirt`, what the tank carries before it has driven anywhere: the soil's colour, dry and wet, and how much
  dust and mud, all dry. The Garage shows it so.

**The marks** (`assets/materials/marks.ktx2`, one 1024² layer each, in the order `marks.ron` lists
them) are shared by every tank. The file says how many colours each lays, and a livery that names more
or fewer is refused. A **pattern** is a linear RGB mask whose channels are its paint's
colours' coverage, 0 where the paint shows. `stripes` and `patches` are generated in-project
(`scripts/visuals/camo_<pattern>.py`, fixed seed, tiling by construction); their look is ASSUMED, not a
reconstruction of a documented scheme. A **hand** is ten digits in four by four cells, red what the
hand painted and green the line it drew over that (`scripts/visuals/turret_digits.py`, which names the
photographs it was drawn after). Each digit is drawn over 224 of its cell's 256 texels, and the empty
rim keeps the smaller mip levels from mixing neighbours until a digit is a few pixels high.

**Which number.** The combatant's identity stepped by a fixed stride over 100 to 999, so it costs nothing
on the wire, holds for every life, and no two tanks of a Battle share one. The range is the game's: with
a range for each tank, two tanks could wear one number.

**The way of a pick.** The Garage keeps it by the tank's folder and the paint's *name*, since a place
moves when a paint is added; a name this version lacks gives the first paint and a line on the screen.
A join states the place, and the server refuses one the list has not. It puts `WornPaint` on every life
of the tank, and a client admits that against the tank's kind (`net::tank_wire`). Bots wear the first
paint. A tank in the Garage is no combatant and wears no number.

**One record a tank.** Every shown tank holds one of 64 slots (`src/tank_slot.rs`; a server that would
field more than its clients have slots for refuses to start), and the `MeshTag` of
each of its parts says the slot, the part's row in the rest table and whose frame that row is: the
hull's, the turret's, or one of its own on either. The shader finds the tank's record by the slot
(`src/tank_surface/coat.rs`): paint, pattern, colours, and the number's three digits, each with its place
and lean already worked out. So tanks of a kind share their materials whatever they wear, a pick writes
one record, and the shader decides nothing. A material per paint was the alternative: up to twice the
materials for each paint worn, tanks of one kind no longer drawn together, and a second dress for a
repaint. DERIVED: 208 bytes a tank, 13 KB for all slots, written only when a tank appears or its paint
changes.

**The number is thrown on straight from the side**, on what stands in the turret's own frame and faces
the side it lies on: the mantlet and the inside of the wall get none. A livery whose number no one
painted part of the turret can hold is refused as the view file is read. MEASURED on both shipped models,
both sides: the whole row lies on the bare wall, with no hatch, port, hook or handle under it.

**What sun and rain leave** (`assets/shaders/tank_weather.wesl`, one function from the paint as sprayed to the
paint as it is). It lies over the number and under all that breaks or covers paint, so bare steel and the hole
of a shot have none of it.

| Layer | What it is | Follows |
|---|---|---|
| plate tones | each plate a little lighter or darker than the next, paler toward its top, darker toward its foot | the plate a triangle belongs to (below), the way the face looks |
| fading | paler, greyer, duller | how far the face looks up, how open its sky is |
| grime | the tank's own soil, rubbed in | hollows most, flat tops next, a little all over |
| seam wash | the soil's darkest, a line a finger wide | the seams (below): inward corners, crossings, rims that all but touch |
| pale edges | thin paint, dried first | the edge lists (below), wider with the pixel so that they hold past 30 m |
| rain streaks | pale soil and dark dirt, carried down in threads | walls: how far below its part's top a point lies, and across the way it faces; and below the fittings, one drip each |
| stains | soot, spilled fuel, rust | the places the tank's `.wear.ron` names |

- **How much** of each is one file for all tanks (`assets/materials/weather.ron`), times the tank's one number,
  `weathered`. The plate tones and the pale edges leave that number out: they come from the spray gun, not
  from age. So does the polish (below), which every day renews.
- **Where a part rests** is what every layer reads: the row of a part (§7) holds its way to the frame of the
  hull, or of the turret it rides, every part at rest, and the box it fills there. So a raised gun keeps its
  streaks, and the open sky is read as it was baked, once for all layers and the dirt.
- **What a plate is** the build says (`scripts/tank/plates.py`), by the plate and not by the mesh: flat faces of
  one material that touch in one plane are one, a bevel belongs to the plate it is cut from, a small piece is
  one fitting (a bolt, a hinge, a grip), somewhat lighter and with half the pale edge. The table of edges holds
  a number a triangle, read with its list, and 16 bytes a plate: how high it reaches, its tone, its size.
  MEASURED: 2 465 plates on the Tiger, 1 842 on the T-34, counted once for each mesh they run over.
- **What turns** has met every side of its turn: it takes one constant for its sky, no plate tones, no lines, no
  streaks and no stains.
- **Seams and drips** the build finds for each year (`<tank>.<year>.seams.bin`, `scripts/tank/seams.py`), the
  hull's and the turret's apart, all parts at rest: a part that moves carries the seams of the place it rests in.
  The distance to a seam is a texture of small bricks, kept only near one. A drip starts at the foot of a fitting
  that stands on a wall. MEASURED: 808 m of seams and 318 drips on the Tiger in 3.7 MB, 598 m and 252 on the
  T-34-85 of 1944 in 2.9 MB.
- **Places** are written by hand (`stains` in `<tank>.wear.ron`), each in metres on the tank at rest with the part
  it lies on: where boots go, which rubs fading and grime off and wears the edges, and where soot, fuel and rust
  come out. The game lays them into the cells of the bricks as it loads, so an edited place needs no build. A pixel
  reads one word for its cell, and a place only where one reaches it.
- **One noise for all:** three reads, over a metre, a hand and a fingertip, that the worn edges break up by
  too. Streaks add three of their own, on walls alone.
- **Turned down:** joining plates whatever they are made of, by which a cast hatch melts into its rolled roof
  and the boxes nobody draws glue the deck together; a picture of streaks a plate, which needs an unwrap; a
  record a moving part, found by a table of its own, where the row a pixel has already read has room; and a
  streak followed up its wall to the part's top by the slope at the pixel, which is right on straight walls
  and turns to spots on a drum that lies on its side; seams in the cells of the open sky, which are 5 cm where a
  line needs 1.5; and places looked up by part, since soot and boots go on from one part to the next.

**Where the paint is worn.** `assets/<tank>/<tank>.wear.ron` says how often each part is handled, a lid's
grip at every mounting and a side plate hardly ever; the livery says how worn the tank is; the shader
multiplies the two. Paint goes smooth and dark first, then comes off in flakes, most of them within a
centimetre of a sharp edge, down to the primer, and in the middle of a large flake to steel (`worn_steel` in
the visual library). Two pieces do it, so that whatever else takes paint off looks the same:
`assets/shaders/tank_wear.wesl` says how far gone the paint is, `tank_stripped.wesl` what that looks like.

- **How near the edge is** comes from the model. The build lists, for each triangle of each shape, the sharp
  edges nearest somewhere on it (`<tank>.edges.bin`, `scripts/tank/edges.py`): outward ones of 28 degrees and
  more, within 25 mm, as ends on a grid of their own mesh. The shader knows its triangle by number and takes
  the least of their distances. MEASURED: 2.5 MB for each of the two tanks, a fifth of it the plates; half
  the lists hold two edges or fewer.
  Far shapes have lists of their own, since their edges lie elsewhere by up to 46 mm.
- **Turned down:** curvature baked to a picture, which needs an unwrap and is blurred at the 5 mm a rubbed edge
  is wide; and distances written into the corners of the mesh, which cost 81 % more corners.
- **Far away** the wear melts into the paint as a pixel grows to the size of a flake: whole up to 8 mm a
  pixel, nothing from 20 mm.

**What is kept bright** (`assets/shaders/tank_polish.wesl`; `polished_steel` in the visual library, how much in
`weather.ron`). Steel that something rubs every day keeps neither paint nor dirt, so this lies over both: the
teeth and rims the belts run on, by the distance from the hub; the sharp edges that hands and boots use most, as
wide as the wear's and gone with it far away; and on the shoes (§6) what meets the ground, far more than what meets
the wheels. Only what takes paint shines so, or the rubber of a road wheel would. Of a shoe that is its raised
part, within `rubbed_to_mm` of the farthest face, read off its mesh as a belt's is built
(`src/track/shoe_rub.rs`): a far shape that has lost its ribs shows their share of the area evenly.

**What eyes must find equal.** A paint only ever works on eyes, so it has to look alike to everyone: no
setting and no level of detail may change the marks' filtering or their contrast.

## 6. Dust and mud

A tank takes up the ground it drives on (`src/tank_dirt.rs`; the look, `assets/shaders/tank_dirt.wesl`).
View only, and each client does it alone for every tank it shows: nothing is on the wire.

- **What there is:** so much dust and so much mud, each 0 to 1 in the colour of its own soil, and the
  share of the mud that is wet. Every metre of belt moves them toward what the ground under the tank
  gives, quickly up and slowly down, and the mud dries as time goes by (`assets/materials/dirt.ron`). So
  the ground alone says where a tank ends, and two clients that disagreed agree again after about a
  kilometre.
- **What a ground gives** is asked in one place, `terrain_blend::soil`, by the painted weights: its dry
  share its dust, as readily as a blast lifts it (`dust.erodibility`), and its wet share its mud, as well
  as it `sticks`. Nothing else in the dirt knows where the colour, the wetness or the sticking come from.
  How wet it lies is the season's, by its map's `surface.ron` (`lies_wet`): a track digs under what the day's
  rain wets, which says how the ground is drawn. Wet mud is as dark as water makes its own soil
  (`dust.damp_albedo`).
- **Where it lies** follows from the place, with nothing baked for it: how near the belts are, how high it
  stands, how far it looks up, and how open its sky is (the contact shade's own pictures), all of it with the
  part at rest, so dirt stays on a gun that rises and a lid that opens. The belt is
  its line at rest, cut to its few corners that say most (`tank_dirt::CORNERS`).
- **What turns has no up and no down.** A wheel's dirt goes by the distance from its hub, muddy at the rim
  and cleaner inside, a raised wheel's like the others, and every shoe is as dirty as one on the ground, wherever on its way it is. Where
  something runs on them, they are rubbed clean again.
- **How it looks:** thin mud is a film the paint shows through, thick mud clods that hide it. A film dries
  with the clods beside it: drawn dry at once, it makes a tank in the wet look clean. On what turns the flecks are finer and weigh less, so that the
  distance from the hub says more than they do. Without the film a half-dirty wheel looks like camouflage.
- **Old mud and fresh.** The belts keep bringing wet mud, close beside them and as deep as they stand in it; what
  lies farther off came earlier and has dried pale (`dried` in `dirt.ron`). Both colours are the soil's own.
  Without it a tank in the wet is one dark brown all over. When it stands, all of it dries with time.
- **The belts** wear the visual of the substance the sheet says the track is of, as every part does its own, a
  finish read in the shoe's own frame (`assets/shaders/track_shoe.wesl`), each shoe at another stretch of the
  noise; then this dirt, then what the ground keeps bright (§5). Turned down: the material in the model, which
  each file drew its own way, one of them in one flat colour; and a pack of maps, which on both tanks' shoes no
  eye told from the finish and which would bind three textures more.
- **Where it is kept:** in the tank's record of the contact table, which its surfaces and its belts bind
  already, so no new texture and no material a tank. A cut tank's copies read the same record.

## 7. The tank surface material

`src/tank_surface.rs` and `assets/shaders/tank_surface.wesl`: one generic
`ExtendedMaterial<StandardMaterial, TankSurface>` (the terrain blend's pattern).

- **Where it goes.** Before the first frame the client reads each kind's view file for the parts whose
  material's `materials.ron` row names a visual. When the glb has landed, their surface materials are
  made and join the kind's look (`kind::look`): one per (kind, material, with or without the pattern).
  Every tank of the kind swaps to them as its scene lands, and the warm-up draws them. A
  primitive whose material names no visual (the collision and shadow proxies, the crew boxes; the
  exporter refuses any other, `L1.SUBSTANCE_IDENTITY`) keeps the glb's own, as the bare track shoes
  do, which nothing draws: the belt draws the shoe. The baked terrain shadow (`terrain_shadow`) falls
  on every surface, and what the tank hides of its own sky darkens it (`contact_shade`, found by the
  same slot and frame); the crew boxes, inside a closed hull, go without either. LOD rungs wear their source primitive's
  material (`geometry_lod`).
- **Loading.** The marks and the maps of every kind a client can show are asked for at startup and
  are among what the loading screen waits for: bevy draws nothing of a material whose images are not
  yet on the GPU, and the swap happens the frame the view lands.
- **Projection.** The plates' UVs are collapsed (scout §1.2), so the shader projects triplanar,
  never through UVs. The projection frame is the vehicle's **rest frame up to the nearest moving
  part**: each primitive's mesh-local position through its node chain, stopping below the first node
  the tank file articulates (servo, recoiling barrel, road wheel, swing arm). Plates of one rigid part
  share one frame, so a stripe runs on across a weld; a part that moves carries its pattern with it,
  so nothing swims. The per-primitive transforms ride a storage table, made once per kind from its view
  file, a row for each shape of each primitive, and the `MeshTag` names the row. A wooden piece's frame is its
  own, its longest side along Z.
- **One face.** Every part is a closed solid, so its back faces are never drawn; the exporter refuses
  a part whose material draws them (`L1.BACK_FACES`).
- **Layers.** A visual that takes paint: the colour of the paint the tank wears, matte by its sheen,
  metallic 0, the camouflage mixed over it by the pattern's coverage, the number over both, as matte
  as the paint, and the weather over all three (§5); the visual's relief still shows through.
  A visual that does not: its own albedo, roughness and metallic. The tank's dirt (§6) lies over either.
  The camouflage leaves alone what
  turns with the running gear and the parts the livery names (`unpatterned`), each with what hangs
  from it. Normals are blended by the whiteout rule; a projection whose weight is zero is not sampled.
- **Cost.** Texture requests per pixel, DERIVED from the shader: a flat face reads one projection, 1 map
  under paint (its relief) plus 1 pattern, or 3 maps without paint; an edge blending two projections
  reads twice that; a pixel inside a digit reads 1 more. What is kept bright reads the noise once more, on such
  edges, teeth and rims alone. A shoe reads 2 of the noise for its grain, 1 where it is kept bright, and its
  dirt's 2. A finish reads no projection: 2 of the noise under
  patches, 3 on bare wood. Paint adds 3 of the noise, which the weather and the worn edges share, 1 of the open
  sky, 3 of the noise where rain streaks run, 1 of the seams near one, and 1 of the noise where fuel or
  rust runs and 2 at a drip; and from buffers the triangle's row, its plate, its cell, each place that cell lists
  (DERIVED from the shipped files: 1.0 on average on the Tiger, 1.6 on the T-34-85, at worst 13) and, up to 60 mm
  a pixel, the edges it lists. Dirt adds 2 of the noise, and takes the sky the paint has read; a tank
  without any asks for none.
- **What to leave out first** on a card that cannot hold its frame rate: the rain streaks, then the seam wash, then
  the places. Upper bounds, DERIVED for a GTX 1650 on LOW with tanks over 30 % of the picture, none timed:
  streaks 0.09 ms; seams and places 0.05 ms together; fading, grime and pale edges 0.18 ms together, which the
  worn edges then get for nothing; plate tones 0.03 ms.

## 8. What rounds leave

The visual layer of the game's damage model (`src/tank_surface/hits.rs`, `assets/shaders/tank_hits.wesl`; what
each kind of mark looks like, `assets/vfx/hull_marks.ron`). The record is the server's: up to 50 marks a
tank, each a place on a part, the shot's way, the face's, the calibre and what the struck steel looks like
bare. The view draws them from that alone, so whoever joins late sees what the others see.

- **In the surface, not on it.** The tank's own shader cuts the mark, in the rest frame the paint lies in.
  So a mark bends with a curved plate and is in its tank's shade, dirt and light like all that lies beside it.
  Turned down: pictures laid on the plate, one draw and nine sets of maps, which hung in the air off a curved
  plate, were lit apart from it and had no true depth; and moving the mesh, which the plates are too coarse
  for.
- **Depth without a mesh.** The eye's ray is followed from the plate to the bowl or the wall of the hole, both
  of one formula, so no steps show at any angle. Where marks overlap, the deepest counts.
- **The struck face alone.** What stands before it, a bolt, a strip or the saw, keeps its own face: the thinnest
  fitting on either tank stands 5 mm off its plate (MEASURED on their models), and there a mark has ended.
  Behind the struck plane it goes on for 4 cm, as far as a curved plate falls away under one. A road wheel's
  far shape lies up to 13 mm (Tiger) and 46 mm (T-34-85) off its near one, by the certificate, and is given that
  much more on both sides.
- **The angle makes the shape.** A shot straight in leaves a round mark; a flat one a long one, shallower, its
  lip and its thrown metal ahead of it. How far the paint breaks has a part that does not grow with the
  calibre, since paint is a film.
- **Paint gives way as it does to wear** (`tank_stripped.wesl`): bright steel within, primer at the broken
  edge. The dirt is shaken off round it. Steel does not dull with time: the record holds none, and steel does
  not rust within a match.
- **What a pixel costs.** What moves as one is cut into cells of 25 cm, and a table a tank says which marks
  reach into each. A pixel far from every mark reads one number; one near a mark works out that mark, and
  asks the noise twice, thrice inside it and in the metal thrown round it. DERIVED: 13.8 KB a tank, 0.9 MB for all slots, of which a new mark sends
  its own tank's part.
- **Not marked:** wood, which has a frame of its own, and the belts. Seen by no one yet, for no wooden part is
  armour.

## 9. Not built yet

- **Zimmerit,** the stack's layer 2.
- **Other markings:** crosses, stars, unit signs. And the Garage's icon of a tank, which shows its first
  paint.
- **The pen cam's own views** (the stage, the kill cam's shooter, the demo) are separate scene
  instances and keep the glb's flat colours.
