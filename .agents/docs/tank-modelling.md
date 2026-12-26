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
- Armour wears a substance linked from `assets/materials/materials.blend`; the sheet's list is what makes it armour. A painted show part wears linked `MildSteel` too, because the livery paints by material name. Other show parts wear local materials.
- Split parts where the game needs it: by plate, by substance, and by what moves. An object is wholly armour or wholly show. Pivots are empties on the true axis.
- Name each part for what it is. The tank's `.tank.ron` takes its names from the model, never the model from the sheet.
- Scale 1, no rotation, no modifiers. Repeated parts share one mesh. Many small show objects rather than one ornate one: a single ornate mesh once took most of an hour-long build (READ).
- Trace no face of a source into armour. Credit every CC BY model used, in the file and later in the tank's `cc.txt`.

**Done when** the script ends with `0 faults` (open edges, no volume, passing through itself).

## 5. Check by overlay

`show.py pictures --body hull.blend:Tank` lays every scan and every drawing over the part from the same camera, roof on roof. Two colours show which surface is outside; drawings are magenta ink. Open every picture. Then list the part as a source with `true_size = true` and measure it like the scans: this catches a wrong tool as well as a wrong part.

**Done when** each visible difference is fixed or named with its cause (sag, warp, variant, stowage), and the measured part returns the sizes at the top of its script.

## 6. Show the owner

Show the plain pictures, the overlays, and the OPEN list. **Done when** the owner has answered each OPEN choice or accepted it.

## 7. Castings: together, in Blender

A cast turret has no planes to compute. The owner's eye and hands shape it, in the file from `show.py workbench --body …`: our hull, every source, the drawings in place, the written sizes as lines. The agent supplies level slices and overlays; the owner judges the shape.

**After the first change by hand, the `.blend` is the source. Running the build script again would throw that work away.** Both scripts refuse to write over an existing file; keep it so.

**Done when** `slices` through our casting lie between the scans, and the owner likes it.

## 8. Into the game

`assets/<id>/<id>.blend` is the only geometric source, and everything in its active scene ships: references and the laid-out track stay in the workbench file. Write it with a script that opens a copy of the finished model, adds what follows and writes the sheet's measured numbers. The model will still change, and then one rerun is the whole cost.

**Add to the model:**

- `Center_Of_Mass`, and one shoe, `Link`, with `Link_Box`, `Pin_Start` and `Pin_End`. The code fixes these names, `Hull` and the material `Mat_Track_Link`. The door refuses a file with no packed image; tyres in `Rubber` bring some.
- A box for each crew station, engine, transmission and ammunition rack, clear of the armour, of each other, and of the gun through its elevation and recoil. Boxes that turn with the turret pass over those in the hull.
- Collision outlines for hull and turret, and the barrel's shadow: a few closed convex pieces each.
- One UV layer on every mesh, painted or not: the detail levels are cut from it.
- A `Dimensions` text saying where the added parts sit and why.

**Then the sheet:**

- `volumes` lists every plate and casting, hatches and covers included, the wheels, sprockets, idlers, swing arms, cranks and shafts (`external: true`), and the modules and crew. A part that is not listed is only drawn, and rounds pass through it.
- Put a listed part behind every opening in the armour: periscopes, sight holes, the slit over the gun, louvres, hatch gaps, shaft holes. The engine room needs a listed wall towards the crew. Then list the `.sim.glb` nodes that wear a registry substance and are not in `volumes`, and account for each. `the_union_field_contract_holds_at_ci_scale` is the check. A round under 20 mm flies as one line (`DISC_MIN_CALIBER`), so a slit of 1 mm lets it through. The check's 10,000 lines find little: the T-34-85 passed them, and of a million with one seed 12 still reached a crew or ammunition box, 7 of them after a bounce (MEASURED). So fly a million with each of several seeds (`scripts/ballistics/fuzz.sh --tank <id> --rays 1000000 --seed 7`), and close each route with the part the real tank has there. A line or two in several million through a real clearance may stay.
- Measure again whatever the sheet or its comments take from the old body: both inertia boxes, the moment about the ring, the pin plane, sprocket and idler radii, the tooth datum, tread radius and spans, bore lengths, the angle the idler asks of a link. Pivots and wheel stations are read from the model itself.
- The tooth datum is the angle that lands on the middle of a shoe. A tooth that enters a shoe's window seats there, so its tip is the datum. A roller that drives a horn does not seat: it touches the horn's flank, off the horn's middle. Where only every second shoe has a horn, the datum is the angle at which the roller just clears it. Where the single drawn shoe puts a horn on all of them, no angle may clear; take the one that cuts least and call it a StandIn.
- Where the model and a manual disagree, the sheet keeps the manual's number.

**Then the exports.** `python3 scripts/tank/build.py build <the .blend>` makes `<id>.glb`, `<id>.sim.glb` and `<id>.lod.json`; never edit those. It compiles the game's checks, so it needs a machine that may compile. Cutting the detail levels takes longest, and a shape cut once is not cut again until it changes. MEASURED: 17 minutes for the turret casting of 6,448 triangles, 5 for a wheel of 4,620, one shape at a time.

## Applying it to the Tiger

| Must stay | Changes, and must be redone |
|---|---|
| The fixed names of step 8 | The three products, the certificate `tiger_1.lod.json` included: it holds hashes of the old model, so it is reissued by `build.py`, never carried over |
| Linked substances on armour; the textured materials of show parts that stay | The sheet values step 8 has measured again |
| Pivot positions, unless measured wrong | Texture layout of new show parts. Plates are painted by their material and `tiger_1.livery.ron`, and need none |
| Credits in `cc.txt` for whatever is still used | The owner's judgement of look and driving |

1. Do steps 1 to 3 with the present model as one more source. The tools find its interleaved wheels: 8 axles, 515 mm apart, 3605 in all (MEASURED). Check 3605 against a manual first: it is the model's number, not a source's.
2. List the differences and let the owner choose what to remodel. Replace one group of parts at a time and rebuild after each.
3. Read "Faults that cost the Tiger repeated repairs" in the T-34-85 model-sources note: 17 of 44 Tiger model commits were repairs (READ).

**Unproven:** whether plates from a script can replace the Tiger's without breaking its sheet, how its driving and armour results move, and how long one round takes.

## Blender traps

- Run only through `bl.sh`: background, factory settings, one Blender at a time, and a check for crash reports. An open Blender is the owner's.
- Version 5.1.2 (pinned in `scripts/toolchain.py`).
- Set values inside a 3D view only. Closing, joining or splitting screen areas in the background crashes Blender and raises a dialog on the owner's screen.
- `matrix_world` is stale until `view_layer.update()`.
- A relative library link needs the file saved once first.
- Mark sharp edges on the mesh; the smooth-by-angle modifier is refused on export.
- The same script may number a few points differently each run. Compare shapes, not bytes.
