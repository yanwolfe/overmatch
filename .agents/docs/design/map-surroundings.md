# The map's surroundings: sky, haze, outland and boundary (design, 2026-11-06, revision 2)

Subject: what the player sees above and beyond the playable map, and the static bound at its edge.
The work covers view data, map data and one static collider. Where it touches rounds, bursts or
debris, the subject is the game's damage model, and the text uses the approved terms (AGENTS.md).

This file owns the design narrative; module docs point here and do not retell it.
The inventory records the starting implementation; lane acceptance and §3.7 track delivery.

Settled before this design, and not reopened here (brief, owner comment on #200, owner 2026-11-06):
- the sky is the procedural analytic sky (S1), drawn;
- the sky is as bright as the light it casts: one number, `sky_intensity_cd_m2`;
- clouds and the sun disk are baked into that sky (S5a), and the sun stands still all match;
- Bevy's `Atmosphere` is out;
- the boundary today is an invisible wall at the map's edge; most of a map's edge later becomes a
  natural border (river, embankment, rising ground);
- for the playtest, rounds that leave the play area fly through the drawn outland; the follow-up is
  #280 "Rounds fired past the map edge end on the drawn land beyond it";
- the workaround rule: chase the root first, but a root fix that adds compute or is invalid loses
  to the simplest honest patch, and that patch is kept as the only path.

New terms, added to `.agents/GLOSSARY.md` by the lane that introduces each:
- **Play area** (W1a): the region bodies may occupy, a polygon in XZ between a floor and a ceiling.
- **Boundary** (W1a): the play area's side bound, as data and as the static wall built from it.
- **Outland** (L3b): the view-only land drawn beyond the terrain's edge.

---

## 1. Inventory: the map asset pipeline today

Classes:
- **B**: best practice, and the precedent new pieces follow.
- **P**: provisional bootstrapping. The row names what replaces it.
- **U**: unclear. The row says what is unclear.

Where code and prose disagree, the code wins, and the row says so.

### 1.1 Files in `assets/maps/kalinovo/`

The game loads `assets/maps/hreblyn/`, which `scripts/map/build_map.py` writes from a tracked drawing,
`scripts/map/hreblyn.toml`. These rows survey the folder it replaces, which the game can no longer
load: a map needs a `surface.ron` with its ground's texture arrays, and a `skies.ron` with a file for each
sky it lists, and this one has none of them.

| File | Producer | Read by | Class | Evidence |
|---|---|---|---|---|
| `level.json` | Houdini export, format `overmatch_bevy_level` v1, hand-edited since. The Houdini scene is not in the repo. | `map::parse` (`src/map.rs:558-623`); the content digest (`map.rs:485-504`); the server pack (`.github/actions/build-server/action.yml:114-115`) | **P**: the source is off-repo and edits land on the exported product. Replaced by #221's pipeline with tracked source. The provisional marks are already in the data: `"placeholder": true` on `house_proxy` and `church_proxy`, `spawn_points_note: "ASSUMED…"`. | 710 instances. MEASURED: `fir_a_0201` stands at x = 749.9 m, 0.09 m from the edge; 26 instances stand within 10 m. Houses are ≥ 117.9 m from the edge, spawn points ≥ 30 m. `church_proxy` has 0 instances. |
| `terrain_height.png` | the same off-repo export | `terrain_grid::decode_height_grid` reads the bytes itself and decodes them (`grid_from_png`); the digest reads them again (`map.rs:493`) | Product **B** (LFS, `.gitattributes:20`); source **P**, as above. | Decoded once and downsampled once to 1025² (`terrain_grid.rs:90`). |
| `terrain_masks.png` | `scripts/map/extract_masks.py`, from a TIFF kept off-repo (`extract_masks.py:6-8`, `:39`) | `ground_field` for sim ground types (`GroundField::load_painted`); the view's mask image, built from that decode (`world::ground_mask_image`) | Product **B**. Script **P**: its source is off-repo, replaced by #221. **U**: the server reads the masks but the digest does not fold them (`map.rs:485-504`); W1a folds them (R1). | The script refuses misalignment at full resolution before writing (`extract_masks.py:17-20`). |
| `prototypes.ron` | hand-authored, game-owned | `map::parse` (`map.rs:562-584`), `check_prototype` (`:524`), the digest | **B** | Every id the placement uses or the author declares must resolve, or `map::parse` panics (`map.rs:571-584`). |
| `derived/map_ui.png` | a python/PIL recipe that is not in the repo | `net::spawn_map`, a client plugin; excluded from the server pack (`action.yml:114-115`); pushed-asset list (`scripts/hooks/test_pushed_assets.sh:382`) | **P**: untracked generator. Replaced by a startup derivation from `HeightGrid` (R3a), a pure 1024² downshift, which deletes the recipe and the LFS product. No lane here does it. | `derived/` is "what WE generate from the authored data" (`map.rs:59-62`, `:86-89`). |

### 1.2 What the map places, and its sources

| Item | Producer | Read by | Class | Evidence |
|---|---|---|---|---|
| `tools/constructions/{fir_1.pieces,house_1.building,hall_1.building,wall_*.building}.ron`, and the form of a grown tree, `<id>.tree.ron` | hand-authored, tracked; a prop's is written by its script, `scripts/prop/{poles,fences,well,firewood,furniture,straw,wagon}.py`; a tree is grown by scripts in the repository overmatch-art, at the commit its head names. Beside either, `<id>.drawn.glb`: the shapes it is drawn in | `bake-constructions` (`tools/src/bin/bake-constructions.rs`) | **B** | A stage reads `tools/`, writes `assets/`, in canonical bytes, and its tests bake twice (`tools/src/lib.rs:3-6`). |
| `assets/constructions/<id>/<id>.construction.ron` | `bake-constructions` | `ConstructionLibrary::load`; the digest (`map.rs:500-501`) | **B**. Header: "Written by the construction bake … Do not edit." | The bake writes only what the game's gate admits (`bake-constructions.rs:4`). |
| `assets/constructions/<id>/<id>.dressing.ron` | `bake-constructions` for a grown tree, with its construction; for a prop, the script that writes its solids, which CI runs again and compares; the fir's is plain data | the construction view | **B**: tracked inputs, reproducible output, and a header that names its producer. | |
| `assets/constructions/<id>/<id>.view.glb` | `bake-constructions`, from `<id>.drawn.glb`: the same shapes, with the parts that break with their solid cut along its chunks | the construction view (`src/construction/drawn.rs`, the format) | **B**: one that holds a cut is refused on load where its sources changed since. One whose parts all go whole holds none and states no sources: the bake's tests, which make every file again and compare, are what finds it stale. | |
| `scripts/prop/parts/<name>.glb`, the shapes of a thing too fine for a script to draw | modelled in overmatch-art, whose scripts write them | the props' scripts (`scripts/prop/drawn.py`, `modelled`), into `<id>.drawn.glb` | **B** | One file for every prop that shows the thing. |
| `assets/constructions/sheets/<name>/` (`<name>_{diff,nor_gl}.ktx2`), the pictures made for props | `scripts/encode-terrain-ktx2.sh <name>_sheet`, from pictures kept in overmatch-art | the visual of that name in `assets/materials/visuals.ron` (`src/construction_surface/sheets.rs`) | **B** | `cc.txt` names each source. |
| `assets/trees/<kind>/` (`bark_*.ktx2`, `twigs.ktx2`, a `.ron` beside each) | `scripts/encode-terrain-ktx2.sh` and `scripts/visuals/twig_picture.py`, from pictures kept in overmatch-art | a kind's own material (`src/construction_surface.rs`, `OwnSurface`) | **B** | `cc.txt` names each source. |

### 1.3 Code

| Module | Role | Class | Evidence and notes |
|---|---|---|---|
| `src/map.rs` | parses and checks the manifest, the library and the constructions; computes the digest | **B**, except the digest's separate second load (**U**, below) | `MAP_ID` is a const (`:47`): one map ships at early access (PRODUCT.md), and no selection framework exists. The root vs `derived/` split is stated at `:59-62` and `:81-89`. `SpawnPoints::checked` refuses at the load edge, naming file and field (`:126-142`). `#[serde(default)]` on the author's prototype block (`:262`) is a named legitimate absence ("An export may omit the block"), read for keys only. **U**: `load` resolves constructions after `parse` returns (`:441-447`), and `content_digest` repeats parse and resolve on its own (`:485-504`). A cross-file check placed in `parse` could not see footprints, and the digest's load could skip a check `load` runs. W1a gives both one sequence (§3.6). **U**: `dir: path.parent().unwrap_or_else(…)` (`:608`) is a fallback in form and unreachable for a joined path; lens ratchet. |
| `src/terrain_grid.rs` | the one height decode, the heightfield collider, mesh tiles | **B** | `ForceFlatWorld` is a fixture world only. A spawn outside the span is a bug and panics (`spawn_surface_height`). Collider with `FIX_INTERNAL_EDGES` (`heightfield_collider`). Edge nodes: `node_world_coord`; normals: full-grid central differences, one-sided at the map's edges (`surface_normal_at`); UVs: world XZ over the base pack's authored metres (`NodeVertices::push`), read from the map's `surface.ron`. |
| `src/terrain_lod.rs` | the startup LOD ladder | **B**: ONE-SURFACE, generated at Startup from the grid, so "no baked product can go stale" (`:11-15`). NO SKIRTS: full-density borders at every tile and level pairing (`:20-24`). Every rung's vertices, tangents included, are written per grid node by `terrain_grid::NodeVertices`. | |
| `src/terrain_shadow.rs` | the baked sun shadow field, startup; every lit battlefield material binds it and multiplies its receiver law (`assets/shaders/terrain_shadow.wesl`) into bevy's `directional_shadow_factor` | **B**. The sun's radius is shared data (`assets/world/sun.ron`); `MIN_PENUMBRA_M` is a `Resolution` | Outside the field a receiver reads lit; inside it the field applies at every distance while the sun casts shadows, and not at all with shadows off (upstream `pbr_functions.wesl`, the shadow-receiver block). Bevy's factor is one scalar for every shadow-casting directional light, so a world that binds the field holds at most one, the sun, asserted every frame (`the_sun_is_the_only_shadow_caster`; `upstream/bevy-directional-shadow-factor-per-light.md`). |
| `src/terrain_blend.rs` | the ground material | **B**. Its packs, their authored metres and grounds, and the blend's tastes are admitted data (the map's `surface.ron`, read through `src/terrain_surface.rs` by the blend, the mesh UVs, the ground field and the ground-type table); only `SKIP_WEIGHT`, a `Resolution`, stays in code | `prints_world` has no sampler of its own; it is read through the mask's clamping sampler (`TerrainBlend::prints_world`). §3.3 depends on this. |
| `src/ground_field.rs` | decodes the masks into ground types for the sim, reading the file itself (`GroundField::load_painted`) | **B** | |
| `src/scatter.rs` | places instances on every composition; both peers derive them, nothing is replicated (`:1-24`) | **B**. Graybox `Block`s are placeholders (`"placeholder": true`). | Statics are `[Terrain]` (`:318`). |
| `src/world.rs`, `src/world/look.rs` | sun, analytic sky, environment light, environment spawn | sky law **B**; sky data home **P** (moved by V0) | Sky data is `include_str!` of `assets/world/lighting.ron` : global, not per map. The sky's radiance (`sky::Dome::radiance`) is baked to 128² `Rgba8Unorm` and filtered once (`sky::light_battlefield_views`). **A bug**: the bake evaluates radiance at cubemap coordinates, but Bevy samples every cubemap at (x, y, −z) of the world direction (`bevy_core_pipeline-0.19.1/src/skybox/skybox.wgsl:78-79`; vendored `light_probe/environment_map.wgsl`, `compute_cubemap_sample_dir`). Today's fill glow therefore sits mirrored across the XY plane: the sun is at azimuth +45° and the glow at −45° (DERIVED). L1a fixes it (`sky::world_direction`). **U**: the sun's `DirectionalLight` spawns on every composition, the server included, and `world::plugin` parses the lighting file on the server. That is view data on the server; V0 moves it. |
| `assets/world/lighting.ron` | 12 `Taste` rows | **P**: moves per map (V0) | Its parse admits `sky_intensity_cd_m2 = 0` (refused since L1a) and zero colour channels, which the new derivations divide by (§3.2, §3.4). |
| `src/net/spawn_map.rs` | the map a player picks a spawn on; where a tank fits is the server's to say (`PlayArea::holds`, §3.6) | **B** | |
| `assets/ballistics/physical_laws.ron:12` | `floor_m: -100`, `StandIn("Finite play boundary until maps author vertical play bounds…")` | **P**, replacement named; W2 retires it into the play area | Read at `src/ballistics.rs:2495`. |
| `src/aim.rs` | aim distance | **U**: the doc at `:41-42` claims the "same `Terrain \| Armor` mask the live shell marches against", but the march meets only `Armor`-member colliders plus the height grid (`ballistics.rs:747-757`, `:784-789`). Code wins: the aim ray stops on `Terrain`-only colliders that rounds pass through. A1 fixes it. | |
| `tools/` | offline Rust stages ("the map compiler", `tools/src/construction.rs:1`) | **B**: never shipped; nothing in the game depends on it (`tools/Cargo.toml:1-4`) | |
| `.github/actions/build-server/action.yml:44-127` | the server's asset allowlist, stated positively: maps' json/png/ron minus `derived/` | **B** | `find … -not -path 'assets/maps/*/derived/*'` (`:114-115`) |
| `.gitattributes:17-22`, `scripts/hooks/test_pushed_assets.sh:340`, `:382`, `DEPLOY.md:20-45` | LFS rules, pushed-asset binding, packaging prose | **B** | |

---

## 2. The precedent: rules a map asset follows

Only rules the pieces below exercise.

**R1. A file's folder says who reads it.**

| Folder | Holds | Digest | Server pack |
|---|---|---|---|
| `assets/maps/<id>/` | authored data both binaries read: manifest, library, heightmap, masks, `boundary.ron`, `surface.ron`, `skies.ron`, and where water stands in a pond and how high (`ponds.ron`), which the client draws and the server keeps new tanks out of | folded | packed |
| `assets/maps/<id>/view/` (new) | authored data only the client reads: a file for each sky in `sky/`, `outland.ron` | not folded | excluded by one `-not -path 'assets/maps/*/view/*'` line, plus a line in the allowlist comment |
| `assets/maps/<id>/derived/` | products we generate for the client: `map_ui.png`, the way of the furrows and how churned the roads and yards are (`worked.png`), where last year's straw stands and how light the grass and the bare slopes are (`terrain_straw.png`), how many tufts and how tall that picture stands for (`straw.ron`), where wheels have run on the roads (`ways.ron`), how much of the map each ground covers (`grounds.ron`), the ground's texture arrays (`ground_{diff,nor_gl,arm}.ktx2`) and the packs they are cut from (`ground_packs.txt`) | not folded | excluded (today) |

- A look edit then moves neither the protocol id nor the server.
- Changing who reads a file means moving it between folders.
- `map.rs` states the three folders once, beside `DERIVED_DIR` (`:59-62`).
- What belongs to no map lives once in shared data, never copied per map: §3.4's solar radius, and the
  look laid over every map's ground and that of its ponds (`assets/terrain/ground_look.ron` and
  `ponds.ron`; no server reads the first, and of the second one takes only how deep a pond may be).

**R2. Source and product.**
- A generated file starts with a header naming its generator and source, and says not to edit it
  (the construction and dressing headers).
- Its source is tracked (ADR-0036). A product whose source is off-repo is P (Kalinovo's heightmap
  and masks).

**R3. Generators.** Best practice is defined by what a generator does, not where it lives:
- tracked inputs;
- reproducible output (canonical bytes, or a re-export compared byte for byte);
- a product header;
- admission of the product by the game's own load gate.

Where each kind lives follows from its toolchain:
- (a) **In the game, at Startup**, when the product is a pure, cheap function of shipped data. It
  writes nothing to disk (`terrain_lod.rs:11-15`, `terrain_shadow`).
- (b) **Offline**, when it is expensive, needs authoring tools, or certifies. Rust stages go in
  `tools/` (`bake-constructions`); Blender pipelines go in `scripts/` (`scripts/tank/build.py`).
- (c) **Provisional**: an untracked or uncertified one-off (`extract_masks.py`, whose source is
  off-repo; the `map_ui.png` recipe). Each names its replacement.

**R4. Provisional is marked in one form per layer.**
- Data: `StandIn("<the missing law or fact>; replaced by <what>")` (`src/provenance.rs`), or the
  author's `"placeholder": true`.
- Code: a `PROVISIONAL:` paragraph in the module doc, naming the replacement and its issue.
- Docs: §3.7's ledger.
- Best practice carries no mark.

**R5. Every authored number in a new file carries its job label.** Code holds only `Resolution`
numbers, each with its reason.
- Every derived quantity a law divides by, or narrows into a texture format, is refused before
  play when its inputs make it non-finite or out of range, naming the rows that made it (§3.2,
  §3.3, §3.4).

**R6. One admitted snapshot per map.**
- `map::load` is the only sequence, and it runs in this order:
  1. read every root file once;
  2. parse;
  3. resolve the constructions;
  4. check across files (play area against spawn points and placements);
  5. compute the digest from the bytes it read;
  6. publish.
- `content_digest(root)` is `load(root).digest`, so the digest's caller (`src/net/protocol.rs:75`)
  gets the same checks.
- Mutation witnesses: editing `boundary.ron` or `terrain_masks.png` changes the digest.
- The height and mask decoders still read their files a second time
  (`terrain_grid::decode_height_grid`, `GroundField::load_painted`). That double read is
  pre-existing and stays: moving those bytes into the snapshot edits `terrain_grid.rs` and pulls
  backlog row destruction-09 into a lane with no hour left for it. Recorded as the R6 remainder.

**R7. Sim and view.**
- Sim state is built at spawn from root data (ADR-0014).
- A view product never feeds the sim.
- The server composition (`SimPlugin` without a client root, `src/lib.rs:648-700`) opens nothing
  under `view/` or `derived/`. The CI server artifact smoke runs from the allowlisted assets, so it
  is the exclusion witness.

---

## 3. Design per piece

### 3.1 Sky (V0, V1, L1a, L1b)

**Data and owner.**
- `assets/maps/<id>/skies.ron` lists the map's skies by name, in turn order, and its head keeps the recipe a
  sky is set by. Each is a file, `view/sky/<name>.ron`: sun, sky, haze, exposure, contrast, how wet the
  ground is and how much old snow is left. No code knows a sky by name.
- `src/sky.rs` owns how a sky looks, for the roots that draw. The sun's `DirectionalLight` spawns under the
  window guard, as the terrain mesh does (`world::spawn_environment`). The server reads the names alone.

**Each match its own (#544).** Looks only: no rule of a Battle reads its sky.
- The pick is a turn in the list (`sky::listed::SkyTurn`), a field of the replicated `BattleState`, which every
  client already builds its world for, a late joiner too. A server draws its first Battle's by lot and each
  next Battle takes the next. The list is in the content digest, so a turn means one sky to both sides.
- A client builds its world under the first listed, before any link, and comes to its Battle's by
  `world::relight`. A task beside the frames works out what is slow: the terrain shadow field, the two cube
  maps and the ponds with their pictures. One frame lays them with the sun, the haze, the ground's weather and the
  effects' palettes. The results start the task for the next Battle, and the loading screen of a joining
  player waits for it. A client too slow to be done when the results end begins that Battle under the last
  one's sky, and its light changes in the fight.
- The task runs on the threads Bevy keeps for work that outlasts a frame, a quarter of the cores and four at
  most, so a fight's frames keep the rest. Rejected: every core, which is done sooner and takes the frames'.
- A view keeps the old sky's light until the new one's is filtered, and a contrast of exactly 1 is refused:
  either would ask for pipelines the warm-up did not draw.
- An offline run stands under the first listed unless its capture plan names another (`scene.sky`), so its
  pictures compare.
- Rejected: a new world for each sky, which spends the loading a rematch skips; a message that carries the
  pick, which a late joiner would need sent again; a lot for every Battle, which can fall on one sky twice
  running.

**Orientation (L1a).** Each bake evaluates `Dome::radiance` at the world direction its texel is
sampled for: `(c.x, c.y, −c.z)` of the cube direction `c`, the inverse of Bevy's sampling flip
(§1.3).
- Test (invariant: the reflected and drawn glow lies where the directional light comes from;
  relied on by every lit surface and by L2b's seam law): for two fixture sun bearings that are
  asymmetric about both axes, the bake, sampled the way Bevy samples, peaks on the sun's world
  azimuth.
- Face-size and Cube-view tests cannot catch this.

**Law.** One radiance function, two bakes: `Dome::radiance(dir, Bake)`, where
`enum Bake { Light, Drawn }`; L1a added `Bake` with `Light`, and L1b adds `Drawn`, its first user.

| | `Light` (filtered into the environment light) | `Drawn` (`Skybox`) |
|---|---|---|
| Face size | 128², as today (`sky::Bake::face_px`) | 512². `Resolution`: 0.18° per texel. The optic's 24.6° field over about 1080 px is 0.023°/px, about 7.7× texel magnification (DERIVED); the gradient and the haze-faded clouds stay smooth at that. |
| Format | `Rgba16Float` (L1a). The generator's copy pass converts formats (vendored `light_probe/generate.rs`) and builds its own `D2Array` views (`:605-608`, `:781-787`). | `Rgba16Float`, with a `TextureViewDimension::Cube` view descriptor (`bevy_image-0.20.1/src/image.rs`) |
| Sun disk | absent: the `DirectionalLight` carries the sun's light. A disk here would add the sun's illuminance twice (DERIVED: disk radiance × disk solid angle = illuminance). | present (§3.4) |
| Below the horizon | what level land sends up, even all over: the mean albedo of the map's ground as the weather leaves it (`terrain_blend::mean`), times the sun's and the sky's light on level ground, over pi (`sky::Admitted::sent_up`) | the horizon value of the same azimuth: infinitely distant ground under haze, Koschmieder's limit, which the fog converges to (§3.2) |
| GPU memory (DERIVED) | 0.8 MB | 12.6 MB (512²·6·8 B) |

**Drawn (L1b).**
- `Skybox { image: Some(image), brightness: sky_intensity_cd_m2, rotation: Quat::IDENTITY }`
  (`bevy_light-0.20.1/src/probe.rs`, exported as `bevy::light::Skybox`).
- It goes on every view whose `CameraProfile::draws_battlefield()` holds
  (`src/render_policy.rs`): the battlefield and the kill cam lesson; and, as the environment light
  does, on a view with no profile (the armour sandbox's) when the view clears its own target. A
  view that does not clear composites over a lower one, which a skybox would paint over.
  `sky::draw_sky` attaches it beside `sky::light_battlefield_views`, through their one predicate.
- The pen cam inset keeps its own clear colour (`src/damage_cam/pen_cam/stage.rs:286`).

**Brightness.** One number, `sky_intensity_cd_m2`: the `Skybox` brightness and the environment
intensity (`sky::light_battlefield_views`).
- Bevy scales the skybox by the view's exposure (`skybox/mod.rs:63-80`).
- It follows from the light a real sky gives level ground at the light's hour: `skies.ron` states the
  formula.
- `Sky::level_ground_light` is what sun and sky together give level ground. Lifted soil is drawn by it.

**Exposure and contrast.** `exposure_ev100` and `contrast` in the same file: every colour on the map is
chosen through them, so every battlefield view carries both (`sky::expose_battlefield_views`), and a
view with a stage of its own (the Garage, the pen cam) keeps its own. The curve is one for the
battlefield and the Garage, Blender's AgX (`src/curve.rs`).

**Startup cost (ESTIMATE).** About 1.6 M radiance evaluations for the drawn bake, tens of ms before
clouds. L4b splits it per face over `ComputeTaskPool` if it measures above one frame.

**Failures.**
- `skies.ron` absent, empty or with a name twice: refused before play on both sides. A listed sky absent or
  malformed: refused before play by the client, whichever the match picks. Each names the file, the field and
  the fix.
- `sky_intensity_cd_m2 = 0`: now refused (R5). A sky that casts and shows nothing divides §3.4's
  disk ratio by zero.
- A cubemap without a Cube view: Bevy skips the skybox with only a `warn_once`
  (`skybox/mod.rs:262-281`). Ruled out by the constructor and pinned by a test.
- A face size that is not a power of two: the generator panics (`generate.rs:1033-1040`). The
  existing `the_source_cubemap_matches_what_the_filter_requires` test covers the light bake;
  L1b extends that contract to both bakes.

**Sim/view.** View only; nothing is replicated.

**Class.** B.

**Culling.** Battlefield views inherit `far = 1000` m (`bevy_camera-0.20.1/src/projection.rs`),
but view culling never tests the far plane:
- `check_visibility` calls `intersects_sphere(…, false)` and `intersects_obb(…, true, false)`
  (`visibility/mod.rs:831-837`);
- `intersects_sphere` stops at the near plane when `intersect_far` is false (`primitives.rs:254-262`);
- `intersects_obb` skips the far half-space (`primitives.rs:271-289`);
- MEASURED in the plan's frame 7: terrain 2.1 km away draws.

No culling reach is added for the outland or distant life. L3b and L5b capture witnesses confirm it
on the shipped composition.

### 3.2 Haze (L2a plain fog, L2b shared lobe, L2c VFX)

**Law.** Koschmieder extinction (L2a).
- `DistanceFog { …, falloff: FogFalloff::from_visibility(V) }` (vendored `fog.rs:55-75`,
  `:312-317`).
- β = −ln(0.05)/V = 2.996/V (`:436`, `:463`). The fragment mixes toward the fog colour by
  `1 − e^(−βd)` (`render/fog.wgsl:41-50`).
- Haze reaches 90 % at 0.77·V (DERIVED).

**Fog colour.** `haze_linear × sky_intensity_cd_m2 × exposure`.
- The exposure is the sky file's (§3.1), as the views that carry the fog are drawn at it.
- Bevy does not scale the fog's base colour by exposure (`render/fog.rs:70-110`), so the fog system
  multiplies once.

**Toward the sun: one unshadowed scattering law for sky and fog (L2b).**
- The sky's glow moves from azimuth-only (`sky::Dome::radiance`) onto a 3-D forward lobe,
  `max(dot(dir, toward_sun), 0)^glow_exponent`, keeping its `(1 − t)` fade above the horizon.
- The fog uses the same lobe through `directional_light_color`, set per channel to
  `(glow − haze) × glow_strength × sky_intensity / (sun_linear × sun_illuminance)` (DERIVED).
  Bevy's lobe multiplies `light.color`, which is premultiplied by illuminance
  (`render/light.rs:1731-1733`), and the exposure (`pbr_functions.wgsl:912-917`).
- **Unshadowed.** Bevy multiplies the fog's lobe by the receiver's shadow
  (`pbr_functions.wgsl:919-925`). That costs a filtered cascade sample, and possibly a blend into
  the next cascade, per fogged fragment (`render/shadows.wgsl:238-263`). It
  also makes the fog differ from the unshadowed sky in exactly the fragments the shared law claims
  equal.
  - A receiver's shadow is no statement about the kilometres of air in front of it, so the shadowed
    form is not the more honest law either.
  - L2b requires a patch to `apply_fog` in
    `vendor/bevy_pbr-0.20.1-overmatch/src/render/pbr_functions.wesl`: Bevy 0.20.1 still multiplies
    scattering by the receiver's shadow. This planned patch removes compute; it is not present
    in the current fork inventory.
- Without the lobe, the horizon toward the sun is brighter than the fog under it wherever a sky's glow
  is brighter than its haze.
- Witnesses:
  - a CPU test pins the shared coefficients (invariant: the fog's horizon colour equals the drawn
    sky's horizon radiance at three azimuths; relied on by the outland's rim and the clouds);
  - the shader is exercised by L3b's capture of the outland rim against the sky at three azimuths,
    pixel values reported MEASURED and judged by eye (visual-parity doctrine: pixels point, they do
    not gate).
- What the haze (L2a) and its lobe (L2b) each cost is reported, MEASURED on the M4.

**Visibility V.**
- One row in each sky's file:
  `visibility_m: (8000.0, Taste("haze: meteorological visibility; playtest fork haze-visibility"))`.
- It is the same for every preset, because fog may not vary by preset (#159).
- V also sets the outland's reach (§3.3), the clump band (§3.5) and the cloud fade (§3.4).

The outland reaches 1.25·V: 10 km at the default, 8 km (DERIVED). Every sightline in the map keeps contrast
above the 5 % threshold at any V above 2.12 km, the map's diagonal. The haze softens distance and never
hides a tank: no abstract spotting (PRODUCT.md).

**The playtest fork.** `.agents/scratch/playtest-forks/haze-visibility.md` holds the default, the
alternatives with the contrast each leaves by distance, and what settles them.

**VFX (L2c).** The billboard and trail fragments apply no fog
(`assets/shaders/vfx_billboard.wgsl:51-52`, `vfx_trail.wgsl:38-39`). L2c applies the same factor
from the view's fog uniform in both.

**Failures.** Refused before play (R5), each naming its rows:
- V not finite, or ≤ 0;
- glow darker than haze in any channel (that makes negative in-scatter);
- any `sun_srgb` channel at 0 (the lobe divides by it);
- a derived `directional_light_color` that is not finite.

**Sim/view.** View only. Haze is the only law of visibility over distance, and it is the same for
every player.

**Class.** B, with the default under a playtest fork.

**Capture.** L2a: frames 1, 3, 4 and 7. L2b: frame 6, toward the sun, checked in the optic. L2c: a
tracer at range in the optic.

### 3.3 Outland ground (L3a topology, L3b spawn, L3c colour)

**Shape (L3a, a pure function of the grid, the width and `outland.ron`).**
- **Reach.** A square annulus around the terrain square, out to 1.25·V beyond the edge.
  - DERIVED: the residual land contrast there is e^(−3.745) = 2.4 %, half the visibility threshold.
  - The ratio is a `Resolution` in code with that reason. The drawn sky below the horizon is the
    same limit (§3.1), so the rim leaves no line.
- **Rows.** Closed square loops.
  - Loop 0 is the grid's own edge nodes: exact samples at `node_world_coord`.
  - Spacing grows geometrically from the grid's 1.465 m cell (`Resolution` ratio, about 1.1;
    `const` assert > 1).
  - The count along each side halves each time the spacing has doubled. At each 2:1 transition, the
    fine loop's odd vertices take the height interpolated on the coarse edge, so no T-junction opens.
  - ESTIMATE ≤ 50 k vertices at 15 km.
- **Sectors.** The mesh is cut into sectors, each with its own `Aabb`, cut along loop indices. Every
  boundary vertex appears in both adjacent sectors with identical attributes. Each loop's corner is
  one vertex. No `VisibilityRange`: its slots leak (`terrain_lod.rs:26-30`).
- **Height (P).** Odd reflection about each edge, `h(e + d) = 2·h(e) − h(e − d)`, separable at the
  corners, blended toward the edge's mean height by a smoothstep over `fade_m`. Data:
  `view/outland.ron`, `fade_m: (…, StandIn("outland height: odd-reflection fade; replaced by the authored outland (#221)"))`.
  - Odd reflection keeps the outward slope continuous, and the smoothstep's zero slope at the seam
    keeps it so.
  - So the grid's one-sided edge normal (`terrain_grid::surface_normal_at`) equals the outland's own
    central difference at the seam by construction: `(2h₀ − 2h₋₁)/(2s) = (h₀ − h₋₁)/s`.
  - An even mirror would fold the slope into a crease one cell out.
- **Seam attributes.** Loop 0 copies the grid's normals (`surface_normal_at`), bit for bit, so f32
  rounding cannot open a shading line. UVs follow the grid's law, world XZ over the base pack's authored
  metres (`terrain_grid::NodeVertices::push`), so they are continuous by construction.
- **Tangents.** The outland's follow the grid's law (`terrain_grid::surface_tangent`): the way U grows
  along the surface, from the vertex normal alone. Loop 0 copies the grid's normals, so the seam's
  tangents are equal bit for bit too.
- **Tests** (invariant: the seam is crack-free and attribute-continuous; relied on by every view
  past the edge):
  - loop 0 equals the edge samples and normals bit for bit;
  - every transition's odd vertex lies on its coarse edge;
  - every sector boundary vertex matches across sectors.
  - The provisional shape itself is judged by eye, not pinned.
- **Best practice for the next map.** The authored terrain covers the play area plus a margin, and
  the play area is a polygon inside it. Rounds then meet the near outland as height grid, and only
  the far outland is view. The margin is the map author's call (#221).

**Spawn (L3b).**
- Spawned in `spawn_environment`'s windowed branch beside `terrain_lod::spawn` (`world::spawn_environment`),
  so the server builds none. The owner is `src/outland.rs`.
- Drawn with the terrain's own material handle (no new material yet).
- A new `VisualScope::OUTLAND`, `BattlefieldWorld` plus `ReceiveOnly`.
  - Same values as `BAKED_CASTER` (`render_policy.rs:243-246`), a different reason; the precedent is
    `LightProfile`'s two names over one mask (`render_policy.rs:362-371`).
  - It casts no shadow and receives cascade shadows near the edge. Beyond the cascades it reads lit,
    and the haze covers that beyond about 0.5·V. Accepted.
- A new `CasterClass::Outland` (`render_cost.rs:163-167`), ablate key `outland`.

**Colour (L3c).** A second `TerrainMaterial` asset, cloned from the terrain's in `outland.rs`:
- `masks` is a second image from `world::ground_mask_image` whose sampler mirrors
  (`ImageAddressMode::MirrorRepeat`, `bevy_image-0.20.1/src/image.rs`). C0 at the seam is
  all colour needs.
- `prints_world` and `prints_near` are empty images. Through the shared clamping sampler
  (`TerrainBlend::prints_world`), the map's prints would otherwise mirror outward.
- Per-pixel cost is bounded by the terrain's.
- No edit to `terrain_blend.rs`, so backlog rows destruction-05 and destruction-08 stay out of this
  lane.

**No collider.** The outland is view (ADR-0014, ADR-0037). Rounds past the edge pass through it
(settled; #280).

**Failures.** Refused before play: `fade_m` not finite or ≤ 0, naming `outland.ron`.

**Class.** The mesh, seam and sectors are B. The odd-reflection height and the mirrored colour are P.

**Capture.**
- L3b: frame 5, outside the east edge looking back (no floating slab); frames 1, 3 and 7; and the
  rim against the sky at three azimuths, for §3.2's shader witness.
- L3c: frame 4, the optic at the edge: no colour seam, no clamp streaks.

### 3.4 Clouds and sun disk (L4a disk, L4b clouds)

Both are baked by `Dome::radiance` and stay static, since the sun stands still all match.

**Sun disk (L4a).** `Drawn` bake only.
- Angular radius: the one shared row, `assets/world/sun.ron` (embedded, `sky::sun_angular_radius_rad`),
  per R1's universal-fact rule, which the baked terrain shadow's penumbra already reads. The drawn
  disk reads the same owner.
- Radiance = `sun_illuminance_lux` / disk solid angle (DERIVED) × `sun_disk_gain`, a
  `Taste("sky: sun disk brightness under bloom")` in the sky's file. The taste scales the physical
  quantity rather than replacing it.
- At 512² the disk is about 3 texels across: soft, judged by eye.

**Clouds (L4b).**
- One cumulus layer in a sky's file:
  - `cloud_base_m: Taste("sky: cloud layer altitude")`;
  - `cloud_cover: Taste("sky: share of the sky clouded")`;
  - `cloud_seed: Taste("sky: cloud pattern")`.
- Lit by §3.2's lobe. Faded toward the horizon by Koschmieder over the slant path `h / sin(elevation)`,
  DERIVED from V with no second number.
- Clouds are sky, so they enter both bakes; L4b judges the fill change on hull shading.
- If the measured bake time exceeds a frame, L4b parallelizes the bake per face.

**Failures.** Refused before play (R5):
- the disk's ratio to `sky_intensity_cd_m2` not finite or above the f16 maximum (65504), naming both
  rows;
- `cloud_cover` outside 0..1;
- `cloud_base_m` not finite or ≤ 0.

**Class.** B.

**Capture.** L4a: frame 6, the disk with bloom. L4b: frame 6, lit rims toward the sun; frame 1; a
hull close-up; bake time MEASURED.

### 3.5 Distant life (L5a data, L5b draw)

**Form.**
- Instanced low-poly 3-D clumps on the outland. They are 3-D because the optic shows parallax at
  2 km (plan §4 H3).
- One mesh and one fog-enabled `StandardMaterial` per kind (`fog_enabled` defaults to true, vendored
  `pbr_material.rs:928`), so each kind instances automatically.
- Scope `OUTLAND`, `CasterClass::Outland`.

**Bindings are data (L5a).** `view/outland.ron` lists kinds. Each kind names a construction id
(Kalinovo's file names `fir_1` and `house_1`), a clump shape (`Spire` or `Roof`), a count and a
seed.
- The loader resolves each id through the map's `ConstructionLibrary` and takes size from its bounds
  (`construction::footprint`, `src/construction.rs:320`).
- An unresolved id is refused before play, naming the file, the kind and the library.
- No asset name appears in generation logic.

**Placement (P).** A seeded scatter over the band from the edge to 0.5·V; beyond that a clump is
over 78 % fogged (DERIVED). Each clump is projected onto §3.3's height function.
- Labels: `StandIn("outland life: seeded placement; replaced by authored placement with the map (#221)")`.
- The replacement uses `level.json`'s instance record shape (`map.rs:213-252`), so one placement
  format serves both.

**Failures.** Refused before play: a band outside 0..1.25·V or empty, a negative count, an
unresolved id.

**Class.** The form and the bindings are B; the placement is P.

**Capture (L5b).** Frame 4, the optic on the hill: a tree line at 2–5 km, hazed. This is also the
culling witness (§3.1). An optic traverse shows the parallax. Draw count and ms, MEASURED.

### 3.6 Boundary wall (W1a–W1d; the floor law: W2, W3)

**What it is.**
- The play area's side bound: an invisible static solid standing in for the natural border not yet
  built.
- The mechanism stays when art builds the border, because a river stops no tank. What is P is its
  square shape at the terrain's edge.

**Data: `assets/maps/<id>/boundary.ron`** (root, R1: both binaries read it, the digest folds it, the
pack carries it as a root `.ron`):

```ron
// The play area: a closed simple polygon in world XZ metres, counter-clockwise in XZ (positive signed area),
// between a floor and a ceiling.
(
    polygon: ([(-750.0, -750.0), (750.0, -750.0), (750.0, 750.0), (-750.0, 750.0)],
        StandIn("play area: the terrain square's edge; replaced by the natural border the map's art builds (#200)")),
    floor_m: (-100.0, StandIn("play area floor: where simulation ends below the terrain; replaced by authored vertical bounds")),
    ceiling_m: (1000.0, StandIn("wall top: provisional authored bound; replaced by a ceiling informed by logged escapes; launched pieces have no speed ceiling")),
    friction: (0.0, Taste("boundary feel: no grip, so a tank grinding into the wall slides along it and cannot rear up or climb it")),
)
```

`map::load` (R6) turns it into one checked type, `PlayArea`, whose one constructor is the load gate
below. `MapManifest` carries it.

**Shape (W1c).**
- One `Collider::cuboid` per polygon edge, along the edge, from floor to ceiling, extruded outward
  by 20 m (`Resolution`: more than one tick's travel of a body at the edge; DERIVED 100 m/s at 64 Hz is
  1.6 m).
- **Corners.** At a convex vertex the two boxes' inner faces meet on the vertex line, leaving no gap
  on the play side. At a reflex vertex their outward parts overlap.
- **Contact margin** (`world::boundary::CONTACT_MARGIN_M`, 0.5 m, `Resolution`): a `CollisionMargin`
  on each box, so Avian holds bodies that far off its faces; ray queries and the belt meet the face
  itself. Parry 0.27's f32 GJK cannot resolve a near touch on a face this large. At touch it takes
  the rounding residue of the face's far corners for the separating direction, so a manifold runs
  along the face with depths toward its far end; a few tenths of a metre off, it takes the separated
  pair for an intersection, EPA fails and the contact drops. MEASURED, bare query, the hull fixture
  of `world::boundary`'s witness held a separation off a box face, faults (normal more than 26°
  off, deeper than 0.15 m, or no manifold) in 4,000 poses:

  | face half-diagonal | touch | 0.1 m | 0.2 m | 0.3 m | 0.5 m |
  |---|---|---|---|---|---|
  | 131 m (the drive bed) | 182 | 0 | 0 | 0 | 0 |
  | 572 m | | 66 | 2 | 0 | 0 |
  | 930 m (shipped) | 887 | 338 | 91 | 2 | 0 |
  | 1,250 m | | 644 | 339 | 77 | 0 |

  Hulls press into the margin by at most 1.4 cm in the W1d drives (MEASURED). Full-throttle
  head-on drives, 9 arrival phases at 5 places along the wall, counting drives with a fault
  (MEASURED; deepest fault 169 m on the bed, 792 m at shipped size, before the margin):

  | bed half-width | no margin | 0.5 m margin |
  |---|---|---|
  | 128 m (the drive bed) | 40 of 45 drives, 211 of 40,325 pair-ticks | 0 of 45, 0 of 45,112 |
  | 750 m (shipped size, 1 km tall) | 45 of 45, 1,638 of 39,192 | 0 of 45, 0 of 45,091 |

  What the margin leaves at shipped size (MEASURED, the witness's 2,000 hulls): every normal
  within 0.05° of the face's; Parry's unlabelled GJK witness point lands 1 mm to 3.2 cm deeper
  than the hull's overlap on about 1 % of hulls, short of the solid. A face past 1,250 m
  half-diagonal is unmeasured: a larger map needs a fresh sweep, and nothing refuses one yet.
- `RigidBody::Static`, `CollisionLayers::new([Layer::Terrain], LayerMask::ALL)`, like every static
  ground solid (`world::spawn_environment`, `scatter.rs:318`).
- No `FieldSurface`, no `TerrainMap` block, no spawn obstacle, no mesh.
- Spawned at Startup on every composition, beside the heightfield (`world::spawn_environment`).

**No grip (owner decision, a `Taste`).** The wall's `friction` row is 0 and goes on its colliders
as `substances::contact_friction(friction)` (`src/substances.rs:70-77`), which carries the
project's one pair rule. It replaces borrowing the terrain's solver stand-in
(`GroundTypes::terrain_friction`). Zero holds on every path that reads a contact's friction:
- **Avian's combine.**
  - `Friction`'s default rule is `Average` (vendored `avian3d-0.8.0-overmatch/src/dynamics/rigid_body/physics_material.rs`),
    and `Friction::ZERO` is `Average` too (`:164-168`). Under `Average`, zero would hand back half
    the partner's grip.
  - A pair takes the higher-priority rule, `Max > Multiply > Min > GeometricMean > Average`
    (`:7-8`, `combine` at `:204-213`).
  - `PAIR_RULE` is `GeometricMean` (`substances.rs:70-71`). It outranks `Average` and mixes
    `sqrt(μ·0) = 0`.
  - Every friction in the game is `PAIR_RULE` or Avian's `Average` default (`DefaultFriction`,
    `rubble.rs:163-169`); no `Max`, `Multiply` or `Min` exists (grep). So every hull, bump stop,
    debris piece and default collider pairs to zero.
- **The track's own grip law.** `track::world_contact::surface_under` reads
  `grip.pair(pieces.friction(collider))`; `track::forces::GripParams::pair` combines the track's
  substance friction with the collider's through Avian's `combine`. The wall therefore gives zero.
- Zero grip and a vertical face prevent upward belt support.
- Refused before play: `friction` not finite, or < 0.

**Landing response (P).** `Terrain` membership still makes a debris landing read soil compliance
(`debris/crumble.rs:491` → `contact_law.rs:47-51`, `Contactor::ground`). That is routing, not a
stated fact. The replacement is material selection through a generic contact interface, where every
collider names its material in data. That would also fix graybox Blocks of brick being read as soil.
It is tracked by #304, outside the wall lanes.

**Why a polygon of edge boxes.** "May become irregular later" and "Commit to one path" have one
answer: one representation and one constructor. The square is a four-vertex polygon, not a mode.
Rejected:
- four boxes from the terrain square: a second path the irregular border would replace;
- `Collider::polyline` or a trimesh: the belt admits only boxes and convex polyhedra
  (`track::world_contact::admission::refuse_unsupported`), and a surface with no thickness can
  tunnel;
- raising the heightmap at the edge: it changes the sim terrain, cannot be invisible, and is art's
  to do.

Rejected for the margin's job:
- a half-space per edge: Parry meets one without GJK (MEASURED 0 faults at touch), but the belt
  reads finite faces and a support map and admits none, a reflex vertex's half-space would cut the
  play area, and its unbounded AABB pairs it with every body;
- coplanar boxes small enough for GJK at touch: the fault follows the face's half-diagonal, so a
  4 × 1,100 m face fails like a 1,500 × 4 m one (MEASURED), which leaves about 10⁵ boxes per
  shipped side and a seam for sliding hulls to catch every few metres;
- a rounded box: the margin's standoff in a shape the belt does not admit;
- checking GJK's direction in the vendored Avian (`park/manifold-repro`): it fixes every large solid,
  but its changed normals move other bodies into an EPA fault at exact touch.

**What it stops.** Every row follows from an existing rule, with no case of its own.

| Body | Meets it | Why |
|---|---|---|
| hull proxies, bump stops | yes | `[Vehicle]`, filter `ALL` (`src/tank/spawn.rs:938`, `src/track/bump_stop.rs:162`) |
| belt support | admitted as an ordinary solid | `track::world_contact::admission::solid` admits any non-sensor collider that is Vehicle-compatible. The solid-admission contract requires no category-specific registration (#198). |
| track side slices | no | their filter omits `Terrain` (`track::bump_stop::side_plate_layers`) |
| debris pieces | yes | `piece_layers` includes `Terrain` (`src/construction/breakage.rs:2688-2699`) |
| a burst's push rays (game's damage model) | yes, as a static surface | `SURFACES` includes `Terrain` (`breakage.rs:1293-1301`) |
| orbit camera | yes | `ground_distance` casts against `Terrain` (`world::ground_distance`) |
| aim ray | no, after A1 | A1 gives aim the march's first-surface query |
| rounds | no | the march meets `Armor` colliders and the height grid (`ballistics.rs:747-757`, `:784-789`) |

**The belt's contact uses the wall's face.**
- `track::world_contact::convex::clip_faces` retains actual clipped surface normals;
  `track::world_contact::patch_contact` returns the struck face's pressure centroid and normal.
- The terrain adapter (`track::world_contact::terrain::faces`) uses the same face representation.
- The convex and terrain adapters are on main. W1c adds no wall-specific exclusion.

**Escape and the floor.**
- **Ceiling.** Admitted, not derived: launch speed is impulse over mass with no ceiling
  (`debris/launch.rs:73`).
- **Below the floor, simulation ends.** One law for everything:
  - a round's copy on a client ends below `PlayArea.floor_m` (`ballistics::path::present`, W2);
  - debris pieces retire there (W3), logged with their speed. Construction chunks publish dust
    entries and a carrier retirement tick, so the shared cursor owns their disappearance. Live
    bodies still never exceed the breakable chunks. Logged escapes inform authored vertical bounds
    and containment diagnosis.
  - A tank below the floor is a broken invariant, since the wall holds hulls (W1d's witnesses). It
    panics, naming the tank.
- **A flight ends on the server when nothing solid lies ahead of it** (`MapManifest::solid_bounds`):
  past a side of the terrain square and not heading back, or below the floor and not climbing, with
  no fuze running. The square, not the polygon: a round lands on terrain beyond the play area, and
  one leaving a concave polygon can re-enter across a notch. Nobody is told; the client's copy flies
  on over the outland to its own end, which is where a hit on the drawn outland belongs (#280).

**Load gate.** In `map::load` after the constructions resolve (R6), refusing before play and naming
the file, the field and the fix.

W1a:
1. The polygon has ≥ 3 finite vertices, is simple, is counter-clockwise (positive signed area), and
   every vertex lies inside the terrain square.
2. `floor_m` is below the lowest decodable height and `ceiling_m` above the highest (both from
   `height_decode`, `map.rs:586-597`).

W1b:

3. Every spawn point lies inside the polygon. The server, which knows the line-up, also refuses one that
   leaves no room for its widest tank (`MapManifest::admit_starts`), and puts a player's pick only where
   the polygon holds their tank (`PlayArea::holds`).
4. No placement's footprint (`construction::footprint`, or the Block transform) crosses the polygon;
   the refusal names the instance id. W1b moves Kalinovo's refused instances (`fir_a_0201` first)
   inward in `level.json` by the least distance that clears them, and lists them in its commit.
5. No edge's outward box enters the polygon's interior (a notch narrower than the wall).

**Aim (A1).** The aim ray takes the march's first-surface query: the height grid's exact caster
plus `Armor` colliders. `ground_distance` stays the camera's physical query.
- Without A1, a concave play area would put a visible tank across a notch behind wall that the aim
  ray stops on and the round passes.
- A1 also makes `aim.rs:41-42`'s claim true.

**Sim/view.** Sim state built at spawn from root data on every composition (ADR-0014). Never
replicated: both peers derive it (`scatter.rs:8-11`).

**Class.** The wall, the polygon, the gate and the floor law are B. The square polygon, the
invisibility and the routed landing response are P. The zero grip is an owner
`Taste`, labelled as one.

**Witnesses (W1c, W1d).**
- W1c (server body containment and physical queries):
  - a debris piece thrown outward, flat and spinning, stays inside;
  - `ground_distance` toward the edge stops the ball at the wall's face;
  - a hull resting on a shipped-size face, or pressed into its margin, gets a manifold with the
    face's normal and no point inside the solid;
  - these witnesses read Avian's configured contact tolerance, never restate it;
  - no grip (invariant: the owner's zero-grip choice holds on every friction path): the wall's
    friction, read from `boundary.ron`, combined with every shipped substance's contact friction,
    with the track's grip friction through `GripParams::pair`, and with `DefaultFriction`, is zero,
    static and dynamic.
- W1d (server hull containment): overlap past the face Avian holds hulls at (the edge less the
  contact margin) remains within the force-and-arrival bound below throughout the drive; drift
  is observed, not gated.
  - Entries: full throttle head-on, at 30° grinding along the wall, into a convex corner, and
    airborne off a ramp through ordinary track support.
  - The oblique drive gains no height: no rearing, climb or perch, and at least a hull width of
    sliding. The height bound comes from the fixture's fully extended roadwheel shoe geometry.

**Compliant-contact bound (DERIVED).** The production witness reads the live static-contact
coefficients from `ContactSoftnessCoefficients::non_dynamic` and the substep duration `h`.
For mass scale `s`, impulse scale `i` and bias `b`, the spring frequency satisfies
`omega² = s*b/(i*h)` (`SoftnessParameters::compute_coefficients`). The speculative margin
`NarrowPhaseConfig::contact_tolerance` only identifies proximity; it does not bound penetration.

`ContactNormalPart::generate` gives the contact's effective inverse mass as
`1/m + (r × n)ᵀ I⁻¹ (r × n)`. The witness bounds every hull proxy's lever arm by its
COM-relative AABB radius `R`, so `m_min = 1/(1/m + R² ||I⁻¹||_F)` is a conservative lower bound
on effective mass under any rotation. Allowing the entire horizontal push at that softest contact
bounds steady compression by `d_s = F_max/k_min`, where `k_min = m_min*omega²`.
`F_max` is the drive's greatest contact-owned traction capacity plus rolling-force magnitude;
no engine-power estimate or vehicle-specific constant replaces that limit.

For arrival, all pre-contact rigid-body kinetic energy may enter that contact:
`E = (m |v|² + wᵀ I w)/2`, with angular velocity in the inertia tensor's local frame.
Discarding damping and allowing the greatest push throughout compression gives
`k_min*d²/2 <= E + F_max*d`, hence `d_a = d_s + sqrt(d_s² + 2E/k_min)`.
Mass, inertia, geometry, arrival velocity and traction capacity all come from the mounted sim.
The separate numeric allowance is a coordinate-scaled f32 pose/AABB operation budget. The witness
also checks that the arrival bound lies below `SolverConfig::max_overlap_solve_speed / b`
(with the configured length unit), where the bias is uncapped and the spring derivation applies.

The witness checks every drive sample against `d_a` plus that numeric allowance, and that is its
only containment assertion. The driven rig can change contact geometry and excite coupled
suspension and rotational modes; scalar contact softness alone establishes no finite-time settling
deadline for that system, so drift is observed, not gated. The witness reports the held position,
the least overlap of each of four successive later-half windows, and whether the later half comes
back within `d_s` plus the allowance, where the static hold sits (revisitation). Neither is a drift
test. A compliant transient slower than the later half never revisits, though nothing drifts, and a
stable damped oscillation that crosses the static hold early in the later half and rises toward
its next peak climbs window after window while its energy decays: the displacement is not its
envelope. Gating drift needs a settling premise from the coupled mode, a derived decay rate or
deadline for the rig's slowest contact-coupled mode, after which the held position's envelope must
lie within the static hold. The later half's peak is reported as an observation too.

A peak relation (the later peak within the earlier peak plus `d_s` and the allowance) was
rejected: it made the first transient an allowance for every later one. On the oblique drive the
hull's rocking after it aligns with the wall brings a corner in for one tick at a time, one tick
of motion before the refreshed manifold resists it (the `discovery` term above). MEASURED on the
fixture tank, later against earlier peak: gravel 0.65 against 0.56 mm, on turf's
and loess's numbers 1.37 against 0.43 mm, on black earth's 1.46 against 0.31 mm, every trace returning to 0.008 mm between the spikes. A wall
that yields 1 mm/s from the start of the drive, MEASURED on the fixture tank, leaves later-half
floors of 6.4 to 9.3 mm, every window past the static hold and climbing 0.6 to 1.3 mm on the one
before, none revisiting the hold, while `d_a` still holds: the witness reports that yield and
does not refuse it.

**Capture.** W1d: third person at the east edge, the tank held at the wall and the camera pulled in.

### 3.7 Ledger: best practice and provisional

| Piece | Best practice now | Provisional now | Replaced by |
|---|---|---|---|
| Sky data (V0 delivered) | the map's `view/sky/`, admitted at client first use; sun behind the window gate; server pack excludes `view/` | none | none |
| Sky module (V1 delivered) | `src/sky.rs` owns admission, the sun, analytic bake and filter-once light; existing sky witnesses retain their assertions | none | none |
| Sky light bake (L1a delivered) | `Bake`; the light bake evaluated in world orientation (`world_direction`), `Rgba16Float`; `sky_intensity_cd_m2 = 0` refused | none | none |
| Drawn sky (L1b delivered) | `Bake::Drawn`, 512² cube view in world orientation, the horizon value below the horizon; `Skybox` on battlefield views that clear, at `sky_intensity_cd_m2` | none | none |
| Haze | Koschmieder fog; one unshadowed lobe for sky and fog | the 8 km default (playtest fork) | the fork's verdict |
| Outland | stitched, attribute-continuous view mesh to 1.25·V | odd-reflection height; mirrored mask | authored outland, or terrain past the boundary (#221) |
| Clouds, sun disk | baked, static; one shared solar radius | none | none |
| Distant life | instanced clumps bound to constructions in data | seeded placement | authored placement in the instance format (#221) |
| Boundary data (W1a delivered) | `boundary.ron`, checked `PlayArea`, gate checks 1–2; no grip is an owner `Taste` | square polygon; floor and ceiling bounds | the natural border's polygon (#200); authored vertical bounds, informed by logged escapes |
| Boundary admission (W1b delivered) | cross-file gate checks 3–5: spawns, resolved placement footprints and outward edge boxes; startup and compatibility share every refusal; a pick follows the polygon | none | none |
| Boundary wall (W1c delivered) | admitted finite wall dimensions; `PlayArea::wall_boxes` supplies outward edge solids at Startup on every map composition; `Terrain` layer, friction through `substances::contact_friction`; camera, debris and pair-path witnesses | invisible; routed landing response | map art; generic contact materials (#304) |
| Placement Y | finite authored Y is admitted | scatter replaces Y with terrain height because the export is stale | #221: restore the off-repo Houdini source, export truthful world XYZ against the shipped height decode (including moved XZ), then retain authored Y; hand-resampling the product alone would be overwritten on export |
| Boundary driving | production-composition hull witnesses; a force/energy-derived containment check, a reported revisitation and held-position trend, and geometry-derived support reach | none new | none |
| Boundary floor consumers (W2, W3 delivered) | shared admitted floor; ordered authority retirement and shared-cursor records | none new | none |
| Map load (W1a delivered) | one admitted sequence and digest, including boundary and masks (R6); height-decode range must remain finite | the decoders' second read (R6 remainder) | the snapshot carrying the bytes, with destruction-09 |
| Map sources | tracked, reproducible, admitted generators | off-repo Houdini scene and TIFF; `map_ui.png` recipe | #221's pipeline; a startup derivation |

---

## 4. Lanes

**Order.**
- Three chains run in parallel: the sky chain **V0 → V1 → L1a → L1b → L2a → L2b**, the boundary
  chain **W1a → W1b**, and **A1**.
- After the sky chain: **L2c**, **L3b** (with L3a) and **L4a**, then **L3c**, **L4b** and **L5b**.
- **L3a** and **L5a** are pure and start early.
- **W2** and **W3** follow W1a.
- **W1c** waits for W1b and trackworld session 3 on main; **W1d** follows W1c.

**Every lane.**
- Under an hour; commits each green step.
- Builders take no timing runs; the orchestrator prices landed changes on the M4 frame-cost runner.
- Capture lanes re-shoot their assigned frames hidden and muted. The owner judges look by eye.

**Capture plans.** `scripts/capture/surroundings/p1-normal.ron` through
`p7-farplane.ron` are the one home of frames 1–7, and `hull-closeup.ron` of the hull close-up.
Each header records its start pose and a hidden, muted command under the machine lock. Outputs go
to `tmp/capture/sky/`.

**Ratchet.** The backlog rows naming files these lanes edit:
- view-13 (`terrain_shadow.rs`) goes to L4a.
- No lane edits `spawn_map.rs` (net-05, net-09, net-10). L4a edits `terrain_grid.rs` and
  `terrain_blend.rs` and closes destruction-05 and destruction-08 (the surface's data,
  `surface.ron`); destruction-09 needs spawn data from the baked construction and
  stays.
- A builder who finds it must edit one stops and reports: the rows come with the edit and need a
  lane of their own.
- Any other file a lane edits carries no backlog row today (`.agents/lenses/backlog.md`, read
  2026-11-06).

| Lane | Builder | Blocked by | Change | Acceptance | Capture | Leaves P |
|---|---|---|---|---|---|---|
| **V0** View folder | Codex | none | Moves `lighting.ron` to `maps/kalinovo/view/sky.ron`, read at first use. The sun spawns under the window guard; `world::plugin` stops parsing. Adds the `view/` allowlist line. States R1 in `map.rs`. | A missing or malformed `sky.ron` panics, naming file, field and fix (test). The server artifact smoke passes without `view/`. Frames compared once in the report; no behaviour change claimed. | 1, 6 | none |
| **V1** Sky module | Codex | V0 | Moves the sky code into `src/sky.rs`, mechanically. | Existing sky tests pass unmoved in meaning; frames compared once in the report. | 1 | none |
| **L1a** World-oriented light bake | Claude | V1 | Adds `Bake`, `Rgba16Float`, and the (x, y, −z) evaluation; refuses `sky_intensity_cd_m2 = 0`. | Asymmetric-bearing test (§3.1). The fill glow moves to the sun's side; hull shading compared in the report. | hull close-up, 6 | none |
| **L1b** Draw the sky | Claude | L1a | Adds the `Drawn` bake (512², Cube view, horizon value below the horizon), and the `Skybox` on battlefield views. | Cube-view test; face-size test covers both bakes; grey gone in frames 1–7; pen cam corner unchanged; sky-to-ground luminance reported. | 1, 2, 4, 6; kill cam lesson | none |
| **L2a** Plain haze | Claude | L1b | Adds `visibility_m`, `DistanceFog` with exposure-scaled colour, the V refusal and the fork file. | Cost MEASURED. | 1, 3, 4, 7 | 5 km default |
| **L2b** One lobe | Claude | L2a | Moves the glow onto the 3-D lobe and derives `directional_light_color`. Adds the vendored unshadowed-scatter patch and its `OVERMATCH_PATCH.md` entry, and the glow, sun-channel and finite refusals. | Shared-coefficient test (§3.2). Cost MEASURED. | 6, in the optic | none |
| **L2c** VFX under haze | Claude | L2a | Billboards and trails apply the fog factor. | A tracer and smoke at 1–2 km fade as the ground behind them; cost MEASURED. | optic tracer | none |
| **L3a** Outland topology | Claude | none (pure) | `src/outland.rs`'s mesh function: loops, transitions, sectors, odd-reflection height, seam normals and UVs, tangents. | §3.3's tests. Vertex count MEASURED. | none | odd-reflection height |
| **L3b** Outland spawn | Claude | L3a, L2b | Spawns from `view/outland.ron` (`fade_m` refusal) to 1.25·V, with the terrain material. Adds `VisualScope::OUTLAND`, `CasterClass::Outland`, ablate key `outland`, and the Outland glossary entry. | Cost MEASURED; rim pixels at three azimuths reported (§3.2's shader witness). | 5, 1, 3, 7; rim ×3 | none new |
| **L3c** Outland colour | Claude | L3b | The second `TerrainMaterial`: mirrored mask image, empty print stores. | Cost MEASURED. | 4, at the edge | mirrored mask |
| **L4a** Sun disk | Claude | L1b | Adds the disk to the `Drawn` bake, the shared `assets/world/sun.ron` radius read by `terrain_shadow`, `MIN_PENUMBRA_M` classified (closes view-13), and the f16 refusal. | Penumbra tests pass reading the shared row. | 6 | none |
| **L4b** Clouds | Claude | L4a, L2b | Adds the cloud rows and their refusals, the lobe-lit layer and the V-derived fade; per-face parallel bake if needed. | Bake time MEASURED; hull shading compared in the report. | 6, 1, hull | none |
| **L5a** Clump data | Codex | L3a | Kinds in `view/outland.ron` resolved through the construction library, with refusals and the seeded placement (pure). | Every refusal fires on its fixture; placement lies in the band and on the height function. | none | seeded placement |
| **L5b** Clump draw | Claude | L5a, L3b | Instanced meshes per kind, scope and caster class. | Draw count and ms MEASURED. | 4 (the culling witness); optic traverse | none |
| **W1a** Play area | Codex | none | `boundary.ron`, `PlayArea`, gate checks 1–2, the R6 sequence with `content_digest = load().digest`, masks in the digest, and the Play area and Boundary glossary entries. | Each refusal fires on its fixture. Editing `boundary.ron` or the masks changes the digest. | none | square polygon |
| **W1b** Cross-file gate | Codex | W1a | Gate checks 3–5; the refused Kalinovo instances moved in `level.json`. | Each refusal fires on its fixture; the shipped map loads. | none | none |
| **W1c** Wall | Codex | W1b; trackworld session 3 on main | Spawns the edge boxes with the `friction` row through `contact_friction`, plus its refusal. | W1c witnesses (§3.6), the no-grip pair witness included. | none | invisible; routed landing response |
| **W1d** Hulls at the wall | Codex | W1c | Driving witnesses with bounds from live contact softness, fixture inertia, traction capacity and arrival energy. | All W1d containment and no-lift witnesses (§3.6). | east edge, third person | none |
| **W2** Round floor | Codex | W1a | Subject: the game's damage model; the brief carries the vocabulary section. The march retires below `PlayArea.floor_m`; `physical_laws.ron`'s `floor_m` is deleted. | A round fired outward over the edge is retired once below the floor (invariant: every march ends; relied on by the server's per-round cost). | none | none |
| **W3** Piece floor | Codex | W1a | Debris pieces below the floor retire, logged with speed; a tank below the floor panics, naming it. `debris.rs:42` is restated. | A piece placed below the floor is retired within one tick (invariant: no body falls forever). | none | none |
| **A1** Aim meets what rounds meet | Codex | none | Subject: the game's damage model. `aim_distance` uses the height grid's exact caster plus `Armor`; the doc claim at `aim.rs:41-42` is corrected. | Aim over a `Terrain`-only fixture block reaches the height grid behind it, as the march does (invariant: the aim predicts the round; relied on by the aim dots). | none | none |

The plan's L6 (an `Atmosphere` spike) is out: settled.

---

## 5. Owner decisions left

1. **Wall driving verdict.** W1c supplies the edge solids after the convex and terrain adapters;
   W1d supplies the compliant containment witnesses (§3.6); the owner's visual verdict remains open.
2. **Haze default.** 8 km under the playtest fork (alternatives 3.5, 5, 12 and 15 km). Settled in play.
3. **When the outland gets authored land.** Odd-reflection height now; an authored outland, or
   terrain past the boundary, comes with #221's map plan. **Recommended:** keep the odd reflection
   for the playtest.

Not decided here: the LOW reference (GTX 1650 or Steam Deck) belongs to #151, and these lanes price
on the M4.

Settled since revision 1:
- Rounds past the edge fly through the outland for the playtest (#280).
- **The invisible wall has no grip** (owner, 2026-11-06): `friction: 0`, a `Taste` for feel in
  `boundary.ron`, so a tank grinding into the wall slides along it and cannot rear up or climb it.
  It replaces the borrowed terrain friction. §3.6 shows that zero holds through Avian's combine
  and the track's grip law.
