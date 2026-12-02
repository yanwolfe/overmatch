# Ram breakup: why a rammed brick wall leaves single-chunk heaps, and the honest levers (2026-12-02)

Subject: the game's building-destruction model, game state only (building cells, chunks, mortar
joints, bonds, loose pieces; a tank's hull and belts as contacting bodies). This note builds
nothing. It answers one question, names candidates, and states the counts that would decide them.

Every number is MEASURED (a drive or a file, named) or DERIVED (inputs and derivation in "Worked
numbers", W1–W10). Authored data keeps its authored label in code font. "The counts" is
`.agents/scratch/landing-bearing-counts-2026-12-02.md`; the ram is house_0046 in its drive ram-a,
one tank at a held 15 km/h (4.17 m/s). A candidate is a corrected reading, a missing law term, or
construction or material data; no size rule, no count limit, no number chosen for a look.

## The answer

1. **A single piece is already a lump.** A chunk is one baked cell: about 13.5 L, seven bricks,
   25 kg (bake, `tools/constructions/house_1.house.ron`; mass DERIVED W1). Nothing comes out
   smaller, so a heap of single-chunk pieces is a heap of seven-brick lumps.
2. **The mortar as authored cannot hold a lump through a knock.** One joint holds 8.7 kN in shear
   and 36 kN in tension (DERIVED W1). Two lumps meeting at 1 m/s, a 5 cm fall, read 38 kN; the hull
   at 15 km/h reads 324 kN (DERIVED W2). The smallest lump parts at 24–35 kN (DERIVED W4). So what
   the ram cuts loose is reduced to single cells within its next one or two knocks: landings make
   314 of the ram drive's 429 single-chunk pieces (MEASURED, the counts).
3. **Mostly that is right for this mortar.** A hull strike at 15 km/h equals dropping the lump
   0.89 m onto a steel plate, 5 to 13 times over what the joints hold under every reading and
   either mortar below (DERIVED W5). Weak-mortar brickwork does come apart at such a blow, and in
   the world it comes apart finer than our cell.
4. **Two readings make knocks read harder than they are.** The contact peak is elastic at 3 to 11
   times the pressure at which brick crushes (peaks 1.2 to 2.7 times high); and a lump meeting the
   belt, which the solver carries on the running gear's own soft law, is read as meeting a rigid
   plate (14 to 37 times the belt's own force) (DERIVED W2, W3, W6).
5. **One data fault, and it is the larger lever.** The Brick seam's numbers come from two
   different mortars: its tension is a modern code value for cement-lime mortar, its shear is a
   laboratory wall built with weak mortar. No one mortar is 4.2 times stronger in tension than in
   shear cohesion; measured joints are the other way round. Which real mortar the houses have is
   a construction choice, and it is the owner's.
6. **Forecast.** The two readings together remove roughly a tenth to a third of single-chunk
   pieces in a ram (DERIVED W8). Under a tank that keeps working, lumps survive in the track lanes
   only with the belt reading corrected and a cement-lime seam together; the bound is 111–137
   awake pieces a tank against 215 today (DERIVED W8; 215 MEASURED,
   `.agents/scratch/capacity-rerun-2026-12-02.md`).

**Decision.** Run the counts K1–K4 first (one instrumented ram drive and offline tables; no
shipped change). Then: correct the belt reading if K1 passes; correct the seam to one mortar on
the owner's answer; add the crushing term only if its replay passes; leave the rate factor out;
park the order-of-failure question behind its replay. Path 1's law stays as it is.

## What all three paths read

**The piece-size floor.** `pitch_m` 0.21 (`Resolution`) and `keep_share` 0.82 (`Taste`) bake
house_1 into 1,077 chunks and 3,240 joints, one cell through the 0.25 m wall (MEASURED, bake). The
cell is the floor on piece size and no law here moves it.

**The seam** (`Seam`, `src/construction/fracture.rs`; `"mortared": Seam("Brick")`,
`assets/materials/attachments.ron`; values `assets/materials/materials.ron`). A joint is judged on
static strength by `JointStrength::limits`: Tension if its peak tension passes `tensile`, else
Shear if its shear passes `cohesion + friction × compression` (`Kernel::hold`).

| Field | Value, label as authored | What the source is | Checked against |
|---|---|---|---|
| `tensile` | 0.69 MPa, `Measured("CLAIMED…")` | Modulus of rupture normal to bed joints, solid units, Type N portland cement-lime, TMS 402 by BIA TN 3A Table 7; 349–919 kPa over mortar types | Confirmed as a code design value for new masonry (search summary; primary not read). Not a measurement of an old wall: field lime-mortar masonry reads 0.03–0.35 MPa flexural bond, and `f'fb = 0.03 f'j` (Almesfer et al. 2014, read primary) |
| `shear_cohesion` | 0.165 MPa, `Measured` | Triplets, Segura et al. 2021, the "C" masonry | Confirmed, read primary. That masonry is extruded brick in a cement mortar of 2.53 MPa; the paper's lime masonry reads 0.167 MPa; the paper calls both "low strength mortars". Field classes: 0.1 (mortar under 1 MPa), 0.3 (1–2), 0.5 (2–5), 0.7 MPa (5–7) (Almesfer, read primary); 0.1–1.8 MPa over van der Pluijm's joints (search summary) |
| `fracture_energy` | 10 J/m², `Measured("CLAIMED, not read…")` | van der Pluijm by Lourenço, 5–20 J/m² | Inside the range (search summary) |
| `shear_fracture_energy` | 28.4 J/m², `Derived` | Segura, same triplets | The paper's Table 3 reads 33 J/m² (C) and 70 J/m² (lime), read primary; inside van der Pluijm's 10–250 |
| `friction` | 0.65, `Unknown("CLAIMED, not read in full…")` | – | The cohesion's own triplets read tan 36.27° = 0.73 (C) and tan 33.71° = 0.67 (lime), read primary; the row could take its friction from the source of its cohesion |
| `youngs_modulus` | 8.6 GPa, `Derived` (`E = 700 f'm`) | TMS relation | Field lime masonry reads `E = 294 f'm` (Almesfer, read primary): 2.4 times softer, which lowers an elastic peak to 0.70 of itself (DERIVED: peak ∝ E^0.4) |
| `compressive_strength` | 36.5 MPa, `Measured` (unit) | – | Not rechecked. Segura's bricks read 18.0 and 27.9 MPa |
| `tensile_dif` | 3.1, `Measured("CLAIMED, not read…")` | Burnett et al. 2007 | Confirmed as reported, at about 1 /s on eight specimens; the authors call it "apparent" (search summary). Read today only by the scab law (`Spall::of`) |

**The mismatch.** The row is as strong in tension as modern code cement-lime masonry and as weak
in shear as a laboratory wall of weak mortar: tension 4.2 times cohesion (DERIVED 0.69 / 0.165).
Measured joints read cohesion above tension: the modelling default is `c = 1.4 f_t` (Lourenço and
Rots, search summary), and the field classes pair 0.03–0.35 MPa of flexural bond with 0.1–0.7 MPa
of cohesion. A mortar that reaches 0.69 MPa in flexure reads 0.5–0.7 MPa in shear, three to four
times the row; a mortar that reads 0.165 MPa in shear reaches 0.03–0.35 MPa in flexure, a half to
a twentieth of the row. No public source found gives the sizes of lumps a rammed or fallen brick
wall leaves; salvage sources say only that lime-mortared bricks part cleanly and cement-mortared
ones do not.

## Path 1: the standing wall at the hull (75 % of joints, 15 % of single-chunk pieces)

**Laws.** `construction::breakage::bounded`: `bound_contacts` → `pressing` (the cells the hull
presses this step form blocks) → `Standing::give_along` picks `Way::ShearOut` or `Way::Shed` by
least force (`holding`, `JointStrength::translation_resistance`) → `price` → `Price::spent` when
the work taken reaches the price → `cut` separates the plug's boundary joints; its inner joints
stay. Then the placed owner's law reads the remainder under weights.

**Data and labels.** The seam above. `BEHIND` cos 45° (`Derived`), `SAME_SIDE` 0.99
(`Resolution`), the push division κ = 1 and the neighbour's bearing on a sliding plug (both
`StandIn`, `fracture/bound.rs`), one generation of blocks a step (`Resolution`, 32 Hz).

**Completeness.** The price never limits a ram: the hull carries 495 kJ against about 1.5 J a
joint (DERIVED W7), so a block is cut in the step that presses it and the hull advances 0.13 m a
step, half the wall's thickness (DERIVED 4.17 / 32). What the cut releases is therefore set by
which cells the hull's shape presses in one step. Across the drive it makes 145 pieces, 64 of them
single, from 1,142 cut joints (MEASURED), so its groups hold between 2 and 8 cells (DERIVED W8),
the stock that paths 2 and 3 reduce. The term a physicist would miss is the wall's bending under
the push ("a standing construction's structure check hears no contact",
`.agents/docs/design/construction-destruction.md`); it would crack joints farther from the hull
and release larger panels that then land, so it would not lower the count of single pieces.

**Outcome.** Complete for this question. Not a lever.

## Path 2: landings on moving pieces (15 % of joints, 44 % of single-chunk pieces)

**Laws.** `debris::crumble`. `landings`: a point closing faster than the rest speed strikes
`min(effective_mass × closing_speed, impulse moved along the normal)`; the rest of its transfer is
a press. The rest speed is Avian's `SleepThreshold::default()` linear 0.15 times
`PhysicsLengthUnit::default()` 1.0 (vendor `dynamics/rigid_body/sleeping.rs`,
`dynamics/solver/plugin.rs`; no shipped code found setting either); closing speed is
`ContactConstraintPoint::normal_speed`, the pre-solve relative normal speed; effective mass is
`ContactNormalPart::effective_mass`, both bodies' masses and rotary terms
(`ContactNormalPart::generate`). Blows on one (collider, other collider) sum to a patch;
`landing_force` peaks it by `contact_law::peak_force`, an elastic Hertz impact with `m = |J| / v`;
`meets` chooses the other side. `Assessment::landing` holds peak and presses as forces, balances
them by the group's rigid acceleration and judges every joint; `crumble` re-solves up to `PASSES`
16 times, a touched fragment then taking its mass share of the force; cracks pay `crack_work`
`G × A`, capped by the group's compliance share of `½ Σ |J| v` (`touches`).

**Data and labels.** The seam. The chunk's curvature, its equal-volume sphere (`StandIn`,
`Contactor::chunk`). `PASSES` (`Resolution`). The rest speed has no label: a solver sleeping
default doing a second job as the line between a press and a blow.

**What a group of 2–9 does at 1–3 m/s** (DERIVED W2, W4, W10). The peak is 38–144 kN at 25 kg of
effective mass and grows as mass^0.6. The smallest lump opens in bending at 24–29 kN and slips at
35 kN, so the overload is 1 to 6: the marginal range, where readings and data decide. Contact
lasts 1.9–2.4 ms, 5 to 12 times a wave's crossing of the group, so the held-force field with
rigid acceleration is a fair closure for these groups. Energy does not decide: a crack costs
0.5–1.5 J against 12.5 J at 1 m/s, so the cap rarely binds and sharing it differently changes
nothing. Force against strength decides.

**Completeness.** Three terms are missing; the first has a form.

1. *Crushing.* The elastic law reads a mean contact pressure of 96 MPa at the rest speed and
   204–317 MPa at 1–3 m/s against a unit strength of 36.5 MPa; crushing begins near 0.011 m/s
   (DERIVED W9; Johnson §11.5). Past it the patch flows at about constant pressure and the peak is
   `P = v √(2π R p m)`, lower by 1.2 to 2.3 times at 1–3 m/s (DERIVED W3). The measurement lane
   read the same at one knock: 290 MPa against 86 MPa, 31 % lower
   (`.agents/scratch/release-and-blow-measurements-2026-12-02.md`, DERIVED there).
2. *The order of failure as the force rises.* A pass cracks every joint over its limit at the
   peak, on the body as it was at first touch. A crack crosses a joint in 0.3–0.4 ms, a quarter to
   a half of the rise (DERIVED W10), so the first joint to fail sheds part of the load before the
   others reach their limits. The truth lies between "one at a time" and "all at once"; MEASURED,
   25 cracking landings at 1–3 m/s make 153 cracks, 6.1 each.
3. *Loading rate.* A joint loaded to its strength in 1 ms strains at about 0.08 /s (DERIVED W10).
   The only source for a rate factor in mortar joints is the one its own authors call apparent.

**Outcome.** Mixed. At 1–3 m/s the breakup follows the seam's weak shear and an elastic peak
outside its range; with both corrected, part of these lumps hold.

## Path 3: the tank as a rigid side (10.5 % of joints, 41 % of single-chunk pieces)

**Laws.** The same landing law; `crumble::meets` returns `Contactor::RIGID`, flat, for "any other
body (a hull, a turret, a belt run)".

**Data and labels.** `Contactor::RIGID` (`StandIn` for the body's stiffness, which no body data
carries). The seam.

**Completeness.**

- *Energy sharing.* Against a rigid side the group keeps the whole of `½ Σ |J| v`; with armour
  steel's stiffness it would keep 96.1 % (`.agents/scratch/landing-energy-share-report.md`). A
  25 kg lump met at 4.17 m/s brings 217 J against 0.5–1.5 J a crack (DERIVED W7). Not a lever.
- *Impact against push.* A point strikes only while it closes faster than 0.15 m/s; once the lump
  moves with the hull its transfer is a press. That is the right form, and the first touch at
  4.17 m/s is a true impact, a 0.89 m drop onto steel.
- *The hull.* Rigid and flat is fair for plate against brick. The peak is 324 kN elastic, 186 kN
  with crushing at the row's dynamic strength, against 24–35 kN: 5 to 13 times over (DERIVED W5).
  MEASURED, 20 landings at 3–6 m/s make 180 cracks, 9.0 each: one strike breaks a whole group.
  Right for the material under every candidate here.
- *The belt.* Wrong reading. A loose piece meets the belt's run through a compliant solver
  contact carrying the running gear's law (`track::soft_run::SoftRun`,
  `avian_ext::compliance::ContactCompliance`; in the vendored solver
  `ContactNormalPart::compliant` and `::spring`, the spring arm of
  `ContactNormalPart::solve_impulse`). The landing law then prices the same contact a second time
  as Hertz on a rigid flat. One cell's Hertz contact is 89 times stiffer than the fixture tank's
  whole running gear; the belt's own law gives about 23 kN a link at 4.17 m/s where the reading
  gives 324–851 kN (DERIVED W6). The contact has one stiffness and the solver already resolved it.
  The counts do not say what share of path 3 came through the run: their kind 4 holds hull, run,
  stop and turret together.

**Outcome.** A hull strike is right for the material. The belt's share is a misreading of unknown
size.

## Candidates

Forecasts are DERIVED (W8) from MEASURED bases: ram drive 494 pieces, 429 single, 705 chunks;
single-chunk pieces by event, ram: moving piece 164, tank 150, cut 64, placed release 43, moving
split 8; junction drive 794 pieces, 759 single (moving piece 379, tank 149); 215 awake a working
tank. A single-pass ram overstates what a reading alone saves under a working tank, which meets
the same lumps for minutes.

| | Kind | Form | Single-chunk pieces, ram drive | Awake a working tank |
|---|---|---|---|---|
| **A. The belt read by its own law** | Corrected reading, path 3 | `meets` gains a third outcome for a collider whose contact carries its own law: its points form no patch, and their transfer is a press at the largest substep force the solver applied. No new data | At most −150 × the run's share. No share is measured; by frontal width alone 0.39, so −59 (429 → 370, −14 %) | 175–207, by the same share from 0.39 to 1. "At most": the belt's 23 kN a link still passes the row's 8.7 kN shear |
| **B. Crushing limit on the peak** | Missing law term, paths 2 and 3 | `peak_force` returns the lesser of the Hertz peak and `v √(2π R p m)`, `p` the weaker side's crushing pressure. The row already holds one (`compressive_strength × compressive_dif`, 86 MPa); codes give 1.5–2 times the static strength under local bearing and tests up to 3, so `p` lies in 55–110 MPa | A tenth to a third of piece-on-piece cracks: −16 to −54 (375–413, −4 to −13 %). Hull strikes unchanged | 181–210 |
| **C. One mortar for the seam** | Material and construction data, all paths | The row takes every seam number from one mortar. *Cement-lime*: tension stays 0.69 MPa, cohesion 0.5–0.7 MPa, mode II energy with it. *Weak lime*: cohesion stays, tension 0.03–0.35 MPa, modulus lower | *Cement-lime*: down by at most the share of landing cracks that fail in Shear today, which is not counted (K2). *Weak lime*: up, toward every fallen chunk single (429 → at most 705) | *Cement-lime with A*: a lump in a track lane holds (joint shear 26–37 kN over the belt's 23 kN); bound 111–137. *Weak lime*: up to about 240, and more wall falls |
| **D. Order of failure as the force rises** | Corrected reading, paths 2 and 3 | A pass stops at the first limit reached as the force climbs, cracks there, and re-solves | No forecast before its replay | – |

Not candidates:

- **A rate factor on joint strength.** One source, which its authors call apparent. Stays out
  until a second source reads it.
- **Wall bending under the hull** (path 1). Would not lower the count; a known limit.
- **A coarser cell.** `pitch_m` is a `Resolution`: pieces go as 1 / pitch², so 0.30 m gives 0.49
  of the pieces, and who breaks barely moves (overload ∝ pitch^0.2, 1.07 times; DERIVED W8). It is
  a cost decision that changes how every break looks, not a truth about brick. Held as the
  owner's fallback.

## The counts, each with its go line

All on the counts' instrumentation branch, never merged. The ram drive repeats exactly (ram-a and
ram-b, 10,995 lines, 0 differ, MEASURED), so one drive is a count.

| | Count | Go line, stated now |
|---|---|---|
| **K1** | One ram drive and one junction drive with the landing line naming the tank collider's kind (hull, run, stop, turret). Report path 3's cracks and single-chunk pieces by kind and closing band | **A is built** if the run's patches make at least a quarter of the single-chunk pieces made against the tank in either drive (30 of 117 in house_0046, or 38 of 149 in the junction drive). Below both, A is logged as a wrong reading with its measured size and not scheduled |
| **K2** | From the existing logs if the landing failure line carries its cause, else the K1 drive: landing cracks by cause (Tension, Shear) × what was landed on × group size (2–9, 10 and over) | **C is expected to move landings** if Shear is at least a third of landing cracks in groups of 2–9. C is a data correction either way; this line sets only the forecast |
| **K3** | The K1 ram drive with `REST_DIAG_MIN=2`, then each cracking landing of a group of 2–9 replayed offline, one tick, under: crushing at 36.5, 86 and 110 MPa; run patches as presses; cohesion 0.5 and 0.7 MPa; tension 0.1 MPa; the order of failure. Report cracks, fragments and single-chunk pieces per arm and closing band | **B is built** if at 86 MPa piece-on-piece landings crack at least a fifth fewer joints, and house_0005's toppling wall keeps at least a third of today's 3,947 first-pass cracks over its 42 landing ticks (the landing design's own line). **D gets a design** if it cracks at least a third fewer at 1–3 m/s under the same wall condition. Else each is recorded beside `peak_force` or `crumble` as a known approximation with its measured size |
| **K4** | From the existing `tanks` and `landsum` lines: each piece-on-piece cracking landing classed by whether either piece touched the tank in the 8 ticks before | If at least half did, path 2 is hull-driven in a ram, and what a fall alone does to lumps is read from the felling drives instead |
| **K5** | Each built candidate as an arm against the base on the ram drive: chunks fallen, pieces, single-chunk pieces by event | **A confirmed** if single-chunk pieces made against the tank fall by at least 0.8 of the run's K1 share and chunks fallen stay within 10 % of 412. **B confirmed** if the drive ends at 413 single-chunk pieces or fewer with those made against the tank within 10 % of 150. **C** has no pass line: its drive is an observation for the owner (pieces, breach shape, whether the 18 houses stand at spawn) |
| **K6** | `e3-junction-shuttle`, hosted, 600 s, by night, after what it prices | **Worth its cost** if awake a working tank reads 190 or fewer (rounds differ 3 %, 209 against 215, MEASURED) with the cost of an awake piece within 5 % |

## Owner questions

1. Are the village's brick houses laid in weak lime mortar (they fall to loose lumps as now or
   more, and cost the server more) or in cement-lime mortar (lumps of several cells survive
   falls and the belts)? **Recommend cement-lime**: the row's tension is already that mortar's,
   only the shear side moves, and it is the cheaper for the server; said plainly, lime is the
   likelier mortar for a village of that time and would give more and smaller pieces than today.
2. Is it acceptable that rubble the hull itself strikes at ramming speed still breaks to single
   lumps, since no honest reading changes that? **Recommend yes.**
3. Go for the counts K1–K4: one instrumented ram drive, one junction drive and offline tables,
   no shipped change? **Recommend yes.**
4. If awake pieces under a working tank stay over budget after A, B and C, may the brick cell be
   baked coarser for cost, knowing it changes how every break looks? **Recommend holding it as
   the fallback, not now.**

## What looked wrong in the counts report

1. **Path 2's name.** "The loose groups that fall from it, landing": 140 of its 180 joints lie
   within 1 m of the tank's contact, its median distance equals path 1's (0.55 m), and its cracks
   peak at 1–3 m/s, a 5–46 cm fall. Pieces the hull has just pushed fit that better than falls.
   Not established (K4).
2. **Path 3's kind** lumps hull, belt run, stop and turret (`play_causes.py`, kind 4), the one
   split candidate A needs.
3. **Joints and pieces are on different bases.** Joints are counted at their first event, single
   pieces at the event that freed them: path 3 opens 54 joints and makes 117 single pieces, path 2
   opens 78 and makes 127. So the joint shares (75 / 15 / 10.5 %) understate what landings do to
   joints another law touched first.
4. **"The cut makes large pieces."** 64 of its 145 pieces are single, and its groups hold 2 to 8
   cells (DERIVED W8). The report gives no size table for the cut.
5. **No table of landing cracks by cause**, though the placed and moving laws have one.
6. **The speed table has no denominators.** It lists landings that crack; landings that crack
   nothing are not counted, so it gives no response curve and no threshold.
7. **The moving owner's law fails 24 joints in Tension at a median spin of 0.42 rad/s**, where the
   spin's pull on a 25 kg chunk at 0.5 m is 2.2 N against 36 kN (DERIVED W1). Either these are
   joints a landing had already cracked, which hold no tension, and the label hides it, or the
   law reads a load that is not spin. 46 of the 51 junction failures have no record.
8. **Few landings carry path 3.** 41 cracking landings against the tank make 248 cracks. A count
   by landing would show a handful of strikes, not a grinding.

## Unknowns

1. The run's share of path 3 (K1).
2. Landing cracks by cause (K2).
3. Records for groups of 2–9 (`REST_DIAG_MIN=10`): every forecast for small groups here rests on
   the two-cell model of W4, not on a replay (K3).
4. The crushing pressure of brick under a local contact: 55–110 MPa by code factors and the
   row's dynamic strength; no primary source read. The chunk's contact curvature is a `StandIn`
   and a broken lump's corner is sharper, which lowers a crushing peak further.
5. The run's stiffness and damping a link: derived from fixture data with two assumed lengths
   (W6), not read from a run.
6. Which mortar (owner question 1), and a triplet source matched to a Type N cement-lime mortar
   for its cohesion and mode II energy.
7. Whether a working tank breaks surviving lumps on later passes whatever the reading: a belt
   pressing a lump that bridges uneven rubble can still exceed the row's shear.
8. How the awake count follows the piece count; taken as proportional here, unmeasured.
9. A crack's speed across a mortar joint (half the Rayleigh speed is recalled, not sourced).
10. What a cement-lime seam does to the cut's choice between `Way::ShearOut` and `Way::Shed`,
    and to how much of a house the placed owner's law releases.

## Worked numbers

Inputs, from the repo as labelled there: `youngs_modulus` 8.6 GPa, Poisson's ratio 0.25 (assumed
in the row), so `E / (1 − ν²)` = 9.17 GPa (compliance 1.090e-10 1/Pa, as the energy-share report
reads); density 1845 kg/m³; mean chunk 13.5 L; joint 0.21 m × 0.25 m = 0.0525 m²; rest speed
0.15 m/s; hull 4.17 m/s; step 1/32 s, six substeps (`src/sim_tick.rs`).

- **W1.** Chunk 24.9 kg, equal-volume radius 0.148 m. Joint: tension 0.69 MPa × 0.0525 m² =
  36.2 kN; shear cohesion 0.165 MPa × 0.0525 = 8.7 kN, plus 0.65 × compression. Crack work
  0.53 J (mode I), 1.49 J (mode II). Spin: `m ω² r` = 25 × 0.42² × 0.5 = 2.2 N.
- **W2. Elastic peak**, the shipped form: `P = (4/3) E* √R δ^1.5`, `δ = (15 m v² / (16 E* √R))^0.4`.
  A 25 kg cell on a rigid flat: 58.4 kN at 1 m/s; 324 kN at 4.17 m/s (approach 1.68 mm, contact
  1.2 ms, mean pressure 416 MPa). Cell on cell (half the radius, half the stiffness): 9.1 kN at
  0.3 m/s, 38.5 kN at 1 m/s, 144 kN at 3 m/s; mean pressure 96 MPa at 0.15 m/s, 204 at 1, 317 at
  3. `P ∝ m^0.6 v^1.2`: 851 kN for 125 kg on a rigid flat at 4.17 m/s.
- **W3. Crushing peak**: constant pressure `p` over the cap `2π R δ` is a spring `2π R p`, so
  `P = v √(2π R p m)`. Cell on cell, per m/s: 20.6 kN (36.5 MPa), 29.1 (73), 31.6 (86), 35.7
  (110). On a rigid flat at 4.17 m/s: 121, 172, 186, 210 kN. Elastic over crushing: 1.9 and 1.2
  at 1 m/s, 2.3 and 1.5 at 3 m/s, 2.7 and 1.7 at the hull (36.5 and 86 MPa).
- **W4. The smallest lump**: two cells, a free bar 0.42 m long struck across at one end. Rigid
  inertial loading gives `M(x) = P x (1 − x/ℓ)²` and `V(x) = P (1 − x/ℓ)(1 − 3x/ℓ)`: at the joint
  `Pℓ/8` and `P/4`; effective mass at the end `M/4` = 12.5 kg. It opens in bending at 24.2 or
  28.7 kN (section modulus 1.84e-3 or 2.19e-3 m³ by direction) and slips at 35 kN. Cracking
  speed: shipped 0.96–1.11 m/s on another cell, 0.68–0.78 on a rigid flat; with crushing at
  86 MPa 1.09–1.29 and 0.77–0.91 (1.15 times); at 36.5 MPa 1.66–1.97 and 1.17–1.39 (1.75 times).
  With tension at 0.1 MPa it opens at 3.5–4.2 kN, 0.19–0.22 m/s: about the rest speed. With
  cohesion at 0.5–0.7 MPa a joint holds 26–37 kN in shear and the bar slips at 105–147 kN;
  bending is unchanged.
- **W5. Hull strike**: 324 kN (elastic) or 186 kN (86 MPa) against 24–35 kN: 9–13 and 5–8 times.
  Equal drop `v² / 2g` = 0.89 m.
- **W6. The belt**: fixture data, mass 57,000 kg, ride 1.2 Hz, damping ratio 0.35
  (`assets/tiger_1/tiger_1.tank.ron`). Whole gear `k = m (2πf)²` = 3.24e6 N/m and
  `c = 2ζ √(k m)` = 3.0e5 N·s/m (`track::derive::damping_coefficient`;
  `track::envelope` calibrates the per-metre law so the rest pose carries the weight). One cell's
  Hertz stiffness at its hull-strike peak, `2 E* a` = 2.9e8 N/m: 89 times the whole gear. One
  link's share over 55 bearing links (ASSUMED: 3.6 m of ground run a side, 0.13 m pitch, public
  figures for the fixture vehicle): 5.9e4 N/m and 5.4e3 N·s/m, so 23 kN from the damper at
  4.17 m/s and under 6 kN from the spring at 0.1 m. A lump takes the belt's speed in `m / c` =
  4.6 ms (25 kg) to 23 ms (125 kg), inside one 31 ms step, so the solver moves about `m v` and
  the shipped reading takes it as a blow: 324–851 kN, 14 to 37 times the belt's law. Frontal
  width: two 0.725 m belts in 3.7 m (ASSUMED, same vehicle), 0.39.
- **W7. Energy**: hull `½ × 57,000 × 4.17²` = 495 kJ. A 25 kg lump at 4.17 m/s 217 J, enough for
  146–410 cracks; at 1 m/s 12.5 J.
- **W8. Forecasts.** A prevented single removes 0.5 to 1 piece; awake is taken as proportional to
  pieces. *The cut's groups*: 1,142 cut joints and 145 pieces, 64 single, with 6 joint ends a
  cell (3,240 / 1,077 = 3.0 joints a chunk), give groups of about 2 cells if each cut joint
  borders one plug and about 11 if two; the 705 fallen chunks cap them at 8. *A*: ram −150 b;
  junction −149 b of 759, pieces −29 to −149 of 794 for b from 0.39 to 1, awake 215 → 175–207.
  *B*: cracking speeds rise 1.15 to 1.75 times; with overloads spread evenly in logarithm over 1
  to 6 that removes ln 1.15 / ln 6 = 8 % to ln 1.75 / ln 6 = 31 % of cracking landings, and the
  landings left crack fewer joints at peaks 0.4 to 0.8 of today's: taken as a tenth to a third.
  Ram 164 × (0.10–0.33) = −16 to −54; junction 379 × the same = −38 to −125, pieces −19 to −125,
  awake 181–210. *Bound*: 76 of 274 awake pieces in a tank's island lie within its reach
  (`.agents/scratch/awake-rubble-second-look-2026-12-02.md`); the other 198 in groups of 2 or 3
  give 175 or 142 of 274, so 137 or 111 of 215. *Weak lime*: every fallen chunk single, ram 705;
  junction 794 → at most 884 pieces, awake about 240. *Cell*: (0.21 / 0.30)² = 0.49;
  (0.30 / 0.21)^0.2 = 1.07.
- **W9. Onset of crushing** (Johnson §11.5, written for a yielding solid, used here for a
  crushing one): `½ m V² ≈ 53 R³ Y⁵ / E*⁴` = 1.6e-3 J for a 25 kg cell on a rigid flat at
  Y = 36.5 MPa, V = 0.011 m/s.
- **W10. Times.** Hertz contact `2.94 δ / v`: 2.4 ms at 1 m/s and 1.9 ms at 3 m/s cell on cell.
  Bar speed `√(E/ρ)` = 2,160 m/s crosses a group of 0.4–0.9 m in 0.2–0.4 ms. Shear speed
  `√(G/ρ)` = 1,365 m/s (`shear_modulus` 3.44 GPa, `Unknown`); a crack at half the Rayleigh speed,
  about 630 m/s, crosses a 0.21–0.25 m joint in 0.3–0.4 ms against a rise of 0.95–1.2 ms.
  Strain rate: 0.69 MPa in 1 ms over 8.6 GPa = 0.08 /s.

## Sources

Read primary:

- Segura, Bernat, Mendizábal, Pelà, Roca, Gil (2021). Experimental comparison of two testing
  setups for characterizing the shear mechanical properties of masonry. *Journal of Building
  Engineering* 44, 103277 (preprint).
- Almesfer, Dizhur, Lumantarna, Ingham (2014). Material properties of existing unreinforced clay
  brick masonry buildings in New Zealand. *Bulletin of the NZSEE* 47(2).

By search summary only:

- Brick Industry Association, Technical Note 3A (2024), Table 7 (TMS 402 modulus of rupture).
- van der Pluijm's joint data as given by Lourenço and Rots (1997), Multisurface interface model
  for analysis of masonry structures; the `c = 1.4 f_t` default as used in "Simulating masonry
  wall behaviour using a simplified micro-model approach"
  (https://wrap.warwick.ac.uk/id/eprint/92260/7/WRAP-simulating-masonry-wall-behaviour-simplified-Gille-2017.pdf).
- Burnett, Gilbert, Molyneaux et al. (2007). The response of masonry joints to dynamic tensile
  loading. *Materials and Structures* 40, 517–527.
- K. L. Johnson, *Contact Mechanics*, §11.4–11.5.
- Local bearing under concentrated load: Eurocode 6 guidance
  (https://www.brick.org.uk/uploads/downloads/d-eurocode-6-masonry-vertical-resistance.pdf);
  "Design recommendations for masonry walls under concentrated vertical loads"
  (http://users.aspete.gr/asteris/Fulltext/8NAMC_055.pdf).
- Salvage of mortared brick: NRC Canadian Building Digest 138; Thormark (2000).

# The owner's answer (decided)

Question 1: the village's brick houses use **cement-lime mortar**. The owner added that both
mortars are references for realistic behaviour, and the game may move off them where that makes
it better overall. A value moved off its reference is a `Taste` anchored to that reference.

Question 3 (the counts K1–K4) is the coordinator's call: yes. They run after the seam correction
and the friction warm-start fix land, so they read the world that ships.
