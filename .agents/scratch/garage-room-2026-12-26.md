# The Garage room: the design to build (#490)

Subject: the game's start screen and its look. Status: steps 1 to 3 of its list are built; the rest is a design.

## For the owner

**What you will see.** The game opens at night in the brick workshop, your tank inside under two work lamps. The big doors stand open on a dark yard: rain, puddles, a few houses. At first the doorway is behind you. Drag to turn the tank; from its rear you look out past it.

The arrows beside its name swap the tank. JOIN looks for a Battle; if you leave, or cannot join, you are back in the room and read why.

**In steps.** The tank under its lamps. Then walls, doorway, yard and rain. Then the room's own light. Once walls, light and yard look right to you, the room is released. Seats, bench and drums follow.

**Left for later.** Sound; reflections on the workshop floor; moving closer; settings in the room; #491 [Back to the Garage after a Battle, with your hits to inspect](https://github.com/yanwolfe/overmatch/issues/491).

The light will differ from the Blender pictures, so judge it afresh.

## For the builder

[path:line] READ, [M] MEASURED, [D] DERIVED; the rest are decisions. `main` is 69a697341; `@pick` is 15b3e4e7e (#489, landed); `br2` is overmatch-art's `garage/build_room_2.py`; `pbr/` is the vendored `bevy_pbr`; other engine files are v0.20.1.

### The Garage has its own camera

Spawned `OnEnter(Flow::Lobby)` from the game camera's bundle (`camera::window_view`), which takes the player's settings, since `apply_settings` runs only when they change [`src/settings.rs:1727-1732`]; order -1, without `PlayerView`. The game's camera goes dark meanwhile. It leaves with the screen: one kept dark holds the textures of its last frame through every Battle, 134 MB of shadow maps at 4096 [D]. Where it stands is a resource, so the next visit finds it there.

- The environment map keeps the view key: no new tank pipelines [D, `pbr/render/mesh.rs:411-500`].
- `bevy_ui` picks the highest order, even inactive [`ui_node.rs:3459-3477`]; the camera that draws carries `IsDefaultUiCamera`.
- Detail levels follow the game's camera, so the tank carries `SourceDetail` (`src/geometry_lod.rs:134`) and belts stay on rung 0 (`src/track/link_view.rs:608`).

New in `render_policy`: `Channel::Garage` with camera and lamp profiles, solid and shadowless scopes, and `CameraProfile::takes_player_settings` for `settings.rs:1834`. Lights reach only views on their layers [`cluster_assign.rs:491`, `pbr/render/light.rs:1459`].

### Room

`scripts/garage/export.sh` opens `room-2.blend` headless, never saves it, and writes `assets/garage/`: `room.glb`, `light`, `curve`, `yard`, `night` and `rain.ktx2`, `baked.ron`, `cc.txt`.

- A named list: no tank, Tiger fittings or door leaves (0.15% of a picture at most [D]).
- Roof and beams wear the shipped `dark_planks`. `scripts/encode-terrain-ktx2.sh` adds `whitewashed_brick` at 1k, `concrete_floor_damaged_01` at 2k; add their LFS line.
- Handwritten `room.ron`, for exporter and game, holds lamps, exposure, night, rain, stand, hall, view, all labelled.
- The export copies its sources first and works from the copies. `baked.ron` says what they were: the block of `room.ron`, and digests of the packs' colours, of `parts.py` and of the scene, beside those of the files made. The load refuses a mismatch in what ships, a test one in `parts.py`, each naming the command; the scene, in the private repository, is only recorded. It also holds the numbers only a bake can tell.
- The export stops on an uncredited download, a look out of the hall by any way but the doorway, or one through the doorway that misses the yard.

### Yard

From beside the tank the doorway shows from the hall's rear, not from the opening view: at most 11% of the picture past the Tiger [M], 16% past an empty stand [D], nearest ground 10 m off. A metre walked shifts things 5, 15 and 40 m out by 89, 56 and 29 pixels at 1080p [D], so ground is real; houses, 44-52 m out, are painted at 50 m, slipping under 3.

- **Ground:** a fan to 50 m, 9k triangles, dropped onto br2's yard mesh; one texture (`GROUND` in `yard_bake.py`), light baked in, water in alpha. It needs relief: a 10 cm ridge hides 0.6-1.3 m of water [D]. Baked straight down, or slopes bend the rails; its shine as seen from (0.4, 11.9, 1.8), the middle of the places that see the doorway; without a tank, so every kind shares it.
- **Houses 5-7, sky:** one 2048x512 Blender picture on a flat card (`card_x`, `card_z` in `room.ron`), part of the ground's mesh; its alpha says what is sky.
- **Rain, every preset:** one blended doorway quad, its shader crossing four planes: the lintel's drip line and 1.5, 4.5 and 10 m out, one 512x1024 streak tap each. The farther a plane, the wider it draws the streaks, or they fall below a pixel and vanish [M]; the nearer, the fewer it keeps. Each falling tile is shifted sideways at random, or the rain repeats twice a second [D]. Drips are looked up by time since the lintel, not height. A hit below the ground draws nothing. Light: the lamp over the doors by distance, plus the night.
- **Puddles need a reflection,** else they are darker than mud [D]. Cheapest: the ground's shader mirrors and jitters the eye's ray into the night picture, one tap, smeared 0.16 of the card's height and 0.02 of its width through its mips: sharp, a mirrored house is a black hole with a hard edge [M]. Two `Taste`s, set beside the approved picture [M]: the mirrored sky, not the houses, counts 9 times the visible one (br2's own 12.5 [br2:2006] comes out too bright), and houses mirror at two thirds of their height, or the pools by the door go dark. The bake dims each pool's half-wet rim, or a bright line runs round it [M].
- **Engine:** two draws, two unlit `Material`s like `src/vfx/trail.rs:133`, times `view.exposure`. Ground and card use `AlphaMode::Mask(0.0)`, never discarding: drawn after walls and tank [`main_opaque_pass_3d_node.rs:86-94`].
- **Bake source only:** br2's yard mesh (232k triangles), mud, rails, boards, both outside lamps (the approved view shows none). Nothing but br2 and CC0 packs.

### Light

- **Live, with shadows:** both work lamps [br2:1442-1443], cones cut to 120°. Only their bounce is baked; other lamps and the doorway's night are baked whole. The hall lamp, baked too, also lights the tank alone, live, without shadows and at a fifth: without it the roof is all but black from above [M], and at its full light brighter than the sides [M].
- **The doorway gets no live lamp:** in the opening view it adds 6% to the hull front, 26% to the near track's, at most 4% elsewhere on the tank [M].
- **Exposure** is `exposure_ev100` in `assets/garage/room.ron`, with its sum: br2 takes 180 lumens a watt, times 1.6 [br2:1384]; Blender's exporter 683 [`exp/lights.py:173`].
- **Colour:** the picture is balanced to 4,000 K [br2:2092], the game to daylight. Lamps start near 4,100 K; the night's grey (.23,.23,.26) becomes (.14,.25,.47) [D]. The pictures went through Blender's AgX. Bevy's `Tonemapping::AgX` is another curve, 6 steps of 255 off on the average [M], so `curve.ktx2` puts Blender's into its table: 0.3 off [M].
- **The night indoors:** br2's renderer lets the sky in through the walls. With every lamp out it still gives 70 % of the far wall's blue and two thirds of the panes' [M]. The bake lets none in but by the doorway, so `night.indoors` adds an even share to every wall and floor, and `glow.pane` lights the panes. The roof's underside and the tank get none: in br2 they owe it 2 to 9 % of their blue [M].
- **Bounce on the tank:** `EnvironmentMapLight::hemispherical_gradient` [`probe.rs:150`]; lightmapped walls ignore its diffuse part [`pbr/render/pbr_functions.wesl:695-735`].
- **Stains go into vertex colours:** a lightmap adds only indirect light.
- **Under the hull:** a soft dark patch, sized from the running gear.

Holds (unsourced: chosen here):

- Ceiling for a frame on LOW, 1080p, M4: 7.6 ms; 4.7 ms a CPU thread; both DERIVED from the target, LOW itself is not timed yet [`preset-tiers-research.md:63-65`]. Yard and rain 0.2 ms of it at worst, rain half of that [M in a browser].
- Room 60k triangles, 40 draws; yard 10k, 2. Live shadowed lamps 2 [`spot_light.rs:61-63`], each at the player's Shadow resolution, 1024 to 4096.
- GPU textures 50 MB [D 44, yard 3.5]; files 50 MB [D 47]. Start-up +1 s; longest swap frame 50 ms.

### View and tank

- The eye turns about a point of the tank, up to 15 m off, inside the hall or out of it (`view` and `eye` in `assets/garage/room.ron`); a wall it is past, a slope of the roof it is over, and the tie beams once it is over them, are not drawn. It opens near br2's Seat, 4° off [D].
- The tank is a root with `Kind`, `looks.view(kind)` and the Garage scope, never `Tank`, at its `hull_rest_y` (`src/track/rig_geom.rs:85`). A swap respawns; looks exist by then [`src/warm_up.rs:263-266`]. It stands by the middle of its length, muzzle to stern: by its hull's origin a long gun would come into the eye while the room behind it stands empty. The load refuses, by name, one larger than the stand has room for.
- Paint: drop the `Tank` filter at `src/tank_surface.rs:781`. Proxies: `src/tank/view.rs:69-71` becomes one function, two callers; shadow proxies hide too.
- Belts: `wrap::step` once over `FlatRest` (`src/track/wrap.rs:145`, `src/track/contact/envelope.rs:60`), then `spawn_belt`; `sprocket_angle` seats the sprocket.

### Screen and flow

A bottom strip: `<` name `>`, its notice, status, JOIN or CANCEL; the region list docks right. The lobby's `scrim_srgba` and centred card go. Room, lamps and tank are `FlowScoped(Flow::Lobby)`; files join `PresentationLoads`, meshes and yard materials the warm-up.

### Commits

0. **overmatch-art:** save `textures/`, `models/`, `doors/`, `outside/` (the yard's sums), git-ignored today.
1. **Your tank under two lamps:** camera, channel, stand, swap, strip, concrete floor. *Proof:* pictures of every kind; timed; no late pipeline; Battle pictures unchanged. Tests: exactly one camera active in every `Flow`; every kind fits the stand, belts on the floor.
2. **Walls and open doorway:** walls, roof, panes, yard, rain. The yard's bake tries the exporter; lamp changes are reruns. *Proof:* both rear corners beside `doors/walk-open.png`; timed at (-3.2,11.2,2.4) with and without yard.
3. **The room's light:** lightmap, stains, patch. *Proof:* a grey board under one lamp matches, baked and live; a changed lamp is refused; timed. Once walls, light and yard look right to the owner, **the room is released**; #490 closes.
4. **Furniture:** seats, bench, drums. *Proof:* the holds.
5. **Direct servers:** a player connects on JOIN, a scripted client at once. It replaces `install_direct_connect_screen` (@pick `src/net/client.rs:1055`). *Proof:* both paths over UDP.

Pictures: hidden client on hosted Mac, `OVERMATCH_API` pointing nowhere. Timing: `SPIKE_FRAME_COST`, hosted build, the M4 when free. Over budget, one lamp loses its shadow, then props go.

### Traps

A warm-up rig falls only when the game's camera draws it, so without a link the client stays on the loading screen while one stands: after a sample-count change in a match, and in the Lobby once settings open there [`src/overlay.rs:262-264`]. Links outlive a Battle [@pick `src/net/server.rs:232-234`]: its end reaches the Garage only with #491.

### Lost

Borrowing the game's camera: too much to hand back. Screen-space reflections: deferred only [`pbr/ssr/mod.rs:59`]. Mirror camera: draws the yard twice. Hall lamp in place of a work lamp: cannot light the tank's flank. Probe, fog: unmissed.
