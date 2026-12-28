# The tank viewer in the game's Garage: what comes first (#488)

Subject: how the game draws a tank and shows its damage model, game state only. Status: 28 December 2026. The armour is built; the rest of the page is ordered, six steps, below. Firing in the Garage and the battle log rest.

## First slice: the armour, standing still

The owner, 28 December: "focus on the static half (armor inspection in the garage), and then the log can build on top of it".

**What the player sees and presses.** The Garage opens as today, and one looks round the tank as today. A switch **Tank | Armour** takes everything off but the main armour. There, pointing at a plate shows a label by the mouse (the page `tmp/art/viewer/armour-label.html`, local, is its model):

- the plate's name and its steel: "Upper side, rolled steel";
- two icons with a number each: how thick the plate is, and how much of it lies along the line of sight;
- a small upright cut through the armour along that line, always at one scale, with the line drawn through it.

Escape goes back to the dressed tank. Nothing else: no firing, no colours, no inside, no cards.

**What it stands on**

| Need | In the game | Work |
|---|---|---|
| Which part is main armour | The sheet's `VolumeSpec::MainArmour` | Reuse |
| Pose of each plate on the stand | `NodeGeometry`'s root pose, as `Reach::of` reads it (`garage/stand.rs`) | Reuse |
| What the mouse meets, and how thick | `trimesh_collider` (`bake.rs`): each plate's own closed shape, the one a round meets, cached with the `Kind` | Small |
| The eye | The walk of today, until step 2 | None |
| Names of plates | Nothing | New: a file of words per tank |
| The steel's word | Nothing: `materials.ron` is in a digest client and server must share | New: `assets/materials/words.ron` |
| The cut | The same closed shapes, those within 40 cm of the spot | New: a plane through triangles, painted into one small picture when the mouse or the eye has moved |

**No second world.** The Garage holds the tank's `Kind`, and that holds every plate's shape. A line from the mouse is cast at each main plate; the nearest hit is the plate, and its name comes with it. Straight through: from that spot inward against the face's normal until the line leaves the same plate. Along the look: the same along the line. Geometric millimetres of that one plate, the glossary's line-of-sight thickness; no material factor and no second plate behind. `HardBodies::cast` would do the same sum, but it is all bodies in one mesh, engine and wheels included, and cannot say which one it met.

**Choices**

1. **The rest: gone, or faint?** *Gone*: hidden parts cost nothing to draw, so the view draws less than the dressed tank, on a LOW that has no room to spare; the hull then hangs over the floor without its tracks. *Faint*: the X-ray's look keeps the outline, for two more full pictures a frame (its masks). **I take gone**, and look at it before deciding about faint. `slice_material` is for cutting and is not needed.
2. **Where the names live.** *In the sheet* (`main: true` gets a name): one file, but the sheet is part of what client and server must hold alike (`content_digest`), so a corrected word needs a new server. *A file of words* (`<tank>.words.ron`), read by the client alone like `<tank>.livery.ron`: a word is fixed by a client release, and cards and their text go there later. **I take the file of words.** A main plate without a name, or a name without a plate, is refused before play. The words exist on the page; the tank threads match them to the 60 or so plates of each sheet.
3. **What lies behind a plate.** *A number* ("behind it: 60 mm") needs a rule for what still counts as behind, since the line goes on and meets the tank's far wall too. **The cut shows it instead**, and no rule is needed (the owner, 28 December).

**Tests:** a plate of known thickness reads it square on and more at a slant.

**Not known:** what the hull looks like without the rest (holes where wheels and drives sit); the time of the casts, some 60 shapes a frame, and of the cut (on the page under 1 ms as a rule, 7 ms at worst, MEASURED in the browser). At a rounded lip, as on the T-34's cast turret, straight in from the face runs along the steel and reads too thick at about one point in fifty (MEASURED on the page); the rule for the plain thickness has to hold there too.

### The second column: Total (#558)

One cast yields the main plates on the line in order, each with where the line enters and leaves; the first is the column *Plate*. The second, *Total*, reads the same list, so nothing is cast twice. It comes when the tanks have their compartments. PROPOSAL:

1. **Name: compartment** (the crew's, the engine's). Not "room": that is the Garage's (`garage/room.rs`, `room.glb`).
2. **In the model:** a closed mesh node of its own, under the turret or the hull, wearing no substance; so it is never matter, and neither drawn nor met.
3. **In the sheet:** `compartments: { "<node>": Crew | Engine }` in `shared`, beside `colliders`, since server and client must hold the same. The page's packs name the same objects.
4. **In the game:** the tank's compile step puts them into the `Kind` as closed shapes with their node, built like the plates' (`trimesh_collider`). One question is asked of them: is this point inside, and where does a line enter? The label is the first to ask; a blast over an open vehicle and sound inside can ask the same.
5. **Refused before play:** a mesh that is not closed, a node that wears a substance or is also a volume or a collider, a crew box whose middle lies in no compartment of the crew's.
6. **"In"** is where the line first lies in a compartment and in no steel. So an edge may lie on the inner face or up to 15 mm in the steel, and changes no thickness. The test: one wall, the edge on its inner face and 10 mm inside it, gives the same two numbers.

## The whole page, in the game

The owner on the plain page, 28 December: "lets put this in the game. we'll iterate on it later, but this should be put in."

**In:** drag turns, the wheel comes nearer, right-drag moves aside, "Reset view" returns to the opening view; eight layers, there or not, with All and None; a slice from five sides with its cut faces; turret, gun, hatches, breech, engine and recoil that move; a name on pointing, a card on clicking. **Not in:** anything that glides, hides or turns see-through by itself; firing, colours, the battle log.

**One viewer** (`src/tank_viewer/`), a module that knows neither the Garage nor any tank: it is given a root with its `Kind` and `Look`, and holds what is off, the slice and the part picked. Garage, battle log and X-ray show the same one. The layers, their names and their order are one list in `assets/ui/`; which part is in which is the tank's data.

| Step, each its own landing | How |
|---|---|
| 1. Armour and its label | Above |
| 2. The eye | The page's numbers (`eye.js`). The Garage opens on today's picture, and the button goes back to it. The eye may leave the room, as on the page: walls and roof are drawn from inside only, so the ones it is behind are not in the way; trusses, purlins and lamps go with the roof. Rejected: an eye kept under the hall lamp, which never sees a whole tank from above. The room is baked once more, for every face that looks into it |
| 3. The inside | `<tank>.inside.glb`: a view and nothing else, asked for when its tank stands in the Garage, never by the server or in a match. Pointing casts at what is drawn (`MeshRayCast`). While no layer is off, no slice is in and no hatch is open, nothing of it is drawn |
| 4. The slice | Every drawn material stops at the plane. The cut face is the page's: the back of a closed piece, painted flat at the plane's own depth |
| 5. What moves | Turret, gun and recoil on the rig the game has, `DeckStop` under the gun. Other joints are data. How far a hatch opens beside the gun ships as a table, made with the drawing it is of: the true shapes, tried at each heading and height, are a tool's work and not a start's |
| 6. The label's second column | Above, after the owner's answer |

**Price.** The inside is 312,000 triangles (Tiger) and 332,000 (T-34-85), 187,000 and 208,000 of them the crew (MEASURED from the page's files); the whole tank the game draws today is 161,000 and 166,000. On LOW the room has no time to spare (8.0 to 8.6 ms for 99 of 100 frames, M4, 1080p, MEASURED, #490), so it is timed before players get it. The crew can be thinned in the file; no code changes. The warm-up draws the inside's materials, the cut face and a picked part before the first click.

### What step 3 needs of both tanks

Made from the model the page is made from, by the same lists (`show.py`, `cards.py`, `rig.py`), so page and game cannot differ. One set for all years of a tank, as `<tank>.glb` is.

1. **`<tank>.inside.glb`:** all that the page draws and `<tank>.glb` does not.
   - Axes, metres and export as `<tank>.glb`. Everything hangs under a joint named as in `<tank>.glb`: `Hull`, `Turret_Yaw`, `Main_Gun_Pitch`, `Main_Gun_Recoil`, `Hull_MG_Yaw` and so on.
   - One mesh for each piece one can click and each joint it hangs on, fasteners in it. At most four materials, by how they shine: paint, bare steel, cloth and rubber, glass. The colour is in the vertices. No pictures, no UV.
   - Every body closed. One that cannot be is named in the export's report, with the reason.
   - The crew in meshes of their own, so that they can be thinned alone.
   - Shells: one of each kind, its node named by the round's id, along +X with its base at the origin. Each place is an empty node, +X from base to nose, named `Place_<group>_<nn>` in the order of `racks.json`.
   - No compartments: they are for the round's own file, step 6.
2. **`parts` in `<tank>.words.ron`:** one entry for each thing with words, left and right in one:
   `"Radiator": (name: "Radiator", line: "…", sure: 1, how: "…", layers: [Cooling], pieces: [["Radiator_L", "Radiator_Pipe_L"], ["Radiator_R", "Radiator_Pipe_R"]], card: (…), does: […])`
   - `pieces` names nodes of both files. What stands in one list lights up together.
   - `years: [1944]` where the thing or its words are of some years only. In each year every main plate is in one piece, and every other drawn node in one piece or in `replaced`, the list at the top of nodes of `<tank>.glb` that are not drawn while the inside is. A node of the inside that has none in a year is not drawn in it.
   - Letters: the game's font (`ui_font`): ASCII and `… — – ° × ±`.
   - A figure the sheet has is written as its name, and the game fills it in: `{mass}`, `{shells}`, `{belt}`, `{gun_up}`, `{gun_down}`, `{recoil}`, `{muzzle_speed 88mm_HE}`. Where the page's text says otherwise than the sheet, tell me.
3. **`<tank>.inside.ron`:** the joints the game lacks, hatches among them: node, turn or slide, its axis, what drives it and by how much, as in `rig.py`; and which joints a shot moves, with their times. The place is the node's own in the glb.

The game refuses before play: a drawn node without a piece, a piece or joint without its node, an unknown layer, figure or round, a place count other than the sheet's. **Order:** 1 and 2 first; 3 is not needed before step 5.

## Rests: can the client fire at the tank in the Garage, beside no match?

Yes, in a small world of its own; by reading, nothing run.

- **The law is on board.** The client is built with the resolver (`ballistics::sim_plugin`, `src/lib.rs:704`). In the client's own world it stands aside, because a client only replays what the server decided (`ClientReplica`, `src/ballistics.rs`).
- **The tank on the stand cannot be hit.** It is a look without rig, colliders or armour set (`src/garage/stand.rs`). Making it one in the client's world would mix it with what a match puts there.
- **The small world exists.** `probe_world_posed` (`src/ballistics/fuzz.rs:498`) builds one: physics, transforms, one still tank from its `Kind`, no window and no files of ours. `record_scenario` puts a round into it, steps it to the end and reads a `PenetrationReport`. The world is in every build; the firing half is compiled for tests only and has to move out of them.
- **What comes back is plain data,** the record the corner view already draws. So the Garage fires, waits for the record and shows it, by the same path as a hit in battle.
- **Where it runs:** on a thread of its own, one world per tank, built when the player first picks the tool and dropped with the tank. No frame waits for it.
- **One more shot is one more world today:** the scripted shots build a world for each. Keeping one for many shots needs the last shot's traces cleared, and the loss of shells and parts from hit to hit, which the page has, needs them kept.

**Not known:** the time to build that world and to fire one shot; both can be read from one hosted test. And the colours for what gets through: they ask the law at thousands of places at once, which is another matter than one shot. The cheap way is thickness along the line by `HardBodies::cast`, coloured by the round's own work against plate, with a real shot to check a click.
