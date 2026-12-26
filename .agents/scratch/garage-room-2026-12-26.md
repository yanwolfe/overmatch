# The Garage room: the design to build (#490)

Subject: the game's start screen and its look. Status: a design. Nothing is built or compiled.

## For the owner

**What you will see.** The game opens at night in the brick workshop, under two work lamps. Your tank stands fully inside, a tight fit. The big doors are shut, the windows blue with night. You look from a person's height, always a few steps from the steel, so the tank fills the view.

Drag to look round it. The arrows beside its name swap it on the spot. JOIN looks for a Battle; meanwhile you can still look round and swap. Loading and the Battle follow, as today. If you leave, or cannot join, you are back in the room and read why.

The light will differ from the Blender pictures, so please judge it afresh.

**In steps.** The tank under two lamps in the dark, then the walls, then seats, bench and drums.

**Left for later.** The open doors, yard and rain; sound; reflections on a wet floor; moving closer; settings in the room. Coming back after a finished Battle is the next step, #491 [Back to the Garage after a Battle, with your hits to inspect](https://github.com/yanwolfe/overmatch/issues/491).

**Yours to decide**

1. *Doors shut at first?* The yard is almost half of the scene's detail, the hardest part to bring over, and hardly seen from beside the tank. But the rain you liked goes with it. I recommend shut now, open later if you miss it.
2. *Release before the furniture is in?* I recommend yes, once the walls and the light look right to you.

## For the builder

[R] READ, [M] MEASURED, [D] DERIVED; unmarked lines are decisions. Paths: `main` at 69a697341; `@pick` is 15b3e4e7e (#489, which lands first); `br2` is `garage/build_room_2.py` in overmatch-art; `pbr/` is the vendored `bevy_pbr`; other engine files are the tag v0.20.1.

### The Garage has its own camera

It is spawned at Startup from the bundle the game's camera uses (`src/camera.rs:299`), inactive, order -1, without `PlayerView`. `OnEnter(Flow::Lobby)` turns it on and the game's off; `OnExit` turns them back. The pen cam's inset lives this way [R `src/damage_cam/pen_cam/stage.rs:294-303`].

- The game's camera keeps its sky light, lens, exposure and profile: nothing is handed back, and `sky.rs` and `CameraCaptive` stay untouched.
- Same bundle plus an environment map: the same view key, so the tank needs no new pipelines [D from `pbr/render/mesh.rs:411-500`].
- It exists from Startup because `apply_settings` runs only when settings change [R `src/settings.rs:1727-1732`].
- `bevy_ui` picks the highest order, active or not [R `ui_node.rs:3459-3477`]. That stays the game's; the strip names the Garage's with `UiTargetCamera`.
- Levels of detail follow the game's camera, so the tank's root carries `SourceDetail` (`src/geometry_lod.rs:134`) and its belts are pinned to rung 0 (`src/track/link_view.rs:608`).

New in `render_policy`: `Channel::Garage` with a camera profile, a lamp profile and a solid scope, and `CameraProfile::takes_player_settings` for `settings.rs:1834`. Lamps and sun reach only views that share their layers [R `cluster_assign.rs:491`, `pbr/render/light.rs:1459`].

### Room

`scripts/garage/export.sh` runs Blender headless on `room-2.blend`, never saves it, and writes `assets/garage/`: `room.glb`, `light.ktx2`, `baked.ron`, `cc.txt`.

- It keeps a named list, shuts both door leaves (the right one lies open against the outside wall [M, tried in a copy]) and closes the 5 to 6 cm gaps, and drops yard, tank and everything fitted to the Tiger.
- Roof, beams and doors wear `dark_planks`, already shipped. New packs through `scripts/encode-terrain-ktx2.sh`: `whitewashed_brick` at 1k, `concrete_floor_damaged_01` at 2k. Add their LFS line.
- `assets/garage/room.ron`, handwritten, holds lamps, exposure, bounce colours, stand and walk, every number labelled. Exporter and game read it.
- `baked.ron` records the lamps used and the digest of `room.glb`. The load refuses a mismatch and names the command.
- The export stops on a download without a credit, and on an object within 0.4 m of the eye's walk: today the left work lamp and the hoist chain [D].

### Light

- **Live, with shadows:** both work lamps [R br2:1442-1443], cones cut from 160° to 120°. The right one lights the flank the opening view faces [D]. Only their bounce is baked; other lamps are baked whole.
- **Exposure starts at EV 2.9, not 5.5.** The script turns lumens into watts at 180 to the watt, times 1.6 [R br2:1384]; Blender's exporter counts 683 [R `exp/lights.py:173`]. So the picture is 6.1 times brighter than its lumens say: 9.7 - 4.25 - log2(6.1) [D].
- **Lamp colour starts near 4,100 K:** the picture is balanced to 4,000 K [R br2:2092], the game's camera to daylight [D].
- **Bounce on the tank:** `EnvironmentMapLight::hemispherical_gradient` [R `probe.rs:150`]; lightmapped walls ignore its diffuse part [R `pbr/render/pbr_functions.wesl:695-735`].
- **Stains go into vertex colours.** A lightmap adds only indirect light [R same file:698], so stains in it would vanish under the live lamps.
- **Under the hull:** a soft dark patch sized from the running gear; the bake knows no tank.

| Hold (unsourced ones are chosen here) | Limit |
|---|---|
| Whole frame, LOW, 1080p, on the M4 | 7.6 ms; 4.7 ms a CPU thread [R `preset-tiers-research.md:63-65`] |
| Room | 60k triangles, 40 draws |
| Live shadowed lamps | 2 [R `spot_light.rs:61-63`]; two 2048 layers, as LOW's cascades take [D] |
| Textures on the GPU | 50 MB [D 40] |
| Files | 50 MB [D 43] |
| Start-up; longest frame in a swap | +1 s; 50 ms |

### View and tank

- The eye walks a rectangle round the stand: x -3.2 to 4.0, y 1.2 to 12.6 (br2's axes), 1.15 to 2.4 m high, 39.4° vertical lens, always looking at the stand's centre. Sideways drag walks, vertical drag raises. It opens near br2's Seat, 4° off its bearing [D].
- The tank is a root with `Kind`, `looks.view(kind)` and the Garage scope, never `Tank`, at its `hull_rest_y` (`src/track/rig_geom.rs:85`). A swap despawns and spawns; every look is made by then [R `src/warm_up.rs:263-266`].
- Paint: drop the `Tank` filter at `src/tank_surface.rs:781`.
- Proxies: `src/tank/view.rs:69-71` becomes one function with two callers. The Garage also hides shadow proxies.
- Belts: fit once with `wrap::step` over `FlatRest` (`src/track/wrap.rs:145`, `src/track/contact/envelope.rs:60`), hang with `spawn_belt`, seat the sprocket with `tooth_angle`.
- A tank larger than the stand is refused at load, by name.

### Screen and flow

A bottom strip: `<` name `>`, its notice, status, JOIN or CANCEL; the region list docks right. The lobby's scrim (`scrim_srgba`) and centred card go. Room, lamps and tank are `FlowScoped(Flow::Lobby)`; files join `PresentationLoads`, meshes the warm-up. Nothing reads the Battle or its mode.

### Commits

0. **overmatch-art:** save the room's `textures/` and `models/`; the only copy is git-ignored [M]. *Proof:* no missing file there.
1. **Your tank under two lamps:** camera, channel, stand, swap, strip, concrete floor. *Proof:* pictures of every kind; the frame timed; no late pipeline in the log on entry or swap; Battle pictures unchanged by the paint and proxy edits. Tests: exactly one of the two cameras is active in every `Flow`; every shipped kind fits the stand, belts on the floor.
2. **The room closes:** walls, roof, doors, panes, lightmap, stains, patch. *Proof:* a grey board under one lamp matches, baked and live; a changed lamp is refused; timed again; the owner judges beside the Seat picture. #490 can close here.
3. **Furniture:** seats, bench, drums. *Proof:* the holds.
4. **Direct servers:** a player starts in the Garage and connects on JOIN; a scripted client still connects at once. It replaces `install_direct_connect_screen` (@pick `src/net/client.rs:1055`). *Proof:* both paths over UDP.

Pictures: a hidden client on a hosted Mac, `OVERMATCH_API` pointing nowhere (looks, never cost). Timing: `SPIKE_FRAME_COST` on the M4 with a hosted build, once the owner frees it. Over budget, one lamp loses its shadow, then props go.

### Traps

- A sample-count change in the Lobby would leave a warm-up rig waiting for the inactive game camera [D]. Settings cannot open there today [R `src/overlay.rs:262-264`]; fix this before they can.
- Links outlive a Battle [R @pick `src/net/server.rs:232-234`], so its end does not reach the Garage until #491.

### Lost

- **Borrowing the game's camera:** sky, exposure, lens and profile to hand back at every exit.
- **Open doors:** 288k of 650k triangles [M], hardly seen from the walk.
- **Hall lamp live:** it hangs above the tank and cannot light its flank.
- **Reflection probe, fog:** nobody misses them yet.
