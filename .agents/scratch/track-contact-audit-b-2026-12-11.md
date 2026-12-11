# Track contact audit B: a loose piece's support is not yet a law (2026-12-11)

Subject: the game's track physics on the loose pieces a building breaks into, game state only.
Read-only: nothing compiled or run; no other audit file read. Code at the slice 2 lane tip
`646b178c4` (not on `main`) and in `vendor/avian3d-0.8.0-overmatch`. Numbers are MEASURED (named
report or trace), DERIVED (here) or READ (code or data). Substep h = 5.208 ms (DERIVED: 31.25 ms /
6). Avian's contact is 24 Hz between pieces, 48 Hz against fixed matter, damping ratio 10 (READ
`solver/plugin.rs`; the game sets no `SolverConfig`): ω² = 22,740 and 90,960 s⁻², g/ω² = 0.431
and 0.108 mm (DERIVED). Λ = L / (m·g): a law load over the weight of the piece under it.

## 1. Sound or wrong in kind

**The run's side is sound**: one displacement and one budget per station, the reaction through the
solver (ADR-0041). **The piece's support is wrong in kind: it is no law.** Three solver
conveniences do a physical job, each erring in proportion to Λ: 55 to 330 on the traced pieces
(DERIVED: 31.3 kN on 57.7 kg, 24.0 kN on 29.6 kg, 12.4 kN on 3.87 kg), about 1 elsewhere.

- **M1, the support's spring is the piece's own mass.** A soft row is m_eff·ω² stiff: under L it
  sinks s = L / (m_eff·ω²). Lone brick: 35 mm for one centred row (DERIVED), 57.9 mm MEASURED; sink
  × mass factor stays 57.9 to 70.4 mm from 1× to 64× (DERIVED from MEASURED 57.9, 15.2, 4.0,
  1.1 mm). B's reference mass: 0.11 mm MEASURED, g/ω² 0.108 mm DERIVED. Board on two bricks: four
  rows at m_eff ≈ 5 kg give 53 mm (DERIVED) under a 50 mm board (READ); MEASURED 126 to 199 mm.
- **M2, the support forgets every tick.** `narrow_phase/system_param.rs:976` matches a pair's points
  only `if contacts.manifolds.len() <= 4` (READ; upstream: "pretty arbitrary"). Terrain gives a
  manifold per triangle, so a piece over more than four starts every ground point cold each tick
  while the run's row starts warm at L·h: on the board's end 125 N·s on m_eff 7.4 kg, 16.9 m/s down
  there and 8.4 m/s up at the far end before the first sweep (DERIVED). The board bounces ±1.25 m/s
  from rest at 24 kN with no release and ≤ 3.6 mm of penetration (MEASURED): not sink. In the
  tables the two long members move down on all 16 ticks with ≤ 4 touching ground manifolds and are
  mixed on the other 56; the K1 chunk has 6 on all 50 (DERIVED counts of MEASURED rows): agreement,
  not proof, as a member in the air touches fewer triangles. The landing report omits the gate.
- **M3, the load steps.** `run_laws` gives a manifold the station laws its ≤ 4 points bin to, so its
  stiffness is a count: 108, 217, 325 kN/m (MEASURED). K1 starts at tick 320, where k goes 216 → 107
  in one tick under 54 to 88 kN (MEASURED): the ground's stored impulse is too large by ΔL·h/m =
  2.4 to 4.0 m/s (DERIVED). The hop is 0.73 to 1.48 m/s, 98 % vertical (MEASURED): a residue of 0.2
  to 0.6. The pair's one normal also alternates there, level and 3 to 13° rearward (MEASURED).

**Missing base truth: one spring per column.** Between hull and fixed matter the only spring is the
suspension. A piece and what it lies on are rigid at that scale (a brick is 3.7 GN/m, READ design
C; a station 0.108 MN/m, MEASURED), so a loaded piece adds its height to the ground's and nothing
else: no deflection, no forgotten load, no step in load. It then holds, slides (Coulomb), tips
(the resultant leaves its support) or breaks (strength), which is all a player can see.

Earlier fixes: factor 3 divides sink by 4 where Λ is needed; option 3 read stiffness from stored
load, which cold points lack; B cured M1 for the lone brick but wrote predicted impulses, an M2 kick
wherever a row was missed (50.8 to 59.1 m/s median, MEASURED); 16× mass divides Λ in all three.

## 2. Recommended formulation: one spring per column

- **(a) No deflection: a support row is referenced to the mass it carries.** Avian states its
  contact spring and damper per unit of the pair's own mass; state them per unit of mass carried,
  M = m_eff + L_g / g, with L_g the run laws' springs entering the row's touching group (known
  before the solve). With Avian's a₂ = ωh(2ζ + ωh) and q = M / m_eff, mass_scale is
  q·a₂ / (1 + q·a₂) and impulse_scale 1 / (1 + q·a₂), bias unchanged: overlap is recovered at
  Avian's own rate and only the deflection goes, s = L / (M·ω²) ≤ g/ω². A touching group is the
  pieces joined by touching contacts to a piece a run bears on, never through a body that owns a
  suspension (the column's spring). Every row among them and against fixed matter takes M: no
  statics split, no predicted impulse, no history. One `src/avian_ext/` seam writes
  `normal_part.softness` after `PrepareContactConstraints` (a public field, READ: no fork line).
- **(b) No forgotten load.** The fork calls `contact_match::match_pair` for every pair: the
  four-manifold condition goes. That law already admits the same two feature ids at any distance
  across all of a pair's manifolds (READ), so a point crossing a terrain facet keeps its impulse.
- **(c) No step in load.** A manifold's law is k' times the length of belt its contact covers: each
  station by the overlap of its span with the contact's extent along the belt, then the join per
  station as today. Both move continuously, so the law rises from zero at entry and falls to zero
  at the rear end, by L·v·dt/ℓ a tick (ℓ: the contact's length along the belt).

**Deletes** (from the lane): `run_laws`' point binning, station dedup and manifold mean; the fork's
gate; whole timber as a solver need (D1's reason); the landing plan's ρ range and mass-worded kill
lines. No new authored number; one goes (the 4). B and the option arms stay unmerged.

**Server cost** per 31.25 ms tick on two cores; each clause runs once a tick, so the six substeps
do not multiply it, and the solve is unchanged per row. (a) One pass over a group's rows; B's
heavier seam rewrote 1,320 to 2,860 points a step on the fine heap (MEASURED): ≤ 0.15 ms at about
50 ns a point (DERIVED, unmeasured). Group sums commit in entity order; rows are written in
parallel by constraint colour, as `apply_laws` is. (b) In the parallel narrow phase, P_new × P_old
comparisons a pair: 68 points → 4,624, about 50 µs (DERIVED, unmeasured). (c) Nil.

**Risks.** (1) (a) on a heap is unproven: B stiffened the same rows and its heap threw pieces, but
it also wrote predicted impulses onto 1.87 kg pieces (MEASURED); rigid rows will show the squeezes
softness hid as sink. (2) The stop and side plates are rigid rows whose load nobody knows before
the solve (2.8 % of the weight at rest on the 12-05 heap, MEASURED); if F6 says it matters, the
stop becomes the station law's last slope (bump-stop stiffness, tank data, `Unknown` today).
(3) Whole timber is a rigid 6.6 m lever: under 24 kN at mid-span the real board is stressed 72 MPa
per metre of span (DERIVED: S = 8.33e-5 m³), and the game has no bending strength or run-time
split. (4) The heap stops cushioning: the hull rode 0.339 m against 0.133 m on the 16× heap
(MEASURED). (5) (b) is quadratic per pair: count dense pairs first.

## 3. Hand-worked cases

- **(i) Board held by one end.** 29.6 kg, 0.05 × 0.20 × 6.60 m (READ); a station on one end,
  L = 24.0 kN (MEASURED); Λ = 83. (1) By (b) its 4 to 17 ground manifolds (MEASURED) keep their
  impulses. (2) By (a) M = 7.4 + 2,446 kg at the end's rows: 0.11 mm against 36 mm for one row
  (DERIVED). (3) Warm start: 125 N·s from run and ground at the same end: no couple; the far end
  stays down. (4) Friction, about 0.57 × 24 kN = 13.7 kN a face (READ: wood on brick), clamps it;
  in a pivot the lower coefficient slips. Range: lies still, slides or swings with the belt at up
  to its speed, or seesaws over a hollow. Absurd: bouncing from rest (today); or lifting a tank.
- **(ii) Chunk at the run's rear end.** 57.7 kg (READ), ℓ = 0.243 m along the belt (READ dimension,
  orientation assumed), creep v = 0.236 m/s, L = 54 to 88 kN (MEASURED). (1) By (c) coverage falls
  to zero over ℓ/v = 1.03 s, 33 ticks: ΔL = 3.0 % a tick, 1.6 to 2.7 kN (DERIVED), against today's
  27 to 44 kN in one. (2) By (a) sink stays ≤ 0.11 mm: no tilt under the wrap. (3) Stale impulse a
  tick: ΔL·h/m = 0.15 to 0.24 m/s; at K1's residue a rock of 0.03 to 0.14 m/s (DERIVED). (4) Above
  ℓ/dt = 7.8 m/s the hand-off is inside one tick for any reader: residue × L·h/m = 1.0 to 4.8 m/s
  (DERIVED), still under belt speed. Range: stays, rocks once, or trails the belt at up to its
  speed. Absurd: hopping at 3.1 × belt speed (today, MEASURED); or unmoved under a pivoting run.
- **(iii) Board on two loose bricks, station between them.** L = 24 kN. (1) Group: board and both
  bricks; every row takes M = m_eff + 2,446 kg. (2) Board on brick: 0.11 mm (DERIVED) against
  53 mm at stock, so the board stays on top; each brick carries 12 kN and its weight. (3) The hull
  climbs 0.179 m (READ: 0.050 + 0.129), just past the free travel 0.1726 m (MEASURED): a stop may
  touch (risk 2). (4) Station outside the span: a seesaw about the near brick, which slides if the
  board grips it harder than the ground does. Range: the board on the bricks; bricks hold, tip or
  are squeezed out at up to belt speed. Absurd: the board inside the bricks, pieces leaving a
  parked tank at 1.26 to 5.82 m/s (both today, MEASURED); or a stack that stands like a table.
- **(iv) 830 kg chunk under a pivoting run.** L up to 90 kN (MEASURED), Λ = 11; 0.8 m cube assumed.
  (1) Stock sink is 1.2 mm on ground, 9.5 mm on another chunk (DERIVED): on ground it is inside
  Avian's own range, which is why chunks fail less than timber. (2) Over a terrain grid vertex it
  spans six triangles and starts cold: L·h/m = 0.56 m/s a tick (DERIVED), a rattle that depends on
  where it lies; (b) removes it. (3) The stations advect and k steps from 108 to 325 kN/m: (c).
  (4) The rest is physics: the face with the lower friction slips, and overturning is 43 kN·m
  against 39 kN·m (DERIVED: 0.6 × 90 kN × 0.8 m, 98 kN × 0.4 m; μ 0.6 assumed), so it may roll.
  Range: the belt scrubs over it, or drags or rolls it at up to belt speed, and the hull rises on
  that side. Absurd: thrown, spun in place or sunk; or shoved aside as if it weighed nothing.
- **(v) Climbing a heap.** 63 pieces, mean 202.8 kg (MEASURED, coarse bake). (1) Group: the touched
  heap; L_g is about the weight on it. Each layer gives ≤ 0.43 mm, against 13 mm a row for two
  200 kg chunks under 30 kN at stock (DERIVED). (2) The heap yields only by sliding (brick μ 0.65
  READ, repose 33° DERIVED), tipping and repacking; the hull rides its geometry. (3) Stops and the
  underside are reached sooner (risks 2 and 4). Range: climbs with visible pitch and heave; pieces
  shift and spread at up to belt speed; the heap ends lower and wider; a tall heap sometimes
  beaches the tank. Absurd: pieces fired out or inside each other, a heap that never settles; or
  a heap rigid as a ramp that no piece leaves.

## 4. Refuting fixtures, cheapest first (each case's range is its "Range" line above)

| # | Claim | Experiment | Refuted if |
|---|---|---|---|
| F1 | M2 is real | no code change: park a run on the K1 chunk inside one terrain cell, then over a grid vertex | the rattle does not follow the ground manifold count passing four |
| F2 | (b) ends the rest bounce | the carry probe's board-across rest window with only the fork condition removed | the board still bounces from rest |
| F3 | (a) carries a stack | (a) alone, parked on the board on two bricks | the board's underside ends below the bricks' tops |
| F4 | (a) is safe on heaps | (a) alone, the 48-start heap drive against the stock lane | the fastest pieces get faster or the heap stops sleeping; then M goes only to the pressed piece's own rows |
| F5 | (c) removes K1's trigger | the reader alone on the K1 case | a hop starts on a tick with no step in k: then the alternating normal is the cause, and the wrap needs the arc its links sweep |
| F6 | stops are a side issue | F4's run, logging each stop's share and what lies inside it | the fastest pieces are the ones under stops (risk 2) |
| F7 | hand-off stays under belt speed | all three clauses, full speed over a lone chunk and a lone board end | a piece leaves faster than the belt |

## 5. The one-step broad-phase peak

READ: `broad_phase_candidates` counts every tree leaf a moved proxy's bounds overlap, before the
layer test and the both-moved skip (`bvh_broad_phase.rs:254`): moved proxies × leaves each. It is
not a cost: 17,000 leaf visits are under a millisecond (DERIVED at about 30 ns each, unmeasured).
The lane's peaks, 17,052 and 17,100 on two drives (MEASURED), differ by 0.3 %: a fixed population,
about 38 leaves for each of the 449 to 457 pieces awake at peak (DERIVED), as if the whole heap's
proxies moved in one step. A whole-island thaw does that (READ `debris/freeze.rs`), and the lane's
run adds its 0.1726 m margin to the reach. But main has the same freeze and peaks at 1,638 and
2,778 (MEASURED), so a thaw alone does not explain the difference: I do not know the cause.

Do: run the unrun `bp_probe.rs` once on lane and main (per step: moved proxies, how many are
pieces', thawed, woken, awake, frozen) and read the peak step. Many moved pieces with a thaw or
wake: say why main's same switch reads a tenth, then report it as the freeze's one-step cost in
hosted milliseconds. Few moved proxies: one has huge bounds (a thrown piece's sweep, or the run's
shape), a symptom or a bug. Neither: it blocks, since unexplained behaviour of our own change is debt.

## Verdict

The run's law is sound and the piece's support is wrong in kind: its spring, its memory and its
load history are three solver conveniences, each failing in proportion to load over weight. Land
slice 2 on one spring per column: (b) first, since it is one condition and F1 costs nothing, then
(c), then (a) behind F3 and F4, with the stop as the next law if F6 says so.

## Attack on audit A and verdict after it

Game state only. A1 to A5 attack A; B1 to B3 attack this audit. Both audits name the same seams.

- **A1, the impulses stay matched while nothing changes.** In K1's carried middle (ticks 296 to
  300) the chunk's velocity holds to 0.01 m/s a tick under A's own F·h/m of 7.3 m/s, a match near
  0.1 % (DERIVED), with six ground manifolds cold by the gate and 10 mm of sink (MEASURED rows);
  the fault comes with tick 320's event. There one spring per column leaves a residue (B2).
- **A2, transmission keeps two books.** A held piece takes no load, so in the solver it grips the
  ground by its own weight: 0.17 kN for the board (A's figure) where the clamp is 13.7 kN (case i).
  A neighbour's push, a falling piece or a second tank moves it about 80 times too easily
  (DERIVED), out from under the station it carries; a heap under a tank packs as an unloaded heap.
- **A3, the face readmits the fault with no law bounding it.** It is Avian's own contact, shifted
  once a step, and the hull moves inside the step: the 30 deg/s pitch peak (MEASURED, slice 2
  report) is 29 mm at a run's end (DERIVED; lever 1.8 m ASSUMED); a yielding piece meets up to
  0.1726 m. A's own risk 4 prices that squeeze at 36 to 51 kN on 58 kg and 3.2 to 4.6 m/s.
- **A4, its first fixture cannot fail.** The arm refuses the run pair and gives no push, so nothing
  of the tank touches the piece: still and unsunk follow under any diagnosis. It prices the ride;
  yield, the face, the friction budget and the verdict inside a heap are not in it.
- **A5, K2 is not sink.** A's 34 mm is the deepest over a whole run (READ landing report); the rest
  rows bounce with ≤ 0.8 mm of ground penetration (MEASURED). Re-made or gated cold: F2 tells.
- **B1, M2 is wrong for chunks.** Those K1 rows show a chunk cold on six manifolds moving steadily:
  case (iv) step 2 and F1 fall. M2 stands only for members across, and only if F2 holds.
- **B2, A's table is right about the lever end**, which needs a 1.2 to 1.4 % match. After (c) my
  residue at the board's end in a creeping pivot is 0.2 to 0.6 × L·h·dt / (m_eff·ℓ) = 0.5 to 1.6 ×
  belt speed (DERIVED: 24 kN, 7.4 kg, ℓ 0.2 m): my own arithmetic does not clear the line there.
- **B3, a fourth seam stays open.** The alternating normal swings 0.22 L sideways a tick under mine
  (DERIVED: sin 13°) and moves no load under A; I left it to F5.

**Verdict after it.** Narrowed, not reversed: (c) is the chunk's fix, (a) and (b) are timber's, and
timber across is where one spring per column may fail. It stays the first build: the smaller
change, the 12-04 rule kept, each clause refuted alone. But no fourth clause: if the experiment
below goes against it, transmission is the design, with a law bounding its face and A2 answered.

**The deciding experiment.** The landing probe's house_1 board across, held by one end, three
starts: parked, then the creeping pivot, then parked with the hall chunk slid into its free end at
about 1 m/s. Two arms on the lane's tip: (a) + (b) + (c), and A's arm (A's full form gives a held
piece nothing more). Mine is refuted if the board bounces at rest or its end passes belt speed in
the pivot; A's if the struck board slides out from under the station instead of turning about it.
