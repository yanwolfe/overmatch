# The part kernel pick, checked (#437), 2026-12-12

Subject: the game's building destruction model, game state only: the refuting check in section 6
of DESIGN, `part-kernel-loads-2026-12-12.md`, whose pick (F3) solves a part's kernel with its
whole component, so only attachments hand it loads from the rigid part field. MEASURED: one run on
`460b17597` of a throwaway test, removed after the run; no game run. DERIVED: arithmetic here,
inputs named. NOTE is `hall-gable-at-rest-2026-12-12.md`; PLANK
`plank-fracture-premise-2026-12-12.md`. Long tables are in `part-kernel-check-2026-12-12/`.

## 1. Verdict: not refuted

| arm | refuted if | MEASURED |
|---|---|---|
| 1. every component at rest | any bond cracks; absurd past 0.5 in a wall | no failure in 137 components; walls at 0.024 to 0.072 in tension |
| 2. the wedge removed | any bond cracks | the inner_north wall cracks nothing, 0.065 at worst in tension |
| 3. `factor.ops` of hall_1's walls | past 1 M each | 0.45 M to 0.63 M |
| 4. single-chunk removals | an observation | 43 of 448 holes change, all to fewer cracks |

One finding beyond the four arms: F3 judges the seams on element lines joint by joint, which no
kernel did before, and at rest a lintel's end reads 0.46 of its shear hold (section 3).

## 2. How it was run

- F3 as DESIGN section 4 states it: a set is the standing, unburied chunks of one component
  that touching seams join; its loads are `Graph::interface_loads` with every joint inside one
  component left to the kernel as an edge; `Kernel::of` and `Kernel::hold` unchanged. Today's
  boundary is the code as it stands: one kernel for each part, loaded by `Assessment::chunk_loads`.
- A ratio is a bonded edge's demand over its capacity as `Kernel::hold` judges it: peak tension
  over the joint's tensile strength (mortar's 690 kPa for brick), or peak shear over its cohesion
  plus friction on its compression. Past 1 it cracks. NOTE's utilisation is the tension ratio.
- The harness reproduces NOTE under both boundaries (MEASURED). Today: the four hall gables at
  0.932, 0.729, 1.131 and 0.897, joints 874 and 879 at 780,325 and 708,511 Pa. F3: the walls at
  0.036, 0.053, 0.066 and 0.072, their gables inside them at 0.012, 0.021, 0.021 and 0.014.

## 3. Arm 1: every component at rest

- The 10 shipped constructions hold 137 components, each one set at rest. Under F3 none cracks
  (MEASURED). Under today's boundary, 2 bonds of 191 parts' kernels crack: 874 and 879.
- Only house_1 and hall_1 hold a component of more than one element (MEASURED). In the other
  eight each F3 kernel is its element's, and the worst ratios match today's to the digit: DESIGN's
  "the pick changes nothing there" holds.
- The ten walls (MEASURED; `elements` counts those with chunks above grade):

| wall | elements | chunks | worst tension ratio (joint, where) | worst shear ratio (joint, where) |
|---|---|---|---|---|
| hall_1 east | 7 | 64 | 0.054 (145, inside pier_1) | 0.222 (49, pier_1 to sill_1) |
| hall_1 west | 7 | 67 | 0.043 (327, inside pier_1) | 0.158 (373, sill_1 to pier_2) |
| hall_1 north | 6 | 64 | 0.036 (423, inside pier_0) | 0.173 (399, inside pier_0) |
| hall_1 south | 6 | 64 | 0.053 (645, inside lintel_0) | 0.323 (613, pier_0 to lintel_0) |
| hall_1 inner_north | 6 | 57 | 0.066 (808, inside lintel_0) | **0.460** (809, lintel_0 to pier_1) |
| hall_1 inner_south | 6 | 61 | 0.072 (963, inside lintel_0) | 0.360 (964, lintel_0 to pier_1) |
| house_1 east | 9 | 18 | 0.024 (30, lintel_2 to pier_3) | 0.106 (3, pier_0 to sill_0) |
| house_1 west | 7 | 20 | 0.024 (74, lintel_1 to pier_2) | 0.134 (71, sill_1 to pier_2) |
| house_1 north | 5 | 20 | 0.026 (140, inside gable) | 0.169 (97, inside pier_0) |
| house_1 south | 5 | 13 | 0.028 (200, inside gable) | 0.196 (175, lintel_0 to pier_1) |

- **Not absurd on DESIGN's measure:** in tension, the walls sit at 0.024 to 0.072, an order
  under its 0.5. The attachments' plane does not bend them.
- **In shear, eight walls' worst sits on an element line, a lintel's or a sill's end;** the three
  highest are lintel ends: 0.460 on inner_north's 0.014 m² end face, then 0.360 and 0.323
  (MEASURED). These are NOTE's lintels, laid the opening's width and held by mortar at their
  ends. Today only the part law judges those joints, as whole interfaces; under F3 the kernel
  judges each one too: DESIGN's second attack on F3 ("two askers for one seam"), now with a
  number. DESIGN's 0.5 names no shear; read against it, 0.46.

## 4. Arm 2: the wedge

- inner_north/gable_1 is one chunk, 321, of 57.7 kg (MEASURED). With it removed, the part law's
  tick (`rebuild`, then `settle`) fails nothing (MEASURED).
- **F3: nothing cracks.** The inner_north set (56 chunks, 336 unknowns) reads 0.065 at worst in
  tension (808) and 0.452 in shear (809, the lintel end); gable_0's own joints at most 0.017
  (MEASURED). The other three sets beside the wedge (west/rafter_11, ridge_1, ridge_2) are one
  chunk each, with no bond to judge.
- Today, on the same field: the first pass cracks 874 and 879 (768,492 and 696,327 Pa), and
  `Assessment::advance`, every pass, cracks 874, 879, 881 and 891 (741,524 and 1,195,308 Pa):
  NOTE's "in play" to the pascal (MEASURED).

## 5. Arm 3: the cost

| wall | chunks | unknowns | factor entries | `factor.ops`, F3 | today: its elements' summed | today: gable_0's |
|---|---|---|---|---|---|---|
| east | 64 | 384 | 9,948 | 545,084 | 484,930 | none |
| west | 67 | 402 | 10,515 | 591,863 | 456,757 | none |
| north | 64 | 384 | 10,056 | 557,288 | 316,956 | 17,124 |
| south | 64 | 384 | 10,596 | 630,404 | 343,128 | 16,063 |
| inner_north | 57 | 342 | 8,613 | 454,641 | 257,077 | 18,530 |
| inner_south | 61 | 366 | 9,525 | 547,697 | 309,309 | 16,063 |

MEASURED: each kernel factored at rest.

- **Every wall is under 1 M: not refuted.** Five of six pass DESIGN's estimate of 0.2 to 0.5 M,
  the worst by 26 %. At PLANK's 0.47 ns an operation, 0.21 to 0.30 ms a factor where DESIGN wrote
  0.10 to 0.24 (DERIVED).
- A wall's refactor is 1.1 to 1.8 times its elements' today when the whole wall changed (DESIGN:
  1.3 to 3.4), and 25 to 39 times gable_0's alone when only the gable did (DESIGN: 10 to 50)
  (DERIVED from the table).
- DESIGN's worst tick, a hull in two hall walls with three hole passes, becomes 2 × 4 × 0.30 =
  2.4 ms where it wrote 1.9; its mean, the drive's 992 kernels each a hall wall at 0.63 M, 0.15 ms
  a tick where it wrote 0.12 (DERIVED).

## 6. Arm 4: the owner's table

Each unburied brick chunk of house_1 and hall_1 removed alone from the design at rest; the part
law's tick as `Assessment::advance` runs it; then the first pass of `holes` beside the hole under
both boundaries, on the same field and state (MEASURED; per removal in the folder's
`removals-house_1.md` and `removals-hall_1.md`):

| | house_1 | hall_1 |
|---|---|---|
| removals | 71 | 377 |
| the part law fails first: the hole waits a tick, alike under both; not compared | 6 | 9 |
| both hold | 64 | 326 |
| F3 holds where today cracks | 1 | 40 |
| both crack, F3 fewer | 0 | 2 |
| F3 cracks where today holds | 0 | 0 |
| bonds cracked: today, F3 | 1, 0 | 77, 2 |
| joints separated: today, F3 | 0, 0 | 51, 2 |

- **43 of 448 holes change, 42 of them in hall_1, every one to fewer cracks** (MEASURED).
- Of today's 77 hall cracks, 75 lie inside the four gable_0 elements, which sit at 0.73 to 1.13
  before the event; the other two lie inside the pier or lintel the chunk was removed from (451 at
  2.54 MPa, 645 at 754 kPa), as does house_1's one (100, inside north/pier_0, at 935 kPa). The
  removals that change are in gables (20), piers (20) and lintels (3).
- F3's two cracks are new joints, both a lintel's end in shear, each after removing a pier chunk
  that end bears on: 778 (pier_0 to lintel_0, 0.0014 m², 255 kPa against 165) and 809 (lintel_0
  to pier_1, 0.014 m², 270 kPa against 165). Today those two removals crack three gable bonds
  each instead.
- What the owner would see in these removals: DESIGN's section 5, item 1, the hall's gables
  staying whole when a brick beside them goes; and its item 2's seam on an element line cracking
  by itself twice, both at a lintel's end.

## 7. Decisions and limits

- The test lived in `parts::kernel` for the run, a child module so it could read each kernel
  edge's stress, and is gone: the commit holds this report and its tables, no code.
- The 15 removals the part law answers first are left uncompared: what the hole meets a tick later
  depends on the part law's cascade, alike under both boundaries.
- Not checked: landings, the `Gravity` preload, any hole pass after the first, a drive, a clock.
  The lintel ends' shear bears on DESIGN's section 8, the lane for the generator's lintel bearing.
