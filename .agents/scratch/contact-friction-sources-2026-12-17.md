# Contact friction sources, 2026-12-17

Subject: the game's contact model, game state only. This note collects physical facts for sliding
friction between a tank hull's steel and brick, and between bricks. `assets/materials/materials.ron`
carries these as `Unknown`: RHA and Cast at 0.5 (near lines 152 and 206) and Brick at 0.65 (near line
663). This is read-only research, and no code or data changed.

The labels are as follows:

- **MEASURED**: the source's own measurement, read at the page or table given.
- **READ**: an abstract, a restatement or a search excerpt. The measurement itself was not inspected.
- **DERIVED**: computed here from the inputs named.

## 1. How the game uses the rows (code facts)

- **The pair rule.** A pair's coefficient is the geometric mean of the two rows (`src/substances.rs:52-84`,
  `PAIR_RULE`). `contact_friction` sets static and dynamic to the row's one value. The vendored narrow
  phase hands the solver only the combined dynamic coefficient
  (`vendor/avian3d-0.8.0-overmatch/src/collision/narrow_phase/system_param.rs:736-748`). So one number
  per row is both the limit for sticking and the coefficient for sliding.
- **Hull on brick today.** The fixture tank's hull and turret proxies wear `RHA`
  (`assets/tiger_1/tiger_1.tank.ron:318-319`). Hull on brick is therefore √(0.5 × 0.65) = 0.570
  (DERIVED), which is the bound note's printed 0.57.
- **Brick's three roles.** The Brick row's value is also the joint law's Coulomb slope.
  `JointStrength::of` limits shear to cohesion + μσ, with μ the `pair_friction` of the joint's two
  chunks (`src/construction/fracture/bondsolve.rs:833-897`). Brick on brick at 0.65 is therefore three
  things at once:
  - chunk-on-chunk contact;
  - an intact bed joint's slope, beside the row's `shear_cohesion` (Segura's 0.165 MPa intercept);
  - the friction of a crack or a rest.
- **What 0.3 to 0.4 would take.** For hull on brick to be 0.3 or 0.4 under the rule, the RHA row must
  be 0.14 or 0.25 (μ² / 0.65, DERIVED). That also makes armour on armour 0.14 to 0.25.

## 2. Steel on brick, concrete and stone

| # | Source | Pair, steel finish | Conditions | μ | Label |
|---|---|---|---|---|---|
| 1 | King & Pandey 1978 (Proc. ICE pt 2, 65:749-760), as Crisafulli, Carr & Park 2000 (Bull. NZSEE 33(1)) restate it, Table 1 | brick on steel 0.50; mortar on steel 0.44; concrete on steel 0.41; brick on concrete 0.62; mortar on concrete 0.42; concrete on concrete 0.44 | none stated, static or kinetic unstated. Crisafulli doubts the set: concrete on concrete sits below brick on concrete | as listed | READ |
| 2 | Morin, Metz 1831-33; *Fundamental Ideas of Mechanics and Experimental Data* (1860 English edition, archive.org `fundamentalideas00moririch`), p. 312 Table I and p. 313 Table II | wrought ("forged") iron on oolitic limestone, and on hard limestone (muschelkalk) | dry ("without unguent"), dressed plane faces; no speed or pressure on these pages | on oolite: static 0.49, in motion 0.69. On muschelkalk: 0.42 and 0.24 (0.30 wet) | MEASURED |
| 3 | PCA lab report behind Rabbat & Russell 1985 (J. Struct. Eng. 111(3):505-515), NRC ADAMS ML19261A846, Table 4 | as-rolled SA 516 Gr 70 plate, hand-tool cleaned per SSPC-SP2: rust scale hammered off, loose mill scale brushed off, tight scale left | concrete (21-34 MPa design) cast on the plate, bond broken before the friction test; dry; 0.41 MPa; 0.1 in of slip in 3-5 min, run to 0.5 in | peak 0.62-0.77 (mean 0.69). Sliding ("effective", the lowest after the peak) 0.56-0.58 (mean 0.57). Wet: 0.62-0.71 and 0.60-0.70 | MEASURED |
| 4 | Baltay & Gjelsvik 1990 (J. Mater. Civ. Eng. 2(1):46-49) | machined mild steel (HRB 68); a mill-scale surface also run | between concrete pads (25 MPa); nominal 0.007 to 469 MPa | "nearly constant", mean 0.47. Mill scale ran lower below 69 MPa. The concrete crushes and the steel ploughs. A citing paper gives a spread of 0.3-0.58 | READ (abstract fragments; ASCE refused the fetch) |
| 5 | Joachim, Ma & Oettel 2026 (Sci. Rep. 16:24197), Table 8 | S355, as-milled "rolled" (Ra 4.0 µm) or ground (Ra ≤ 0.8 µm), on C80/95 concrete cast against ground steel (Ra 1.0 µm) | push-out per EN 1994-1-1 at 1, 5 and 10 MPa, 0.01 mm/s | rolled on concrete: static 0.42-0.51, dynamic 0.21-0.23. Ground on concrete: 0.31 and 0.19-0.21. Steel on steel in the same rig: rolled 0.23-0.30 and 0.24-0.36; ground 0.22-0.25 and 0.13-0.14 | MEASURED |
| 6 | Al Shanti et al. 2026 (ACI Mater. J. 123(3):95-106) | concrete on blast-cleaned steel (SSPC-SP6) | four concrete roughnesses, 18-50 kPa, 3-9 mm/s | static 0.68-0.75 (mean 0.72). Roughness, rate and stress had no significant effect. No kinetic value reported | READ (abstract) |
| 7 | Zhang et al. 2008 (14th WCEE, paper 12-01-0050) | polished steel blocks on cement mortar (35 MPa) | shake table, repeated sliding, 82 kN on four 75 mm square contacts. The paper's 14.6 N/mm² is 82 kN over one contact; shared by four, it is 3.6 N/mm² (DERIVED) | about 0.5 on first sliding. About 0.8 after a few cycles, as the steel scraped the mortar, then stable. Polished steel on steel: 0.15, rising to 0.6 with adhesive wear | MEASURED |
| 8 | McCormick et al. 2009 (Earthq. Eng. Struct. Dyn. 38(12):1401-1419), the journal version of row 7 | as row 7 | as row 7 | constant while sliding, mean about 0.78, 0.74-0.84 across cases | READ (abstract) |
| 9 | Uesugi & Kishida 1986 (Soils Found. 26(4):139-149), Table 13 and Figs. 11-13 | dry sand sheared on mild steel, Rmax 2.9 to 115 µm | simple shear and shear box, 98 kPa | at yield: 0.27 at Rmax 2.9 µm (sand D50 0.18 mm), up to 0.84-0.87 at Rmax 40 µm (dense sand). It rises with Rmax / D50 and is capped by the sand's own peak shear ratio. At Rmax 8.7-23 µm, inside the 5-20 µm the paper cites for pile steel, it is 0.40-0.66 | MEASURED |

**What the steel rows say:**

- **The full range.** All sources on dry steel against a mineral face give 0.31-0.77 static and
  0.19-0.84 sliding.
- **Where values fall at or under 0.4.** Only these cases:
  - smooth or machined steel on smooth, hard concrete (row 5);
  - iron sliding on hard limestone (row 2, 0.24);
  - sand on polished steel (row 9);
  - the low end of Baltay's spread (READ).
- **Cases close to a hull on brick.** These are steel scraping or ploughing a face of brick-like
  strength, under high local pressure. They run 0.47-0.84: rows 1, 2 (oolite), 3, 4, 7 and 8.
- **Debris.** A dry granular layer does not lubricate a rough face. The interface takes the smaller of
  two values: the one the steel's roughness allows, and the grains' own shear ratio (row 9). Brick
  dust itself has no source.
- **Steel finish.** No source tested armour plate, cast armour or painted plate.
  - The nearest is row 3's as-rolled plate with tight mill scale.
  - Row 4's mill-scale surface ran lower than machined steel below 69 MPa.
  - The only direct steel-on-fired-clay value is row 1's 0.50, with no conditions.

## 3. Brick on brick, and the mortar joint

**Dry unit on unit:**

| Source | Units | Conditions | μ | Label |
|---|---|---|---|---|
| Morin, as row 2 above | common brick on oolitic limestone, and on muschelkalk | dry | 0.67 static and 0.65 in motion (oolite); 0.67 and 0.60 (muschelkalk). Morin has no brick-on-brick row | MEASURED |
| Bui et al. 2017 (Eng. Struct. 136:277-294), §3.1 | brick units 50 × 105 × 220 mm, 35 MPa, 2200 kg/m³. The passage states neither the unit material nor the test method | dry-jointed walls | friction angle between brick faces 38°, so μ 0.78 (DERIVED from the angle) | READ |
| Quezada et al. 2016 and Savalle et al. 2020 (Lyon) | small clay bricks | inclined plane | 32° ± 2°, so μ 0.58-0.67 | READ in a search summary only. The HAL copy refused the fetch, so the figure is unconfirmed |
| Lin et al. 2015 (Materials 8:8731-8744), Table 2 | solid concrete bricks, not clay | dry cyclic triplets at 0.1, 0.3 and 0.5 MPa, ±0.8 to 3.2 mm | sliding 0.48, 0.56 and 0.62 by stress level. Pooled 0.61, falling to 0.58 with wear | MEASURED (analogue) |

No source gives a kinetic value for fired clay brick sliding on fired clay brick. A sled or tilt test of
the row's brick on itself, dry and dusted, static and kinetic, would settle it.

**The mortar joint, intact and cracked:**

| Source | Specimens | μ | Label |
|---|---|---|---|
| EN 1052-3:2002 §8.2, §10 | triplets: at least 3 at each of 0.2, 0.6 and 1.0 MPa (for units over 10 MPa), shear stress raised at 0.1-0.4 MPa/min | A linear regression of peak shear on precompression gives fvo (intercept) and tan α (slope). Characteristic values: fvok = 0.8 fvo and tan αk = 0.8 tan α | READ (a copy of BS EN 1052-3:2002) |
| EN 1996-1-1:2005 §3.6.2(3), eq. 3.5 and Table 3.4 | design rule | fvk = fvko + 0.4 σd, capped at 0.065 fb or fvlt. Clay fvko is 0.10-0.30 MPa by mortar class. The 0.4 is a design slope on the design stress over a wall's compressed part, not a measured joint coefficient: it is 0.33-0.62 of the measured means below (DERIVED) | READ |
| Segura et al. 2021 (J. Build. Eng. 44:103277), §3.3 and Tables 3-5 | TC triplets: extruded solid clay brick (27.9 MPa), Portland cement mortar (2.53 MPa), 12 mm joints. TL triplets: handmade brick, hydraulic lime | TC: c 0.165 MPa, φ 36.27°, so μ 0.73 (characteristic 0.59). TL: c 0.167 MPa, φ 33.71°, so μ 0.67. Couplets: 0.84-1.11. τ_res/σ at 2.5 % shear strain: TC 0.72-0.83 (one at 0.40), TL 0.63-0.98 (DERIVED from Table 3; this includes any residual cohesion) | MEASURED |
| Lourenço 1996 (TU Delft thesis), pp. 18-19, restating van der Pluijm 1993 | couplets of solid clay and other units, 0.1-1.0 MPa | initial tan φ0 0.7-1.2, by unit-mortar pair. Residual tan φr about 0.75, near constant. Dilatancy tan ψ 0.2-0.7 at low confinement, falling to 0 with slip | READ |
| Gooch et al. 2025 (Constr. Build. Mater. 489:142348), Tables 1-4 | couplets of six clay units (3 extruded, 2 pressed, 1 solid), 1:1:6 cement:lime:sand, shear box at 1.14 mm/min | Residual: 0.60-1.16 over 0.2-1.0 MPa, falling as stress rises (solid unit: 1.06, 0.91, 0.82). Fits, σ in MPa, tested 0.2-3.0: 1.12 e^(−0.35σ) extruded and 1.04 e^(−0.13σ) pressed or solid, COV 0.13-0.14. Cracked in tension first: 0.53-1.38, with a mean ratio to uncracked of 1.01. Slopes from an EN 1052-3-style regression: 0.64-1.00, below the residual (ratio 0.91). Codes and models adopt 0.25-1.20 | MEASURED |
| Esposito, Sasikumar & Cabboi 2026 (Mater. Struct. 59:201) | cracked clay brick on lime-cement mortar, reciprocating tribometer, two frequencies | mean kinetic 0.4-0.6, independent of normal load | READ (abstract) |

**Characteristic against measured.** EN 1052-3 takes 0.8 of the fitted slope: Segura's TC 0.73 becomes
0.59, and Gooch's 0.64-1.00 becomes 0.51-0.80. The measured means already spread 0.64-1.2 for the
initial slope, and 0.4-1.16 for residual and kinetic values.

**For the game:**

- **Joint stress is below every test.** A wall's joints carry 0.04-0.15 MPa of self-weight for 2 to 8 m
  of brick (ρgh at the row's 1845 kg/m³, DERIVED). That is below every test's lowest level.
- **What the sources give there.**
  - Gooch's fits, extrapolated: 1.03-1.10.
  - van der Pluijm's residual: 0.75.
  - Reciprocating kinetic: 0.4-0.6.
- **Where 0.65 sits.** The row's 0.65 is inside the dry unit range and at the low end of the joint's.
  The slope fitted alongside the row's own intercept (Segura's TC) is 0.73.

## 4. Friction belongs to the pair: the geometric mean against measured pairs

- **What the standards say.** ASTM G115-10(2018) §5.1 treats the coefficient as that "of a
  tribosystem". §5.3 says data that omit the tribosystem's specifics cannot be reused (READ, excerpts).
  Blau 2001 (Tribol. Int. 34:585-591) writes: "the systems-dependence of frictional behavior is
  sometimes ignored, leading to misapplication of published data" (READ, an abstract fragment).
- **Where the rule comes from.** It is a convenience, not a law fitted to data. Box2D v2.4.1
  `b2_contact.h`, `b2MixFriction`: "The idea is to allow either fixture to drive the friction to zero.
  For example, anything slides on ice." (READ, source code).
- **Tests inside one programme.** All are DERIVED. A "row" here is the one-side value the rule would
  need.
  - **Morin, in motion.**
    - Oolite × muschelkalk: the rule gives 0.49 against 0.65 and 0.67 measured, 24-26 % low. The
      measured cross pair is at or above both self pairs (0.64 and 0.38), which no mean can reach.
    - Iron: the row that reproduces iron on oolite (0.69) is 0.74. The row for iron on muschelkalk
      (0.24) is 0.15. The best single row, 0.34, misses them by −33 % and +49 %.
    - Brick: rows of 0.66 and 0.95. The best single row misses by ±9 %.
  - **Morin, static.** Oolite × muschelkalk: 0.72 against 0.75 (4 % low). Iron rows are 0.25 and 0.32
    (the best single row misses by ±6 %). Brick rows are 0.61 and 0.64 (±1.4 %).
  - **King & Pandey.** Concrete on concrete (0.44) fixes the concrete row. The steel, brick and mortar
    rows (0.38, 0.87, 0.40) then give brick on steel 0.58 against 0.50 (+16 %), and mortar on steel
    0.39 against 0.44 (−11 %).
  - **Joachim 2026, dynamic.** Rolled steel on concrete (0.21-0.23) is below rolled steel on itself
    (0.24-0.36). To match it, the rule needs concrete on concrete at 0.13-0.20, against the 0.50-0.90
    the paper cites.
- **Finding.** Friction is a property of the pair.
  - For static pairs of like minerals, the rule holds to within about 16 %.
  - It misses kinetic pairs by 25-50 % where one body ploughs the other (iron on soft stone against
    hard stone).
  - Steel on brick is a hard-on-soft pair of that kind. The steel in rows 4 and 7 ploughed or scraped
    faces of 25-35 MPa, and the Brick row's unit strength is 36.5 MPa.

## 5. What each finding would settle

- **RHA (line 152) and Cast (line 206).**
  - No source measured armour plate, cast armour or painted plate on brick or on any mineral.
  - A sourced steel-on-brick pair μ settles the row only through the rule: row = μ² / 0.65. That moves
    every other RHA pair with it. Examples (DERIVED):
    - 0.50 (row 1) gives 0.38;
    - 0.57 (row 3, sliding) gives 0.50, today's value;
    - 0.78 (row 8) gives 0.94.
  - The rule misses ploughing pairs (section 4), so one pair cannot settle a one-side row.
  - **Settling test:** dry sliding of armour-grade rolled plate as delivered (mill scale or
    shot-blasted, bare and painted) on fired clay brick of the row's class.
    - Run it bare and dusted, from 0.1 MPa to the brick's crushing stress, at 0.1 to 5 m/s.
    - Report the static peak and the kinetic plateau per ASTM G115.
    - Test plate on plate and brick on brick in the same rig, to check the rule.
- **Brick (line 663).**
  - The RoyMech table it cites gives no source for each entry ("approximate ... guidance only", READ),
    so it cannot carry a measured label.
  - Sourced values:
    - dry unit on unit: 0.58-0.78 static, with 0.65 inside;
    - joint slope: 0.64-1.2;
    - residual: 0.6-1.16 at 0.2-1.0 MPa, and about 0.75;
    - cracked kinetic: 0.4-0.6.
  - Two separate settlements:
    - the seam's slope, taken from the same regression as its cohesion. Segura's TC gives 0.73: one
      fit gives one c and one μ.
    - the unit surface, from the brick-on-brick sled test in section 3.
  - If those two land apart, the row's one number is doing two jobs (AGENTS.md, "One number, one job").
- **TrackSteel (line 276).** It cites a CLAIMED steel-on-stone range of 0.4-0.8. Morin measured iron on
  stone at 0.42-0.49 static and 0.24-0.69 in motion (row 2). This bears on that row but is not settled
  here.

## 6. Line 9

Yes, the sourced range includes 0.3 to 0.4. Dry steel on mineral faces runs 0.19-0.84 sliding and
0.31-0.77 static. But every value at or under 0.4 comes from one of these:

- smooth or machined steel on smooth, hard concrete;
- iron on hard limestone;
- sand on polished steel.

Every source closer to a hull pushing brick sits above 0.4, at 0.47-0.84:

- brick on steel, 0.50 (King & Pandey, no conditions);
- ploughing steel on concrete, 0.47 (Baltay);
- as-rolled plate sliding on concrete, 0.57 (PCA);
- iron on soft stone, 0.69 (Morin);
- steel scraping 35 MPa mortar, 0.74-0.84.

Under the game's rule, 0.3 to 0.4 would need an RHA row of 0.14 to 0.25. So cell 181's edge, which
flips between 0.3 and 0.4, sits on a value the literature brackets but has not measured for this pair.
The plate-on-brick test in section 5 would settle it.
