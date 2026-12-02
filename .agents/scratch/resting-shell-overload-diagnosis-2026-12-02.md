# Resting-shell overload: diagnosis (2026-12-02)

Subject: the game's building-destruction model, game state only. A felled house is a group of brick,
timber and board chunks joined by bonded joints. The landing law (`src/debris/crumble.rs`) decides
which joints crack when the group lands or is knocked. The earlier finding was this: a presses-only
solve of the landing law's field cracks 602–1625 joints in every felled brick shell, and house_0074
and house_0025 came apart at brick-on-brick knocks of 0.27–0.73 m/s, about 0.8 J per crack.

Every number below is MEASURED (the drive, the run and the tick are named) or DERIVED (the inputs
and the derivation are named). Drive names:

- **single-site drives:** `fell-<site>.json`, one house felled at 10 s.
- **all-18:** `fell-all-18.json`, eighteen houses felled together.

Each drive ran twice, a and b. Tick numbers are server ticks of run a, at 32 Hz.

## 1. The answer

**The overload is not a real load.** Once a felled shell rests, the ground pushes on it with its
weight and no more:

- The upward sum of the contact forces is 1.00 of the weight at the median, over 1096 records at or
  below 0.03 m/s from every drive. It lies within 0.95–1.05 in 99 % of them, and in 0.88–1.41 at
  the extremes.
- The momentum check closes to 0 N.

What overloads the shell is where the landing law puts that weight. The law reads the physics
solver's contact impulses one point at a time, as if each were the ground's bearing at that point.
A rigid shell on many contact points has no unique split of its weight among them: only the total
force and the total moment are fixed. The solver's split puts:

- 90 % of the weight on 2–6 points;
- a peak of 1.7–4.3 MPa, against 60–70 kPa when the weight is spread evenly.

Spread the same total by area over the shell's touching underside: an intact shell then has 0–23
joints over strength (the median per site; at most 177). The solver's points give 247–1977 on the
same intact shells, and 335–1585 on the shells as they are (medians 730–1391).

**Two facts from the release add to the overload:**

1. The shell is born with its bottom chunks 0.21–0.26 m inside the terrain. The solver pushes it
   out in the first ticks at up to 1.65 times its weight.
2. The shell arrives with 223–239 joints cracked and 319–366 opened before it ever rests. Under
   an even bearing, that opened shell still has 4–973 joints over strength at rest (medians 6–869
   by site).

**At a gentle brick-on-brick knock, the solver's points choose what cracks.** The law spends a
knock's energy on the most overloaded joints first:

- In the single-site knocks of 1–50 J, 329 of the 448 cracked joints (73 %) were already over
  strength under the previous tick's points.
- In house_0074's 44 J knock on its 660-chunk piece, all 102 were, at a median of 5.9 m from the
  blow.

The same split also decides whether a house comes apart. house_0025 is identical at its birth
record in both drives, to four digits. One tick later the two drives part:

| | Single-site drive | All-18 drive |
|---|---|---|
| Next landing | 2.2 J, cracking 5 joints | 29.7 J, cracking 84 joints |
| Outcome | 28 pieces, frozen by about 2.2 s | pieces awake until 55–56 s |

The only difference between the drives is what else the solver holds.

**What a felled house would do with the cause removed:** it settles onto the ground and rests as one
piece, or sheds a few loose members, such as a roof board on its nails or a corner pier. A knock
below about 1 m/s cracks a few joints near the struck chunk. The believable range at rest or at
such a knock runs from no cracks to a few tens. Hundreds is absurd, and so is a shell that
survives a fall of several metres whole.

A wall that topples at 3–4 m/s and lands flat stays in range when it breaks into hundreds of pieces.
house_0005's wall does: 9.5 kJ, and its own blows account for 436 of its 447 cracks.

## 2. The five measurements

**Method.** The TEMPORARY instrumentation lives at `src/debris/crumble/rest_diag.rs`, gated by
`REST_DIAG`.

- Every tick, it logs:
  - each chunk group's pose, velocity and mass;
  - every contact point's force from `ContactTransfers`, with its overlap from the `ContactGraph`
    manifold;
  - every landing's input.
- At each change, it logs the construction's joint state.

The offline harness `src/debris/crumble/rest_diag/offline.rs` replays each record through the
shipped law on read-only copies. It does three things:

- recomputes every landing and checks it reproduces the drive's cracks;
- solves the counterfactual bearings;
- runs the hand case and the wall tests.

**Neutrality.** The 0074 drive was run with the plain binary (built at main `65cf2d49c`, the
instrumentation's parent) and with the instrumented binary. The world fingerprint (awake,
constraints, pairs, points, touching pairs, colours) differs on 0 of 1055 common ticks (MEASURED).

**Repeats.** For every drive, runs a and b were compared after aligning them at the felling.

| Drive | Dump lines that differ | Common ticks whose world fingerprint differs |
|---|---|---|
| 0074 | 0 | 0 of 1173 |
| 0025 | 0 | 0 of 1311 |
| 0004 | 0 | 0 of 1301 |
| 0072 | 0 | 0 of 1333 |
| 0005 | 0 | 0 of 1339 |
| all-18 | 0 | 0 of 1852 |

The two runs differ only in the felling's absolute tick, which follows connect time: for example,
0074 is born at tick 435 in one run and 431 in the other. Every number below therefore holds for
both runs.

**Reproduction.** The harness recomputed 490 landings (145 in the single-site drives, 345 in
all-18). Every one gave the same cracked and separated joints as the drive (MEASURED).

### 2.1 Presses against the weight

**What the reading is.** `ContactTransfers` (`src/contact_transfer.rs`) gives each point's force as
minus its normal-plus-friction impulse over the whole 1/32 s tick. That sums six substeps, the warm
start, the biased and relaxed passes, and restitution. The momentum residual is ΣF − m(Δv/dt + g).
It is 0 N, to the largest component, on every record that has a previous tick, in every drive
(MEASURED). So the reading is the shell's whole contact force.

**The terms.** Each term is split out by the overlap at its point. The source of each branch,
checked against `vendor/avian3d-0.8.0-overmatch/`:

| Term | Source | Present on pieces? |
|---|---|---|
| Position correction / soft contact | Overlap > 1 cm takes the biased soft branch of `ContactNormalPart::solve_impulse` (normal_part.rs:143). Its target separating speed is `(softness.bias × separation).max(-max_overlap_solve_speed)`. | Yes |
| Resting contact | Overlap 0–1 cm, the same branch with a small bias. | Yes |
| Speculative | Apart: `-effective_mass × (normal_speed + separation/dt)`. | Yes |
| Restitution | Coefficient 0 by default (`Restitution` default, physics_material.rs:325–328). No construction or debris code sets one. | No |
| Compliant spring (OVERMATCH patch) | `ContactNormalPart::compliant` is false by default (normal_part.rs:132). Only `src/avian_ext/compliance.rs` sets it, for track runs. | No |

**The softness, DERIVED.** Inputs: `SolverConfig` defaults (plugin.rs:593–595: damping ratio 10,
frequency factor 1.5, cap 4 m/s), which the game does not override, and 1/32 s with six substeps
(`src/sim_tick.rs:143`).

1. `update_contact_softness` (plugin.rs:625) sets hz = 1.5 × min(1/(2 × 1/32), 0.25/(1/192)) =
   24 Hz, and doubles it to 48 Hz against static bodies such as the terrain.
2. `compute_coefficients` (softness_parameters/mod.rs:64) gives bias = ω/(2ζ + ωh) =
   301.6/(20 + 1.571) = 13.98 1/s.
3. So a 0.214 m overlap asks for about 3.0 m/s of separation, under the 4 m/s cap.

**Table 1** (MEASURED, run a of each single-site drive). Each value is the force's share of the
weight mg: its range, with the median in brackets. "First 8 ticks" are the first records after a
group's birth, the push out of the terrain. "Resting" means at or below 0.03 m/s.

| Site, group (chunks) | Window | Records | ΣF·up / mg | Σ\|F\| / mg | Deepest overlap m | Ground, overlap > 1 cm | Ground, overlap 0–1 cm | Ground, apart | Other pieces |
|---|---|---|---|---|---|---|---|---|---|
| 0004, birth (929) | tick 433 | 1 | 0.63 | 0.69 | 0.221 | 0.64 | 0.00 | 0.00 | 0.00 |
| 0004 (857) | first 8 ticks | 8 | 1.00–1.32 (1.01) | 1.15–1.72 | 0.020–0.128 | 0.00–1.40 (1.03) | 0.00–1.02 (0.00) | 0.00 | 0.02–0.09 |
| 0004 (857) | resting | 15 | 0.99–1.01 (1.00) | 1.10–1.20 | 0.008–0.022 | 0.00 | 0.83–1.04 (1.02) | 0.00–0.19 | 0.04–0.05 |
| 0025, birth (926) | tick 458 | 1 | 1.65 | 1.89 | 0.230 | 1.65 | 0.00 | 0.00 | 0.00 |
| 0025 (830) | resting | 51 | 0.93–1.04 (1.00) | 1.07–1.23 | 0.005–0.075 | 0.00–1.01 (0.00) | 0.00–1.03 (1.02) | 0.00–0.49 (0.00) | 0.04–0.12 |
| 0072, birth (922) | tick 433 | 1 | 1.07 | 1.31 | 0.214 | 1.14 | 0.00 | 0.00 | 0.00 |
| 0072 (850) | first 8 ticks | 8 | 0.96–1.02 (1.00) | 1.15–1.39 | 0.038–0.137 | 0.00–1.13 (0.95) | 0.00–1.03 (0.02) | 0.00 | 0.04–0.08 |
| 0072 (850) | resting | 16 | 1.00 | 1.12–1.23 | 0.019–0.039 | 0.00 | 1.01–1.03 | 0.00 | 0.05–0.08 |
| 0074, birth (890) | tick 436 | 1 | 1.04 | 1.20 | 0.214 | 0.86 | 0.19 | 0.00 | 0.00 |
| 0074 (158) | first 6 ticks | 6 | 0.15–3.38 (0.74) | 0.37–16.22 | 0.024–0.124 | 0.00–5.42 (1.39) | 0.00–0.15 | 0.00 | 0.32–9.26 (2.00) |
| 0074 (660) | first 5 ticks | 5 | 0.64–1.41 (0.76) | 1.15–3.76 | 0.025–0.103 | 0.44–1.10 | 0.00–0.61 | 0.00 | 0.44–2.34 |
| 0005, birth (941) | tick 425 | 1 | 1.15 | 1.32 | 0.258 | 1.15 | 0.00 | 0.00 | 0.00 |
| 0005 (662) | resting | 291 | 0.99–1.01 (1.00) | 1.08–1.20 | 0.001–0.010 | 0.00 | 0.93–1.04 (1.02) | 0.00–0.09 | 0.04–0.07 |

**Reading.** At rest the sum does not exceed the weight (MEASURED, 1096 records from every drive):

- ΣF·up/mg has a median of 1.00, lies within 0.95–1.05 in 99 % of the records, and spans 0.88–1.41
  at the extremes.
- The sum points within 7° of up in 99 % of the records; the largest angle is 26.6°, on 0025 at
  tick 463.

The sum exceeds the weight only in two windows:

1. **At birth, from position correction.** The ground push at overlap > 1 cm is 82–100 % of the
   push on every birth record, against a deepest overlap of 0.214–0.258 m. house_0025's birth
   record reads 1.65 mg (MEASURED, tick 458). The deep share falls to 0 by the eighth tick on 0004
   and 0072.
2. **When a split pops, from the speculative branch.** On house_0074's 158-chunk piece at tick
   437, the up sum is 3.38 mg and the absolute sum 16.2 mg. Of that, 374 kN, or 9.3 mg, is the
   speculative push between the two halves just split (MEASURED).

**Self-cancelling forces.** At rest Σ|F| is 1.07–1.23 mg, because the solver's friction impulses
partly cancel each other. Σ|Ft| is 35–116 kN, while their resultant is 8–45 kN (MEASURED, 0004,
0025 and 0072 at rest). The law reads those cancelling in-plane forces as stretching of the base
(INFERRED from the law's input: every press is a point force on its chunk).

### 2.2 The sampled support

**How many points.** Avian keeps at most four points per manifold (`ContactManifold::prune_points`,
contact_types/mod.rs:493, called at narrow_phase/system_param.rs:950). A resting shell touches the
terrain at 10–21 points on 3–7 of its chunks, and 2–6 of those points carry 90 % of the ground
push.

**Columns of Table 2:**

- **Support box:** the plan box of the points that carry 90 % of the push.
- **Feet box:** the plan box of the shell's base chunks.
- **Max bearing:** the largest point force over its chunk's underside area.
- **Uniform:** the weight over the base area.
- **Bearings:**
  - **Uniform:** the same total spread by area over the free undersides within reach of the
    terrain.
  - **Linear:** the same total as a balanced linear pressure through the centre of mass.
  - **Whole:** the same bearing on the same chunks with every internal joint whole.
  - **Level course:** the shell's own lowest course in its own frame, within 0.5 m of its lowest
    underside.

**Table 2** (MEASURED, run a; every record of a group of 100 chunks or more at or below 0.03 m/s).
Each crack count is the first-pass cracks; the bracket is the median.

| Drive | Group (chunks) | Records | Ground points (chunks) | Points for 90 % | Support box / feet box m² | Max bearing / uniform kPa | Presses | Uniform | Linear | Whole: presses | Whole: uniform | Level course, uniform: actual / whole |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0004 | 857 | 15 | 10–15 (6–7) | 3–5 | 4.2–13.1 / 45 | 2219–2515 / 60 | 1001–1354 (1282) | 48–96 (88) | 55–117 | 1038–1977 (1921) | 0 | 505 / 290 |
| 0025 | 830 | 51 | 13–21 (3–7) | 2–6 | 2.5–8.4 / 46 | 1686–4345 / 63 | 1278–1523 (1371) | 633–973 (869) | 619–977 | 807–1923 (1443) | 0–177 (0) | 958–966 / 17 |
| 0072 | 850 | 16 | 15–21 (6–7) | 5–6 | 19.1 / 37 | 1994–2086 / 62 | 1145–1569 (1391) | 308–398 (330) | 172–207 | 247–1258 (729) | 2–5 (5) | 455 / 249 |
| 0005 | 668 | 83 | 13–15 (6) | 2–4 | 9.2–19.1 / 37 | 2083–4266 / 70 | 335–1007 (730) | 55–187 (73) | 57–159 | 315–1167 (842) | 15–163 (20) | 10–24 / 0 |
| 0005 | 662 | 291 | 13–17 (6) | 3–4 | 15.7–19.1 / 37 | 2121–2262 / 68 | 592–1070 (898) | 4–74 (6) | 4–73 | 698–1182 (956) | 15–32 (20) | 0–8 / 0 |
| all-18 0004 | 857 | 15 | 10–15 (6–7) | 4–5 | 4.2–13.1 / 45 | 2296–2507 / 60 | 1071–1354 (1291) | 47–94 (88) | 54–121 | 996–1971 (1917) | 0 | 503 / 290 |
| all-18 0072 | 850 | 47 | 15–21 (6–7) | 5–6 | 19.1 / 37 | 1985–2091 / 62 | 1082–1585 (1176) | 310–398 (324) | 172–204 | 210–1253 (316) | 2–5 (5) | 451 / 249 |
| all-18 0005 | 660 | 275 | 13–17 (6) | 2–4 | 15.7 / 37 | 2104–2304 / 68 | 637–1086 (782) | 11–30 (12) | 7–29 | 699–1151 (819) | 19–45 (23) | 4 / 0 |

0025's 177 comes from one record, tick 463. It is a landing tick: the push points 26.6° from up,
and all of the ground push sits at overlap > 1 cm. Of the other 50 resting records of that shell,
49 give 0 and one gives 1 (MEASURED).

The per-part bearing gave the same counts as the uniform one on 0004 and 0025, and counts within 5
of it on 0074. In it, each whole-bonded component bears its own mass on its own base chunks. The
counts match because the whole joints still join each resting shell into one component (MEASURED).

**The bearing's location matters.** The level-course column puts the shell on its own lowest course
in its own frame, which carries 65 of 0004's 81 base chunks. There the whole shell has 290 joints
over strength on 0004 and 249 on 0072, against 0–5 when the base chunks that actually reach the
terrain bear. The felled shell's underside is not flat. A bearing that leaves part of the touching
underside out leaves walls hanging (INFERRED from the chunk counts).

**Table 3: the felled shell on level ground, from shipped data** (offline, `rest_diag_wall`). The
shell is 928 chunks, 21,909 kg and 214,932 N, upright, with every joint whole (DERIVED from the
shipped house and the felling's buried marks).

| Bearing (same total) | First-pass cracks | Cascade, energy unbounded |
|---|---|---|
| Uniform over free undersides within 0.5 m (80 chunks, 3.54 m²) | 1 (a roof board, ratio 1.05) | — |
| Linear, within 0.5 m | 0 | — |
| Uniform, within 0.2 m | 13 | — |
| Linear, within 0.2 m | 3 | — |
| Balanced on 64 / 32 / 16 points | 0 / 0 / 0 | — |
| Balanced on 8 points | 3 | 948 |
| Balanced on 4 points | 226 | 1900 |
| Uniform on 2 chunks | 1720 | — |

The count follows the number of points the weight is put on, not the weight. The shipped solver
puts it on 2–6 points (Table 2).

### 2.3 The field's solve

**How presses become joint demands:**

1. `crumble` (crumble.rs) runs `Assessment::landing` (fracture/parts.rs:1416) for up to `PASSES`
   (16) passes.
2. Each touch from `touches` (crumble.rs:345) is a point force on its chunk: a press as read, or a
   blow at its Hertz peak (`peak_force`, from the effective mass |J|/v).
3. Each chunk's weight is added.
4. `accelerating_frame` (fracture/bondsolve.rs:504) removes the group's rigid acceleration, ΣF/M
   plus the angular terms. The field the joints carry is then self-balanced, and uniform gravity
   cancels exactly.
5. The part graph solves interfaces between parts, and each part's kernel solves the joints inside
   it.
6. `bonded_verdict` (parts.rs:1609) judges each bonded joint: tension against tensile strength, and
   shear against cohesion plus friction times compression. One joint past strength cracks its whole
   interface.
7. Failures are sorted by overload (demand over capacity), highest first. Each crack is charged its
   fracture energy times its area (`crack_work`) until the landing's energy is spent.
8. That energy is the group's compliance share of ½ Σ|J| v over its blows (crumble.rs:362–367).

**Does a group's free-body balance close?** Yes, three ways (MEASURED):

- The momentum residual is 0 N (§2.1).
- Every landing reproduces exactly.
- The law matches the closed forms of the hand case to 0.1 Pa (§3).

So the solve is not where the overload comes from. It turns a concentrated input into a
concentrated field, as it should.

### 2.4 The strengths, and standing against loose

**Brick seam data** (`assets/materials/materials.ron`, with each number's label):

| Quantity | Value | Label |
|---|---|---|
| Tensile strength | 0.69 MPa | Measured, BIA TN 3A Table 7, marked CLAIMED |
| Shear cohesion | 0.165 MPa | Measured, Segura 2021 |
| Friction | 0.65 | Unknown, CLAIMED |
| Fracture energy | 10 J/m² | Measured, "CLAIMED, not read" |
| Shear fracture energy | 28.4 J/m² | Derived |
| Density | 1845 kg/m³ | Measured |
| E | 8.6 GPa | Derived |
| G | 3.44 GPa | Unknown, stand-in |

Other data:

- **Nailed board attachment** (`assets/materials/attachments.ron`): tensile strength 3,240 Pa (Derived: 10.7 nails/m²
  × 304 N) and fracture energy 65 J/m² (Derived).
- **Ground:** E 30 MPa and ν 0.3 (Unknown).
- **Rest speed:** `SleepThreshold.linear`, 0.15 m/s.

**Standing against loose** (MEASURED offline, the shipped law on shipped data):

- **Standing house under gravity:** 2993 bonded joints. None is over strength; the largest ratio
  is 0.768, and 7 kernel joints are over half.
- **The standing house's base joints:** 242 joints, largest ratio 0.176 (joint 1468, west/pier_2),
  mean compression 22,252 Pa.
- **The same wall pier as a resting loose group:** west/pier_0, 72 chunks and 1734 kg.
  - Standing, its largest ratio is 0.117.
  - Loose, on a uniform bearing over its lowest course, it is 0.22.
  - Loose, on two end supports, it is 0.29.
  - No cracks either way.

So the law's field, under a bearing spread like the ground's, puts a loose wall at 0.2–0.3 of its
strength. That is the same order as the standing house's 0.18.

**Weak members in the opened shell.** The highest readings under a uniform bearing are the nailed
board joints at the plates, such as west/plate | west/board_10 and east/plate | east/board_10:
97–324 kPa of tension against 3,240 Pa (MEASURED, uniform counterfactual on 0004 ticks 433 and
450, 0025 ticks 458 and 530, and 0074 tick 436). The kernel cracks sit inside piers whose bonded
corners are already open.

At tick 458, house_0025 has these opened bonded corners (MEASURED, `REST_DIAG_DETAIL`):

- east/pier_0 | north/pier_1: 34 joints;
- west/pier_2 | north/pier_0: 33;
- east/pier_3 | south/pier_0: 26.

At tick 530, the shell at rest, one west/pier_2 | north/pier_0 interface joint still bonded on that
opened corner reads 13.9 MPa of tension under the uniform bearing, against 0.69 MPa.

### 2.5 Who cracks at a brick-on-brick knock

**Table 4** (MEASURED, run a; landings over 1 J; selected rows). The columns:

- **Pre-overloaded:** of the joints that cracked, how many were over strength under the previous
  tick's presses.
- **Blows alone:** how many the landing's blows crack at the same energy with the presses removed;
  the bracket counts those shared with the drive's cracks.
- **Distance:** from each cracked joint to the nearest blow, median and maximum.

| Drive, tick | Group (chunks) | Energy J | Blows | Cracked | Pre-overloaded | Blows alone (shared) | Distance, median / max m |
|---|---|---|---|---|---|---|---|
| 0074, 441 | 660 | 43.9 | 1 | 102 | 102 | 84 (56) | 5.9 / 6.8 |
| 0074, 441 | 158 | 43.9 | 8 | 64 | 27 | 56 (46) | 0.7 / 1.7 |
| 0074, 444 | 648 | 2.0 | 1 | 10 | 10 | 11 (8) | 3.0 / 4.9 |
| 0074, 446 | 154 | 121.6 | 2 | 120 | 51 | 110 (106) | 1.0 / 3.1 |
| 0074, 451 | 448 | 38.8 | 2 | 38 | 34 | 22 (20) | 3.1 / 4.4 |
| 0074, 474 | 233 | 49.0 | 2 | 67 | 38 | 52 (45) | 1.2 / 2.2 |
| 0005, 541 | 668 | 7.7 | 1 | 14 | 14 | 6 (0) | 5.2 / 7.0 |
| 0005, 545 | 662 | 5.5 | 3 | 7 | 7 | 9 (2) | 5.3 / 5.9 |
| 0005, 516 (the wall lands flat) | 199 | 9456.3 | 9 | 447 | 119 | 438 (436) | 0.8 / 2.5 |
| all-18 0025, 438 | 837 | 29.7 | 15 | 84 | 84 | 73 (43) | 1.6 / 3.6 |
| all-18 0025, 453 | 620 | 37.8 | 2 | 63 | 55 | 15 (10) | 2.9 / 4.6 |

**Totals by energy** (MEASURED; landings with a previous record).

| Landings | Drive | Cracked | Pre-overloaded | Blows alone |
|---|---|---|---|---|
| 1–50 J | single-site, all sites | 448 | 329 (73 %) | 270 (60 %) |
| 1–50 J | all-18 0025 | 322 | 256 | 203 |
| Over 50 J | single-site (0074's two, 0005's wall) | 703 | 171 (24 %) | 663 (94 %) |

The single-site totals by site:

| Site | Cracked | Pre-overloaded | Blows alone |
|---|---|---|---|
| 0074 | 385 | 266 | 257 |
| 0025 | 29 | 29 | 7 |
| 0005 | 34 | 34 | 6 |

**Reading:**

1. **At the gentle knocks, the presses choose.** The energy goes to the most overloaded joints
   first, and the most overloaded are the press-overloaded ones, metres from the blow. house_0074's
   660-chunk knock spent its 43.9 J on 102 joints that the previous tick's presses had already
   overloaded, at a median of 5.9 m from the blow. The cost was 0.43 J per crack (DERIVED:
   43.9/102).
2. **The blows' own field also reaches far.** With the presses removed, the same blow at the same
   energy cracks 84 joints, at a median of 5.8 m. That is the rigid-group closure: one blow is
   balanced by the inertia of the whole pre-opened shell.
3. **At the large knocks, the blows decide.** house_0005's wall rocks at 0.09 m/s and 5° of tilt
   around tick 450, then topples: 3.4 m/s and 69° by tick 512. It lands at tick 516 at 83° with
   9.5 kJ, and its blows alone crack 436 of its 447 joints.
4. **The same state gives different landings.** house_0025 is identical at its birth record in
   both drives: Σ|F| 405,417 N, 316 points, 0.2304 m overlap. At the next tick it reads 302 kN
   (single-site) against 336 kN (all-18), with the same resultant to 0.15 %. At the tick after,
   its landing is 2.23 J with 5 cracks against 29.74 J with 84 cracks (MEASURED).
   - In the single-site drive, its 11 landings stay at or below 8.1 J. It lands as 28 pieces,
     frozen by about 2.2 s.
   - In the all-18 drive, its pieces stay awake until 55–56 s (runs a and b).

## 3. The hand-computed case

**The fixture** (`src/construction/fracture/parts/diag/tests.rs`, both tests pass):

- a row of 20 brick cubes, each s = 0.25 m;
- m = 1845 × 0.25³ = 28.83 kg, so w = 282.8 N (DERIVED);
- square joints of 0.0625 m², with the brick seam above.

**Case 1, uniform presses:** each cube's weight is pressed up at its centroid. The law gives zero
demand at every joint, both as one part and as two parts (MEASURED).

**Case 2, simply supported at both end cubes' centroids.** Write V_k and M_k for the shear and the
moment at joint k, between cubes k and k+1. The closed form, with reactions R = 10w:

- V_k = R − (k+1) w
- M_k = R (k+½) s − w s (k+1)²/2
- σ = 6M/s³ and τ = V/s²

| Quantity | Closed form | Law |
|---|---|---|
| Midspan σ (k = 9: M = 45 w s = 3181.5 N·m) | 1,221,712.9 Pa | 1,221,712.9 Pa |
| End-joint τ (k = 0: V = 9w) | 40,723.8 Pa | 40,723.8 Pa |

σ > 0.69 MPa at joints 3–15, and the first pass cracks exactly joints 3–15. The edge joints check
out: joint 3 has M = 27 w s, so σ = 0.733 MPa, while joint 2 has M = 20.5 w s, so σ = 0.557 MPa.

**Case 3, a standing cantilever with cube 0 buried:**

- V_k = (N−1−k) w
- M_k = w s (N−1−k)²/2

| Quantity | Closed form | Law |
|---|---|---|
| Joint 0 σ | 4,900,426.3 Pa | 4,900,426.3 Pa |
| Joint 0 τ | 85,972.4 Pa | 85,972.4 Pa |

All law values match the closed forms to 0.1 Pa.

The case carries the point of this diagnosis. The same 20 cubes:

- pressed where their weight is, carry nothing;
- on two points, crack 13 joints.

## 4. Cause

1. **Wrong truth: "a solver impulse at a point is the ground's force at that point."**
   - MEASURED:
     - the resultant is right (ΣF·up/mg 1.00 at rest, residual 0 N);
     - 2–6 points carry 90 % of a resting shell's push;
     - the split carries self-cancelling friction;
     - the same state, with only other bodies in the world, gives a different split and a 13×
       different landing energy.
   - INFERRED: for a rigid body on more than three contacts, the split of the resultant among
     points is statically indeterminate. Avian's sequential-impulse solve fixes it by warm start
     and iteration order. The ground does not.
   - The missing truth is contact compliance: the ground's and the brick's stiffness, which spread a
     resultant over the touching footprint. The landing energy, ½ Σ|J| v over per-patch impulses,
     inherits the same split.
2. **Missing truth at release: the ground the house was built into.**
   - MEASURED: the shell is born with kept chunks 0.214–0.258 m inside the terrain. The biased
     soft-contact branch pushes it out over 7–8 ticks, at up to 1.65 mg. On 0074 the split halves
     then push each other through the speculative branch, at 9.3 mg.
   - INFERRED: a released house starts in contact with its seat, not overlapping a heightfield that
     cuts its base.
3. **A pre-opened shell.**
   - MEASURED: every felled shell arrives with 223–239 joints cracked and 319–366 opened (81 of them
     unbonded faces on 0004 and 0025), including whole bonded wall corners, before it first rests.
     Under an even bearing, that shell has 4–973 joints over strength at rest, where the same
     matter whole has 0–23 (medians by site).
   - INFERRED: which part of the release opens them is not settled (§6). The earlier lane's
     reading on 0074 was 329 lift and 37 tip openings by the moving owner's law at t+1; it was not
     re-measured here.
4. **Knock order.**
   - MEASURED: the most-overloaded-first spend makes the presses pick the cracks at gentle knocks
     (73 %).
   - This is no separate truth. It is how cause 1 reaches play.

## 5. Remedies by kind

None of these was built. Each obeys the standing ban: no contact stops answering, no pieces phase,
no number is tuned, there is no limit or body-type rule, and nothing is damped, decayed,
thresholded or given grace.

1. **The bearing from compliance, in the landing law's input.** The law keeps the solver's
   resultant force and moment per touching side, which are determinate and close at 0 N. It spreads
   them over the touching underside by an elastic bed (ground E and ν, brick E), and takes blows and
   their energy from the pair's total impulse spread the same way.
   - Changes in play: resting and gently knocked shells crack where the bearing and the blow
     actually sit, and stop cracking metres away. The same state gives the same cracks whatever
     else is in the world.
   - Leaves: motion, the solver and its cost, the release, and the blows' Hertz peaks. On the
     pre-opened shell it still leaves 4–973 joints over strength at rest. These are judged only
     when a landing runs, and paid only from its energy.
2. **Compliant contact in the solver, for pieces against the ground.** Use the existing seam
   (`src/avian_ext/compliance.rs`), with stiffness from the materials.
   - Changes in play: the per-point forces become a function of overlap, and so of state. Pieces
     settle at the overlap their stiffness sets.
   - Leaves: the law unchanged.
   - Costs: every piece contact changes; stability at 1/192 s substeps needs a Resolution check;
     the seam's damping term needs a material truth of its own, never a value chosen to stop
     motion.
3. **Seating at release.** The released shell starts in contact with its seat instead of 0.21–0.26
   m inside the terrain. Either the terrain under a footprint follows the foundation (map data), or
   burial is read by volume so that ground-held matter stays with the ground.
   - Changes in play: no birth push (1.65 mg), and no split-pop at birth.
   - Leaves: the rest-state split (cause 1).
4. **A release that opens only what releases.** The owner's law at release reads the group's
   support instead of free fall, so pressed faces and bonded corners stay closed, and the felling's
   deposit stays confined to the chunks it crushes.
   - Changes in play: a shell is born whole above its base, so an even bearing leaves 0–23 joints
     over strength (medians) instead of 4–973.
   - Leaves: causes 1 and 2.
   - Which half applies waits on unknown 1.

## 6. Unknowns, and what would settle each

1. **Where the birth cracks come from:** the felling's deposits at the buried chunks, or the owner's
   law at t+1. Settle it with a dump of the construction state after the felling's deposits and
   before the owner's law, then at t+1, with each opening's cause.
2. **Whether the blows' far cracks are physical.** Blows alone at the same energy crack 60 % of the
   gentle knocks' cracks, at median distances up to 5.8 m from the blow, through a quasi-static
   rigid-inertia closure. Settle it with two runs:
   - the shell's lowest bending period against the Hertz contact time for one knock, such as 0074
     tick 441;
   - the blows-only solve on the same shell with every joint whole, which separates the opened
     state's share.
3. **The ground's compliance:** E 30 MPa and ν 0.3 are labelled Unknown. Remedy 1's bed depends on
   them only weakly while the ground is far softer than brick (8.6 GPa); the bearing then
   approaches the uniform and linear cases of Table 2. Settle it with a sourced modulus for the
   map's soil.
4. **Whether an elastic bed keeps the opened shell from cascading at a knock.** The uniform and
   linear counterfactuals on the actual state still cross strength at 4–977 joints. Only a build of
   remedy 1, driven on the same recipes, settles it.
5. **Why the solver's split changes with the rest of the world** (house_0025, single-site against
   all-18). The cause is consistent with constraint-graph colouring and body order, but it was not
   traced. Settle it by diffing the shell's per-point impulses and constraint colours at the tick
   after birth in both drives.

## 7. Files

**On the lane branch, committed:**

- `src/debris/crumble/rest_diag.rs`: TEMPORARY instrumentation, gated by `REST_DIAG`; never merges.
- `src/debris/crumble/rest_diag/offline.rs`: the offline harness. It holds the ignored tests
  `rest_diag_offline` and `rest_diag_wall`, configured by environment variables documented at the
  top of the file.
- `src/construction/fracture/parts/diag.rs` and `diag/tests.rs`: the per-joint read of the
  landing law, and the hand case.
- `src/debris/crumble.rs` and `src/construction/fracture/parts.rs`: the hooks, `mod` lines only.
- `.agents/scratch/resting-shell-overload/`:
  - recipes: `fell-0004.json`, `fell-0005.json`, `fell-0025.json`, `fell-0072.json`,
    `fell-0074.json`, `fell-all-18.json`;
  - drive runner: `run_drive.sh`;
  - run comparison: `same_world.py` (world fingerprints), `dump_diff.py` (dumps aligned at the
    felling);
  - dump readers: `dump_summary.py`, `dump_trace.py`;
  - tables: `offline_table.py`, and `report_tables.py`, which produced every table above
    (`--resting` for Table 2).

**Reproduction:**

```
bash .agents/scratch/resting-shell-overload/run_drive.sh <bin dir> .agents/scratch/resting-shell-overload/fell-0074.json target/rest-diag/runs/0074-diag-a diag
REST_DIAG_DUMP=target/rest-diag/runs/0074-diag-a/server.log REST_DIAG_OUT=target/rest-diag/0074-diag-a.offline.jsonl \
  REST_DIAG_CASCADE=1 scripts/serial-cargo test --lib --features dev_ui,bitprobe rest_diag_offline -- --ignored
python3 .agents/scratch/resting-shell-overload/report_tables.py "house_0074 a=target/rest-diag/0074-diag-a.offline.jsonl"
```

For all-18, set `REST_DIAG_IDS=house_0025,house_0004,house_0072,house_0005` to keep the parse small.
The dumps (server logs up to 105 MB) and the offline JSONL files stay under `target/rest-diag/` and
are not committed.
