# The tank viewer in the game's Garage: what comes first (#488)

Subject: how the game draws a tank and shows its damage model, game state only. Status: a proposal on paper, 28 December 2026. Nothing gets built before the owner has played with the page (`tmp/art/viewer/index.html`, local).

## For the owner

The tank in the Garage gets its inside, and you look around it as on the page: click a part, glide to it, read about it. Most of the page need not be written again. The game has better versions of the shot, the cut and the see-through tank; what it lacks is the drawn inside, the gliding eye and the words. The first step is a measurement, since the inside nearly triples what is drawn for a tank.

## For the builder

READ with a path, MEASURED or DERIVED as marked; the rest is proposal.

**What the page has, and who answers it in the game**

| On the page | In the game | Work |
|---|---|---|
| Drawn inside | Only plain volumes: engine 60 triangles, breech 20 (Tiger, MEASURED) | **New:** a file per tank |
| Gliding eye (`eye.js`) | An eye that walks a rectangle, always toward the tank (`src/garage/eye.rs`) | **New,** replaces the walk; the room's walls bound it |
| Names, lines, cards | Nothing | **New:** text in the tank's data; a figure the sheet has is read from it, never written twice |
| Layers, solid or see-through | The X-ray's look draws glass one layer deep (`src/damage_cam/pen_cam/look.rs`) | Reuse; which part is in which layer is data |
| Clicking a part | Bevy's `MeshRayCast` (`bevy_picking` 0.20.1) | Small |
| Cut | `slice_material` (`pen_cam/stage.rs:659`) cuts a tank; it has no flat cut face | Reuse, face added |
| Fired shell, what gets through (`march.js`, `aim.js`) | The resolver itself. Firing one scripted shot and reading its record exists in tests only (`src/ballistics/pen_cam.rs:135`) | Make that callable; **the page's laws are thrown away** |
| Path, burst, parts reached | The corner view draws them from a `PenetrationReport` | Reuse |
| Rounds, shell bar, room | Landed (#490, #492) | None |
| Turning turret and gun | `servo_pose`; `DeckStop` reads the lowest gun angle at each turn off the model (`src/tank/deck_stop.rs`) | None |
| Hatch tables | Nothing | Work them out from the model by `DeckStop`'s way, so no table is shipped |

**The file.** `<tank>.inside.glb`, a view and nothing else. It never enters `<tank>.sim.glb`: reading the tanks at start went from 0.36-0.58 s to 2.1-3.8 s on hosted machines in the days those files grew (MEASURED; that they are the cause is DERIVED, `simplify-2026-12-27.md`). The bake refuses a drawn part more than 5 cm outside its volume, or one that moves with another part (`tank-insides-2026-12-26.md`). What a round meets inside is #556 and does not wait for this, nor this for it.

**What it costs on LOW: unknown, and the first thing to find out.**
- The room alone takes 8.0 to 8.6 ms for 99 of 100 frames (M4, 1080p, MEASURED, #490). Its own ceiling is 7.6 ms (DERIVED), so there is no room to spare.
- What the page adds inside, every rack full, is 312,000 triangles on the Tiger and 332,000 on the T-34-85 (MEASURED from the page's files). The game's whole tank today is 161,000 and 166,000 (MEASURED from its models).
- The crew are three fifths of that inside, 187,000 and 208,000 (#577 wants fewer).
- That inside is 268 and 256 meshes on the page, drawn in 448 and 362 places. Joined by part it is 73 and 74 meshes, one place each (MEASURED).

So: a closed tank draws nothing of its inside. The inside shows once a layer opens or a part inside is chosen, and its specimens join the warm-up, or the first click stutters.

**Order, each step something to look at**
1. **The price.** One tank's inside exported and drawn in the Garage: closed, open, open without crew, all see-through. Timed on LOW. If it does not fit: the crew's triangles first, then joined meshes, then a coarser inside for LOW.
2. **The eye.** Click, glide, wheel toward the mouse, move aside, Escape. What stands before the chosen part turns to glass.
3. **Layers and cards,** in the owner's sets once they exist.
4. **Colours and firing,** with the game's own laws.
5. **The battle log** (#491) on the same eye, fed by the records the client kept. The X-ray in battle takes the same layers.

**Goes when it lands:** the Garage's walk (`Walk` and its data), and the page's `march.js`, `aim.js` and `hit.js`. The page itself stays as the place to try ideas until the game's viewer does all it does.

**Open**
- Whether a part may stand in two layers (the fan): with the owner.
- The game's glass is one layer deep and grey; the page's keeps every layer faintly. Which reads better in the room is for the eye, at step 2.

## Can the client fire at the tank in the Garage, beside no match?

Yes, in a small world of its own; by reading, nothing run.

- **The law is on board.** The client is built with the resolver (`ballistics::sim_plugin`, `src/lib.rs:704`). In the client's own world it stands aside, because a client only replays what the server decided (`ClientReplica`, `src/ballistics.rs`).
- **The tank on the stand cannot be hit.** It is a look without rig, colliders or armour set (`src/garage/stand.rs`). Making it one in the client's world would mix it with what a match puts there.
- **The small world exists.** `probe_world_posed` (`src/ballistics/fuzz.rs:498`) builds one: physics, transforms, one still tank from its `Kind`, no window and no files of ours. `record_scenario` puts a round into it, steps it to the end and reads a `PenetrationReport`. The world is in every build; the firing half is compiled for tests only and has to move out of them.
- **What comes back is plain data,** the record the corner view already draws. So the Garage fires, waits for the record and shows it, by the same path as a hit in battle.
- **Where it runs:** on a thread of its own, one world per tank, built when the player first picks the tool and dropped with the tank. No frame waits for it.
- **One more shot is one more world today:** the scripted shots build a world for each. Keeping one for many shots needs the last shot's traces cleared, and the loss of shells and parts from hit to hit, which the page has, needs them kept.

**Not known:** the time to build that world and to fire one shot; both can be read from one hosted test. And the colours for what gets through: they ask the law at thousands of places at once, which is another matter than one shot. The cheap way is thickness along the line by `HardBodies::cast`, coloured by the round's own work against plate, with a real shot to check a click.
