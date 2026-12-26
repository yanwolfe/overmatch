# Contact: the darkness where things meet (2026-12-26)

A video game's looks, game state only. Paper: nothing was built in the game. It follows [what makes it look good](what-makes-it-look-good-2026-12-26.md).

## For the owner

**What you get.** Dark gaps between the wheels, under the fenders, behind the boxes and under the turret's overhang, and a dark patch on the ground that stays with every tank on slopes, in ruts and down to its belly.

**How.** The tank build works out, once, how open to the sky each spot around the tank is, and ships that as a small file. A wheel or shoe takes the darkness of the place it is in, so a spinning wheel does not carry its shade round. The ground needs no file: a tank is one box to it.

**What to expect.** Contact dims light from the sky and leaves the sun alone. In today's low sun the sky gives about 11 % of the light on open ground (READ, `src/sky.rs`), so contact shows on shaded sides and inside the tank's own shadow, and hardly at all in sunlight. On the page's grey noon it did more (2.5 to 2.9 against 1.6 to 1.8, MEASURED there). Judge it together with the brighter sky that note puts first.

**You judge first:** the ground patch alone, on tanks already in the game.

## The choice

MEASURED on the shipped T-34-85: rays in 96 directions against its real shape, turret forward (a throwaway script, not kept). *Error* is the mean difference in open share, where 0 is closed and 1 is open.

| Way | Error, hull / turret | Why it wins or loses |
|---|---|---|
| A number per corner, corners as built | .118 / .073 | 86 % of the hull's visible surface lies on triangles over 20 cm long. Drawn, it made false dark streaks on the nose and rear plate |
| The same, triangles cut finer (the page) | .023 / .017 | 212,000 triangles for hull, turret and gun; the whole shipped tank has 93,000. The server's model is a byte copy of the drawn one (READ, `build.py`), so it would grow too |
| A small texture, 2 to 3 cm a texel | .016 to .022 (hull) | Sharpest and smallest: about 0.35 MB plus 0.8 MB of coordinates (DERIVED). Needs every part unwrapped in Blender. Ten wheels share one mesh and get one average (error .055); so do parts that several years share |
| **A small 3D grid around the tank, 5 cm cells** | **.070 / .082** | **Touches no mesh.** At 4 cm (.056 / .070) I could hardly tell my rough drawings from the rays; I did not draw 5 cm |
| Bevy's `ScreenSpaceAmbientOcclusion` | not tried | Requires `DepthPrepass`, `NormalPrepass` and `Msaa::Off` (READ, vendored `ssao/mod.rs`). We dropped the prepass and use MSAA. Sees only what is on screen |
| `ContactShadows`; `ClusteredDecal` | not tried | The first requires `DepthPrepass` and dims lamps and sun, not the sky. The second is disabled on macOS and paints the base colour, so it dims the sun too (READ, vendored source) |
| Boxes and capsules only | ground: .047 | Right for the ground. A tank's gaps would take dozens of shapes |

**Recommendation: the 3D grid for the tank, one box for the ground.** Each cell holds four numbers: how much is open, and towards which side. A pixel asks with its own normal: `open = a + b·normal`.

## What each part uses

1. **The standing tank.** Two blocks: one fixed to the hull, one to the sheet's turret node. A tank without a turret has one.
   - *Hull block:* hull, wheels, arms and belt at rest, and the turret averaged over eight headings. *Turret block:* turret, hatches as modelled, gun level, and the hull averaged the same way.
   - Every pixel looks up where it is **now** in its block, through the tank's live position. Errors: turret turned 90° .078 on the hull and .106 on the turret; wheels .074, one lifted 8 cm .071; shoes .048 (MEASURED).
   - *Ignored:* which way the turret points (up to .07 on the deck, MEASURED), the shadow of a raised gun, gaps narrower than a cell. The barrel beyond the block counts as open, and so does its bore.
2. **A missing part or year.** The build makes one grid per year from the parts that year has, so a lid 1944 lacks leaves no shade. A turret thrown off takes its block along, but the deck keeps the turret's average shade (.14 too dark on average, MEASURED). A lost wheel or belt also leaves its shade.
3. **The ground.** One box per tank: belts' outer edges, belly height and hull length, all read from data the game has. The terrain shader works out exactly how much sky that box hides, in the hull's live frame, at the point the rut sank to. MEASURED error: .047 at rest, .042 with 25 cm more clearance, .051 with 12 cm less.
   - It slopes and drives with the tank, fades as the tank leaves the ground, and closes when the belly touches.
   - Thirty tanks: a coarse map grid says which tanks are near, so open ground pays one read. A thrown turret gets no patch.
4. **Everything else waits.** *Houses first:* ground at the foot of a long wall loses half its sky (DERIVED), and the same box law can take standing walls, rewritten when one falls. That needs a count of boxes per map square. Rooms are lit as if roofless; a coarse grid per house, remade when it breaks, is the likely answer. Fences, trees, grass and rubble get nothing, and a tank does not darken a wall beside it.
5. **Dust and rain** ask the same grid with "straight up", or with the rain's slant, instead of the normal. Against true open sky overhead the error is .12, correlation .88 (MEASURED): enough for "sheltered or not", not for a sharp dry edge.
   - *Separate:* distance to the belt (mud), edges and seams in millimetres (wear; a 5 cm cell cannot hold them), how long it has rained, and the fine grain in the paint's own texture. Dirt in corners is a colour and must not add shade again.
6. **Where it acts.** On `diffuse_occlusion` and `specular_occlusion`, which Bevy applies to sky light, mirror images and ambient light, never to direct light (READ, `pbr_functions.wesl:741-755`). The mirror part uses the formula Bevy has for its own effect (`pbr_fragment.wesl:545`). Light bouncing between surfaces of one colour gives `open / (1 − colour × (1 − open))`, so no strength slider.
   - *Darkest side:* today's darkest 2 % is .023 to .057 (MEASURED in that note). The hull's average open share is .50 (MEASURED), so its shaded side falls to about half, and the gaps to .002 to .006, the garage pictures' level (DERIVED). If that is too dark, raise `sky_intensity_cd_m2`; do not add a floor.
7. **Price on LOW.** Per tank and year: 1.67 MB in memory, 0.75 MB in the download (MEASURED; 4 cm is about twice the memory). A painted flat pixel goes from 3 texture reads (READ) to 4, plus one table row. No new pass or draw. Upload about 16 KB a frame (DERIVED). Time: 0.05 to 0.2 ms on a GTX 1650 (GUESS).
   - *The one measurement:* GPU time of the main opaque pass on LOW, thirty tanks near (`OVERMATCH_PROBE_TANKS=30`), old and new build in turn A/B/B/A, before step 2 lands. Line: 0.2 ms at p50 on the M4 (CHOICE); no GTX 1650 figure exists.

## For the builder

- **Table of tanks,** one shared `ShaderBuffer` of fixed size, written after transforms settle, as the belt table is (`src/track/belt_draw.rs`). Per tank: hull and turret `block_from_world`, and the box. Behind it, the map grid with a bit per tank. Sized at match load.
- **`MeshTag`** today names a rest row. It becomes tank slot plus row, also on parts with their own look. Slot 0 means "no table entry, all open", for staged tanks.
- **`contact.wesl`,** imported like `terrain_shadow.wesl`: `open_share(place, normal)` for tanks, `ground_share(place)` for ground. Readers: tank surface, belt, terrain, and hull marks, which would otherwise glow in dark gaps. The Garage floor (#490) calls `ground_share`.
- **Reading a cell:** step off the surface by half a cell times `|nx|+|ny|+|nz|`, or thin plates leak. The build fills closed cells from their open neighbours. The existing sampler repeats, so clamp by hand and call everything outside open.
- **Build:** a stage in `build.py` after the view glb, plain Python with fixed directions, no Blender. The trial took under a minute for one tank (MEASURED). In the bake a ray that meets the ground counts as open as that spot of ground is; the trial left the ground out.
- **File:** `<id>.<year>.open.ktx2`, 3D, `Rgba8Unorm`, one level, zstd. Bevy's loader makes a 3D image from it (READ, `ktx2.rs:279`).

### Order

1. **Ground patch:** table, box law, terrain shader. No asset changes. Before and after clips: a slope, a rut, belly on rubble, thirty tanks.
2. **The grid** for both tanks: bake, certificate, tank surface with wheels, together with the sky's brightness. The owner compares 5 with 4 cm once.
3. **Belt and hull marks,** in the same release as 2, or the belt looks lit inside a dark gap.
4. **Dust and rain** read it when the surface layers are built. 5. **Wall feet,** then rooms.

**Replaced:** the baked shade in the planned unwrap (`tank-surfaces.md` §7), which now has only wear to justify it; the page's extra factors for height, undersides and seams. No drawn feature is deleted, and no switch is kept.

**Refused before play:** the certificate gains the grid's hash and a digest of what it was made from: the view glb, each year's parts, the moving nodes. The client already checks the view glb's hash at startup and panics, naming the file; the grid joins that check, so a missing file, a mixed set or a sheet edited without a rebuild stops there. `build.py verify` bakes again and compares within a rounding step. This amends ADR-0035's four fields.

## Open questions

1. **Brighter sky before or with step 2?** With it: contact alone makes shaded sides darker, and either one judged alone misleads.
2. **5 or 4 cm?** 5, unless the owner sees the difference in step 2.
3. **The dark deck of a tank without its turret?** Leave it; it may pass for soot. If it bothers, bake a second hull block (1.35 MB).
4. **The page's thin dark lines at seams?** Leave them to the dirt layer.
5. **Weakest point:** all errors come from one tank in a rough trial, and nobody has seen this in the game's own light.
