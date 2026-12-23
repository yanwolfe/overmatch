# Drawn rubble, a fresh look: the loose bricks are the chunks the server crushed, 2026-12-23

Subject: how broken buildings look in the game's building-destruction model, view only, game state only. Paper:
nothing built or run. READ: source at `be79a36a4` (drawn rubble) or `da29b3da8` (press law). MEASURED: a cited
run, or a count here over shipped data. DERIVED: arithmetic here. ASSUMED: chosen here. CLAIMED: another file's.

## 1. The premise is wrong
A baked joint is a cut of the bake through brick and mortar alike. When it parts, the server removes nothing:
both chunks keep their hulls and are drawn whole, their open faces already roughened by the relief. So a brick
shed there is drawn twice, and it starts on the one plane that by construction lies between two hulls. `parted`'s
7 cm, the sweep's inside rule and the tabs are its symptoms.

| Where loose bricks come from | What the record holds | Draw |
|---|---|---|
| A panel breaks up where it lands | nothing: a landed chunk stays whole (`press.rs` names the blow law as a StandIn) | nothing: a client guess is drawn twice and a joiner never sees it |
| The toothed edge of a crack | `Crack`, `Separate`: an area, no matter lost | its mortar as dust, once; no lump |
| Masonry crushed under a load | `Crushed(chunk, Lay)`: the chunk leaves, broken into its units, where it lay | **its units** |
| A round's or a blast's hole | `Dust`, `Hole`: a pool spent | as today, the round's own effects |

## 2. The choice (A): lumps come from `Event::Crushed` alone
- **Whose matter.** The crushed chunk's. The server removed it and its mesh is gone (`Fate::Dust`), so nothing
  is drawn twice. One layer of its units is drawn: those that cover its largest face lying flat, never more
  than it holds: 22.1 of 73.4 a house chunk (MEASURED here: `house_1`'s 72 brick chunks, mean largest face
  0.745 m², unit bed 0.26 × 0.13 m). The rest is the bed under them, which `press.rs`'s StandIn says bears nothing.
- **Where a brick starts.** An even draw over the chunk's own hull at the record's lay: the one volume the
  server has just emptied, so no server hull holds it. It falls by the law that exists.
- **Why it is seen.** In the owner's drive the press is a tank, which drives on: the bricks lie on open ground
  and top faces in its wake, where belts roll and strike them. Where a falling piece was the press it settles
  over them, and bricks under a slab's foot are what such a heap shows.
- **A late joiner** reads the same entry: the same lumps (seeded by construction and chunk), falling onto the
  heap as drawn at join, no dust. What belts did since is not replayed, as with track prints.
- **Against the wall's photograph.** A whole unit shows fired skin and clinging mortar, never the core a break
  face shows (`exposed`, sRGB (190, 92, 58), which its own label calls more saturated). Each lump takes
  `skin_linear_rgb`, the photograph's bricks' mean (sRGB (171, 106, 73) CLAIMED in `materials.ron`; linear
  (0.407, 0.144, 0.067) DERIVED), mixed toward the visual's `mortar_linear` by its own draw of `mortar_cover`.
  One flat tone a lump: at 18 m a brick is 14 px long (DERIVED: the study's 4 px for 70 mm on Low). Shadows as built.
- **Counts against 8,192 (READ).** The owner's drive: 1,770 to 2,100 (DERIVED: 80 to 95 chunks MEASURED ×
  22.1). Ten felled houses, not driven: 1,330 (DERIVED: 6 a house crushed by falling masonry, MEASURED as 18
  over three at an earlier commit of the law). Ten crushed to the last chunk: 15,880 (DERIVED), the nearest
  6,144 kept (READ `KEPT`). The table holds five whole houses.

## 3. Changes
Base: `main` with `da29b3da8` merged and `be79a36a4` rebased on it. About 300 lines out, 200 in (ASSUMED).

**`src/construction/view.rs`**
- `present_record`: for `Event::Crushed(c, lay)` write `crumbs::CrushedShown { construction, chunk, lay,
  age_ticks }`; `plugin` registers it. `opened`: the `Dust` arm takes `Crushed` too (a lone chunk holds no joint).

**`src/construction/view/crumbs.rs`**
- Delete `Seam`, `Rubble::seams`, `Rubble::clock`, `Scene::clock`, `Scene::parted`, `Scene::part`, `point_in`,
  `Crumb::crush`, `Crumb::splits_pa` and `Scene::tread`'s split branch: no shipped unit is split by a shoe (57 kN
  for a half brick, DERIVED, against the notes' 12.4 kN a station, CLAIMED), so mortar lumps were its one user.
- `Rubble::crack` keeps the site and its three early returns, then raises the joint's dust at once unless read
  late (`age > SEEN_S`): at `site.frame(joint.a) * joint.centroid`, volume `joint.area × units.joint ×
  dust_share`. No seam is kept and no lump shed.
- New `Rubble::crush(&CrushedShown, &Breakage, frame, raise)`: the site as in `crack`; `shed_by` or return; the
  lone chunk's frame is `lay.pose()` (`expect`: `Entry::admitted` refused a lay with no turn) about its baked
  centroid, x ↦ pose · (x − centroid); `ViewRng::seeded(construction << 32 | chunk)`; `matter.layer(largest of
  block.face_areas(), volume)` lumps, the leftover by its own share; each an even draw over the hull (its box,
  kept where `Block::outside` is 0), `matter.unit` whole or broken, the colour of §2, a yaw draw on the chunk's
  turn, `Place::falling(at, ZERO)`, and its share of `volume × matter.mortar_share() × dust_share`, none read
  late; then `Crumbs::shed`, still the one way in.
- `drive` reads `CrushedShown` beside `CrackShown`, before `follow_chunks`, which spends the chunk so its own
  hull is never swept. `stir` calls `make_room` every frame (it returns at once while there is room). Restate
  the module doc, the GLOSSARY entry, and the DERIVED figures in `CAPACITY`, `SWEPT_PER_FRAME` and `KEPT`.

**`crumbs/matter.rs`, `assets/materials/crumbs.ron`**
- Out: `loose_share`, `lump_m`, `unit_tensile_share`, `mortar_splits_pa`, `fines_share`, `look.sides`,
  `look.fines_m`, `Matter::{loose_per_m2, thickest, unit_splits_pa}`, `carrying_fraction`, the `bulk.blast` read.
- `lump_share` becomes `dust_share`: the same 0.5 `Unknown`, stated as the share of a joint's mortar raised.
- In: `skin_linear_rgb`, `Measured` from the pack's diffuse by whoever authors the row; `mortar_cover: (0.0,
  0.5)`, `Unknown` (ASSUMED; photographs of bricks out of a wall in this mortar settle it);
  `Matter::layer(face_m2, volume_m3)`, the face over the unit's bed with its joints, at most volume × units per
  m³; `Matter::mortar_share()`, 1 − Π unit/(unit + joint), 0.231 for the shipped brick (DERIVED).

**`crumbs/motion.rs`**: `Tread::load_n` out; the sweep test's doc speaks of a crushed chunk's units. `beds.rs`,
`draw.rs`, `crumb_mesh.wesl`, `rubble_dust.rs`: unchanged.

## 4. Tests, each with the mutant it kills
Both replace `a_seam_sheds_once_when_it_parts_whichever_event_opened_it`; the other five stay.
1. **A crushed chunk leaves one layer of its units where it lay, once, the same for a joiner.** Relied on by
   the look (nothing drawn twice, nothing born in a hull) and by the late joiner. Fixture: any shipped chunk
   whose substance has a row, at a lay away from and turned against its construction's frame. Asserts: no lump
   from `Crack` or `Separate` alone (mutant: joints shed); every lump's centre inside the hull placed by the lay
   (mutants: placed by the construction's frame or the drawn piece; centroid dropped); the count is
   `Matter::layer`'s and lump volume plus dust is at most the chunk's (mutants: every unit drawn; dust from the
   whole volume); a second frame sheds none; a second world shown the same record `SEEN_S` late holds the same
   starts and no `RubbleDust` (mutants: seeded from the frame's `ViewRng` or an entity; dust replayed on join).
2. **A cracked joint raises its mortar as dust once, whichever events opened it, and no lump.** Volume read
   from the joint and the row's owners. Mutants: `Separate` after `Crack` puffs again; a spent neighbour puffs
   it again; a joint's dust on join.

## 5. What to look for in the next pictures (same scout on the merged base, 18 m)
- At rest, before the tank: no tab in any face and no grey speck; about 130 bricks a house (DERIVED) on and
  beside the heap, where falling masonry crushed a chunk.
- As a track bears on a block: the block goes, the hull settles, about twenty bricks drop where it lay under
  one puff. At the drive's rate (0.44 to 0.53 chunks a second a tank, DERIVED) a 27 s clip leaves up to 300
  bricks in the wake (DERIVED); a pivot drags and knocks them aside.
- Colour: every loose brick within the wall's own range of tones, the palest reading as mortar. Absurd: a brick
  in a face of a chunk that still lies; bricks where no block went, or a block gone with none; a brick at rest
  in the air; a belt drawn riding on bricks; flicker inside a patch.
- Judge once: a loose brick is 250 mm (ASSUMED, the unit row) beside a wall pattern of 143 mm heads (MEASURED,
  `fracture.ron`). If it jars, the two disagree on the bond: a data question for the owner, not a view fix.

## 6. Why the others lost, and what each deletes from `be79a36a4`
- **B, dust alone (much smaller).** A crushed chunk and a cracked joint raise a puff; nothing lies. Deletes
  `crumbs/` (1,137 lines READ), the shader and most of `crumbs.rs`, about 2,000 lines (DERIVED). Lost: a block
  blinks out, and the owner's ask, rubble that a track moves, goes unmet.
- **C, the bed.** The crushed chunk stays drawn in the wall's own material, pressed to one course at its lay:
  colour, mortar and shadow match by construction, a joiner is free. Deletes `motion.rs`, `beds.rs`, `draw.rs`
  and the shader, about 1,900 lines, for some 150 in `view.rs` (DERIVED). Lost: nothing moves under a track.
- **D, mend the seams.** `parted` by face gap, a sweep that pushes out of hulls, bites off chunk corners to pay
  for the matter. Deletes nothing, adds 200 to 300 lines (ASSUMED): a fourth patch on a source that owns no
  matter (the lens's Compensation), and bricks still start between hulls.
- **E, a landing skirt guessed from drawn poses.** Drawn twice, absent for a joiner, a view rule in place of a
  server fact. Its true form is a server blow law recording `Crushed`, which A draws with no view change, as it
  would a round's `Dust` on standing masonry (left out: it needs the round's direction).

**Biggest risk.** A heap no tank has touched shows few bricks, since a collapse crushes few chunks: the skirt
grows where tanks drive. More at rest is a server law, outside this round's bound.
