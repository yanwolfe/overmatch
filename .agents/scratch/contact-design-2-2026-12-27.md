# Contact, second design: tank and ground from one bake (2026-12-27, #523)

A video game's looks, game state only. Steps 1 to 3 are built (`src/contact_shade.rs`, `assets/shaders/contact.wesl`); step 4 is not. It replaces the ground part of [the first design](contact-design-2026-12-26.md); the last section says what still holds there. Chosen from three drafts written without sight of each other, then attacked and corrected.
MEASURED = timed or counted today; DERIVED = worked out from such numbers; READ = seen in source; GUESS = neither.

## For the owner

1. **On the tank:** the gaps between the wheels, under the fenders, behind the tracks and under the turret's rear go dark, in the match and in the Garage. The aim is the page's Contact stop, which made sense to you.
2. **On the ground:** the dark under and beside the tank follows its real shape instead of a plain box. By itself it is not darker than the patch you called minimal; the darker look comes from the tank's own gaps.
3. **In which light:** clear on a grey day and in the tank's own shadow. In today's low sun, sunlit ground at the track's foot loses only about 5 %, because contact dims the sky's light and never the sun's.
4. **When:** after the first step of the new tank surfaces. Tank, tracks, hit marks, ground and Garage come in one build, shown in today's light and in a grey noon, so you judge the whole and not a part.
5. **What changed and why:** the first patch cost 0.7 to 1.3 ms a frame against a line of 0.2, because the ground worked out an exact formula for every tank in the area. Now the tank's build works it out once and the game only looks it up.
6. **Not certain: the price.** On the Mac it came out at 0.19 ms against a line of 0.20, too rough to say on which side. It lands so; a rented graphics card's reading follows and decides about LOW. If it is over, the ground pays first: its dark gets softer and a little too strong right at the track. The tank's own gaps stay as they are.
7. **Still missing:** tanks do not darken rubble, walls, grass or each other. A tank on rubble will show bright stones against a dark belly. That picture will be among the ones you see, so you can say if it must come sooner.

## The choice

| Way for the ground | Cost on LOW, M4 | Why it wins or loses |
|---|---|---|
| The parked patch: exact box law, 25 m map cells | +0.71 ms (28 tanks), +1.29 (8 near), MEASURED | Out. 5.4 million pixel-tank pairs a frame (DERIVED) |
| **A baked block round each tank, found through 4 m map cells** | **0.08 to 0.13 ms (GUESS)**, processor about 12 µs a frame (MEASURED, stand-in) | **Chosen.** 0.25 million pairs with 28 tanks, 0.38 with 8 near; 0.12 and 0.18 of them read the block (DERIVED). Same bake, table and law as the tank's own surface, and right at the track's foot |
| A second channel in the track prints' world picture | about 0.03 ms (GUESS), the same for any number of tanks | **Runner-up,** and the way out if the price is too high. 37 cm texels carry the dark under the belt outwards. Only the map's ground can use it. 26 µs of processor time per moving tank (MEASURED, stand-in), so 0.7 ms with 28 (DERIVED) |
| A small ground map stamped by its own pass each frame | 0.05 to 0.12 ms (GUESS) | Not dearer: it works out 0.18 million texels (28 tanks) or 0.05 (8 near), fewer than the pairs above (DERIVED). It loses on what it adds, a pass, a 4 MB height texture and a second table, and on holding one number per spot, so nothing that faces another way than the ground can ask |
| Decals; a mesh laid on the ground | not tried | The first dims the sun too. The second runs the whole ground shader twice |

**At the track's foot,** where the owner looks. How far each way is off, T-34-85 / Tiger, by rays on both shipped models with plain bands for belts; plus is too bright (MEASURED):

| | Open, by rays | Block, 20 cm cells | Runner-up, 37 cm |
|---|---|---|---|
| 0 to 20 cm beside the belt | .53 / .51 | +.017 / +.012 | −.120 / −.113 |
| 20 to 40 cm beside it | .62 / .59 | .000 / +.002 | −.019 / −.017 |
| Between the belts | .02 / .01 | +.005 / +.002 | −.003 / −.002 |
| Rut wall leaning 58° to the belt, the steepest in 150 mm mud (DERIVED) | .11 / .09 | +.037 / +.035 | not asked |

**As baked** (step 1, real shoes, T-34-85 of 1945 / Tiger, MEASURED): −.004 / +.002, +.003 / +.001, .000 / +.001, +.013 / +.021. A ground cell whose middle lies under a belt looks from the belt's side: from its middle the Tiger's foot came out .061 too dark. **Over the whole patch** the block's mean error is .006, the box's .033 and .024 (MEASURED), if the block ends 3.5 m past the tank; at 2.5 m it is .016. With the belly 0.3 m low, the tank lifted, a 15° side slope or a crest, a 2.5 m block is off by .014 to .021, the box by .017 to .036 (MEASURED).

## What each part uses

**The files.** One file per kind (a year is a kind of its own, #515), `<id>.<year>.open.ktx2`: a 3D picture with that kind's blocks stacked by height. One ray tool in `scripts/tank/build.py` makes it after the view glb. The certificate gains one hash, a digest of the sources, and a row per block: fixed to what, corner, cell size, first layer. A stale or missing file stops startup, naming it (amends ADR-0035). A year's file is 3.1 MB for the T-34, 4.6 for the Tiger (MEASURED): the three blocks are of unlike width and length, and it stays uncompressed so that two bakes can be compared. A year took GitHub's machine 155 s for the T-34, 228 for the Tiger, on one thread (MEASURED); the rays now share its threads, and two of them take a third off (MEASURED on the Mac).

| Block | Fixed to | Cell | In memory | What its rays meet |
|---|---|---|---|---|
| Hull | hull | 5 cm | 1.4 MB T-34, 2.0 Tiger (MEASURED) | hull, wheels, arms, belts at rest, turret averaged over eight headings |
| Turret | turret node | 5 cm | 0.8 MB T-34, 1.2 Tiger (MEASURED) | turret, gun level, hull averaged the same way |
| Ground | hull | 20 cm | 0.25 MB T-34, 0.27 Tiger (MEASURED) | as the hull block; from 2.0 m under the rest ground to 1.6 m over it |

- **One texture for all.** At startup the lineup's files are stacked into one 3D texture, before a material binds it. Ground, plates, belts and marks all bind it and the table, and one shader function answers. About 9 MB for one year of each tank, 3 of it empty (DERIVED); a side may have 2048 cells (READ, wgpu's default), far more than a lineup needs.
- **One cell, one law.** `Rgba8Unorm`: alpha is `a`, rgb is `b/2 + 1/2`, and `open = clamp(a + b·normal)`. No second copy of this law exists in Rust.
- **The fit.** Each cell is fitted to the directions that will ask it. Tank blocks: the normals of nearby surfaces, plus 15 % on straight up for dust and rain. Error falls from .043 to .028 (T-34) and .049 to .031 (Tiger); straight up from .055 to .040 (MEASURED). Ground block: directions within 40° of the hull's up. A fit to 60° is no better on rut walls (.035 against .037), one to all directions is worse (.12) (MEASURED).
- **Who else may ask the ground block.** Stones, on their upper sides: off by .024. Not a wall that faces the tank: off by .19 (MEASURED).
- **Ground first.** In the tank blocks, a ray that meets the ground at rest counts as open as that spot of it is.
- **Edge.** The ground block eases to fully open over its outer 1 m; everything outside a block is open. Closed cells take their open neighbours' value, in the ground block only sideways.

**The ground** asks at the point the rut sank to, with its leaned normal, as the parked code does. Shares of several tanks multiply (error .014 to .017 at 4.5 m apart, MEASURED).
**The tank's surface** looks up where each pixel is now, through the live pose of hull or turret, so a spinning wheel carries no shade round. It steps half a cell off the surface first.
**Belts** do the same in the hull block. Their `MeshTag` already names their table record, so the slot rides in a free `w` of that record's header (READ, `belt_draw.rs`).
**Hit marks** carry the same tag as the part they sit on and ask at the surface under them. Marks and belts share today's shader with small rubble, which has no slot, so the two that ask push a shader define.
**The Garage's tank** holds a slot like any other. Its light off the room is sky light to the shader (READ, `garage/eye.rs`), so its nooks go dark too. With its armour or running gear off, or a section in it, it is not the tank that was baked: its record says so and its parts are open. **The patch under it** has a law of its own today, two crossed strips in `garage/shade.rs`. That goes: the patch becomes one flat square that asks the ground block and draws black as strongly as the sky is hidden. As today, it also dims what the live lamps lay on the floor, whose own light is baked.
**A thrown turret** keeps its slot and its block. In step 4 it also gets a small ground block, fitted to all directions because it can land any way up. The hull's ground block keeps the averaged turret: at most .035 off (MEASURED, T-34).
**The light.** One function, `under_sky`, in `contact.wesl` for all: the parked bounce formula on `diffuse_occlusion`, Bevy's own mirror formula on `specular_occlusion`. Never the sun, no strength slider, no floor. Open ground skips it.

## The price

- **Ground:** 0.08 to 0.13 ms (GUESS).
- **Tanks:** 0.06 to 0.15 ms (GUESS). A ceiling: in today's trivial-law test a ground pixel paid 0.19 to 0.29 ns for a cell, about four tanks' records and both light formulas (DERIVED). A tank pixel reads fewer records, plus one 3D read. At the surface design's 639,000 to 899,000 shader runs that is at most 0.12 to 0.26 ms (DERIVED, in its scene; ours is not counted).
- **Belts and marks:** 0.02 to 0.04 ms (GUESS).
- **Together 0.16 to 0.32 ms (GUESS) against a line of 0.20: missed more likely than met without a cut.** A GTX 1650 perhaps twice that (GUESS, nobody owns one).
- **Cuts, in this order.** A: hull and turret plates skip the tank's record, because their rest frame already is the block's and the shader has the point in it (READ, `rest_row`, `tank_surface.wesl`). Nobody sees it. B: the ground takes the runner-up, fed from the same block. If still over: stop and ask the owner, line or look.

### Timed, 28 December (step 0 below)

One throwaway build on the M4 at LOW, all readers, arms switched every 2 s inside a run (MEASURED):

| All contact over none | Runs | Added | Standard error |
|---|---|---|---|
| 8 tanks near, as planned | 3 | +0.19 ms | 0.07 |
| the same, second round | 6 | +0.19 ms | 0.14 |
| 28 tanks, as planned | 3 | −0.18 ms | 0.14 |
| 8 tanks near, cut A | 3 | +0.48 ms | 0.15 |
| 28 tanks, cut A | 3 | +0.07 ms | 0.10 |

- **Near, both rounds together: 0.19 ms, between 0.07 and 0.31** (two standard errors, DERIVED). So neither under the line of 0.20 nor over it. Which reader pays is not known: the ground alone gave 0.03 in one round and 0.28 in the other.
- **Cut A shows no gain** and is not taken on this evidence, though step 0 says to take it when undecided: it measured dearer, not cheaper.
- **The Mac was not quiet.** Other programs ran beside both rounds, and memory was tight in most of the second. Pairs inside a run take out a slow drift, not a sudden one.
- **What settles it:** the same build on a rented Linux machine with an NVIDIA T4, which times each pass on the card.
- **Steps 1 to 3 are built and land without that reading:** 0.19 ms, give or take 0.12 (two standard errors), on the M4 against a line of 0.20. The card's reading follows, and decides about LOW.

## For the builder

**Table,** one `ShaderBuffer` of fixed size, about 140 KB (DERIVED), written after transforms and visibility settle. In a match something always moves, so it is made, compared, cloned and written whole every frame: 12 µs for the four passes (MEASURED, stand-in). The belts' page is as big. A write of the same size keeps the GPU buffer (READ, `bevy_render` 0.20.1 `storage.rs`). 64 x 64 cells would save 9 µs, but 12 % of open cells would name a far tank instead of 3 % (DERIVED), and the graphics card has less to spare.

```
struct Tank  { hull: mat3x4<f32>, turret: mat3x4<f32>, blocks: u32, bared: u32 }  // world to block frame; its kind's hull block, the turret's and the ground's follow; its armour or running gear off, or a section in it, in the Garage
struct Block { low: vec3<f32>, cells_per_m: f32, size: vec3<f32>, first_layer: f32 }
struct Contact { cells: array<vec2<u32>, 16384>, tanks: array<Tank, 64>, blocks: array<Block> }
let near = contact.cells[...];   // 4 m cells, 128 x 128, by whole cell & 127: repeats every 512 m
```

- **A bit names a tank by its slot.** Its record says which blocks to test. Two places 512 m apart share a cell; the block's bounds refuse the wrong one.
- **The lasting slot stands** (`src/tank_slot.rs`, built with the paint, its first user), in one module: given to every root that takes a `Look`, the Garage's included, and freed when it goes. 0 is what is no tank (the warm-up's specimens): open. 63 are free for a 30-tank Battle. A start lever that asks for more is refused at start. The surface design calls slot 0 "a staged tank"; that line changes.
- **`MeshTag` on tank parts and marks** is slot, which block the part moves with (hull or turret), whether its rest frame is that block's, and the rest row. One Rust function packs it, one shader file takes it apart; LOD rungs copy it (READ). **A turret bit alone is not enough:** the mantlet moves with the turret but its rest frame is the gun's, where the same numbers are another place. Cut A may skip the record only where the frames are one, and the turret's number (#553) would else land on the mantlet too.
- **Bindings.** 152 the table, 153 the texture with `dimension = "3d"` (READ, `as_bind_group.rs`), on all four materials. KTX2 files of depth over 1 load as 3D (READ, `ktx2.rs`). No new sampler: 16 a stage is the limit that binds, and textures follow the card's own limit (READ, `renderer/mod.rs`).

### Order

0. **Price first, all readers together, no bake.** One throwaway hosted build from the parked branch: the table as planned with the real tanks in its cells, written every frame; one 3D texture of the planned size with a made-up smooth shade, nowhere fully open; the planned function in ground, tank surface and belts.
   - Bits in the table switch off, ground, ground and tanks, all, 2 s each in turn, by the clock the frame log writes (READ, `frame_cost.rs`). Each run then holds its own pairs, and the scatter from run to run (.01 to .26 ms, MEASURED) drops out. One more pair without the code at all shows what its mere presence costs.
   - **Decide on all of it, in both scenes.** Two standard errors under 0.20: go. Two over: cut A, then B, in the same build. Neither after 8 runs a scene: take cut A and go on.
1. **The bake,** certificate and loading, for both tanks, with the real shoes posed. Repeat the ray comparison, the track's foot by itself.
2. **Slot, tag, table and the ground.** The tag tells three kinds of part apart: in the hull's frame, in the turret's, in one of its own on either.
3. **Tank, belts, marks and the Garage's patch. All contact at most 0.20 ms in both scenes;** as a guide, ground 0.08, tanks 0.09, belts and marks 0.03. Now the owner looks at steps 1 to 3 together: today's light, a brighter sky, a grey noon (another `sky.ron` in a test asset folder), the Garage, and a tank on rubble.
4. **The thrown turret's ground block.** Later, each with its own price: rubble, then walls, which need a fit of their own.

### What stays of the parked ground patch (commit 378099698)

- **Stays:** `contact_shade.rs` as owner of the table: its place in the frame, drawn tanks only, `install`, the plugin line. The hook and both light formulas in `terrain_blend.wesl`. Binding 152 and the walk over bits. `root_points` with its two users, and the corrected comment in `belt_draw.rs`; both can land alone.
- **Goes:** `HullBox`, `Look::hull`, the reach formula, the exact law in the shader with its GPU test, the grid over the whole map and its blocks of 32 tanks; in the Garage `Plate`, its strips and their test. No switch between old and new.

### What the tests hold

- The bake tool, given one plain box, agrees with the exact box law (it moves into the tool's test). This is the only check that does not come from the rays themselves.
- A cell names every tank whose ground block touches it: turned, over the 512 m seam, in the last slot.
- The table follows the pose drawn this frame, and a tank that is not drawn leaves nothing, or the shade would give it away.
- Every root that shows a tank holds a slot, no two hold one, a freed one is used again, and the tag comes back whole for the largest slot and row.
- The shaders validate and their struct sizes match Rust's. `build.py verify` bakes again and compares within one step.
- No test holds an error figure, a time or a look.

### Where it may be wrong

- **Belts are baked at rest.** Under a hanging or lifted wheel the shade at the belt's foot is off, up to .24 at the worst spots (MEASURED, belts as bands).
- **Narrow gaps on the turret** come out too bright, by .034 (T-34) and .058 (Tiger) where under .25 of the sky is open (MEASURED): 5 cm cells are wider than the gaps.
- **No smaller levels in the textures,** so a far tank may shimmer. Look at one driving at 300 m; add levels to the tank blocks if it does.
- **A gap that stays bright in the sun** is a fault of the sun's shadow. Within 120 m the drawn parts cast it (READ, `shadow_proxy.rs`).

## What still holds from the first design

**Kept:** the 3D grid for the tank at 5 cm and why it beat the other ways; the step off the surface; clamping by hand and "outside is open"; where contact acts; what dust and rain may ask; what waits (houses, rooms, fences, trees, grass); the refusals; the deck that stays too dark without its turret. **Replaced:** one box for the ground; the grid over the whole map; the fit of a cell; "a thrown turret gets no patch"; "slot 0 for staged tanks"; the ground patch as a first step the owner judges alone; one file per year, now one per kind.
