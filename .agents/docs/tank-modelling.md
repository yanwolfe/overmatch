# Modelling a tank from scans and drawings

For a new tank or a remodel. Tools: `tools/tank-modelling/`; each script's head says how to call it.
Worked example: the T-34-85 hull (`t34_85/` there; findings in `.agents/scratch/t34-85-*-2026-12-25.md`).

**Proven:** steps 1 to 6, once, on that hull and running gear; step 8, once, on the whole T-34-85, short of a drive. **Unproven:** step 7 as written: a script fitted the T-34-85's casting between the scans, and the owner approved it from pictures.

Numbers below are MEASURED with our tools, READ in a source, or a CHOICE.

## 1. Find sources, and let the owner choose

Fix the exact variant first (factory, months). Look for three kinds:

| Kind | Good for | Bad for (met on the T-34-85) |
|---|---|---|
| Modelled tank, free | Shapes and places of fittings, clean surfaces | Sizes. Ours came 7.6 % too big, its lower bow plate 8° too steep, belly 125 to 150 mm low, a wrong loader's hatch (MEASURED) |
| Scan of a real tank | Plate angles, castings, distances | One was warped: its right edge ran 100 mm outward from bow to stern (MEASURED). Big smooth triangles are holes closed by guess. Museum tanks sag on their springs: roofs 36 to 58 mm low (MEASURED) |
| Factory drawing, manual | **Written** numbers | Ruler distances: sheets are stretched, and disagree. One "wheelbase" of 3850 was track on the ground; the axles stand 3705 apart (READ). Blurred digits |

- Prefilter hard: right variant, whole, opens in a 3D viewer, true surface rather than a toy or a game rip. About 130 listings became 12 (READ).
- Licence: use only a free licence that allows our use (CC BY, CC0). A paid model is looked at and measured, never copied; its files stay outside the repo.
- Give the owner one page of pictures with links, each with what it is good and bad for. They pick.
- Note each file's page address when downloading, drawings included: models and drawings stay out of git, so the address is the way back.

**Done when** the owner has picked one modelled base and at least two scans, and every file has its address and licence in `settings.toml`.

## 2. Scale everything to one written length

Use the distance between first and last axle: it is written, long, and visible on every source.

1. `measure.py import`, `look`: read the nose direction and rough size off the pictures.
2. `wheels` proposes the axles; `frame` fits a circle to every tyre, then sets scale, level, origin (Y = 0 midway between those axles, ground Z = 0, nose +Y).

**Done when** left and right wheelbase and every axle gap are printed for each source, and each gap over 10 mm off is explained. Left and right that differ mean a bent scan: ours showed 3677 against 3733 (MEASURED). Use it for shapes, not lengths.

## 3. Settle each size

Run `planes`, `edges`, `circles`, `widths`, `turn`, `slices` and `sheet`. Settle the angle between two plates first: it needs no levelling. Then enter the pitch and roll that make a level plate read 0, and measure again.

A size is **settled** when two scans agree within 20 mm (CHOICE), or a drawing states it in writing. The modelled base never settles anything. Labels, one per size:

- **W** written on a drawing or in a manual
- **M** measured; **S** scans agree, with their range
- **OPEN** nothing settles it: write the choice, the candidates and what would settle it

Prefer the written number to a sagged scan: our roof stands at its written height. Sources that disagree stay OPEN, like the T-34-85's hull length: scans 100 to 200 mm over the sheets (MEASURED), 5791 between them a CHOICE.

**Done when** every size the script needs has a value and a label, and the OPEN ones are listed for the owner.

## 4. Write the part as a script

`solids.py` makes and checks the plates; `t34_85/build_hull.py` shows how.

- One named value per size at the top, with its label.
- Real plates: closed solids of true thickness that meet at their joints. The game reads thickness from the shape.
- Armour wears a substance linked from `assets/materials/materials.blend`; the sheet's list is what makes it armour. Every show part wears a linked material too: `MildSteel` where it is painted, else the look it has (`BareWood`, `WireRope`, `Glass`; the list is in `materials.ron`). Only collision and shadow proxies and the track shoes keep a local one. A part is closed, and its material culls back faces.
- Split parts where the game needs it: by plate, by substance, and by what moves. An object is wholly armour or wholly show. Pivots are empties on the true axis.
- Name each part for what it is. The tank's `.tank.ron` takes its names from the model, never the model from the sheet.
- Scale 1, no rotation, no modifiers. Repeated parts share one mesh. Many small show objects rather than one ornate one: a single ornate mesh once took most of an hour-long build (READ).
- Trace no face of a source into armour. Credit every CC BY model used, in the file and later in the tank's `cc.txt`.

**Done when** the script ends with `0 faults` (open edges, no volume, passing through itself).

## 5. Check by overlay

`show.py pictures --body hull.blend:Tank` lays every scan and every drawing over the part from the same camera, roof on roof. Two colours show which surface is outside; drawings are magenta ink. Open every picture. Then list the part as a source with `true_size = true` and measure it like the scans: this catches a wrong tool as well as a wrong part.

**Done when** each visible difference is fixed or named with its cause (sag, warp, variant, stowage), and the measured part returns the sizes at the top of its script.

## Before the owner sees it: look for slips

The owner found a dozen slips in our two tanks by eye. These rules catch their kind. Go through the whole tank with them, inside and out, and again after every change:

1. **Move everything to both its ends, and look at every joint.** What moves together hangs together: the hinge has a half on the lid and a half on the wall, a lid's bolts go with the lid, a handle moves what it drives, two halves that meet still meet, bent or turned.
2. **Follow every change inward.** Where an outer part differs between two years, so do its inside, its mount, and the hand and eye that use it.
3. **What is hollow is hollow, all the way.** Look down every barrel, sight and port, through the ball or shield round it.
4. **Nothing floats.** Everything touches something; and with each layer shown alone, every bolt, bracket and clamp touches something of that layer. A part may be in two layers, as a fan on the engine's flywheel is.
5. **A fastener is a piece of what it holds.** A bolt, screw, rivet, nut, clip, clamp, bracket or hinge leaf may be a mesh of its own, but it belongs to the component it holds (`with` in the viewer's format), and has no name, card or selection.
6. **Try what can collide in every position at once:** turret turned and gun raised or lowered, hatches open, gun at full recoil. A limit that knows only the heading is wrong. **A lid on the hull opens only as far as the turret, the gun and the turret's own lids, however far those are open, leave it room at that heading and height of the gun.** For the viewer, `--limits` works that out and writes it into the tank's file; in the game `DeckStop` does.
7. **The same kind of part has the same detail on every tank.** Then hold it against a photograph: what is missing there, such as the glass a driver looks through with the hatch shut?
8. **Machined steel has edges, castings are soft, and all is solid** unless there is a reason to see through it.

`tools/tank-modelling/bl.sh tools/tank-modelling/slips.py <the viewer's tank.json> --limits --bends Antenna --beside <another tank's> --sheet sheet.png`

It finds what a script can of all but 2 and 8, in about four minutes, worst first; for rule 6 it tries every two parts that move against each other over all positions of the joints between them: part, node, driver, position, millimetres. Those two are for the eye. The sheet helps it: each layer alone, then each joint at rest and at both ends, what moves in orange. For rule 2, lay the sheets of two years side by side.

**Done when** every line of the report is mended or named with its cause (`--bends` names what gives way, such as a whip aerial; `off: "<driver>"` on a rig node says that it is taken off before that driver moves), and every joint on the sheet has been looked at.

## 6. Show the owner

Show the plain pictures, the overlays, and the OPEN list. **Done when** the owner has answered each OPEN choice or accepted it.

## 7. Castings: together, in Blender

A cast turret has no planes to compute. The owner's eye and hands shape it, in the file from `show.py workbench --body …`: our hull, every source, the drawings in place, the written sizes as lines. The agent supplies level slices and overlays; the owner judges the shape.

**After the first change by hand, the `.blend` is the source. Running the build script again would throw that work away.** Both scripts refuse to write over an existing file; keep it so.

**Done when** `slices` through our casting lie between the scans, and the owner likes it.

## 8. Into the game

`assets/<id>/<id>.blend` is the only geometric source, and everything in its active scene ships: references and the laid-out track stay in the workbench file. Write it with a script that opens a copy of the finished model, adds what follows and writes the sheet's measured numbers. The model will still change, and then one rerun is the whole cost.

**Add to the model:**

- `Center_Of_Mass`, every shoe the track repeats, once each, and `Link_Box`, the space a shoe fills on the belt: a direct child of the listed shoe it stands about, wherever that shoe is kept, or the game refuses the model. The code fixes these two names and `Hull`; the sheet's `track.shoes` names each shoe and its two pin markers, in belt order. One belt is one mesh in one draw, so the shoes share one material and the same vertex attributes, each is one primitive, and their pins stand at one place in every shoe's own frame. The door refuses a file with no packed image: the track shoe's own texture is the one it needs (the T-34-85's is one flat colour).
- What a round meets of each crew station, the engine, the transmission, the breech and the machine guns' bodies: closed, coarse shapes (the crew member at their work in about 500 triangles, the breech in 200 to 300), clear of the armour, of each other, and of the gun through its elevation and recoil. What turns with the turret passes over what is in the hull. The breech block is a mesh of its own under an empty that the sheet's `block` moves; the sheet calls it `part_of` the breech, whose HP pool it shares. Shells get none: the sheet says for each place where the shell's base and nose are, and the game makes the body a round meets there.
- Collision outlines for hull and turret, and the barrel's shadow: a few closed convex pieces each.
- The compartments: closed, coarse shapes of the air the crew and the engine sit in, wearing no substance. `compartments.py` in overmatch-art makes them from the plates' inner faces, by a table of the tank's own; an edge may lie up to 15 mm in the steel. Then run `air_gaps.py` there: where a shape is missing before a plate, a line of sight counts on through plates behind it. One missing shape over the Tiger's front sponsons made 214 to 427 mm of a side with about 80 (MEASURED).
- A piece of bare wood is a part of its own, or shares one only with pieces that lie the same way: the game draws the grain along the part's longest side.
- A round part you walk up to has 17 sides or more. The paint gives each plate a tone of its own, and a wall that bends by over 22 degrees from side to side counts as so many plates: 16 sides are 16 stripes. Small ones, under 0.12 m² in all, are free of it.
- One UV layer on every mesh, painted or not: the far shapes are measured only on parts that have one.
- A far shape for each road wheel and each track shoe, the parts that repeat most; the rest is drawn as built at every distance. See below.
- A `Dimensions` text saying where the added parts sit and why.

**A far shape** is a plainer object drawn in a part's place far away.

- **Declaring it.** The near mesh carries the custom property `far_shape`, a pointer to the far mesh. The far mesh stands on an object in a second scene, so it is not exported as a part of the tank; only that object's place is free, for the mesh ships without it. The build reads the pointer, never a name. `tools/tank-modelling/declare_far.py` puts the shapes of the tank's own script into the `.blend` this way.
- **Making it.** From the measures the near part was built from, not from its triangles, about the same origin and along the same axes. Closed bodies, every face outward, one UV layer; modifiers, scale and rotation applied. It wears the near mesh's materials, each on at least one face. A left wheel with its own mesh needs its own, mirrored; of two equal meshes declare it on both, or let them share one.
- **What to keep.** The outline, the holes that go through, and every edge between two colours. The T-34-85's wheel read darker without the bright edge of its rim. A round outline of few sides keeps its size when its corners lie as far outside the circle as the middles of its sides lie inside.
- **Judging it.** The build measures how far the two surfaces lie apart, and the game changes shapes where that is one pixel, or two on LOW, which draws three quarters of the lines: 45 mm at about 78 m on a screen of 1440 lines, and on LOW 29 m there and 22 m on 1080 (DERIVED). A small gap brings the change near: the Tiger's wheel, 13 mm, changes at 23 m, and on LOW at 7 to 9 m. Draw near and far beside each other with the pixels they have there, from the side, at three quarters and steeply, before the build.

The T-34-85's wheel has 1,362 triangles for 6,060, its shoes 40 and 20 for 900 and 652 (MEASURED).

**Then the sheet:**

- `volumes` lists every plate and casting, hatches and covers included, the wheels, sprockets, idlers, swing arms, cranks and shafts (`external: true`), and the modules and crew. A part that is not listed is only drawn, and rounds pass through it.
- Put a listed part behind every opening in the armour: periscopes, sight holes, the slit over the gun, louvres, hatch gaps, shaft holes. The engine room needs a listed wall towards the crew. The asset door refuses a part in armour, gun steel, a crew box or a module's substance that is not in `volumes`; the rest that wear a substance it lists in one line (`L2.DECOR`): account for each. `the_union_field_contract_holds_at_ci_scale` is the check. A round under 20 mm flies as one line (`DISC_MIN_CALIBER`), so a slit of 1 mm lets it through. The check's 10,000 lines find little: the T-34-85 passed them, and of a million with one seed 12 still reached a crew or ammunition box, 7 of them after a bounce (MEASURED). So fly a million with each of several seeds (`scripts/ballistics/fuzz.sh --tank <id> --rays 1000000 --seed 7`), and close each route with the part the real tank has there. A line or two in several million may stay under the one rule of `src/ballistics/fuzz.rs`: the clearance is real, and the tank's notes name the ray.
- Measure again whatever the sheet or its comments take from the old body: both inertia boxes, the moment about the ring, the pin plane, sprocket and idler radii, `first_shoe_rad`, tread radius and spans, bore lengths, the angle the idler asks of a link. Pivots and wheel stations are read from the model itself.
- `roadwheels` names each wheel's node and the arm it swings on. The arm's origin stands on its pivot in the hull; only its height and its place fore and aft count. The game refuses an arm that ends inside the travel its springs ask for, and neighbours that come level in it.
- `first_shoe_rad` is the angle on the resting sprocket that lands on the middle of the first shoe the sheet lists; where unlike shoes alternate, a place one tooth away lands on another shoe. A tooth that enters a shoe's window seats there, so its tip is the angle. A roller that drives a horn does not seat: it touches the horn's flank, off the horn's middle. Where only every second shoe has a horn, take the angle at which the roller just clears it. Where the sheet lists one shoe for a track that alternates two, every drawn shoe has a horn and no angle may clear; take the one that cuts least and call it a StandIn.
- `compartments` names those shapes, each `Crew` or `Engine`. The game refuses one that is not closed, and a crew box whose middle lies in none of the crew's.
- `exhaust.nodes` names the part each exhaust's gas leaves by. The engine is heard from there, so each such part keeps its origin at itself; the game refuses one whose origin is the model's.
- Where the model and a manual disagree, the sheet keeps the manual's number.
- What a tank wears stands in two files beside the sheet, and a client does not start without them: `<id>.livery.ron`, its paints, its number, how worn and how dirty it comes and the primer under its paint; and `<id>.wear.ron`, how often hands and boots are on each part and where boots, soot, fuel and rust have stained it. A stain gives its part and its place in metres on the tank at rest; the game refuses one more than a millimetre outside that part's box.
- What a player reads of its variants and paints in the Garage stands in `<id>.history.ron`, written by hand: a name for each year of the sheet, and for each year and each paint what is known of it, where that was read, and the names of its photographs, `photographs: []` where there are none. A photograph is a jpg of three by two in `assets/photographs/`, with its words in `photographs.ron` and its terms in `cc.txt` there; it goes in only on terms that allow a sold game, read at its archive. The game refuses a year or a paint without an entry.

**The years of a tank** share one `.blend` and one sheet. What differs between them:

- One top node for each make of a thing and each frame it moves with: an empty at its parent's origin, unturned and unscaled, with everything of the make under it. The wheels' moving nodes stay shared, and the make hangs below each.
- All of these, and nothing shared, lie in the collection `Fits`, one collection a make below it. The sheet's `varies` names the top nodes and the years that have them; `L1.FIT_PARTS` refuses a part the two do not agree on.
- Names say what a part is, not when: `Cupola_Two_Leaf`. A year in a name turns false once two years share the part. `_Look` stays last.
- Another lower hull or turret ring makes another tank, not a year.

**Then the exports.** `python3 scripts/tank/build.py build <the .blend>` makes `<id>.glb`, `<id>.sim.glb`, `<id>.edges.bin` (the sharp edges paint wears off along, and which plate each triangle is of), `<id>.<year>.open.ktx2` and `<id>.<year>.seams.bin` for each year (the open sky each spot sees; the seams dirt gathers in and the drips below fittings) and `<id>.lod.json`; never edit those. Run it again after an edit of the sheet's belts, turret node or `varies`: the game refuses a year's files made before it. It compiles the game's checks, so it needs a machine that may compile. Before that, run `tools/tank-modelling/shells.py` on an exported `.glb`: it needs no compiler and finds the shapes that pass through themselves, which the build refuses. The Tiger's upper side plate did, by 2 mm (MEASURED).

**The inside**, for the Garage alone: `python3 tools/tank-modelling/inside_file.py <id> <racks.json> <its id there> <year>=<pack> … <out>` makes `<id>.inside.glb`, `<id>.inside.ron` and `<id>.words.ron` from the tank viewer's packs, one for each year, so page and game cannot differ. It needs numpy and no Blender, and runs in seconds. It stops, naming every fault, where a joint is not where the game has it, a node the game draws is in no piece or in two, a body is open without a reason, a figure in the words is not the sheet's, the shells' places are not the sheet's, or the model passes 16 MB. Run it again after any change to the model, the sheet or the words.

## Replacing a tank that is already in the game

Done once, with the Tiger. The present model is one more source to measure, and usually the weakest: the Tiger's track stood 117 mm too far out on each side (MEASURED), and its turret's weight was a placeholder.

| Must stay | Changes, and must be redone |
|---|---|
| The fixed names of step 8, and every node name the sheet uses for something that turns | The three products. The certificate holds hashes of the old model, so it is written anew with them, never carried over |
| Linked materials on every part; the track shoes' own | The sheet's numbers that step 8 has measured again, and the comments that quote them |
| Credits in `cc.txt` for whatever is still used | Pivots and wheel stations, where a source says otherwise |

- Crew, engine and gearbox boxes may come over from the old model until the inside is made. Move them with the hull or the turret and cut them back where the measured hull is smaller.
- Count the rays that get in on the old model too, with the same seeds. That is the yardstick for the new one.
- A gun that swings in a port: turn it through the sheet's whole range in small steps and look for contact, as with the main gun and its recoil. If the port stops it sooner, the sheet's range is wrong or the port is. The hull under the gun needs no such search: the game reads off the model how high each part on the deck holds the barrel, so a part drawn too tall there costs the gun its depression. A part that bends out of the barrel's way, such as a whip aerial, is a node of its own and is named in the sheet's `flexible`.
- Expect the drive to feel different. The Tiger's centre of mass rose from 0.88 to 1.13 m, and its turret's moment about the ring grew. Show the owner a drive before and after.

## Blender traps

- Run only through `bl.sh`: background, factory settings, one Blender at a time, and a check for crash reports. An open Blender is the owner's.
- Version 5.1.2 (pinned in `scripts/toolchain.py`).
- Set values inside a 3D view only. Closing, joining or splitting screen areas in the background crashes Blender and raises a dialog on the owner's screen.
- `matrix_world` is stale until `view_layer.update()`.
- A relative library link needs the file saved once first.
- Mark sharp edges on the mesh; the smooth-by-angle modifier is refused on export. The edges of a shoe's ribs too, or the bright steel on them fades down the whole flank (`src/track/shoe_rub.rs`).
- The same script may number a few points differently each run. Compare shapes, not bytes.
