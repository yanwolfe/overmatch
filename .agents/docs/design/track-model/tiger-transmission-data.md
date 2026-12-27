# Tiger I transmission — authored data tables (2026-07-18)

Supersedes the geometric inference in codex's derivation run: the REAL per-gear speed
ladder surfaced (alanhamby.com/technical.shtml, corroborated by the Jentz & Doyle scan's
2.84 km/h first-gear figure and the panzerbasics top-gear anchors). Confidence per value:
ANCHOR (source-stated) / DERIVED (arithmetic from anchors) / INFERRED (assumption, stated).

## Anchors

- Maybach OLVAR OG 40 12 16, 8F/4R preselector [ANCHOR]
- OLVAR direct addressing: British Preliminary Report No. 19 and period operating instructions
  describe preselection of an arbitrary gear while any gear is engaged [ANCHOR]. Therefore the
  Tiger authors `gearbox.shift_addressing: Direct`: the scheduler may commit F6→F4 in one paid
  shift window. This is a selection capability, not a faster generic gearbox rule.
- Per-gear max speeds @ 3000 rpm (km/h): F1 2.8, F2 4.3, F3 6.2, F4 9.2, F5 14.1, F6 20.9,
  F7 30.5, F8 45.4; R1–R4 identical to F1–F4 [ANCHOR — hamby; Jentz scan gives 2.84 for F1;
  the reverse speeds are contradicted by D 656/21+, #561]
- Top gear: gearbox 0.98 × final drive 10.55 = total 10.339 [ANCHOR]
- The gearbox part of D 656/21+ (February 1943), p. 3, prints the speeds at 3000 rpm as 2.8, 4.2,
  6.1, 9.1, 13.9, 21.3, 30.0 and 45.0 km/h [ANCHOR]; the sheet keeps the list above.
- Steering: "wheel controlled hydraulic operated regenerative" [ANCHOR — architecture
  confirmation]; minimum turning radius 3.44 m, MAXIMUM turning radius 165 m [ANCHOR];
  two fixed radii per gear, 16 total [ANCHOR]; "steering ratio 1.28" [ANCHOR, meaning
  unresolved — not used]
- Track contact surface 3.605 m; 96 links/track; 26.76 kg/link; combat track width 720 mm
  [ANCHOR — authoring cross-checks: our spec has 97 links (loop-rounding, fine),
  link_mass 30.0 and width 0.79 differ slightly — feel-neutral, revisit at Tiger authoring]

## The engine follows the tank's date

The sheet's tank is of December 1942 and has the HL210 P45. The first 250 Tigers had it; the HL230
P45 came with the 251st, in May 1943 (tiger1.info).

**HL210 P45.** From *Panzerkampfwagen Tiger Ausführung E, Firmen-Gerätbeschreibung und
Bedienungsanweisung zum Fahrgestell*, February 1943 (D 656/21+,
<https://bushmakow.com/library/155-d-656_21-tiger/>), which describes both engines; pages are of its
engine part:

- 650 PS @ 3000 rpm, 12 cylinders, 125 × 145 mm, 21,350 cm³, compression 6.8:1, 1050 kg [ANCHOR, p. 1]
- "The engine may run at a normal speed of 3000 rpm. Higher speeds are not allowed." [ANCHOR, p. 18,
  for both engines]
- A centrifugal governor closes throttles of its own, whatever the pedal does, "to protect against
  passing the highest speed" [ANCHOR, p. 16]. Its setting for this engine is not printed.
- A warm engine idles at about 500 rpm [ANCHOR, p. 22]. The Panther's manuals of 1944 give 800 rpm.
- Torque: no figure found.

**HL230 P45**, for a tank from May 1943 on:

- 700 PS @ 3000, 23,000 cm³ (130 × 145 mm), compression 6.8:1, 1250 kg [ANCHOR, D 656/21+ p. 1];
  peak torque ~1850 N·m @ 2100 (alternate conversion 1810) [ANCHOR, medium confidence]
- Its governor acts at 3000 rpm in February 1943 [ANCHOR, D 656/21+ p. 16] and at 2500 rpm, with
  600 PS and 38 km/h, on 10 May 1944 [ANCHOR, D 656/23 pp. 6 and 13]. The change is dated November
  1943 second-hand (Jentz & Doyle 1993); the order's text is not found, nor whether it reached tanks
  that still had an HL210. At 2500 rpm F8 = 37.8 km/h [DERIVED].

## Open discrepancy (resolve at Tiger authoring)

Sprocket: RON authors 19 teeth (mesh-measured) → r_s = 19×0.130/τ = 0.3931 m; the
2.6 m/rev anchor implies 20 links/rev → r_s = 0.4138 m. IMPLEMENTATION RULE: author
per-gear SPEEDS (the anchors) and derive reductions internally against the spec's own
r_s — speed ratios are r_s-independent, so the ladder survives whichever tooth count wins.

## The ladder (DERIVED from speed anchors, scaled off the anchored G8 = 10.339)

| gear | G_total | v @3000 (km/h) | v @2900 (m/s) | R_tight (m) | r_tight | R_wide (m) | r_wide |
|---|---:|---:|---:|---:|---:|---:|---:|
| F1 | 167.64 | 2.8 | 0.752 | 3.44 [A] | 0.3954 | 10.2 | 0.7445 |
| F2 | 109.16 | 4.3 | 1.155 | 5.28 | 0.5599 | 15.6 | 0.8259 |
| F3 | 75.71 | 6.2 | 1.665 | 7.62 | 0.6727 | 22.5 | 0.8759 |
| F4 | 51.02 | 9.2 | 2.470 | 11.30 | 0.7670 | 33.4 | 0.9147 |
| F5 | 33.29 | 14.1 | 3.786 | 17.32 | 0.8416 | 51.2 | 0.9435 |
| F6 | 22.46 | 20.9 | 5.612 | 25.68 | 0.8903 | 76.0 | 0.9615 |
| F7 | 15.39 | 30.5 | 8.190 | 37.47 | 0.9235 | 110.8 | 0.9735 |
| F8 | 10.34 | 45.4 | 12.191 | 55.78 | 0.9479 | 165.0 [A] | 0.9821 |
| R1–R4 | = F1–F4, sign reversed | | | | | | |

- Radius law: R_g = R_F1_tight × G_F1/G_g within each step (radius ∝ output speed per
  engine rev — codex's corrected direction) [INFERRED mechanism, anchored at BOTH corners]
- Tight:wide ratio = (165/3.44)·(G8/G1) = **2.958 per gear** [DERIVED from the two radius
  anchors — replaces the earlier 2× guess]
- r = (R − b)/(R + b) with b = 1.4904 m (spec plane_x): the belt-speed ratio the fixed-radius
  constraint enforces.

## HL210 torque curve (piecewise-linear authoring points)

| rpm | N·m | provenance |
|---:|---:|---|
| 800 | 1207 | INFERRED: the HL230's point × 650/700; the game holds it flat down to idle |
| 2100 | 1718 | INFERRED: the HL230's peak × 650/700 |
| 2500 | 1566 | INFERRED: the HL230's point × 650/700 |
| 3000 | 1522 | DERIVED from the 650 PS anchor |

The two engines share stroke, compression, valve timing and the type of carburettor, and their powers
at 3000 rpm are in the ratio of their printed displacements (0.929 and 0.928), so one factor carries
the curve over. The carburettors' control differs (the pedal, p. 6; the HL230's by its governor from
1800 rpm, p. 16), so the shape below that speed is the weakest part. A full-load curve of the HL210
would replace it.

The sheet's `governed_rpm` is where the game's governor begins to cut and its cut is complete
`governor_cut_rpm` (100) later, so 2900 puts the engine's highest speed at the 3000 that p. 18 allows.
Rejected: a cut that begins at 3000, which needs a crank limit of 3100 that the manual forbids.

## HL230 torque curve (piecewise-linear authoring points)

| rpm | N·m | provenance |
|---:|---:|---|
| 800 | 1300 | INFERRED (~0.70 × peak) |
| 2100 | 1850 | ANCHOR (medium — 1810 by alternate conversion) |
| 2500 | 1686 | DERIVED from 600 PS anchor |
| 3000 | 1639 | DERIVED from 700 PS anchor |

No sheet uses this curve; it is for a tank of the later year.

## Sanity

- F8 @ 2900 → 12.19 m/s = 43.9 km/h; the manual gives 45 km/h on a road (chassis part, p. 37).
- F1 combined sprocket force at peak torque ≈ 1718×167.6/r_s ≈ 700–730 kN (r_s-dependent)
  → far past the 2×252 kN grip cap: first gear saturates traction, as it should.
- Stage-C 20-degree reconstruction: total grade demand is **191.2 kN DERIVED** from
  `57 000 × 9.81 × sin(20°)`. At the investigation's **~980 rpm DERIVED** F4 landing, the authored
  curve and reduction give **~157 kN DERIVED**, a reserve deficit; F3 clears the
  `0.10 D + 10 kN` scheduler margin.
