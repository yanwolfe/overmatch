# hall_1's inner north gable at rest (#437), 2026-12-12

Subject: the game's building destruction model, game state only: a brick gable's mortar bonds,
judged at chunk scale while the hall stands. MEASURED: a run on main at `f1087bfcd` (throwaway
tests, not kept). DERIVED: arithmetic here, inputs named. READ: a cited file. DOC is
`.agents/docs/design/construction-destruction.md`. A utilisation is a bond's peak tension over
mortar's 690 kPa.

## 1. Verdict: a law, not data

- **Reproduced on main.** inner_north/gable_0's kernel, asked at rest as a hole asks it
  (`Assessment::chunk_loads` on the at-rest field, then `Kernel::hold`), cracks joint 874 at
  780,325 Pa and joint 879 at 708,511 Pa (MEASURED): the plank lane's numbers to the pascal.
- **The cause is the kernel's boundary.** The kernel takes the forces its part's interfaces
  carry in the rigid part field as fixed loads (DOC, "Limits": "its event loads come from the
  rigid part field"). That field spreads each pier's support along its whole top, so the gable
  must bend to carry its heavy middle out to them. Solved as one body with the wall under it,
  under the same outside loads, the same gable holds at 0.021 (MEASURED).
- **Nothing moved.** No data or law changed, and the guard is not landed: it is red on main for
  this cause (section 5). The law change goes back to the orchestrator.

## 2. The two joints (READ `assets/constructions/hall_1/hall_1.construction.ron`)

Both lie at the gable's bottom (its base at y = 3.15 m), over and beside the 2 m doorway
(x from −1 to 1):

- 874: chunks 312 and 314, 0.011377 m² at (1.40, 3.17), normal (−0.88, −0.47): a sliver of the cut.
- 879: chunks 314 and 315, 0.044352 m² at (−0.40, 3.24), normal −X: a face 0.18 m high
  (DERIVED: its area over the 0.25 m wall). It carries 25.5 kN of pull along the wall (MEASURED).

## 3. Ruled out

- **Mortar's strength.** 690 kPa is labelled Measured and sourced, not tuned (READ
  `assets/materials/materials.ron`: claimed from Brick Industry Association Technical Note 3A,
  Table 7, Type N cement-lime mortar, normal to the bed joints; 349 to 919 kPa across mortar
  types). No type holds once a hole is made: one bond then reaches 1.195 MPa (section 4).
- **The lintel's bearing.** The generator lays the lintel exactly the opening's width, held by
  mortar on its two ends and nothing under them (READ `tools/src/construction/house.rs`,
  `wall_elements`). In the rigid field it hangs from the gable: 3.14 kN of its 8.14 kN pulls the
  gable down (MEASURED; weight DERIVED from its chunk masses). With that pull taken off, 874 still
  cracks, at 1.076 (MEASURED). A lintel pressing up at the base's mean pressure (22.5 kPa, the
  piers carrying the rest in their own proportions) is about the most a lintel part could give in
  this field; it leaves the four hall gables at 0.48 to 0.67 (MEASURED), six to eight times the
  next element's 0.081. A real lintel part presses less than that: its support is the gable joint
  in series with its own bearings, and it carries its own weight first (DERIVED from the joint
  law's series compliance). A built lintel bears on its jambs (no source read here), and the
  generator states no bearing: a missing construction truth, but not this cause.
- **The gable's own construction.** One 11.5 m element over two piers and the doorway, cut at the
  buildings' 0.8 m pitch. All four hall gables sit near the limit (table below); the cut's small
  faces at the bottom decide which one crosses. Solved with their walls, the same chunks hold at
  0.012 to 0.021 (MEASURED).

## 4. The cause, measured

Forces on inner_north/gable_0 in the rigid field at rest (MEASURED): pier_0 and pier_1 hold it up
with 32.96 and 31.86 kN and squeeze it inward with 2.47 and 2.49 kN; the lintel pulls 3.14 kN;
the rafters on its rake press 5.87 kN each, the wedges 2.30 kN each, the ridge beam 0.77 kN; it
weighs 44.55 kN (DERIVED from its 4,541 kg).

pier_1's support rises outward along its top, from 20.0 kPa at x = 1.21 m to 34.8 kPa at
x = 5.29 m (MEASURED), so its 31.86 kN acts at x = 3.64 m. The 32.2 kN of load on the gable's
east half acts at x = 2.17 m (DERIVED: its weight, 22.3 kN at 2.14 m from the outline and the
brick's 1845 kg/m³; the rafter's 5.87 kN at 3.42 m; the wedge's 2.30 kN and the lintel's 1.38 kN
at 0.58 m; the ridge's 0.35 kN at 0). Less the thrust's 1.7 kN·m, that offset leaves about
44 kN·m of sagging moment on the gable's 1.33 m by 0.25 m middle section: about 0.59 MPa at its
bottom by beam theory (DERIVED, Z = b h²/6), 0.86 of mortar's. The chunk faces at the gable's
bottom read 0.71 and 0.78 MPa.

| wall | as the game asks | lintel's pull off | lintel at the base's mean pressure | the wall as one kernel: gable, wall |
|---|---|---|---|---|
| north | 0.932 | 0.889 | 0.508 | 0.012, 0.036 |
| south | 0.729 | 0.708 | 0.476 | 0.021, 0.053 |
| inner_north | **1.131** | **1.076** | 0.675 | 0.021, 0.066 |
| inner_south | 0.897 | 0.888 | 0.669 | 0.014, 0.072 |

MEASURED: the worst utilisation in each gable_0 kernel. The last column solves the wall's unburied
chunks as one kernel, its buried chunks the anchors, every joint to a chunk outside the wall
loaded from the same rigid field.

**In play** (MEASURED, `breakage::run_laws` on the hall at rest). Wearing away the 58 kg wedge
above the gable (inner_north/gable_1) cracks four of the gable's bonds in tension in that tick:
874 at 768 kPa, 879 at 696, 881 at 742 and 891 at 1.195 MPa. Wearing away pier_1's top chunk
under the gable's far end cracks nothing: the support it took lay furthest out.

The same rigid-field loads reach every kernel reader (READ `src/construction/fracture/parts.rs`):
`Assessment::holes`, `Assessment::landing`, and `Gravity::get`, the gravity preload the block law
reads (`src/construction/fracture/bound.rs`).

## 5. The guard, handed over

`every_element_holds_its_own_weight_at_chunk_scale`, for `fracture/parts/tests.rs`: each part of
several chunks of every shipped construction, its kernel asked at rest as a hole asks it, cracks no
bond. The plank lane's `every_member_holds_its_own_weight_at_chunk_scale` (`ed3ae2f43`, unmerged)
folds into it by dropping its `Grain::Laid` filter. Run on main over the 50 such parts of the 10
shipped constructions (MEASURED): one fails, inner_north/gable_0; hall_1's other gables sit at 0.93,
0.90 and 0.73; every other part is at 0.081 or less (house_1's north gable). It is red on main for
the cause above, so it lands with the law change as its acceptance test.

## 6. For the law change

Two compatible boundaries, neither built here: the kernel's interface joints as edges to the
neighbouring parts' motion rather than as forces; or the event solved over the part together with
the parts it is bonded to, the form section 4's last column measured. Either must hold every shipped
element under the guard.
