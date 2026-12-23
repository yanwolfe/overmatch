# Friction sources for tracks on building rubble (2026-12-23)
Subject: the game's track physics on loose building pieces, game state only. Read-only; no data changed.
Extends `contact-friction-sources-2026-12-17.md` (hull steel on brick, mortar joints), cited as [17 Dec].
**MEASURED**: the source's own test, read at the page given. **TABLE**: a handbook or code value read at the
page, test not shown. **READ**: second hand, abstract or search excerpt. **DERIVED**: computed here.
All pairs are dry unless stated. s = static or peak, k = sliding.

## 1. How the game combines them (code facts)
- A pair is the geometric mean of two rows (`src/substances.rs`, `PAIR_RULE`), one number for static and
  sliding. `contact_law.rs` holds no friction; `ground_field.rs` only blends each ground's own `grip`.
- Today (DERIVED): belt on brick 0.624, brick on brick 0.65, brick on ground 0.570, belt on wood 0.548.
- The solver applies the row as the sliding value, so a row should carry a **sliding** value where one exists.
- The Brick and Wood rows also set the slope of their joints (`bondsolve.rs`, `pair_friction`).

## 2. Steel and steel tracks on masonry, concrete and stone
| Source | Pair and conditions | Value | Label | Fit to a cast shoe on a broken face |
|---|---|---|---|---|
| Wong, *Theory of Ground Vehicles*, Table 6.1 | steel track skidding sideways in a turn: concrete / hard unpaved ground / grass | k 0.50-0.51 / 0.55-0.58 / 0.87-1.11 | READ (last two also on a university slide) | best motion match (a pivot); flat concrete |
| Caterpillar Performance Handbook 50 (2022), p. 27-3 | crawler, pull over weight: concrete / quarry pit / loose gravel road | 0.45 / 0.55 / 0.50 | TABLE | grousers; quarry pit is the nearest thing to rubble |
| *Tank Theory* (Russian text, US Army translation AD0834071), Table 5, p. 36 | tracked, greatest pull plus rolling resistance: paved street; compacted highway without / with grips | s 0.6-0.8; 0.7 / 1.2 | TABLE | real tracks at the onset of slip; shoe type not stated |
| Ziogos et al. 2023, doi 10.1680/jgeen.20.00183, Table 4 | mild steel, Ra 0.4-34 µm, on saw-cut sandstone of 34 MPa, 79 kPa, 0.005 mm/s | s 0.63-0.72, k 0.55-0.58 | MEASURED (tan of its angles) | brick's strength and the belt's pressure; flat |
| same, three harder rocks, Ra 34 µm, 79 kPa | flagstone, andesite, limestone | s 0.46-0.73, k 0.36-0.47 | MEASURED | harder than brick |
| King & Pandey 1978, via [17 Dec] row 1 | brick / mortar / concrete on steel | 0.50 / 0.44 / 0.41, kind not stated | READ | the only steel on brick; conditions unknown |
| PCA report, via [17 Dec] row 3 | as-rolled plate on concrete, 0.41 MPa | s 0.62-0.77, k 0.56-0.58 | MEASURED | flat |
| Zhang 2008, McCormick 2009, via [17 Dec] rows 7-8 | polished steel on 35 MPa mortar, megapascals, repeated strokes | 0.5 at first, then k 0.74-0.84 once it scrapes | MEASURED / READ | the case for a high value: a grouser edge that ploughs |
| NASA TN D-999 (1962), Figs. 10a, 11 | 1020 steel skid on concrete runway | k 0.31-0.37 at 12-14 m/s, about 0.22 at 55 m/s | MEASURED (read off the plot) | far above belt slip speeds; shows a fall with speed |
| EN 13782:2005, Table 3 | steel on concrete | 0.2 | TABLE | a safe-side design value, not a mean |

## 3. Brick and masonry on themselves
| Source | Pair and conditions | Value | Label | Fit to a broken face |
|---|---|---|---|---|
| Trautwine, *Civil Engineer's Pocket-Book* (1887), p. 373 | common brick on common brick, smooth, clean, plane | k 0.64 (average) | TABLE, headed as experiments | the only direct sliding value; flat |
| Rankine, *Manual of Civil Engineering* (1862), p. 172 | dry masonry and brickwork | k 0.6-0.7 | TABLE, condensed from Morin and others | probably where today's 0.65 comes from |
| Morin 1860, p. 313 | brick on soft / hard limestone | k 0.65 / 0.60 (s 0.67 / 0.67) | MEASURED | dressed faces |
| Lyon wall tests; Bui 2017, via [17 Dec] §3 | small clay bricks; brick faces | s 0.58-0.67; 0.78 | READ | flat |
| NAVFAC DM 7.02 (1986), p. 7.2-63 | dressed soft rock on soft rock / hard on soft | 0.70 / 0.65 | TABLE | dressed |
| Grains from demolition waste, UCL eprint 10229973, §3.2 | crushed-brick grains, 5 N, 0.1 mm travel, at least 3 pairs | 0.6-0.7 with mortar skin; 0.7-1.3 washed clean | MEASURED | **real fragments**, but at grain scale |
| ACI 318-19, Table 22.9.4.2 | concrete cracked in one piece / roughened / smooth / on rolled steel | 1.4 / 1.0 / 0.6 / 0.7 | READ | broken against flat; design values for bolted-together faces, so read the order only |

## 4. On soil and grass
| Source | Pair | Value | Label |
|---|---|---|---|
| NAVFAC, same page (it gives masonry the mass-concrete values) | gravel, coarse sand / clean to silty sand / silty or clayey fine sand / stiff clay | 0.55-0.60 / 0.45-0.55 / 0.35-0.45 / 0.30-0.35 | TABLE |
| Rankine p. 172; Trautwine p. 373 | masonry on dry / moist clay | k 0.51 / 0.33 | TABLE |
| EN 13782 Table 3 | concrete, and wood, on sand and gravel / loam / clay | 0.65 / 0.40 / 0.25, the same for both | TABLE |
| Potyondy 1961, lowest ratios, via a sheet-pile manual, Table 3-2 | wood: 0.76 of a sand's friction angle, 0.55 of a silt's or clay's | 0.40 / 0.29 on the game's 29° loam (DERIVED) | READ |
| Horvat et al., *Croat. J. For. Eng.*, Tables 3-4 | whole logs winched over forest soil, 0.15-0.23 m/s | k mean 0.62-0.81, peaks to 1.69 | MEASURED; includes ploughing |

Masonry on grass: no measurement found; one engineer's guide uses 0.3-0.4 for concrete on wet grass (READ).

## 5. Softwood
| Source | Pair and conditions | Value | Label |
|---|---|---|---|
| Almeida et al. 2020, doi 10.1617/s11527-020-01483-y, Table 3 | sawn fir on sawn fir, 8-12 % moisture, under 0.5 MPa, 0.1 mm/s | s 0.66 ± 0.08, k 0.63 ± 0.09; planed 0.33 / 0.29; grain direction not significant | MEASURED |
| same, Table 2 | sawn / planed / 16th-century timber on mortar | k 0.77 ± 0.08 / 0.64 / 0.70; static about the same | MEASURED; nearest to brick |
| Möhler & Maier 1969, via Dorn 2021 p. 3 | sawn spruce on itself, 10-17 % / over 30 % moisture | 0.49 / 0.93 | READ |
| EN 1995-2:2004, Table 6.1 | sawn on sawn, 12 % moisture or less, across / along grain; timber on concrete | 0.30 / 0.23; 0.40 | TABLE, design values |
| NAVFAC, same page | masonry on wood, across the grain | 0.50 | TABLE |
| Dorn et al. 2021, doi 10.1007/s40544-020-0377-0, Tables 6-7 | steel on laminated softwood, 0.3 MPa, pressed on end grain / side grain | sandblasted s 0.82 / 0.68; polished 0.24 / 0.18. Its abstract: sliding across the grain is higher than along | MEASURED |
| McKenzie & Karpovich 1968 | unpolished steel on air-dry wood; grain direction weak | s 0.65, k 0.4 at 4 m/s | READ |

## 6. What moves, and what stays `Unknown`
| Row | Today | Sources say | Label to carry |
|---|---|---|---|
| Brick | 0.65 | **0.64** (Trautwine). Flat faces; the note should give 0.58-0.78 and say a broken face is unmeasured | `Measured` |
| TrackSteel | 0.60 | **0.39** = 0.50² / 0.64. Pair 0.50 is the middle of Caterpillar's concrete 0.45 and quarry 0.55; Wong and King & Pandey agree, second hand. Pair range 0.45-0.58, so row 0.32-0.53. Steel surface only: grouser bite is geometry or a missing law | `Derived` |
| Wood (dry, sawn) | 0.50 | **0.63** (Almeida, sliding); second-hand 0.49 is the low end | `Measured` |
| `concrete` ground `grip` | 0.600 | **0.50** (Wong; Caterpillar 0.45): a direct pair, no rule needed | `Measured`, once Wong's table is read in the book |
| `terrain_solver_friction` | 0.50 | no single number: with Brick at 0.64, 0.52 on gravel, 0.39 on sand, 0.25 on silty loam (DERIVED, middle of each NAVFAC range) | stays `StandIn` |
| three green woods | 0.50 | upward (sawn green 0.93), but a trunk's face is bark, unmeasured | `Unknown` |
| RHA, Cast | 0.50 | no armour plate on any mineral ([17 Dec] §5) | `Unknown` |

- The moved rows give (DERIVED) belt on brick 0.50, on wood 0.50; wood on brick 0.635 (measured on mortar 0.64-0.77).
- A piece that does not dig in cannot hold more than its soil can. At the belt's 89.5 kPa that is each ground's `grip`:
  0.418 on `dirt`, below today's 0.570 for brick there; 0.574 on `sandy loam`, about equal to it (DERIVED).
- **To settle the rest:** one rig, dry, 90 kPa, onset and 0.1-1 m/s: broken brick on broken brick, one cast shoe on
  broken brick, then the same on flat faces. Plate and barked green logs on brick; brick and board on loam and turf.

## 7. Belt on brick: above or below brick on brick?
- **Flat faces, sliding: below, fairly firm in sign, loose in size.** 0.45-0.58 against 0.60-0.65. Within one programme,
  steel over mineral pair (DERIVED): King & Pandey 0.81 (brick on steel over brick on concrete); Ziogos 0.66-0.77 on
  four rocks (steel sliding over rock on rock at onset, so partly the drop from onset to sliding).
- **Flat faces, at onset: about level.** Ziogos 0.79-1.08; Morin below on both stones (0.49 against 0.74, 0.42 against 0.70).
- **Against:** steel that ploughs mortar (0.74-0.84), and Morin's iron on soft limestone, k 0.69. That figure is disputed:
  Trautwine, citing Morin, prints 0.49. [17 Dec] leans on the 0.69.
- **Broken faces under grousers: open.** Fragments raise brick on brick (0.7-1.3); grips raise a track (0.7 to 1.2 on a
  highway, 0.45 to 0.55 from concrete to quarry). No source measures both.
- **No source resolves 4 to 9 %.** Steel plate on concrete alone spans 0.62-0.77 at onset (PCA), and one timber pair
  scatters by 9 to 15 % (Almeida). A result that turns on that margin is not sourced, whichever way it falls.
