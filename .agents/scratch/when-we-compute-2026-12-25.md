# When we compute what (2026-12-25)

Read-only research at `309a52f93` (0.7.0-alpha.26). Everything here is a video game's rendering and
game state; "damage camera" is the game's x-ray view (X), "round" a projectile in its damage model.

**The rule.** A result that depends only on our own files is computed at **build**; on this machine
or a setting, **while loading** and again when the setting changes; on this match, **while the match
loads**; on what players do, **live**, inside a budget.

**Labels.** MEASURED names its source. DERIVED is arithmetic on measured stamps. INFERRED is read from
code and not seen in a run. UNKNOWN has no evidence. "Drive" is the owner's drive of alpha.26 on an
Apple M4 (10 cores, macOS 27.2): `tmp/orchestrator/drive26/client.log` and `mtl.log` (Metal compiler).

## 1. What the drive shows

| Stretch | Time | Source |
|---|---|---|
| First log line to Lobby | 2.77 s | DERIVED from stamps |
| of it: height decode, shadow bake, prints, terrain LOD, constructions, one after another | 1.26 s | DERIVED |
| Metal compiles from launch to match entry | 0 | MEASURED, system log |
| Metal compile at match entry (19:42:21.218) | 171 + 31 = 202 ms, one shader and one function | MEASURED |
| First X | 1.08 s, of it about 1.01 s in Metal's compiler | MEASURED; the split is DERIVED |

- **Zero compiles at startup is the owner's machine, not the game.** macOS keeps compiled shaders per
  application between launches, and this Mac has held them since June. A new player's first launch
  compiles everything. Its total is UNKNOWN. The one record is a comment in `src/net/client.rs:502-503`:
  a cold cache was "observed to stall >10 s compiling pipelines after connect, lose keepalive and
  reconnect repeatedly".
- **On a Mac every new pipeline stops the frame.** `create_pipeline_task` has two versions
  (`bevy_render-0.20.1/src/render_resource/pipeline_cache.rs:1058-1091`). On macOS it blocks inside the
  render frame. On Windows and Linux it runs on a background pool, and the object is not drawn until
  it is ready. So a missed warm-up is a freeze on a Mac and a missing object on a PC.

## 2. Inventory

Costs are the drive's unless named. "Older logs" are `.agents/scratch/battle-verify/` (2026-11-03) and
`.agents/scratch/stack-upgrade-baseline/` (2026-11-15), both other builds.

### Client and server startup

| What | Where | Depends on | Today | Should be | Cost |
|---|---|---|---|---|---|
| Height grid: 4096² PNG to 1025² | `src/terrain_grid.rs:563`, `:642`, `:716` | our files | Startup, client and server | build | DERIVED 145 ms client, 121 ms server (older log) |
| Terrain shadow field | `src/terrain_shadow.rs:341`, `:121` | grid and `sun.ron` | Startup, client, **all cores** | build | MEASURED 386 ms on 10 cores |
| Terrain LOD meshes | `src/terrain_lod.rs:212` | grid | Startup, client | stay (section 7) | MEASURED 84 ms |
| Terrain tangents | `src/terrain_lod.rs:666` | grid | Startup, client, **all cores** | nowhere: closed form | MEASURED 437 ms; 3.19 s on one thread (code comment) |
| Ground masks | `src/ground_field.rs:188` | our files | Startup, both | stay | MEASURED 10.1 ms |
| Overlap check of every placement | `src/scatter.rs:227`, `src/scatter/clearance.rs:101` | our files | Startup, both | build (CI already runs a stricter one) | UNKNOWN, inside the next row |
| Constructions: siting, a hull per element **per instance**, merged meshes | `src/scatter.rs:220`, `src/construction.rs:312` | our files | Startup, both, and every Battle | hulls once per kind | DERIVED at most 185 ms for 717 |
| Sky cubemaps, on the CPU | `src/sky.rs:449`, `:498` | our files | first battlefield view | build, or keep | UNKNOWN |
| Sky filter, on the GPU | `src/sky.rs:425` | our files | once, done 0.4 s after Lobby | see change 2 | UNKNOWN; its late arrival matters more |
| Hull mark textures | `src/vfx/hull_marks.rs:165` | constants | Startup | stay | MEASURED 15.0 ms |
| Track print stores | `src/track_prints.rs:285` | constants | Startup | stay | DERIVED 8 ms |
| Tank file check: hashes the 67 MB view model | `src/geometry_lod.rs:190` | our files, on this disk | Startup, client | stay | UNKNOWN |
| Tank geometry for armour and hulls | `src/bake.rs`, colliders cached on first use `:184` | our files | Startup, both; the proof that the armour's shells are closed at the asset door | stay | MEASURED 76 ms (T-34-85) and 100 ms (Tiger) on a hosted two-core machine, 46 ms of each the trimeshes |
| LOD chains bound to the tank | `src/geometry_lod.rs:293` | our files | when the model loads | stay | DERIVED under 1 ms |
| Second full read of the map for its digest | `src/net/compatibility.rs:71`, `src/map.rs:616` | our files | first use, at startup | stay | DERIVED at most 17 ms |
| Range tables per round | `src/firecontrol.rs:57` | our files | first tank spawn | stay | UNKNOWN |
| Fonts and sound headers checked | `src/ui_font.rs:74`, `src/sfx/mod.rs:82` | our files | PreStartup | stay | UNKNOWN; decoding runs during playback |
| About 50 `LazyLock` values, mostly authored RON tables | e.g. `src/rounds.rs:679`, `src/substances.rs:1230` | our files | first read | stay | UNKNOWN each, small text files |

Server total, first log line to ready: DERIVED 0.54 s (older log). Nothing there needs moving for its own sake.

### Joining and during a match

| What | Where | Depends on | Today | Should be | Cost |
|---|---|---|---|---|---|
| **The whole construction set, built again** | `src/net/world_reset.rs:61`, `src/world.rs:43` | our files, until something breaks | the first Battle after connecting, and every later one | keep the untouched startup world on the first | DERIVED at most 236 ms (logged twice: 02.811 and 20.939) |
| Shoe stamp for prints | `src/track_prints.rs:402-433` | the tank | first tank shown | stay | MEASURED 0.4 ms |
| Tank surface materials | `src/kind/look.rs`, `make_looks` | our files | when the model loads | stay | not measured |
| Belts, shadow ribbons | `src/track/belt_draw.rs:681`, `src/track/view.rs:662` | the tanks present | first tank of a kind | match load | pipelines only, section 3 |
| Break meshes, hole tables, trails, print stamps | `src/construction/view.rs`, `src/vfx/trail.rs`, `src/track_prints.rs` | what players do | live | live | not measured here |
| Pipelines | section 3 | our shaders, this GPU, MSAA | 5 s rig, then first use | loading, and on the setting | MEASURED 202 ms and 1.08 s |

There is one map, so "this match" adds almost nothing today: nearly all of the above is our own files.

## 3. Pipelines still built on first use

The fix in review (`66f84006f`, #462) covers the damage camera's four views. The other lane's list, checked:

| Candidate | Verdict |
|---|---|
| Tank surface layouts, `src/tank_surface.rs:896`, `:903` | **Uncovered.** The model has 7 combinations of vertex layout, sidedness and normal map (MEASURED from the glb). No tank is drawn before a match. |
| LOD rungs, `src/geometry_lod.rs:460` | **Uncovered only where a rung's layout differs from its source's.** The bands are abrupt (`src/geometry_lod/certificate.rs:282`), so a band adds no key of its own. |
| Track belt with shadow, `src/track/belt_draw.rs:743` | **Uncovered**, main and shadow pass. The player camera draws no prepass (`src/scene_depth.rs`), so there is no third one. |
| Track shadow ribbon, `src/track/view.rs:691` | **Uncovered**, shadow pass only. |
| Plain placed blocks, `src/scatter.rs:312` | Not reached: the shipped map places none (MEASURED, "0 graybox"). |
| A round's shadow pass, `src/ballistics/view.rs:147` | **Uncovered.** The rig strips shadows from the round's model (`tag_prewarm_meshes`); a live round casts. |
| Gunner sight glass, `src/sight/reticle.rs:509` | **Uncovered.** Spawned hidden, so first drawn when the sight opens. |
| Render-scale upscale, `src/render_scale.rs:254` | **Uncovered**, and it blocks on every platform (`block_on_render_pipeline`). Only below 100 % scale. |
| MSAA change, `src/settings.rs:1802` | **Uncovered.** Every 3D pipeline has the sample count in its key; the rig is gone by then. |

What the list missed:

1. **The 202 ms at match entry** (MEASURED). Unidentified: the log names no shader. The tank surface
   and the belt are the candidates, being first drawn there; the belt's vertex shader also changed in
   alpha.26, so a cache filled by an earlier release could not hold it. The check in section 6 would have named it.
2. **Everything drawn before the sky filter finishes is compiled twice on a cold machine** (INFERRED).
   The environment map is a bit in every view's key (`bevy_pbr` `render/mesh.rs:437`), and it arrives
   0.4 s after the Lobby (MEASURED).
3. **Turning shadows on after launching with them off** (INFERRED): the shadow-pass pipelines were
   never needed, so the rig never built them.

## 4. The end of warm-up

**Today:** a rig 400 m under the map lives 5 s of game time, counted once the six construction maps
have loaded (`src/vfx/prewarm.rs:28`, `expire_prewarm`; `src/vfx/mod.rs:129`). Nothing checks that
anything compiled.

**The lobby can be left before it ends.** The screen depends on the link and the tank's assets
(`src/flow.rs:58`), and the connection starts as soon as those assets load (`src/net/client.rs:817`).
In the drive Join was pressed 3.1 s after the Lobby appeared, before the 5 s could have passed.

**What Bevy offers:** `PipelineCache::waiting_pipelines()` (`pipeline_cache.rs:242`) and `pipelines()`
(`:237`), each with descriptor and state. Two traps:

- An empty waiting set is also true before the specimens' materials are ready to ask for a pipeline.
  Pipelines asked for this frame are invisible until `process_queue` (`:863`).
- A pipeline whose shader is broken leaves the set as an error (`:911-934`), which Bevy logs.

So warm-up has ended when the specimens' assets are loaded with their dependencies, the sky light is
filtered, and for a few frames nothing waits and the pipeline count has not moved. The render world can
report this the way `src/sky.rs:386` already reports its finished filter.

## 5. Shader translation at build, and keeping compiled pipelines

**Translation at build: not on this version without changing Bevy.**

- Bevy takes WGSL, WESL or SPIR-V only (`bevy_shader-0.20.1/src/shader.rs:223-230`; precompiled maps are
  a TODO there). It composes per shader and set of defs at run time, then hands wgpu WGSL text to parse
  again (`pipeline_cache.rs:133-165`).
- wgpu can take finished Metal, DXIL, HLSL and SPIR-V (`wgpu-types-30.0.2/src/features.rs:1360`;
  `wgpu-core-30.0.2/src/device/resource.rs:2501`) and load a precompiled Metal library
  (`wgpu-hal-30.0.2/src/metal/library_from_metallib.rs:27`). Bevy forwards only SPIR-V, behind a feature
  (`bevy_render-0.20.1/src/renderer/render_device.rs:66`).
- wgpu's own note says not to expect bindings to work except on SPIR-V (`wgpu-types-30.0.2/src/shader.rs:124`). Our materials are mostly bindings.
- It would need a build step listing every shader and def set per platform, plus a Bevy patch to pick one.
- What it could save, for the X view on this Mac: Metal's source step was DERIVED 697 of 1078 ms. Our own
  part (compose, parse, write Metal) was at most DERIVED 68 ms.

**Keeping compiled pipelines between launches:**

| Platform | Today |
|---|---|
| Metal | macOS does it for us (MEASURED: a per-application cache on disk, no startup compiles). wgpu's cache is a stub (`wgpu-hal-30.0.2/src/metal/device.rs:1908`). |
| Vulkan | wgpu supports it (`features.rs:1172`, `vulkan/device.rs:2454`), but Bevy passes `cache: None` (`pipeline_cache.rs:647`, `:709`, `:847`), so it needs a Bevy patch. |
| DX12 | Stub in wgpu (`dx12/device.rs:2269`). Whether the driver keeps its own is UNKNOWN here. |

## 6. Recommendation

In order.

1. **Name every late pipeline, then complete the warm-up list.** The check is below. Add to the existing
   rig: one tank view dressed by the code that dresses a match's tank (surface, rungs, belts, ribbon),
   the round's model with its shadow, the sight's glass, and the upscale when the scale is under 100 %.
   Spawn the rig again when MSAA changes or shadows are turned on.
   *Player:* no 0.2 s freeze entering a match, none on first opening the sight or after a graphics change.
2. **End warm-up when the work is done, and connect only then.** Replace the 5 s timer with the condition
   in section 4, and add it to the gate at `src/net/client.rs:817`, which already holds the "LOADING…"
   screen. Give the views their environment map from the first frame (a black one until the filter
   finishes), so nothing is compiled twice. To check in the lane: how long a matchmade seat is held, and
   that a hidden or headless client still reports an end.
   *Player:* on a first launch the wait is on the loading screen, not a freeze or a lost connection in the
   match. This is the largest gain, and the owner's Mac cannot show it.
3. **Write terrain tangents directly.** Texture coordinates are world X and Z, so a tangent is +X laid onto
   the surface: one line per vertex. Deletes the threads and `TangentStartupError`. Confirm the sign once
   against Bevy's convention. *Player:* about 0.4 s off every launch here, more with fewer cores.
4. **Bake the terrain shadow** with a tool beside `tools/src/bin/bake-constructions.rs`, into the map's
   `derived/` folder, refused on load if the grid or sun it names differs. The file is DERIVED 8.4 MB raw.
   *Player:* about 0.4 s off every launch here, more with fewer cores. One question first: on this map only
   7 of about a million nodes are in shadow (MEASURED, drive log), so ask whether the field earns its place.
5. **Keep the untouched world on the first Battle, and one hull per element kind.** The startup world is
   thrown away and rebuilt identically on joining. *Player:* up to 0.24 s less on the joining screen. The
   shared hulls also cut the server's work at every Battle.

Next in line: the 1025² height grid baked by the tool from change 4. It takes DERIVED 145 ms off the client
and about 120 ms off the server, and replaces a 10.9 MB file with DERIVED 4.2 MB. It comes later because
the map digest folds the PNG, so both sides change together.

**The one check.** In `src/vfx/prewarm.rs`, a render-world system after `process_queue`. Once warm-up has
ended it remembers how many pipelines exist, and logs an `error!` for each one added after that: label,
shader path and defs, all in the descriptor from `PipelineCache::pipelines()`. It needs no list to
maintain, runs in every build, and costs a length comparison a frame. It does not stop play: a missed
specimen is a hitch, not a broken state.

## 7. Not worth moving

| What | Why |
|---|---|
| Terrain LOD meshes | 84 ms to make, about 200 MB to ship (DERIVED in the module's comment). |
| Hull marks, masks, print stores, shoe stamp, second map read | 15, 10, 8, 0.4 and at most 17 ms. Each would add a file that can go stale. |
| Shader translation at build | Needs a Bevy patch and a build list per platform. On a Mac the OS already keeps the result after the first launch. |
| A wgpu pipeline cache | Vulkan only, and a Bevy patch. Reconsider if a PC shows long warm-ups on every launch. |
| Range tables and RON tables | First read falls at startup or spawn, and no log shows a cost. |
| Break meshes, trails, prints | They depend on what players do. They belong live, under the frame budget. |

## 8. Not known

- A cold first launch, in seconds, on any platform. No log holds one; the Mac's system log reached back only to 2026-12-25.
- Which pipeline cost the 202 ms at match entry.
- A 1.0 s gap at 12:43:01.9 UTC in the drive with no shader compile. The window changed size 1.4 s later;
  the cause is not established.
- Anything on Windows or Linux: every time here is from a Mac.
