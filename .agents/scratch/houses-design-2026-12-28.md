# Three real houses: how they are built and how they come apart (paper design, 2026-12-28)

The game's buildings, game state only. Paper, but for what says it was built or measured.

**For the owner, in ten lines.**
1. The town house, the clay hut and the threshing barn are each one page of data. One new layout tool reads it, and today's two tools go.
2. House number four (the low house, the long shed) is then data only. If it is not, this design is wrong.
3. Every wall can wear any surface: plaster outside, bare brick or clay where it breaks. It costs the card less work per pixel than today.
4. The hut stands on real posts with clay between them; the thatch lies on rafters. Knock the posts out and the roof comes down whole, like a hat.
5. The barn is 16 x 8 m with a gate in each end. A Tiger drives in, is hidden whole, and drives out forward.
6. How large a piece may be is two numbers in each house's file: masonry 0.8 m, as today, and timber 3.2 m long. A hosted run settled them.
7. Two new materials (clay, thatch) and three new joints (peg, clay on its frame, thatch on its rafters). No rule is made for one kind of house.
8. First we build a bare frame, two rows of posts under a flat deck, in the yard, and drive a tank through it. One day; it can refute the hut.
9. The town house can come first in play: it needs no new material.
10. My biggest doubt: what a whole thatched roof costs the server in the tick it lands.

Labels: MEASURED (run or file), READ (source opened), DERIVED (worked out here), ESTIMATE, ASSUMED. Notes leaned on: `tmp/art/world/build/houses-page/`.

## Outlines

| | walls, m | eaves / ridge, m | at the drip, m | bears the roof |
|---|---|---|---|---|
| Town house | 12 x 9, brick 0.38 | 3.2 / 6.6 | 12.6 x 9.8 | brick walls, one cross wall |
| Clay hut | 12 x 6, clay 0.18 on posts | 2.1 / 6.5, four slopes | 13 x 7 | 24 outer posts, 6 inner; ceiling beams lie on the plates and tie them |
| Barn | 16 x 8, boards on posts | 2.1 / 6.8, half-hipped ends | 17 x 9 | two inner rows of 18 x 18 cm posts, 4.7 m between centres |

The town house stands under gables by this paper's choice, not by a loss on the way: the table gives it no hip, the outcomes below speak of its "far gable", and `town_house.building.ron` says `ends: (Gable, Gable)`. The approved picture hips its roof at the ends. That is open; the recipe can lay such an end (`Hip`), and the gable walls would then stop at the eaves.

Barn gates: one in each end, 4.2 m wide, 3.3 m high. A Tiger is 3.7 m wide, 3.0 m high and 8.45 m long with its gun, so it has 0.25 m a side at the gate, 0.4 m a side between the posts (DERIVED), and 7.5 m of length to spare. Ends, not a long side: at 2.1 m eaves a long-side gate needs its thatch lifted. Cross ties sit at 3.5 m or higher; at eaves height they would stop a tank. The outer posts carry little, so a tank in at the side leaves the roof up. All three stand on level plots, so copies share one rest state once #433's fix lands (it is on `lane/new-map`).

## 1. The outside: three texture arrays, one layer a surface

**Today** (READ, `src/construction_surface.rs`): two surfaces, brick through the engine's standard maps, timber through three more. **Choice:** three arrays (colour, normal, roughness) with one layer a surface. The standard half carries no maps. A face's vertex holds one whole number: the layer it shows, the layer of the bare matter under it, and whether it is a break. `visuals.ron` says `construction_layer: true` where it says `construction_lane` now.

**The coat.** `dressing.ron`'s `skin` becomes a list: `(parts, side: Outside | Inside | Both, visual, tint)`. The view already finds each part's original outer faces (`Exterior`, `src/construction/view.rs`), and `Element::outward` tells the side. A break face and the inner wall of a shell hole show the bare matter. It is one layer a face, never a blend. The coat has no thickness and no strength; the simulation never hears of it. Colours: plaster is authored near white and tinted, since a tint only darkens. For 19 town houses, the mesh tag picks from a small table of colours, no new meshes.

| | today | arrays, 10 layers |
|---|---|---|
| Material samplers | 7 | 7 (engine's 6, unused, and 1) |
| Map reads a pixel | 4 brick, 7 timber | 3 |
| Card memory | 8.4 MB (DERIVED: 1024², 1 byte a texel, mips) | 42 MB |
| On disk (LFS) | 7.4 MB (MEASURED) | about 37 MB |
| Draws | one mesh a kind, one material | the same |

On a GTX 1650 (4 GB, 1080p) the memory is 1 % and the pixels get cheaper. If the download matters, cut the roughness array to 512². Layers: brick, dark planks, weathered planks, plaster, clay, thatch, tin, shingle, stone, reed. Tin and shingle are coats on boards; stone is a coat on brick matter. The look agent has CC0 packs for each on disk (`tmp/art/houses/sources.tsv`); it picks, this design takes names.
**The arrays are cut at build** by `scripts/encode-terrain-ktx2.sh`, which cuts the ground's arrays already. The encoder writes the layers' names, in order, beside the array, and the load refuses a list that differs from `visuals.ron`.
**This lane waits for `lane/new-map`**, which rewrites the same shader and view for trees. A tree's own bark there becomes a layer too, with repeats across and along.

## 2. The layout tool: one `building` recipe, and two go

**Choice:** `tools/constructions/<id>.building.ron`, read by one new `building.rs`, replaces `house.rs` (420 lines), `wall.rs` (127) and the house half of `spec.rs` (about 350). New: 932 lines, 776 of them code (MEASURED; the estimate was 500). `.pieces.ron` and the new map's `.tree.ron` stay.

`building.rs` owns the recipe: its module doc says what lays a building out, how a weaker part is cut around a stronger one, how an opening is cut and what sizes the pieces. Three shapes do it where this paper planned five: a box is a wall, a row is a beam laid several times, and a half hip is a hip that starts higher. The bake refuses an overlap nobody ordered, a touching pair no join names, a join that holds nothing, a sliver under 5 cm, two parts that miss each other by less, and a joint the building's own weight opens, naming the parts.

*Rejected: a wall that is one element, openings and all.* The game would have to read an element as more than one hull: its collider, its drawn faces and its law shape are its hull today (`src/construction/hulls.rs`).

**Low house and long shed** use the same shapes (hip or gable, posts, filling, boards, chimney). A slab on a slope is a roof's layer without rafters. `house_1`, `hall_1` and the seven test walls are ported in the same lane and compared once, piece by piece; no comparison test stays. When the town house takes over their maps and tests (`src/construction.rs`, `src/map.rs`, `tools/src/construction/tests.rs`), `house_1` and `hall_1` are deleted.

**The piece size is two numbers a building**: `piece_m: (0.8, Resolution("..."))` and, where it has timber, `timber: (pitch_m: (3.2, Resolution("...")), ..)`. The constants `BUILDING_PITCH_M` and `TIMBER_PITCH_M` go. Masonry and clay cells are `piece_m`; thatch states its own, `2 x piece_m`; board courses are as wide as the boards' part says (`width_m`), each standing for several real boards; lengths of timber `timber`'s pitch. They are two questions: larger masonry brings more of the house down and costs more, longer timber only halves its count (section 5). Below, what each masonry size would change, timber at twice it.

| `piece_m` | What else changes |
|---|---|
| 0.8 | Today's cut. Nothing. Heaviest brick piece 0.45 t (DERIVED) |
| 1.2 | Rafters 1.2 to 1.5 m apart, or they are the bulk of the count. A pier is one piece wide. An HE burst takes one or two whole cells. Heaviest piece 1.0 t |
| 1.6 | Every pier and lintel is one piece; `keep_share` goes to 1. An HE burst mostly leaves a drawn hole, seldom a gap. Heaviest 1.8 t: a tank can ground on it |

## 3. Materials and joints

Two rows in `assets/materials/materials.ron`. Clay is READ from [Miccoli et al., tables 1, 6 and 7](https://cobcode.s3.amazonaws.com/MiccoliJCBM61.pdf) (clay with straw, no stakes). Thatch is straw on laths, taken as one matter: Ø 40 mm poles every 0.4 m under 0.28 m of straw, in the plane of the roof, from the Wood row.

| Fact | Clay | Label | Thatch | Label |
|---|---|---|---|---|
| Density, kg/m³ | 1550 | Derived: middle of 1400 to 1700 | 150 | Derived: 42 kg/m² over 0.28 m |
| Pull, Pa | 1.7e5 | Derived: 0.09 to 0.34 MPa, geometric mean | 4.8e4 | Derived: the poles bent; pulled straight they bear 3.1e5 |
| Opening work, J/m² | 10 | StandIn: Brick's. Low: straw bridges a crack. No value found | 269 | Derived: the poles' section at Wood's work |
| Shear, Pa | 5.0e5 | Measured (table 7) | 1.0e5 | Derived: the poles' section |
| Sliding work, J/m² | 28 | StandIn: Brick's | 269 | Unknown: held at the opening work |
| Stiffness E, Pa | 6.5e8 | Measured, wide: 651 ± 441 MPa | 1.26e8 | Derived: poles along the roof. Too stiff for a landing |
| Shear modulus, Pa | 2.8e8 | Derived: E at the read Poisson 0.15 (420 ± 137 measured) | 5.0e7 | Unknown: ν 0.25, as Wood |
| Crushing, Pa | 1.0e6 | Derived: 0.45 to 1.40 MPa; their own walls 1.59 | 3.0e4 | Unknown: a straw bale at 10 % squeeze, from a search extract, not opened |
| Crushing, rate ratio | 2.36 | StandIn: Brick's | 1.0 | Unknown |
| Solid density | 2650 | Unknown: quartz, recalled | 1500 | Derived: cell wall, the Wood row's source |
| Friction | 0.6 | Unknown | 0.5 | Unknown: Wood's |
| Resistance to rounds | 1.0 | StandIn: strength ratio, as Brick | 0.03 | StandIn: the same |

E and G must describe an ordinary solid (`Compliance::of`); both pairs do. A machine gun will pierce clay too easily under today's strength-only rule. That is the resistance law's fault, not this row's. With the arrays each gets a layer and a `fracture.ron` row (clay rough, thatch torn), and no `crumbs.ron` row: they state no units.

Three rows in `attachments.ron`, each per m² of contact:

| Kind | Pull, Pa | Shear, Pa | Work, open / slide, J/m² | Slope, normal / shear, N/m³ | Source |
|---|---|---|---|---|---|
| `pegged` | 4.4e5 | 1.2e6 | 3,100 / Unknown, the same | 1.3e9 / 1.7e8 | One 25 mm oak peg a joint of 18 x 18 cm. READ, [Miller, table 2-1](https://ftet.com/sites/default/files/2018-07/miller_report.pdf), 19 joints of two pegs: 12.0 kN a peg at yield, 14.2 at most, 9 mm of slip, 5.5 kN/mm (means DERIVED). Shear: a 4 x 18 cm tenon bearing at 5.6 MPa (DERIVED) |
| `clay_on_frame` | 1.0e4 | 1.2e5 | 5 / 28 | 9.8e8 / 4.2e8 | 35 mm stakes every 0.175 m, 20 mm into the post, bearing at Wood's 5.6 MPa over a panel 0.18 m thick; slopes are the clay's over half a panel, 0.66 m (DERIVED). Pull and both works Unknown: settled by pulling a panel off a frame |
| `lath_nailed` | 2.2e4 | 2.5e4 | 425 / 129 | 3.1e7 / 2.4e7 | One 16d nail where a lath crosses a rafter, 25 a m² (DERIVED from the nail table in the file). Sliding under its own weight asks 5e3 (DERIVED) |

- **A joint has one slope for pull and press.** `pegged` takes the wood's bearing (1.3e9, DERIVED) and not the peg's 1.7e8, because it spends its life pressed. Error: it is stiff in pull; its force and work stay right.
- **No post-in-soil row.** Posts of this region also stood on stones (READ, `region.md`). They stand on brick strips, `mortared`, as every building does. Error: a real loose post lifts sooner.
- **No `resting` joint in any path that carries the roof**, until #575 is mended: today any blow opens a rest for good. Clay stops 5 cm short of the plate, the least gap the bake takes, so it touches nothing there and makes no joint.
- **Laws these three can do without:** a folding frame, a leaning joint, folding tin, a post weakened by its shell hole, a tenon that still guides. #453 (a rammed post snaps) would look better, and none of the trials below rests on it.

## 4. What a player should see

Expectations with absurd ends, never values and never tests. A 57 t tank at 20 km/h unless said; HE is a high-explosive round.

| | Believable | Absurd |
|---|---|---|
| Town house, long wall | An opening from the tank's width to a room's (3.7 to 7 m); the roof over it sags or drops, the rest stands; plaster gone at the edge, brick showing | The tank stops. The whole house falls. Brick hangs on nothing |
| Town house, corner | The corner and 2 to 4 m of each wall go; that corner of the roof drops or hangs on its rafters | The far gable falls. Nothing above moves |
| Town house, 88 mm HE | A hole from a head to a doorway, wider where a window is near | No mark. A whole wall gone |
| Hut, long wall | Two or three posts and their clay go at once, then the plate; the roof comes down in one piece, may ride on the tank, and breaks where it lands | The roof hangs over missing posts. It turns to scraps in the air. The tank is held for good |
| Hut, corner | One corner post row goes; that end of the roof drops, the far end stands | The hut stands untouched, or all of it goes at once |
| Hut, HE | One to three panels of clay out, posts and roof standing | The roof falls. The clay is unmarked |
| Barn, gate | The leaves burst or swing off, nothing else moves; the tank drives through and out at the far end | A gate stops a tank. Brushing a gate brings the roof down |
| Barn, long side | Boards and outer posts go, the roof stays; when two or more neighbouring inner posts are gone, that part comes down | All of it falls when only outer posts are gone. The roof stays with one row gone |
| Barn, HE | Boards blown off between two posts, some thatch open to the sky | No mark. The roof falls |

A tank inside the barn must not be seen from outside at eye height on level ground, gun included, with the gates shut or from the sides with them open.

## 5. Budget

Pieces by the baker's own rules (ESTIMATE; `hall_1` is 905 bytes a piece MEASURED; let go at 0.035 ms a piece, DERIVED from an older build's 38 ms for 1,077 pieces, hosted).

| `piece_m` | House | Pieces | KB | Triangles, whole / all apart | Let go whole, ms over idle |
|---|---|---|---|---|---|
| 0.8 | Town / hut / barn | 770 / 450 / 480 | 700 / 410 / 435 | 1,200 / 1,600 / 1,400; 10,800 / 6,300 / 6,700 | 27 / 16 / 17 |
| 1.2 | Town / hut / barn | 385 / 250 / 285 | 350 / 225 / 260 | 1,000 / 1,500 / 1,300; 5,400 / 3,500 / 4,000 | 14 / 9 / 10 |
| 1.6 | Town / hut / barn | 235 / 185 / 185 | 210 / 170 / 165 | 900 / 1,400 / 1,250; 3,300 / 2,600 / 2,600 | 8 / 7 / 7 |

- **Every size fits the 1 MB file.** The tick decides, not the file. Our bar is 18.75 ms of 31.
- **Masonry 0.8 m, timber 3.2 m** (MEASURED, hosted, two cores, three cuts a size, 2026-12-28). One house stays inside the tick at every size tried. With five falling at once the worst tick took 20.7 ms at 0.8 m and 34.9 ms at 1.6 m: larger pieces bring more of the house down. At 0.8 m the breach stays a tank and a half wide; at 1.6 m the whole bay goes. Five at once are over our bar and inside the tick. The table above, which feared one town house at 0.8 m, prices pieces and not how many let go.
- **Memory is what grows**: about 4.5 MB of the server's a house at 0.8 m (DERIVED).
- **Timber and boards are over half of every house** (DERIVED: 540 of 770 in the town house at 0.8), so longer timber is what saves: at 3.2 m a town house is about 500 pieces (DERIVED: 540 halved, and 230).
- **The landing is the unknown.** Three landings in one tick took 65.9 ms (MEASURED, hosted, `hosted-planks-2026-12-23.md`), and the work grows near the square of the slab's pieces. Hut roof at 1.2 m: about 85 pieces in one body, 23 of thatch; at 0.8 m the thatch is about 52 (DERIVED, by area).

## 6. Lanes, cheapest refutation first

| | Lane | Refuted if | Touches | Waits for |
|---|---|---|---|---|
| 1 | **The post frame** in the yard | see the brief | `assets/materials/{materials,attachments}.ron`, `tools/constructions/frame_*.building.ron`, their bakes, kalinovo's `level.json` and `prototypes.ron`, `scripts/perf/ram-frame*.json` | nothing |
| 2 | **The building recipe** | a port of `hall_1` needs a sixth part or an option only it uses; the code grows | `tools/src/construction/**`, `tools/constructions/*`, re-baked files | nothing |
| 3 | **Surface arrays and coats** | an existing house looks different; a frame on LOW gets dearer | `construction_surface.rs`, its two shaders, `construction/view.rs`, `visuals.ron`, `fracture.ron`, dressings, the encoder | `lane/new-map` landed |
| 4 | **The falling hat**: a bare hut roof on posts, felled, one and five at once, hosted | one landing over 18.75 ms at 0.8 m, timber 3.2 m; the roof scatters in the air | one `.building.ron`, a thatch row, a schedule | 1, 2 |
| 5 | **The town house** | a tank through it leaves the bar, or the section 4 row | one `.building.ron`, its dressing, both maps' kinds | 2, 3, the size run |
| 6 | **The hut** | as 5 | the same | 1, 3, 4 |
| 7 | **The barn** | a player cannot drive in and out at the first try | the same | 1, 3, 4 |
| 8 | **Low house and long shed**, data only | any line of Rust changes | two `.building.ron` files | 6 |

Side by side: **1 with 2** (1 was laid with the old `wall` recipe; the later of the two to land ports `frame_*`, and the bake refuses a file no recipe reads). **3 with 2, and 3 with 4**: no shared source file. **5, 6 and 7** once their inputs land. Until 3 lands, clay wears the brick surface and thatch the planks, tinted; 3 gives both their own. #575's mend is a law lane of its own, best before 6. The new map's thread keeps the plots and which kind stands where.

## Rejected

- *Material per surface:* a mesh and a draw for each surface, and one mesh a kind is what keeps standing houses cheap.
- *A third and fourth lane of maps:* three more map reads a surface, and the count stops at the next house.
- *Blending plaster into brick:* six reads a pixel for an edge that breaking already draws. Worn feet and corners can come later as a hard pick by the plaster's own height.
- *Plaster as pieces:* doubles the walls' pieces for something nobody can act on.
- *Growing `house` with options:* hips, posts, filling and stacked windows each touch its rectangle; it stays code for one shape.
- *A script a house writing convex shapes:* house four is then code, and the refusals no longer name the data.
- *Thatch as soft straw alone:* no strength of its own to hang by, and a soft matter in the solver for no gain a player sees.
- *Thatch as a skin on boards:* a hut would fall as planks. *Tin and shingle as matter:* no law folds them.
- *Dug-in posts:* a building has one foundation kind, the row would be ten times too strong in lift (`frame.md`), and posts on stones are as true.
- *A barn gate in the long side:* true of the region, but needs a lifted roof, and the tank leaves in reverse.

## The brief of the first lane: the post frame

**Subject:** the game's buildings, game state only. **Goal:** learn whether a pegged post frame with clay between its posts behaves under today's laws, before a hut is built on it. Nothing changes in `src/`. If a trial needs a law changed, stop and report; the report is then the lane's result.

**Build** (the `building` recipe; every number labelled in the spec's comments):
- `frame_high.building.ron`: two rows of six posts, 18 x 18 cm, 1.5 m apart, rows 4.0 m apart between centres. A brick strip under each row, 0.45 m deep, two courses proud. Sill 18 x 18 cm on the strip, posts on the sill, plate 18 x 18 cm on the posts (its underside at 3.2 m, above a tank's 3.0). Six ties 15 x 18 cm lie on top of both plates, over the posts. On the ties a flat deck of wood boards 0.20 m thick and 0.8 m wide along the rows (90 kg/m²; a dry hut roof is 97, DERIVED). Clay 0.18 m thick, flush with the posts, between neighbouring posts, from sill to 5 cm under the plate.
- `frame_low.building.ron`: the same with the plate's underside at 2.1 m, the hut's real height.
- Cuts: posts and beams in `Lengths`, the deck in `Boards`, clay and brick in `Cells`, as the board wall.
- Joins: strip to sill `mortared`; sill to post, post to plate, plate to tie `pegged`; tie to deck `plank_nailed`; clay to post and clay to sill `clay_on_frame`; board to board `plank_edge_nailed`. No `resting`. Clay to plate: no join, since they do not touch; the bake refuses the spec if they do.
- Rows: `Clay` in `materials.ron`, `pegged` and `clay_on_frame` in `attachments.ron`, values and labels from section 3. Open both papers and check the tables before writing `Measured`. Clay's `visual` is `"brick"` until the arrays land (a visual of its own is refused today: only two may have a surface), tinted by each frame's `dressing.ron`; its breaks will show mortar lines, and the clip says so. Leave thatch out: nothing here uses it.
- Place both in the yard on kalinovo at x -25 and x -50, z -50. The nearest building is the double wall, 25 m off (READ, `level.json`); check that the ground is level to 0.16 m.

**Laws it leans on** (read, do not edit): `src/construction/fracture/bondsolve.rs` (joints as springs over their face), `fracture/parts.rs` (pull before shear; a face cracks at once), `fracture/bound.rs` (a push takes the pressed pieces and what lies behind them; a member's run leaves whole, #453), `src/debris/crumble.rs` (landing), `breakage.rs` (a standing house hears its weight and blows, not a push).

**Trials**, each on a fresh frame, `frame_high` then `frame_low`; recipes beside `scripts/perf/ram-wall-boards.json`, run by `collapse.sh --target local --rehearsal`, three nudged lines each:

| Trial | Believable | Absurd: stop, find the cause |
|---|---|---|
| One 7.9 mm round at a post | A mark | Any piece leaves |
| One 88 mm HE at a panel | One to three panels go, the deck stands | The deck comes down. The clay is unmarked |
| Drive across one row at 20 km/h | Two or three posts go; the deck sags or drops on that side; the other row stands | A post stops the tank. The far row falls with nothing on it |
| Drive along a row, down its line | The posts go in turn; the deck drops on that side in large pieces | The deck hangs on clay or on nothing. It falls to scraps before it lands |

The two rounds use the headless instrument in commit 8a52a0a91 (branch `park/board-wall`): take the test file into the bay, aim it at the frame, and do not land it.

**Tests** (each names what a mutant breaks):
- `every_shipped_construction_is_admitted_and_stands_as_its_elements` takes both frames in by itself. Mutant: `pegged` pull at a hundredth, or the ties left out.
- New, in `tools/src/construction/tests.rs`: *a panel that stops short of a beam holds none of it.* Inline fixture: a panel under a beam with a gap has no joint to it, and closing the gap makes the bake ask for a join. Relied on by every filled frame: clay must not carry a roof. Mutant: a contact search that reaches across a gap.
- No test of a trial's outcome, and none that names clay, pegs or this frame. Run `construction`, `substances` and the tree guards (`doc_citations`, `flow_boundary`).

**The owner looks at:** one clip of the four trials in a row on `frame_low`, each panel labelled, one thing named to watch: *does the roof come down because its posts are gone?* Then they drive through both themselves.

**Report:** each trial against its row; pieces, let-go tick and landing tick of the deck (counts here, prices from a hosted run); what `frame_low` does when the turret meets the plate, since today the whole plate leaves with it; whether any peg opened under no load. **The lane is done** when each trial has a verdict, whether or not the frame passed.

**Rules:** one bay, `scripts/serial-cargo` only, clippy with `--features dev_ui,bitprobe`, commit to `lane/post-frame`, never push. No windows, no sound.

## What the look asks for (28 December, from the page that draws the houses under the game's limits)

The town house and the hut were rebuilt with solid pieces, repeating pictures and nothing painted for one house, and photographed beside the rich ones (Blender, not the game). From 40 m on the two are hard to tell apart. Counts are MEASURED on those models, costs are guesses.

- **The weight to build is the middle one:** town house about 3,400 triangles, hut about 3,600. Lighter loses the steps of shingles and straw, and the roof reads as cloth even at 150 m. Lane 3 and lanes 5 and 6 hold to it.
- **Board courses under shingles 0.75 m** (three rows of shingles).
- **Not drawn while hidden:** faces between two standing parts (a quarter of the town house) and timber under a closed roof (another quarter). Both appear when their neighbour goes.
- **Window reveals are faces of their own,** with their own surface.
- **A broken edge shows its matter:** brick courses stand out by up to 6 cm and the plaster stops short of the edge. With today's 1.6 cm and plaster to the very edge a fallen piece looks like cut foam. It belongs to the drawing of a break, by material, and changes nothing a round or a hull meets.
- **Wear by position on the wall** (rain under eaves, damp at the foot, bare corners) is as good as a small picture for each house, costs no memory and differs from house to house.
- **Layers, 1024 squared, metres to a repeat:** plaster 2.4, brick 2.0, boards 1.5, shingle 3.0, tin 2.0, stone 1.7, clay 2.1, thatch 2.2, woven brushwood 2.4. Glass needs none.
- **Thatch, third version** (counts MEASURED on the hut, middle weight): 4,336 triangles against the second version's 3,658; the caps on the corners take the difference. One straw layer and 45 cut-out cards of loose ends, at eaves, corners and ridge only. The straw layer shows short cut ends, not long stalks, and is pale grey.
  - **Two kinds of roof:** stepped on the hut, smooth on the barn (steps only at eaves, ridge and corners). Both stand in one photograph of 1915.
  - **A corner is a column of round caps,** because a thatcher lays it apart from the slopes: each bundle is tied by its head on the hip and its cut ends are spread in a fan over both sides, from the eaves up. References with sources: `tmp/art/houses/sources.tsv`, rows `ref_corner/`. On the photographs there are 1 to 2 caps to a step (COUNTED on five roofs, by eye).
  - **The cap:** an arc of 0.42 to 0.49 m radius sunk into both slopes (0.35 to 0.42 on the barn), 12 to 15 cm thick at the cut end (10 on the barn), about 0.38 m apart, 19 triangles: 15 to a corner on the hut, some 9 on the barn. What makes it read as round: seven sides with no point in the middle, a dark cut end under a light top, the straw drawn lengthways from the head outwards, and ends sunk into the slopes. Five sides show their corners at 5 m; a lit cut end reads as a pillow; a hard edge reads as board.
  - **The shadow under a step ends raggedly by position,** worked out like the wear on the walls, and the lip frays the same way. That hides the straight edges of long triangles for no triangles at all. Stains and moss come the same way. The steps sag and wander by some 5 cm.
  - **The ridge ends in a rounded hood** over the topmost caps.
  - **A break in straw needs its own drawing:** torn outline, loose ends and the laths below, and a fallen piece that sags at its edges. A cap goes whole with the piece it sits on.
- **Still wrong:** a broken house draws 26,000 to 32,000 triangles, two thirds of them in fallen pieces.
