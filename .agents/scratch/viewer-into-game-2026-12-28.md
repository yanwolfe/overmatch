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
- What the page adds inside is 282,000 triangles on the Tiger and 318,000 on the T-34-85, the gun's outside counted in (MEASURED from the page's files). The game's whole tank today is 161,000 and 166,000 (MEASURED from its models).
- The crew are two thirds of that inside, 187,000 and 208,000 (#577 wants fewer).
- That inside is 278 and 264 meshes on the page. Joined by part and material they are fewer draws; not counted.

So: a closed tank draws nothing of its inside. The inside shows once a layer opens or a part inside is chosen, and its specimens join the warm-up, or the first click stutters.

**Order, each step something to look at**
1. **The price.** One tank's inside exported and drawn in the Garage: closed, open, open without crew, all see-through. Timed on LOW. If it does not fit: the crew's triangles first, then joined meshes, then a coarser inside for LOW.
2. **The eye.** Click, glide, wheel toward the mouse, move aside, Escape. What stands before the chosen part turns to glass.
3. **Layers and cards,** in the owner's sets once they exist.
4. **Colours and firing,** with the game's own laws.
5. **The battle log** (#491) on the same eye, fed by the records the client kept. The X-ray in battle takes the same layers.

**Goes when it lands:** the Garage's walk (`Walk` and its data), and the page's `march.js`, `aim.js` and `hit.js`. The page itself stays as the place to try ideas until the game's viewer does all it does.

**Open**
- Whether the shipped client can run the resolver on a tank of its own in the Garage, beside no match, without a second physics world. Not looked into.
- Whether a part may stand in two layers (the fan): with the owner.
- The game's glass is one layer deep and grey; the page's keeps every layer faintly. Which reads better in the room is for the eye, at step 2.
