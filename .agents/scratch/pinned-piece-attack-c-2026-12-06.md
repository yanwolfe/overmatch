# Pinned piece, attack round: design C's author on A and B (2026-12-06)

Subject: the game's track and rubble physics, how a tank's belts bear on loose building pieces; game
state only; paper only. A, B: `pinned-piece-design-{a,b}-2026-12-06.md`; C is mine; REPORT, AUDIT,
REST, E3, CD as in C; vendor paths under `vendor/avian3d-0.8.0-overmatch/src/`. The brick is REPORT's
fixture (0.25 × 0.12 × 0.07 m, 3.87 kg) under a station's 12.4 kN (MEASURED, REPORT §10); substep
5.208 ms, step 31.25 ms (READ). Numbers are MEASURED, DERIVED or READ; an ASSUMED input says so.

## 1. Design A

**The case that breaks it: a rest on a sliding piece.** A opens a rest on a body "nothing holds" and
calls a piece "whose chain ends on a sliding flank piece" free (A §1, H4). Coulomb caps a slipping
contact's shear at μN; it keeps its normal.
1. Brick P bridges Q, flat on terrain, and R, which rests on a flank piece S that slides under the
   track's load, as A's H4 expects.
2. The walk: R's chain ends on S, so R is free and P's rest on R opens. The station's line passes
   between Q and R, outside the one rest P has left: P is free.
3. The solver meets P at the shoe face, placed at the station's deflection on everything else
   (`Shift`); P's top stands d = 30 to 70 mm above it (ASSUMED, up to P's height).
4. P cannot move: R is still under it, moving at S's pace. The face holds P at 24 Hz on its mass,
   88 kN/m (DERIVED: 3.87 kg × (2π · 24 Hz)²), its two brick rests 44 kN/m each (pair mass 1.94
   kg), in series 44 kN/m: P carries 1.3 to 3.1 kN, 34 to 81 times its weight, sunk d/2 (DERIVED).
5. The station passes and the face goes; P's rests warm-start 6.9 to 16.0 N·s with nothing against
   them: 1.8 to 4.1 m/s before any solve (DERIVED). REPORT's brick left at 3.42 of its 9.08 m/s
   (MEASURED); P leaves at about 0.7 to 1.6 m/s (DERIVED), at or past the guard's 0.708 (READ).

REPORT §10's store at a tenth to a quarter of its load, made by A's chain-end rule, not the series
compliance A names (§9.3); A expects sliding flank pieces in every heap. **Fixture:** P bridging a
brick flat on terrain and one riding a brick that slides down a 35° slope, under one station at 1
m/s: P's rests carry station-scale load while P reads free. My walk also drops a yielding support
and re-judges the piece above (C §2): the case breaks C too; section 4 fixes both.

**Engine facts.** `Shift` is game-side, as A says: `ContactConstraintPoint::initial_separation` is
public and each substep's separation adds to it (READ `dynamics/solver/contact/mod.rs:82, 353`). The
dragged budget is not: `surface_motion::solve` reads `friction * normal_part.impulse` (READ
`src/avian_ext/surface_motion.rs:324`), zero on A's inert row, and a budget written there would
warm-start as a station-sized push; it needs its own input in `SurfaceModel`. The biases, the 4 m/s
overlap cap (READ `dynamics/solver/plugin.rs:595`) and the 2.4 mm stop sink check out.

| Other defect | Fixture that shows it |
|---|---|
| Held pieces are weight-soft sideways (A §9.7): 21.6 N of friction (DERIVED: 0.570 × 38 N) where a station clamps 14.8 kN (DERIVED, C H9), 685 times less. A free neighbour pushed at A's ≤ 0.51 m/s moves a held brick 16 mm a step, its own 0.12 m width in about 8 steps (DERIVED) | a free brick shoved by the next station's face into a held brick under a parked station: the held brick moves past its sag |
| Dust carries the heap's give (H4) though A files it as a saving, and it removes matter. It is shape-selective: a 0.21 m cell (READ CD) over a 0.2 m gap holds 21 kN against 0.69 MPa (DERIVED: 4σW/L, W 1.54e-3 m³), so one station never dusts it; a 5 cm fragment holds 1.15 kN (DERIVED). Thin pieces vanish and the cell skeleton rides as A §9.1's lump | A's census with each loaded piece's thickness: most loaded singles are cells that hold, while the heap loses its thin pieces' volume |
| Cost: the walk's 0.03 to 0.5 ms is plausible, but inert rows keep the pile in the tank's island (A H7), so A saves none of the awake pile; presses unpriced | E3 with the walk and the presses bracketed |

## 2. Design B

**The case that breaks it: a station rolling across a piece at 5 m/s.** (b) scales each pair's total
with the law, keeps matched points' ratio, and passes loads down by "the solver's own last split"
(B §2). The total is this step's; where it acts is last step's.
1. At 5 m/s the load moves 0.156 m a step (DERIVED); take a quarter of the brick, 62.5 mm (ASSUMED).
2. The run's law pushes at the new place (B starts cold run points at their law's impulse), the
   ground's warm start returns L·h = 64.6 N·s (DERIVED; 64.7 MEASURED, REPORT §10) at the old: a
   couple of 4.0 N·m·s a substep, 186 rad/s on the brick's pitch inertia of 0.0217 kg·m², its ends
   at ±23 m/s (DERIVED). REPORT's release from two misplaced points spun at 342 rad/s (MEASURED).
3. Corner points at ±0.125 m couple at 0.47 (DERIVED, (x²/I − 1/m)/(x²/I + 1/m)): a sweep leaves
   a quarter of the error, overshot, and REPORT's solve took back only 1.07 of a misplaced 9.08 m/s
   in a substep (MEASURED). Two points, the run's left out, move the centre 15 mm and the loaded
   end 30 mm in that substep (DERIVED): every passing station rocks the piece.
4. B's bound, a sink "at most g/ω² past Avian's sag" (0.1 to 0.4 mm), holds for a load at rest,
   not one crossing a piece. B names the lag (§9.3), but its fixtures hold the load still and its
   kill probe pivots at 0.236 m/s (MEASURED): 7.4 mm a step, 21 times less (DERIVED).

**Fixture:** the throw probe's brick lengthwise under a station rolling across it, straight at 1
and 5 m/s; it shows the defect if the brick sinks past B's bound or any step ends past 0.708 m/s.
The remedy B names, statics about the load's point, is A's elastic split.

**Engine facts.** (a) is Avian's soft step at a heavier reference (READ
`dynamics/solver/softness_parameters/mod.rs:69-77`): `a₂ = ωh(2ζ + ωh)` is `mass_scale/impulse_scale`
and the bias `ω/(2ζ + ωh)`, so scaling stiffness and damping by `m_ref/m_eff` scales `a₂` and keeps
the bias; softness is per point (READ `contact/normal_part.rs:31`). Friction is rigid, capped at μ
times the accumulated normal (READ `contact/tangent_part.rs:189`): B's Q2 holds from the first
substep. Warm starts re-apply every substep (READ `plugin.rs:781, 792`, coefficient 1.0).

| Other defect | Fixture that shows it |
|---|---|
| "No coefficient reads the solver" (B §2, H7) is false below the first layer: a lower body's L is its shares `C_j w_j/S`, the solver's last answer, and its `m_ref` follows. That is the loop B blames for option 3 | H7's parked tank on a two-layer pile: a second-layer reference moves while every law stands still, or the pile is awake past main's 13.1 s (MEASURED) |
| (b) computes reactions outside the solver: its impulses move bodies at each substep's warm start before any sweep checks them (step 2), so "every reaction is the solver's" (B §7) holds only after the sweeps | the worked case's fixture |
| Loads no law names stay Avian's (B §9.5): stops and hull. A stop was on 3 of the 19 fast pieces (MEASURED, AUDIT), and B's higher ride makes hull contacts likelier. All three designs share it | the 48-start heap drive, fast pieces by source: one from a stop or the hull |
| The walk "ends at a sleeping body", but a new touching contact wakes its island (READ `plugin.rs:425-451`): a skip for a case the engine rules out, which ADR-0011 makes a panic | review |
| Cost: under 0.1 ms is plausible, but every claimed piece stays awake in the tank's island (H7): no saving on 408 to 480 awake pieces (MEASURED, E3) at 44.6 µs each (READ, REST) | E3 with the seam |

## 3. What makes a heap of bricks give way under 57 t

Inputs: 559 kN (MEASURED, REPORT §11) on two 0.725 × 3.6 m tracks (ASSUMED, as B): 107 kPa
(DERIVED). The house heap is 11.04 m long and the fixed arm rose 0.94 m on it (MEASURED); its cells
are 0.21 m (READ CD), 20 kg (DERIVED), and the fast pieces were 2 to 10 kg (MEASURED, REPORT §2). A
loaded piece takes 107 kPa over 0.03 to 0.05 m², 3.2 to 5.6 kN (DERIVED), on two to four contacts
(ASSUMED); a force chain carries a few times the mean (ASSUMED), up to a station's 12.4 kN.

| Mechanism | Magnitude | Where |
|---|---|---|
| Crushing at contacts | At 36.5 MPa (READ, unit compressive strength), 1 to 10 kN needs 27 to 274 mm² (DERIVED). A 90° corner crushes 3.2 to 10.3 mm to reach it (DERIVED: patch (√3/2)t², depth t/√3), an edge 50 to 100 mm long (ASSUMED) 0.1 to 2.7 mm (DERIVED), a face nothing; down 4 to 10 layers (DERIVED: 0.94 m of 0.1 to 0.25 m pieces), 1 to 10 cm (DERIVED order). It ends by its own law, when the patch carries the load | every corner and edge under a chain |
| Sliding and tipping into voids | Contacts steeper than atan 0.65 = 33.0° slip (DERIVED); a top shear of 0.6 moves the load line 42 to 126 mm on 0.07 to 0.21 m pieces (DERIVED), so pieces near their support's edge tip. Loose rubble at porosity 0.45 packing to 0.38 to 0.40 (ASSUMED) strains 8 to 11 % (DERIVED) | the core, once crushing unlocks contacts and the belt shears the top |
| Snapping | Against 0.69 MPa (READ, "normal to bed joints": right for a cell's beds, low for a loose unit, whose rupture modulus is not in data): a cell over 0.2 m holds 21 kN and a 5 cm fragment 1.15 kN (DERIVED), the brick 1.35 kN (DERIVED by A) | thin pieces and long bridges, rarely a cell |
| Bearing failure, flank slumping | B's capacity on a broad level heap, 140 kPa (DERIVED by B, ASSUMED inputs), is 1.3 times the pressure: the core punches and packs. A flank at repose, 33°, is already at its limit (tan φ/tan β = 1), so its capacity falls toward nothing (DERIVED): it slides out until the track bears | crests, edges, any heap a few track widths wide |

The give is packing in the core, crushing unlocking slips and tips, and slumping at the flanks;
snapping is a minority. On the 0.94 m heap, 10 to 40 cm (DERIVED order): a rise of 0.55 to 0.85 m,
between rock (0.94 m) and a vanished heap; main's 0.35 m is near or past the soft end.

**Who can host it.**
- **Crushing: C, directly.** A held piece is static on fixed supports, and static pairs are never
  solved (READ `collision/broad_phase/bvh_broad_phase.rs:135`): a crushed support settles the piece
  by a pose shift that nothing pushes back. It needs each support's force by a law (A's elastic
  split, not C's LP), the contact's feature for how its patch grows (`PackedFeatureId::{is_vertex,
  is_edge, is_face}`, READ `collision/contact_types/feature_id.rs:44-55`), the row's
  `blast.compressive_strength` (READ), and each support's crushed depth in `Fixed::Pinch`. A
  released piece regains it at 13.98 /s × δ, 0.04 to 0.14 m/s for 3 to 10 mm (DERIVED): the
  `Resolution` of a cell-sized collider, stated. A must hold an offset (`Shift`) on a dynamic piece
  every step; B needs a per-point plastic cap and a depth kept across the narrow phase's re-matching.
- **Sliding and slumping: B natively**, friction at load scale in the solver, if its loads were
  placed by statics and its sweeps hold a heap of near-rigid contacts on light pieces, which nobody
  has shown. C and A by verdict cascades: a piece that cannot hold moves under the run's push at the
  bias's pace, and a piece pressed while it slides needs A's Dragged state or it stores again.
- **Snapping: any**, given a cell split: the walk's moment against `bulk.tensile` cuts a cell into
  two convex halves at its most loaded plane, masses from volume and density, spawned at rest as
  `PendingSplit` fragments are. Volume stays, unlike A's dust. The owner decides (C O2, A 2, B 3).

## 4. What I take, and the pick

**Still C, amended.** It alone takes solver time back (held pieces leave it: 0.5 to 3.5 ms a tank,
DERIVED in C), stores nothing in a held piece by construction, releases cold, hosts a crush law with
no solver term, and fits the rulings that settled rubble may rejoin and that headroom comes first.

Taken (1 to 3 from A):
1. **The elastic split** on `contact_law` stiffness, with stick, slip and open, as the held test and
   the source of every support force, in place of C's LP and its lean toward held (8.2 %, DERIVED
   in C).
2. **Dragged:** a piece whose rests slip under the shoe's shear goes with the shoe, its support and
   sliding friction carried by the law. It closes O1 and holds a piece pressed while it slides.
3. **The census** as the first probe, with crushed depths and split counts added.
4. **From B:** the bearing capacity as the ride's reference, and its finding (B §9.1) that main's
   0.35 m was partly the store, so a higher ride is no regression.

Fixed in C and A together (section 1): a support on a moving body is a slipping rest, its normal
kept and its shear μN, never dropped; the piece on it is Dragged with it. New to C: the crush law on
held pieces (section 3), and O2 becomes a cell split.

Not taken: A's dust, its weight-soft held state and its open rest on a sliding body; B's (a) and (b),
for the moment lag, the solver-read shares and a pile kept awake.

**What would change the pick.** If the census with crushing still rides the heap near the fixed arm
(0.94 m, 40.6 m/s², MEASURED), the missing give is sliding at load scale, which only the solver
carries: then B, warm-started from A's elastic split so its moments are placed, over C.

**Left at risk in C:** switches unpriced (4 to 32 a tank a step at 5 m/s, DERIVED in C); the hull's
own colliders (all three); slumps paced by the law's bias, not the shoe's mass.
