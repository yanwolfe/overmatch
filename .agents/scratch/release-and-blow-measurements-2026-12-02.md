# Release-and-blow measurements, 2026-12-02

Subject: the game's building-destruction model, game state only (building chunks, bonded joints,
loose groups that land and crumble). This note measures and explains. It changes no shipped
behaviour, its instrumentation branch never merges, and it proposes no remedy.

It continues `.agents/scratch/resting-shell-overload-diagnosis-2026-12-02.md` ("the diagnosis") on
the same recipes, on top of its branch (b3530a0a1, b77f25f12). T is a site's felling tick and T+n
the n-th tick after it. Every number is labelled MEASURED (drive, run, tick) or DERIVED (inputs and
derivation). Runs a and b of every drive print the same lines, so a MEASURED number holds for both
(Method).

## The answers

**1. Where a felled shell's birth cracks come from.** Two sources, one tick apart, and neither is
the release. At T, the push rule (`fracture::strike` → `crack`, the Lamé cavity field) cracks
477–511 joints per site. Its input is the felling instrument's own deposit, about 3.6 MJ at each of
148–187 supports in the same tick. The cracks reach the shell's full height (0.22–4.52 m above its
base, median 1.8–2.2 m) and lie a median 1.5–1.6 m from the nearest crushed chunk. Replayed at half
that energy, the rule cracks 312–349. So they are the cost of the instrument, not a law of release.
At T+1, the first moving-owner law separates 319–366 joints (LiftForce and Tip): the 81 rests
between elements, and 238–285 of the seams the push rule cracked. It reads the shell as a
free body in an accelerating frame: gravity cancelled, no contact read. Meanwhile the solver is
pushing the shell up out of the ground with 0.63–1.65 times its weight, and the 0.04–0.07 rad/s
spin the law does read comes from that push. Replayed with zero spin, it separates nothing. So
this cause reads the wrong state. There is no free fall: 0 ticks and 0 m, MEASURED. The shell is
born with its lowest chunks 0.22–0.23 m inside the ground, and its frame rises 0.06–0.07 m in its
first step and 0.13–0.19 m by T+6. The first landings (T+2 or T+3, 0.005–2.2 J) then separate
90–127 more cracked seams.

**2. The burial at birth.** The ground cuts through the bottom course of every wall.
- *What is buried.* 35–51 kept chunks per site start inside the ground, 0.22–0.23 m at the deepest
  and 0.075–0.090 m at the median. They are the piers and sills of the lowest course: 1.0–1.5 t of
  a 21–22 t shell.
- *Foundation or cut wall.* 10–34 of them lie below grade by design. The other 14–25 are walls the
  ground cuts above grade, because the ground under the footprint is not level (−0.54 to +0.66 m
  about grade).
- *Why 0.22 m everywhere.* `Site::covers` buries a chunk whose centroid is under the ground, and the
  felling crushes exactly the buried chunks (plus 0–22 anchored ones). So every chunk the shell
  keeps reaches down by at most about its centroid-to-underside distance, 0.18–0.23 m on this
  course.
- *What the standing building does with them: nothing.* Its root and the terrain are both static
  bodies, and the broad phase skips static pairs (`bvh_broad_phase.rs`). So no contact exists
  until release, and the overlapping chunks are held only by their bonds.
- *The released shell's starting contact.* These chunks become its whole seat. In its first step,
  40–60 chunks touch the ground and all of the ground's upward force is on the 35–51 that were
  inside it at birth. No chunk starts at zero overlap.
- *What pushes it out.* The solver's biased soft-contact branch (`ContactNormalPart::solve_impulse`
  with `USE_BIAS`). Against a static body its softness is 48 Hz with damping ratio 10, which gives
  a bias rate of 13.98 per second (DERIVED). The bias speed at birth, 3.1 m/s, is under the 4 m/s
  clamp.
- *The push over time.* The overlap should shrink by exp(−13.98/32) = 0.646 per tick (DERIVED). It
  shrinks by 0.63–0.66 per tick at 0025 and 0072, 0.58–0.64 at 0004 and 0.50–0.68 at 0074 (which
  splits), MEASURED. The relax pass removes the bias velocity, so the push moves the shell 0.06–0.07 m in
  its first tick but leaves it with little speed (0.01–0.2 m/s). The contact force it stores reads
  0.4–1.7 times the weight.

**3. Whether a gentle knock's far cracks are physical.** In timing, a quasi-static closure is the
right kind of model; in size, the closure's far readings are not physical.
- *The knock.* The 43.9 J knock on 0074's 660-chunk piece (T+6) is a brick-on-brick contact at
  0.28 m/s with an effective mass of 2.27 t. Its Hertz contact lasts 18.5 ms and peaks at 126 kN
  (DERIVED). The law loads the piece with that same 126 kN.
- *Timing.* The shell's lowest bending periods are bracketed from 2.1–3.4 ms (a free-free beam of
  its long walls) to 55–112 ms (one wall panel bending out of plane), on either side of the
  contact. A half-sine pulse of that length drives every mode in the bracket to 0.64–1.22 of its
  quasi-static response. Within the contact, bending waves cross 6.1 m and shear waves 25 m, and
  the shell is 6.6 m long (all DERIVED). So the load is not local, and a quasi-static closure is
  right to within a factor of two.
- *Not the opened state.* The same blow alone, at the same 43.9 J, on the same shell with every
  joint whole, still cracks 63 joints and separates 38, a median 5.8 m from the blow. As ran it
  cracked 102 and separated 98, median 5.9 m.
- *Not physical in size.* On the whole shell, the first pass reads 1069 of the 1312 joints 4–8 m
  from the blow as above their limits. The worst carry 4.9–8.4 MPa of peak shear on joints of
  0.007–0.06 m² inside the far end wall's part, against a holding strength of 0.165 MPa. A
  free-free beam carrying the same 126 kN by its own inertia puts 9–13 kPa there. Even the blow's
  whole force through one wall's full section would be 112 kPa (DERIVED).
- *Where the far cracks come from.* How the law's closure shares the blow out inside a part, not
  the physics of the knock.

**4. Unknown 5** (why the solver's split differs between the single-site and all-18 drives) was not
attempted.

## 1. Birth cracks: tables

**Table 1.1: joint state at the five moments.** MEASURED, run a (b identical), law and landing lines.
"Cracked" counts every cracked joint, separated or not.

| moment | house_0074 | house_0025 | house_0072 | house_0004 |
|---|---|---|---|---|
| T, run a (run b) | 435 (422) | 421 (422) | 422 (422) | 422 (421) |
| 1. before the felling: chunks / cracked / separated | 1077 / 0 / 0 | 1077 / 0 / 0 | 1077 / 0 / 0 | 1077 / 0 / 0 |
| 2. after the deposits, before the owner's law: loads queued (with energy); joints | 374 (187); unchanged | 302 (151); unchanged | 310 (155); unchanged | 296 (148); unchanged |
| 3. after the owner's law at T: crushed / push-rule cracks / part-law failures | 187 / 511 / 0 | 151 / 508 / 0 | 155 / 477 / 0 | 148 / 508 / 0 |
| 4. after the split at T: departures; shell chunks; cracked / separated; launch v, w | 1; 890; 511 / 0; 0, 0 | 1; 926; 508 / 0; 0, 0 | 1; 922; 477 / 0; 0, 0 | 1; 929; 508 / 0; 0, 0 |
| 5. T+1, moving law: separated (LiftForce + Tip); cracked after | 366 (329 + 37); 592 | 366 (337 + 29); 589 | 319 (252 + 67); 558 | 360 (313 + 47); 589 |
| T+1 split, largest pieces | 660, 158, 18, 8, 5 | 837, 17, 17, 5, 3 | 850, 35, 6, 3, 3 | 857, 18, 8, 5, 3 |
| first landing: tick, energy, joints changed | T+3, 0.40 J, 90 separated | T+3, 2.23 J, 118 separated + 5 cracked | T+3, 0.005 J, 127 separated | T+2, 1.22 J, 120 separated + 1 cracked |
| later landings before rest | T+4 0.99 J (15), T+6 43.9 J (the knock of item 3), … | T+4 8.09 J (50), T+6 0.37 J (8) | T+4 0.46 J (31), T+6 0.001 J (6) | T+3 0.02 J (31), T+4 (7), T+5 (1) |
| first rest (≤ 0.03 m/s) | not within 64 ticks | T+6 | T+8 | T+8 |

The two moving-law lines after T+1 change nothing: the law is idle from T+2 until the item-3 knock,
except 0025 at T+5 (2) and 0072 at T+5 (6, on its 35-chunk piece). "After the deposits" changes no
joint because a deposit only queues a load. The removal and the push rule both run inside the
owner's law (`run_laws` → `fracture::strike`).

**Table 1.2: every changed joint, by tick, law and cause, with where it lies.** MEASURED, run a.
Height is the joint centroid above the shell's lowest underside (construction frame y −0.39 to
−0.42 m). Distance is to the nearest crushed chunk's centroid. Medians, with ranges in brackets.
Kinds map to the brief's words: a *rest between elements* is a pressed face, a *seam between
elements* is a bonded junction (corner, sill, floor line), and a *seam inside one element* is a bed
or head joint within one wall.

| site | tick | law: cause | change | joints | kinds (inside / between / rest) | height m | distance m |
|---|---|---|---|---|---|---|---|
| 0074 | T | felling deposits: push rule | cracked | 511 | 232 / 279 / 0 | 2.21 (0.26–4.52) | 1.61 (0.15–4.66) |
| 0074 | T+1 | moving part law: LiftForce | separated | 329 | 6 / 242 / 81 | 3.31 (0.31–4.49) | 2.70 (0.24–4.52) |
| 0074 | T+1 | moving part law: Tip | separated | 37 | 0 / 37 / 0 | 1.34 (0.34–4.52) | 1.24 (0.28–4.66) |
| 0074 | T+3 | landing: LiftForce | separated | 90 | 90 / 0 / 0 | 1.72 (0.26–2.88) | 1.06 (0.19–2.41) |
| 0074 | T+4 | landing: LiftForce; Tension | separated; cracked | 14; 1 | 14 / 1 / 0 | 1.18; 3.17 | 0.70; 2.25 |
| 0074 | T+5 | landing: LiftForce | separated | 28 | 28 / 0 / 0 | 2.44 (1.32–4.04) | 1.56 |
| 0074 | T+6 | landing (43.9 J): LiftForce; Shear; Tension | separated; cracked; cracked | 30; 32; 134 | 164 / 32 / 0 | 2.08; 3.35; 3.00 | 1.14; 2.50; 2.56 |
| 0025 | T | felling deposits: push rule | cracked | 508 | 224 / 284 / 0 | 1.94 (0.25–4.50) | 1.51 (0.15–4.59) |
| 0025 | T+1 | moving part law: LiftForce; Tip | separated | 337; 29 | 1 / 284 / 81 | 3.29; 1.34 | 2.97; 1.28 |
| 0025 | T+3 | landing: LiftForce; Tension | separated; cracked | 118; 5 | 119 / 4 / 0 | 1.46; 3.15 | 1.09; 2.70 |
| 0025 | T+4 | landing: LiftForce; Tension | separated; cracked | 30; 20 | 44 / 6 / 0 | 1.68; 2.57 | 1.13; 2.38 |
| 0025 | T+5, T+6 | moving law: LiftForce; landing: LiftForce | separated | 2; 8 | 10 / 0 / 0 | 2.73; 1.41 | 2.48; 1.21 |
| 0072 | T | felling deposits: push rule | cracked | 477 | 245 / 232 / 0 | 1.95 (0.22–4.52) | 1.48 (0.17–4.41) |
| 0072 | T+1 | moving part law: LiftForce; Tip | separated | 252; 67 | 6 / 232 / 81 | 3.31; 1.62 | 2.99; 1.09 |
| 0072 | T+3 | landing: LiftForce | separated | 127 | 127 / 0 / 0 | 1.57 (0.22–3.39) | 1.11 (0.21–2.81) |
| 0072 | T+4 | landing: LiftForce; Tension | separated; cracked | 31; 6 | 31 / 6 / 0 | 1.75; 3.85 | 1.10; 3.37 |
| 0072 | T+5, T+6 | moving law: LiftForce; landing: LiftForce | separated | 6; 6 | 6 / 6 / 0 | 3.85; 2.23 | 3.37; 2.02 |
| 0004 | T | felling deposits: push rule | cracked | 508 | 229 / 279 / 0 | 1.78 (0.34–4.52) | 1.45 (0.14–4.56) |
| 0004 | T+1 | moving part law: LiftForce; Tip | separated | 313; 47 | 0 / 279 / 81 | 3.31; 1.77 | 2.97; 1.49 |
| 0004 | T+2 | landing: LiftForce; Tension | separated; cracked | 120; 1 | 120 / 1 / 0 | 1.55; 3.17 | 1.16; 3.04 |
| 0004 | T+3 to T+5 | landing: LiftForce | separated | 31; 7; 1 | 39 / 0 / 0 | 1.34; 0.96; 1.89 | 1.05; 0.70; 1.61 |

The T+1 openings sit high (LiftForce median 3.3 m, at the floor and roof lines where the rests
are). The Tip openings sit low (1.3–1.8 m). The first landing's openings are all seams inside one
element, low in the walls (median 1.5–1.7 m), all of them seams the push rule cracked at T.

**Table 1.3: the push rule at T.** MEASURED (law line; stress at each cracked joint, split by
source with `fracture::push_attribution`) and replayed offline (`release_birth`: `fracture::strike`
on the standing state with the recorded loads).

| | 0074 | 0025 | 0072 | 0004 |
|---|---|---|---|---|
| supports loaded; energy each (median); total | 187; 3.56 MJ; 706 MJ | 151; 3.58 MJ; 576 MJ | 155; 3.69 MJ; 605 MJ | 148; 3.56 MJ; 561 MJ |
| cracks; replay at the recorded energy | 511; 511, same joints | 508; 508, same | 477; 477, same | 508; 508, same |
| replay at half the energy | 341 | 349 | 316 | 312 |
| stress over threshold, median | 3.46 | 3.86 | 3.49 | 2.97 |
| cracks one source alone reaches | 262 | 288 | 245 | 277 |
| sources at ≥ 0.1 of threshold per crack, median | 9 | 11 | 11 | 10 |
| largest single source over threshold, median | 1.08 | 1.73 | 1.13 | 1.33 |

The energy is the felling instrument's (`felling.rs`: one zero-length line per support, energy
`2 · volume · crush`), and the rule reads it as it reads a blow's. About half the cracks need the
sum of about ten supports' fields, because the supports fire together. The other half are reached
by one source alone. The count follows the energy: at half energy it is 0.62–0.68 of itself.

**Table 1.4: the first moving law at T+1, and the same state under the seat, replayed.** Offline,
`release_birth`, on the shell exactly as released (shell chunks, the push rule's cracks, nothing
separated). "As ran" calls `Assessment::default().advance(…, spin, 1/32)` with the spin the drive
read, and reproduces the drive's failures joint for joint. The last four rows run the landing law's
first pass (`Assessment::landing_diag`). They use either the contact forces the solver put on the
shell in its first step, or the same total spread evenly over its base (`bearings`, reach 0.5 m).

| | 0074 | 0025 | 0072 | 0004 |
|---|---|---|---|---|
| spin read, magnitude (rad/s) | 0.048 | 0.072 | 0.037 | 0.041 |
| as ran: separated | 329 LiftForce + 37 Tip (= drive) | 337 + 29 (= drive) | 252 + 67 (= drive) | 313 + 47 (= drive) |
| same state, zero spin | nothing | nothing | nothing | nothing |
| every joint whole, same spin | 81 LiftForce (the 81 rests) | 81 | 81 | 81 |
| solver's push in the first step, Σ up / weight | 1.04 | 1.65 | 1.07 | 0.63 |
| first pass, solver's forces: cracked / parted | 1179 / 366 | 1564 / 366 | 1490 / 318 | 1147 / 337 |
| first pass, same total spread evenly (chunks): cracked / parted | 394 / 360 (75) | 1218 / 364 (73) | 746 / 318 (77) | 769 / 360 (81) |
| every joint whole, solver's forces: cracked / parted | 1880 / 81 Tip | 2322 / 81 Tip | 2227 / 81 Tip | 1819 / 81 Tip |
| every joint whole, even: cracked / parted | 19 / 5 | 46 / 0 | 76 / 5 | 3 / 0 |

Each cause, judged against the shell it acts on:

- **Push rule at T.** It acts on the instrument's energy, which no release supplies. A base removed
  any other way brings its own deposits, and this rule would read those. So the cracks are true of
  the instrument, not of a shell whose base has gone.
- **Moving law at T+1. It reads the wrong state.**
  - The law takes a moving group to be a free body (`loads_of` with `accelerating_frame`: gravity
    cancels, spin adds centrifugal and gyroscopic loads, no contact is a source).
  - In the same tick, the solver's ground contacts carry 0.63–1.65 of the shell's weight, so the
    seat is the largest load on the shell. The spin itself comes from that uneven push.
  - Under spin alone, any rest or cracked seam that carries less than `IDLE` = 1e-9 of the owner's
    weight in compression lifts (parts.rs, `IDLE`; the LiftForce branch of the interface verdict).
  - Zero spin opens nothing, and whole seams hold the spin (only the 81 rests open). So the
    openings are the push rule's cracks plus the rests, lifted by a load that does not exist on a
    seated shell: weightless spin.
- **First landings, T+2 and T+3.** The landing law reads the seat. In its first pass it opens
  cracked seams low in the walls (LiftForce, a parting with no fracture work). Every one of them
  is a push-rule crack, and none had already separated at T+1. The replay shows the seat's
  distribution decides the first pass:
  - With every joint whole, the solver's forces crack 1819–2322 joints, while the same total
    spread evenly cracks 3–76.
  - The solver's forces bear only on the chunks the ground overlaps (item 2). This is the
    diagnosis's finding again, now present from the first step.

**Table 1.5: free fall.** MEASURED, run a, `group` records. Deepest is the shell's lowest hull
point below the ground (the clearance printed for every chunk). Rise is the construction frame's
height over its pose at the felling.

| | 0074 | 0025 | 0072 | 0004 |
|---|---|---|---|---|
| deepest at birth (hull, at the placed pose) | 0.220 m | 0.233 m | 0.219 m | 0.223 m |
| penetration the first step's contacts read | 0.214 m | 0.230 m | 0.214 m | 0.221 m |
| deepest after the first step (T+1) | 0.129 m | 0.151 m | 0.141 m | 0.130 m |
| rise after T+1; after T+6 | +0.056; +0.125 m | +0.073; +0.186 m | +0.062; +0.148 m | +0.069; +0.157 m |
| ticks of free fall; drop | 0; 0 m | 0; 0 m | 0; 0 m | 0; 0 m |

The shell never falls. Its base is born 0.22–0.23 m inside the ground, and from its first step it
is pushed up (item 2). The 0.21–0.26 m of burial is overlap at birth, not a drop height.

## 2. Burial at birth: tables

**Table 2.1: which chunks start inside the ground.** MEASURED, run a (b identical). Source: the
`site` line, which reads every chunk of the standing construction against the map's ground grid at
its placed pose, plus the house tables. "Inside" means the chunk's hull reaches below the ground.
Grade is the construction frame's y = 0, placed at the ground height under the origin
(`scatter::place`).

| | 0074 | 0025 | 0072 | 0004 |
|---|---|---|---|---|
| ground under the footprint, minus grade | −0.544 to +0.658 m | −0.289 to +0.302 m | −0.475 to +0.563 m | −0.220 to +0.186 m |
| buried (centroid under the ground) | 165 | 150 | 144 | 148 |
| crushed by the felling = buried + anchored | 187 = 165 + 22 | 151 = 150 + 1 | 155 = 144 + 11 | 148 = 148 + 0 |
| shell chunks inside the ground | 35 | 51 | 44 | 48 |
| depth: deepest; median | 0.220; 0.090 m | 0.233; 0.087 m | 0.219; 0.075 m | 0.223; 0.079 m |
| depth bins 0–5 / 5–10 / 10–15 / 15–20 / ≥ 20 cm | 12 / 9 / 9 / 4 / 1 | 15 / 18 / 14 / 3 / 1 | 16 / 12 / 11 / 4 / 1 | 14 / 16 / 12 / 5 / 1 |
| below grade by design / walls the ground cuts above grade | 10 / 25 | 30 / 21 | 20 / 24 | 34 / 14 |
| deepest of each | 0.149 / 0.220 m | 0.233 / 0.181 m | 0.181 / 0.219 m | 0.223 / 0.112 m |
| centroid height above the ground, those chunks | 0.007–0.222 m | 0.001–0.223 m | 0.003–0.291 m | 0.005–0.208 m |
| mass inside / shell mass | 982 / 20 953 kg | 1458 / 21 839 kg | 1193 / 21 643 kg | 1375 / 21 944 kg |
| elements (pier / sill chunks of the lowest course) | S, W, E piers 22; sills 13 | piers 34; sills 17 | piers 28; sills 16 | piers 35; sills 13 |
| deepest chunk: depth vs centroid-to-underside (height) | 0.220 vs 0.204 m (0.41 m), south pier | 0.233 vs 0.232 m (0.44 m), east sill | 0.219 vs 0.216 m (0.39 m), south pier | 0.223 vs 0.279 m (0.53 m), west pier |
| largest depth over centroid-to-underside | 1.24 | 1.00 | 1.14 | 1.03 |

Why the depth sits at about half a bottom-course chunk at every site (DERIVED from `Site::covers`
and Table 2.1):
- `Site::covers` marks a chunk buried when its centroid is under the ground at the placed pose
  (breakage.rs). Buried chunks are fixed parts, and the felling supports.
- The felling crushes exactly the buried chunks plus the anchored ones, so a kept chunk's centroid
  is above the ground.
- Such a chunk's hull reaches down by about its centroid-to-underside distance: 0.18–0.23 m for the
  0.35–0.44 m chunks of this course. It reaches a little further (ratio above 1) where the ground
  under a low corner is higher than under the centroid.

**What the standing building does with these chunks.** Verified in source:
- The standing construction's root is `RigidBody::Static` (construction.rs:335), and the terrain is
  a static heightfield (world.rs:303).
- Avian's broad phase skips static–static pairs (`bvh_broad_phase.rs`: "Skip static-static body
  collisions"), so no ground contact exists while the building stands.
- The 35–51 overlapping kept chunks are not buried, so they are held only by their bonds to the
  rest of the building. Every law ignores the overlap until the felling makes them part of a
  dynamic body.

**Table 2.2: the released shell's first contact and the push out.** MEASURED, run a. "Points" are
the solver's contact points with the ground in the first step (T+1). "Up / weight" is the stored
contact impulse over dt along world up, over the group's weight. "Deepest" is the lowest hull point
below the ground after each step.

| | 0074 | 0025 | 0072 | 0004 |
|---|---|---|---|---|
| T+1: points; chunks touching; chunks bearing | 156; 40; 35 | 316; 57; 51 | 273; 51; 44 | 294; 60; 48 |
| share of the upward force on chunks inside at birth | 1.000 | 1.000 | 1.000 | 1.000 |
| deepest, T+0 (birth) … T+6, m | 0.220, 0.129, 0.065, 0.039, 0.021, 0.012, 0.008 | 0.233, 0.151, 0.098, 0.065, 0.042, 0.027, 0.018 | 0.219, 0.141, 0.090, 0.057, 0.036, 0.023, 0.015 | 0.223, 0.130, 0.081, 0.051, 0.032, 0.019, 0.012 |
| per-tick ratio of deepest, T+1 … T+6 | 0.59, 0.50, 0.60, 0.55, 0.58, 0.68 | 0.65, 0.65, 0.66, 0.65, 0.65, 0.66 | 0.64, 0.64, 0.63, 0.64, 0.64, 0.65 | 0.58, 0.63, 0.63, 0.62, 0.60, 0.64 |
| frame rise, T+1 … T+6, m | 0.056, 0.087, 0.105, 0.116, 0.121, 0.125 | 0.073, 0.117, 0.146, 0.165, 0.178, 0.186 | 0.062, 0.097, 0.119, 0.133, 0.142, 0.148 | 0.069, 0.105, 0.128, 0.142, 0.151, 0.157 |
| vertical speed after each step, T+1 … T+4, m/s | 0.012, 0.162, 0.065, −0.047 | 0.199, 0.204, 0.113, 0.053 | 0.021, 0.027, 0.015, 0.008 | −0.112, −0.014, −0.015, −0.009 |
| up / weight, T+1 … T+6 | 1.04, 1.09, 0.40, 0.40, 0.57, 1.23 | 1.65, 1.12, 0.73, 0.82, 0.95, 0.98 | 1.07, 1.08, 1.00, 0.99, 0.99, 1.03 | 0.63, 1.39, 1.03, 1.04, 1.04, 1.04 |

Rows from T+2 on follow the largest piece: 660 chunks at 0074, 837 at 0025, 850 at 0072 and 857 at
0004.

**The branch that pushes the shell out.** Verified in `vendor/avian3d-0.8.0-overmatch/`:
- The shell's chunk–ground contacts are not compliant: only `track::soft_run::write_runs` writes
  `avian_ext::compliance::Laws`. So `ContactNormalPart::solve_impulse` (contact/normal_part.rs)
  takes its `USE_BIAS` branch in the substep solve (`solve_contacts::<true>`,
  `SubstepSolverSystems::SolveConstraints`):
  `bias = (softness.bias * separation).max(-max_overlap_solve_speed)`, with the softness for
  contacts against non-dynamic bodies.
- The relax pass (`solve_contacts::<false>`, `SubstepSolverSystems::Relax`) solves again without
  the bias. That removes the bias velocity after positions have moved, which is why the shell rises
  0.06–0.07 m a tick while leaving each step at 0.01–0.2 m/s.

DERIVED coefficients:
- Inputs: `update_contact_softness` (plugin.rs) with the `SolverConfig` defaults (plugin.rs: damping
  ratio 10, frequency factor 1.5, `max_overlap_solve_speed` 4.0 × length unit 1.0); no game
  override outside tests; dt = 1/32 s; 6 substeps, so h = 1/192 s (`sim_tick::SIM_STEP`).
- Frequencies: hz = 1.5 × min(1/(2 dt), 0.25/h) = 1.5 × min(16, 48) = 24 Hz, doubled against static
  bodies to 48 Hz, so ω = 301.6 rad/s.
- `compute_coefficients` (softness_parameters/mod.rs): bias = ω / (2ζ + ωh) = 301.6 / 21.571 =
  13.98 per second, and mass scale = a2 / (1 + a2) = 0.971 with a2 = ωh (2ζ + ωh) = 33.9.
- The bias speed at birth is 13.98 × 0.22 = 3.1 m/s, under the 4.0 m/s clamp, so the clamp does
  not bind.
- With the push as the only motion, overlap would decay by exp(−13.98 / 32) = 0.646 per tick. That
  is MEASURED at 0025 (0.65–0.66) and 0072 (0.63–0.65). 0004 (0.58–0.64) and 0074 (0.50–0.68) read
  lower, and their motion is not the push alone: 0074 splits at T+1, and 0004 leaves its first step
  moving down at 0.11 m/s.

So the stored contact force (Table 2.2, last row) does not carry the push. It reads about the
weight because the relaxed impulse is what stops the shell's approach. The push lives in the pose:
a first-order position correction at 13.98 per second, started from 0.22 m of overlap that the
standing building never saw.

## 3. The gentle knock: tables

The knock is MEASURED in the 0074 drive, run a, at tick 441 (T+6). The 158-chunk piece lands on
the 660-chunk piece, and the 660 piece's landing record carries one blow patch (the `patches`
field).

**Table 3.1: the blow's contact.** DERIVED with K. L. Johnson, *Contact Mechanics* (1985), §11.4,
from the inputs the landing law reads (`crumble::landing_force`).

| quantity | value | source |
|---|---|---|
| struck chunk; striking chunk | 308 (660 piece); 844 (158 piece), brick on brick | MEASURED |
| blow J; closing speed v | 631.4 N·s; 0.278 m/s | MEASURED |
| effective mass m = J / v | 2269 kg | DERIVED |
| E* = 1 / (c₁ + c₂), with c = (1 − ν²)/E = 1.090e-10 1/Pa each | 4.59 GPa | materials.ron, DERIVED |
| R, from each chunk's equal-volume sphere | 0.079 m | DERIVED |
| approach δ = (15 m v² / (16 E* √R))^(2/5) | 1.75 mm | DERIVED |
| peak P = 4/3 E* √R δ^(3/2) | 125.6 kN; the law's blow force is 125.6 kN | DERIVED; MEASURED (offline `release_blow`) |
| contact time t_c = 2.94 δ / v | 18.5 ms | DERIVED |
| energy ½ J v × the struck side's compliance share | 43.9 J (the record's 43.9 J) | DERIVED |
| Hertz mean pressure | 290 MPa, against brick's dynamic crush strength of 86 MPa (36.5 MPa × DIF 2.357) | DERIVED |
| sensitivity: a crushing contact at 86 MPa (k = 2πR p) | t = 22.9 ms, peak 86.6 kN | DERIVED |

The contact would crush brick locally. Read as a crushing contact instead of an elastic one, it
lasts 24 % longer and peaks 31 % lower. Neither changes the comparisons below.

**Table 3.2: the shell's lowest bending periods against the contact time.** DERIVED from the
inputs below.

Inputs:
- the 660 piece's box, 4.22 × 4.49 × 6.60 m;
- its mass, 16 237 kg (the house tables);
- its wall thickness, 0.25 m (the median thinner plan side of its brick chunks);
- the brick's stiffness and density from materials.ron: E 8.6 GPa (`Derived` there), ν 0.25
  (`ASSUMED` there), ρ 1845 kg/m³ (`Measured` there).

The shock response is the largest response of an undamped single mode of period T to a half-sine
pulse of duration t_c, over its static response to the peak. During the pulse it is
(sin ω_p t − b sin ω t)/(1 − b²), with b = T/(2 t_c); after it, |4r cos πr / (4r² − 1)|, with
r = t_c / T. The quasi-static closure reads 1.

| model | stiffness | period T | t_c / T | shock response |
|---|---|---|---|---|
| free-free beam along the 6.6 m side, two long walls as webs, vertical plane: ω = 4.730² √(EI / (μL⁴)), μ = M/L | I = 2tH³/12 = 3.77 m⁴ | 3.4 ms | 5.5 | 1.10 |
| the same beam bending in plan | I = 2(tH(W/2)² + Ht³/12) = 10.0 m⁴ | 2.1 ms | 8.9 | 1.05 |
| one long wall panel out of plane, simply supported on its ends and base, free at the top (as a 2H-high simply supported plate): ω = π²(1/L² + 1/(2H)²) √(D / (ρt)) | D = Et³/(12(1 − ν²)) = 11.9 MN·m | 112 ms | 0.17 | 0.64 |
| the same panel with all four edges simply supported | same D | 55 ms | 0.34 | 1.22 |

How far the load reaches within the contact (DERIVED):
- Shear waves travel √(G/ρ) = 1365 m/s (G 3.44 GPa, a stand-in in materials.ron), so they cross
  25 m in 18.5 ms.
- The wall plate's bending waves travel at a group speed of 2 √(π/t_c) (D/(ρt))^(1/4) = 331 m/s at
  the pulse's own frequency, so they cross 6.1 m.
- The piece is 6.6 m long.

Limits of these models:
- The beam is Euler–Bernoulli on a squat box (L/H = 1.5), where shear deformation lengthens the
  period.
- Masonry joints are softer than the brick's E, which lengthens every period.
- Both push the beam periods toward the pulse, where the response is near 1. For any period at all,
  the half-sine response never exceeds 1.77. So the closure is right to within a factor of two
  whichever model is nearer the truth.

**Table 3.3: the blow's solves on the 660 piece.** Offline (`rest_diag_offline`): the landing law's
own cascade (`crumble`), on the record's state. "As ran" reproduces the drive (`reproduced: true`).
Reach is each cracked joint's distance from the blow point.

| solve | sources | joint state | energy | cracked | separated | fragments | largest | spent | reach median / max |
|---|---|---|---|---|---|---|---|---|---|
| as ran | presses + blow | as landed (the push-rule cracks and the T+1 to T+5 openings) | 43.9 J | 102 | 98 | 3 | 654 | 42.7 J | 5.86 / 6.79 m |
| blow only | blow | as landed | 43.9 J | 84 | 86 | 4 | 632 | 42.7 J | 5.83 / 6.79 m |
| blow only, every joint whole | blow | whole | 43.9 J | 63 | 38 | 1 | 660 | 43.5 J | 5.80 / 6.62 m |
| blow only, every joint whole, unlimited energy | blow | whole | unlimited | 1441 | 1313 | 323 | 88 | 1164 J | 5.67 / 6.89 m |
| for contrast, the 158 piece at the same tick (a 3.5 × 3.8 m wall slab, struck on its edge) | blow only, whole | whole | 43.9 J | 53 | 23 | 1 | 158 | 43.8 J | 0.84 / 2.08 m |

**Table 3.4: the first pass on the 660 piece, by distance from the blow.** Offline,
`landing_diag` (each bonded joint's utilisation: the larger of tension over tensile strength and
shear over holding). Each cell: joints / over 1 / over 0.5 / largest ratio / over 1 at an interface
between parts.

| distance from the blow | blow only, as landed | blow only, every joint whole | presses + blow, every joint whole |
|---|---|---|---|
| 0–0.5 m | 16 / 16 / 16 / 14.2 / 0 | 31 / 28 / 31 / 6.3 / 0 | 31 / 31 / 31 / 9.8 / 0 |
| 0.5–1 m | 46 / 42 / 46 / 10.9 / 0 | 70 / 60 / 69 / 3.7 / 0 | 70 / 70 / 70 / 7.8 / 3 |
| 1–2 m | 93 / 56 / 66 / 22.1 / 10 | 125 / 78 / 95 / 4.7 / 13 | 125 / 89 / 100 / 10.9 / 11 |
| 2–4 m | 361 / 177 / 240 / 81.4 / 20 | 403 / 164 / 262 / 6.8 / 19 | 403 / 220 / 286 / 23.0 / 38 |
| 4–8 m | 1155 / 956 / 1039 / 80.5 / 106 | 1312 / 1069 / 1163 / 50.9 / 158 | 1312 / 1136 / 1229 / 48.4 / 207 |

The most loaded far joints in the whole state (blow only; 359 of the 1069 far joints over 1 are
tension-led, the rest shear-led) all sit inside a part's kernel (level 1), in the far end wall at
z = +2.88 m, 5.6–6.7 m from the blow. A sample:

| joint | distance | area | peak shear / holding | tension / tensile |
|---|---|---|---|---|
| 1713 | 5.65 m | 0.007 m² | 8.39 / 0.165 MPa | 4.35 / 0.69 MPa |
| 1771 | 5.75 m | 0.040 m² | 6.36 / 0.165 MPa | 2.20 / 0.69 MPa |
| 1725 | 5.65 m | 0.016 m² | 5.40 / 0.165 MPa | 4.54 / 0.69 MPa |
| 1689 | 5.67 m | 0.057 m² | 5.31 / 0.165 MPa | 3.28 / 0.69 MPa |
| 1935 | 6.67 m | 0.007 m² | 5.04 / 0.165 MPa | 3.15 / 0.69 MPa |

**The continuum reading of the same closure.** DERIVED:
- With the blow as its only source, the law balances the blow by the body's own inertia: a free
  body, no supports.
- Model the 660 piece as a uniform free-free beam of length L = 6.6 m, with the 125.6 kN blow P at
  one end and the rigid-body inertia distributed along it.
- The inertia then loads it at w(ξ) = (P/L)(4 − 6ξ), with ξ the distance from the blow over L. The
  shear is V(ξ) = P(−1 + 4ξ − 3ξ²) and the moment M(ξ) = −PL ξ(1 − ξ)², largest at ξ = 1/3
  (123 kN·m).
- Over the far end, ξ = 0.85–1.0, |V| ≤ 0.23 P = 29 kN and |M| ≤ 0.019 PL = 16 kN·m.
- On the two long walls' section (2.25 m², I = 3.77 m⁴, c = 2.25 m), that is a mean shear of
  13 kPa and a bending stress of 9 kPa.
- The bluntest bound: the blow's whole force through one wall's full section (1.12 m²) is 112 kPa.

The law's far readings are 4.9–8.4 MPa: 45–75 times that bluntest bound, and roughly 380–650 times the
beam's 13 kPa mean shear. A virtual cut through a continuous wall carries the wall's stress, whatever the cut's area.
So the area dependence (the worst are the smallest joints) and the size of these readings belong to
the law's distribution inside a part, not to the knock. The timing analysis (Table 3.2) rules out a
dynamic cause, and the whole-joint solve (Table 3.3) rules out the opened state.

## Method

**Base and instrumentation.** The base is `lane/agent-a1f17b95b2c265400` at b77f25f12, the
diagnosis's branch. It was kept although main has moved, as the brief asks. This lane adds
TEMPORARY instrumentation, gated by `REST_DIAG` like the diagnosis's, which never merges:
- `src/construction/breakage/release_diag.rs` and its hooks in `breakage.rs`. Every owner's law run
  prints a `law` line: the joint census before and after; the loads with their energy, crushed
  radius, blow, press and peak; the chunks crushed and worn; each push-rule crack with its stress,
  threshold, largest source and number of sources (`fracture::push_attribution`, added to
  `fracture.rs`); each part-law failure with its cause, demand, capacity and work; the split; and
  the departures. Lines print in root order, so the dump is deterministic.
- `src/construction/fracture/parts.rs` and `src/debris/crumble.rs`: each landing's changes with
  their cause, pass and whether the cascade paid for them (a `landcause` line).
- `src/debris/crumble/rest_diag.rs`: a `site` line per construction (every chunk's centroid and
  hull clearance over the ground grid at the placed pose), and the landing record's blow `patches`.
- `src/debris/crumble/rest_diag/offline.rs`, all `#[ignore]`:
  - `release_tables` writes the house's chunk and joint tables;
  - `release_birth` replays the felling's push rule and the first moving law, with the seat
    counterfactuals of Table 1.4;
  - `rest_diag_offline` gains the whole-joint solves and the by-distance first pass (Tables 3.3 and
    3.4).

**Neutrality, proved once.** The drive 0074-base ran the base binaries (b77f25f12) against 0074-a on
this branch, both MEASURED.
- The base's line kinds (`group`, `state`, `crumbled`, `buried`), with the new `patches` field
  removed: 184 against 184 lines, 0 differ (`neutral_diff.py`).
- The world fingerprint: 0 of 1327 common ticks differ (`same_world.py`).

**Repeats.** Every site drove twice (a, b).
- Every line kind, new ones included, matches: 0074, 17 502 lines with 0 differing; 0025, 320 with
  0; 0072, 76 with 0; 0004, 83 with 0.
- World fingerprints differ on 0 of 1327, 1342, 1347 and 1341 ticks.
- The derived traces and burial tables of run b equal run a's byte for byte, except the absolute
  felling tick (Table 1.1).
- Each drive was VALID: 2 clients, 1285–1286 ticks over 40 s at 32.1 Hz.

**Machine.** No two game processes ran at once: `run_drive.sh` waits for none, and every drive ran
in sequence. Every build checked memory pressure first and went through `scripts/serial-cargo`.

**Recipes.** Binaries are built with
`scripts/serial-cargo build --features dev_ui,bitprobe --bin overmatch-server --bin overmatch` and
copied into a bin directory. The base binaries came from b77f25f12 the same way.

```
bash .agents/scratch/release-and-blow/run_all.sh <diag bin dir> <base bin dir> target/release-blow/runs
python3 .agents/scratch/release-and-blow/neutral_diff.py target/release-blow/runs/0074-a/server.log target/release-blow/runs/0074-base/server.log
python3 .agents/scratch/resting-shell-overload/same_world.py .agents/scratch/resting-shell-overload/fell-0074.json target/release-blow/runs/0074-a/server.log target/release-blow/runs/0074-b/server.log
RELEASE_TABLES=$PWD/target/release-blow/house_tables.jsonl scripts/serial-cargo test --lib --features dev_ui,bitprobe release_tables -- --ignored
REST_DIAG_DUMP=$PWD/target/release-blow/runs/0074-a/server.log REST_DIAG_IDS=house_0074 \
  scripts/serial-cargo test --lib --features dev_ui,bitprobe release_birth -- --ignored --nocapture
python3 .agents/scratch/release-and-blow/release_trace.py target/release-blow/runs/0074-a/server.log target/release-blow/house_tables.jsonl house_0074
python3 .agents/scratch/release-and-blow/site_burial.py target/release-blow/runs/0074-a/server.log target/release-blow/house_tables.jsonl house_0074
REST_DIAG_DUMP=$PWD/target/release-blow/runs/0074-a/server.log REST_DIAG_OUT=$PWD/target/release-blow/0074-a.offline.jsonl \
  REST_DIAG_IDS=house_0074 REST_DIAG_UNTIL_AFTER_BORN=8 REST_DIAG_STRIDE=1000 \
  scripts/serial-cargo test --lib --features dev_ui,bitprobe rest_diag_offline -- --ignored
python3 .agents/scratch/release-and-blow/blow_times.py target/release-blow/runs/0074-a/server.log target/release-blow/house_tables.jsonl house_0074 441 660
```

Swap the site id (0025, 0072, 0004) for the others. The dumps and the offline JSONL stay under
`target/release-blow/` and are not committed.

## Unknowns left

1. **What sends the far end wall's kernel readings to MPa.** `Kernel::hold` reads them inside the
   part, on joints as small as 0.007 m², under a 126 kN blow (Table 3.4). This unknown decides
   item 3's far cracks.
   - *Settle by* summing the kernel's carried wrenches across a section of that wall and setting
     them against the part's own inertial load (mass × acceleration from the closure). Then apply
     the same blow to a lone whole wall part, and compare the readings with the continuum's
     9–13 kPa.
2. **What energy a support removal should deposit.** The felling instrument's 3.6 MJ per support
   (twice the crush work, all supports in one tick) sets the 477–511 birth cracks. At half the
   energy they fall to 312–349.
   - *Settle by* a felling drive whose removal deposits nothing, which isolates what the release
     itself cracks. On Table 1.4's evidence, that is the 81 rests opened by weightless spin.
3. **Whether the first step's solver forces are a seat load the landing law should read as they
   are.** With every joint whole, they crack 1819–2322 joints at the first pass, while the same
   total spread evenly cracks 3–76 (Table 1.4).
   - *Already known:* they bear only on the 35–51 chunks the ground overlaps, and they come from
     the biased push, whose stored part is about the weight (Table 2.2).
   - *Settle by* reading a felled shell born at zero overlap: the same drive on level ground, or
     with the bottom course's overlap removed from the instrument's starting state.
4. **Unknown 5** of the diagnosis (the single-site against the all-18 split) was not attempted.
