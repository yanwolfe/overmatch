# The tank viewer in the game's Garage: what comes first (#488)

Subject: how the game draws a tank and shows its damage model, game state only. Status: 28 December 2026. The first slice is ordered and on paper below; the rest is a proposal and rests. The page (`tmp/art/viewer/index.html`, local) stays the reference for how the eye feels.

## First slice: the armour, standing still

The owner, 28 December: "focus on the static half (armor inspection in the garage), and then the log can build on top of it".

**What the player sees and presses.** The Garage opens as today. A drag turns round the tank, the wheel comes nearer to what lies under the mouse, a drag with the right button moves aside, a click glides to that spot. A button **Armour** beside the tank's name takes everything off but its main armour; there, pointing at a plate says three things by the mouse:

> **Upper front plate**
> 100 mm thick
> 131 mm along your line of sight

(The numbers here are an example.) Escape goes one step back: from close up to the whole tank, then to the dressed tank. Nothing else: no firing, no colours, no inside, no cards.

**What it stands on**

| Need | In the game | Work |
|---|---|---|
| Which part is main armour | `Tier::of` (`pen_cam/view.rs`), by the tank's data | Reuse: it moves out of the X-ray's folder |
| Pose of each plate on the stand | `NodeGeometry`'s root pose, as `Reach::of` reads it (`garage/stand.rs`) | Reuse |
| What the mouse meets, and how thick | `trimesh_collider` (`bake.rs`): each plate's own closed shape, the one a round meets, cached with the `Kind` | Small |
| The eye | `eye.js`, for its feel | New, in place of the walk |
| Names of plates | Nothing | New: a file of words per tank |

**No second world.** The Garage holds the tank's `Kind`, and that holds every plate's shape. A line from the mouse is cast at each main plate; the nearest hit is the plate, and its name comes with it. Straight through: from that spot inward against the face's normal until the line leaves the same plate. Along the look: the same along the line. Geometric millimetres of that one plate, the glossary's line-of-sight thickness; no material factor and no second plate behind. `HardBodies::cast` would do the same sum, but it is all bodies in one mesh, engine and wheels included, and cannot say which one it met.

**Choices**

1. **The rest: gone, or faint?** *Gone*: hidden parts cost nothing to draw, so the view draws less than the dressed tank, on a LOW that has no room to spare; the hull then hangs over the floor without its tracks. *Faint*: the X-ray's look keeps the outline, for two more full pictures a frame (its masks). **I take gone**, and look at it before deciding about faint. `slice_material` is for cutting and is not needed.
2. **Where the names live.** *In the sheet* (`main: true` gets a name): one file, but the sheet is part of what client and server must hold alike (`content_digest`), so a corrected word needs a new server. *A file of words* (`<tank>.words.ron`), read by the client alone like `<tank>.livery.ron`: a word is fixed by a client release, and cards and their text go there later. **I take the file of words.** A main plate without a name, or a name without a plate, is refused before play. The words exist on the page; the tank threads match them to the 60 or so plates of each sheet.
3. **How far the eye goes.** `room.glb` keeps only what is seen from the walk's rectangle, 1.15 to 2.4 m up, and the yard is cut for looks at the tank's middle (`export_room.py`, `seen`, `check_sightlines`). *Inside those limits* nothing is baked again, but the roof of a Tiger, 3 m up, is never seen, and a look past the tank through the doorway may meet the yard's edge. *Higher*, to 3.6 m, under the lamp at 4.23: the exporter tests a space in place of a line, and the room is baked again, a quarter of an hour. **I take higher, second**: first the eye within today's limits, so its feel is judged early, then the bake in the same lane. The view from straight above stays out of reach.

**Deleted:** the walk: `Eye`'s place on a line, `Walk`'s edges and lengths, the two numbers of `drag`, the refusal of a tank too near the line (`crowding_corner`), and their tests. The rectangle stays, as the space the eye may be in. A capture plan's stop then names a place and what it looks at.

**Lands with it:** the eye's numbers in `room.ron` as `Taste`, taken from the page. Tests: a plate of known thickness reads it square on and more at a slant; no eye leaves its space, whatever the hand does.

**Not known:** what the hull looks like without the rest (holes where wheels and drives sit); how the eye behaves very close, where on the page it can pass through a plate; the time of the casts, some 60 shapes a frame. And two plates one behind the other (the mantlet before the turret front): the tip should say that more stands behind, and how thick, but a line goes on through the tank and meets its far wall too, so what counts as behind needs a rule that is no tuned distance. If it takes more than a second hit of the same cast and a line in the tip, it stays out of the slice.

## Later: the whole viewer

The tank in the Garage gets its inside, and you look around it as on the page: click a part, glide to it, read about it. Most of the page need not be written again. The game has better versions of the shot, the cut and the see-through tank; what it lacks is the drawn inside, the gliding eye and the words. The first step is a measurement, since the inside nearly triples what is drawn for a tank.

### For the builder

READ with a path, MEASURED or DERIVED as marked; the rest is proposal.

**What the page has, and who answers it in the game**

| On the page | In the game | Work |
|---|---|---|
| Drawn inside | Only plain volumes: engine 60 triangles, breech 20 (Tiger, MEASURED) | **New:** a file per tank |
| Names, lines, cards | The names, after the first slice | **New:** text in the tank's file of words; a figure the sheet has is read from it, never written twice |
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

**Order, after the first slice**
1. **The price** of the drawn inside, timed on LOW when there is a quiet moment: closed, open, open without crew, all see-through. If it does not fit: the crew's triangles first, then joined meshes, then a coarser inside for LOW.
2. **Layers and cards,** in the owner's sets once they exist. What stands before the chosen part turns to glass.
3. **Colours and firing,** with the game's own laws.
4. **The battle log** (#491), fed by the records the client kept; it rests until then. The X-ray in battle takes the same layers.

**Goes when it lands:** the page's `march.js`, `aim.js` and `hit.js`. The page itself stays as the place to try ideas until the game's viewer does all it does.

**Open**
- The game's glass is one layer deep and grey; the page's keeps every layer faintly. Which reads better in the room is for the eye, once layers come.

## Can the client fire at the tank in the Garage, beside no match?

Yes, in a small world of its own; by reading, nothing run.

- **The law is on board.** The client is built with the resolver (`ballistics::sim_plugin`, `src/lib.rs:704`). In the client's own world it stands aside, because a client only replays what the server decided (`ClientReplica`, `src/ballistics.rs`).
- **The tank on the stand cannot be hit.** It is a look without rig, colliders or armour set (`src/garage/stand.rs`). Making it one in the client's world would mix it with what a match puts there.
- **The small world exists.** `probe_world_posed` (`src/ballistics/fuzz.rs:498`) builds one: physics, transforms, one still tank from its `Kind`, no window and no files of ours. `record_scenario` puts a round into it, steps it to the end and reads a `PenetrationReport`. The world is in every build; the firing half is compiled for tests only and has to move out of them.
- **What comes back is plain data,** the record the corner view already draws. So the Garage fires, waits for the record and shows it, by the same path as a hit in battle.
- **Where it runs:** on a thread of its own, one world per tank, built when the player first picks the tool and dropped with the tank. No frame waits for it.
- **One more shot is one more world today:** the scripted shots build a world for each. Keeping one for many shots needs the last shot's traces cleared, and the loss of shells and parts from hit to hit, which the page has, needs them kept.

**Not known:** the time to build that world and to fire one shot; both can be read from one hosted test. And the colours for what gets through: they ask the law at thousands of places at once, which is another matter than one shot. The cheap way is thickness along the line by `HardBodies::cast`, coloured by the round's own work against plate, with a real shot to check a click.
