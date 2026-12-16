# The grain seam law (#436), 2026-12-12

Game state only: the game's building-destruction model, how a seam in grained wood holds and parts.
Code read at the lane's tip `74d306ee2`. Numbers are MEASURED, DERIVED or READ. Worked row, READ
from `materials.ron`: GreenNorwaySpruce, along 36 MPa in pull and bending, across 2.4, shear 8.9;
opening works 22,340 across the fibres, 327 along them, 740 J/m² in shear. θ is the angle of the
seam's normal n from the grain g; c = |n·g|, s = √(1 − c²).

## 1. The answer

A seam has no strength of its own to interpolate. Wood parts two ways only, across its fibres or
along them, and a row states values for those two planes only. A seam at an angle is made of both:
it crosses the fibres over its shadow along the grain (area A·c) and runs along the grain over its
shadow on the grain plane (area A·s). Each law reads the seam's load on those two shadows, each as
it reads a section and an along-grain seam today, and the seam parts when both have. The tilt only
sizes the shadows. A member stressed along its grain then parts at its row's along values wherever
the cut lands, and Hankinson's weakness, a split along the grain, is made by the along-grain seams,
where it runs. Opening work is paid per area of each shadow. Hankinson at the seam's normal goes.

## 2. The law

- **Inputs, all at the seam already:** n and the face polygon (area A); its chunks' grain axis; the
  wrench it carries about its centre (`Edge::resultant`: N, M and shear are its parts); the row's
  along pull and bending, across tension, shear, friction and three opening works.
- **Shadows (DERIVED, geometry).** The section shadow is the face projected along g onto the plane
  square to g through the face's centre; the grain shadow is the face projected onto the plane of
  normal T = (n − (n·g)g)/s through the same point. Any surface parting the two chunks through the
  seam's rim breaks every fibre it crosses, A·c of section, and joins the breaks over A·s or more.
- **Pull and bending.** `Edge::stress` runs on each shadow, with that shadow's patch, area and
  normal and the seam's own wrench: on the section shadow along g, against the along pull and
  bending by EN 1995-1-1 eq. 6.17, as a section reads today; on the grain shadow along T, against
  the across tension, as an along-grain seam reads today. Both checks are SOURCED and in the
  kernel; that they belong to the grain's planes is READ (section 3). The wrench moves to a shadow
  unchanged (DERIVED, statics: the wedge between them balances when its third side bears nothing).
- **The seam parts when both shadows have failed** (DERIVED: it cannot part otherwise, and the wood
  has not failed while one way of carrying the load lies inside its strengths). A shadow of no
  area has failed, so a square seam and an along-grain seam read as they do today.
- **Shear.** On each shadow, against the row's shear plus friction on that shadow's compression
  (EN 1995-1-1 eq. 6.13, as today). The seam's own plane is no longer asked: on it a pull along
  the grain shows as σ·sinθ·cosθ of shear that shears nothing.
- **Opening work (DERIVED: work per area of surface made).** W = A·c·G(section shadow's mode) +
  A·s·G(grain shadow's mode): opening costs the along work on the section shadow and the across
  work on the grain shadow, sliding the shear work on either. A snap at the 24° seam costs
  20,710 J/m², from the lane's 1,841; a split at an 80° seam 451, from 337.
- **The other askers.** The block law prices each shadow as a face (`translation_resistance`, the
  shadow's area and normal, the seam's preload pressure) and adds the two, as it adds every face a
  plug must part. The blast's push rule (`joint_load`) reads the Lamé normal stress on each
  shadow's plane against that shadow's pull strength, and cracks the seam when both pass.
- **Cost.** Per grained oblique edge, two `Edge::stress` calls and two patches built once: O(1).
- **What follows (DERIVED), by tilt.**
  - Stress along the grain: the section shadow reads it exactly. The seam parts at max(along,
    shear·tanθ): the along values up to 76°, later on steeper seams, which barely carry it.
  - Shear along the grain: both shadows read it exactly, and the seam parts at the row's shear
    (within 9 % near 74° for the Wood row, whose along pull is 27.5 MPa).
  - Pull across the grain: max(across, shear/tanθ): the across value within 15° of the grain
    plane, more on seams nearer a section, which a split does not need.
  - Pull along the seam's own normal: 20.0, 8.9, 4.0 and 2.4 MPa at 24°, 45°, 66° and 80°, against
    Hankinson's 10.9, 4.5, 2.8 and 2.5. An along-grain seam beside it reads that pull at 14.5,
    4.8, 2.9 and 2.5 MPa, and makes the split.
  - Limit: inside a trunk the wedge's third side is wood, and the section shadow over-reads the
    fibres by the along-grain shear times tanθ: 3 % for a 0.42 m trunk pushed 1 m up, at 24°.

## 3. The reviewer's claims, and the alternatives

- **Hankinson's angle is load to grain: verified (READ).** "N is strength at angle θ from fiber
  direction" (FPL-GTR-190 eq. 5-2); the next paragraph applies it to slope of grain, the fibres
  against a piece's long axis. EN 1995-1-1 agrees: eq. 6.16 is Hankinson at "the compressive stress
  at an angle α to the grain", and 6.4.2 checks a "bending stress at an angle to grain" by its
  parts on the grain's axes (eq. 6.39: σ, σ·tanα against shear, σ·tan²α against across tension).
- **σcos²θ and σ·sinθ·cosθ, 13 against 36.5: verified (DERIVED).** The traction is σ(n·g)g: at 24°
  0.835σ of pull and 0.372σ of shear. Hankinson at the normal is 10.86 MPa, so the member reads
  13.0; the linear form is 30.4, so 36.5, by its pull check alone: its flat 8.9 MPa shear check
  trips at 24.0. One addition: `Edge::stress` turns a bending moment into traction normal to the
  seam whatever the fibres do. The kernel has no load direction to hand a law; it has a wrench.
- **n = 2 on opening work comes from a toughness row: verified (READ).** "Toughness" is "Energy
  required to cause rapid complete failure in a centrally loaded bending specimen" (Tables 5-8 and
  5-9), apart from "Fracture toughness" (Table 5-10). No source read gives opening work at an angle.

Two probes on a 24° seam, all DERIVED. A: the member stress along the grain at which the seam
parts (the wood: 36 MPa). B: a pull along the seam's normal (Hankinson: 10.9 MPa).

| law | A | B | why it loses |
|---|---|---|---|
| Hankinson at the normal (the lane) | 13.0; 9.0 at 45° | 10.9 | Right for B alone. It reads the cut's tilt as the load's angle, so a Taste (`size_m`, `stretch`) sets the trunk's strength. |
| Fibre crossing, linear in cos² (11-18 note) | 36.5 in pull, 24.0 by its shear | 30.4 | Right that crossed fibres must break. Wrong share (c², from projecting the traction as well as the fibres), no shear law, and B is three times any source. |
| Hankinson at the traction's direction | 36.0 pulled, 13.0 bent | 10.9 | Exact for every uniaxial pull (the stress is t·tᵀ/σn). No answer as the traction turns to shear, and bent it is the lane's law, the kernel's rim traction being normal. |
| Norris, Tsai-Hill or eq. 6.39 on the seam's traction, nothing acting parallel to the seam | 35.9; 28.6 at 45°; 26.0 at 60° | 11.9 | A criterion needs six stresses and a seam carries three. This closure lets the tilt set the strength again, and bent it reads 14.3. |
| The same criterion, least utilisation over the unseen stress | 36.2 to 39.2 over 24° to 60° | 18.4 | The shadows' answers by a minimisation with sign cases. It still needs the wrench resolved for bending, and adds a pull and shear interaction sections do not have today. |
| Two shadows (chosen) | 36.0, up to 76° | 20.0 | B reads 1.8 times Hankinson, 2.0 at 45°; the split is the along-grain seams' to make. |

## 4. What it moves, and the cheapest check

- **The bakes (MEASURED: all ten `*.construction.ron` at `74d306ee2`, each `Seam` or `Section`
  joint with a chunk in a `Grain` element).** fir_1 alone has oblique grained seams: 126 seams,
  none square, 11 within 1° of the grain plane, 115 oblique at 24.0° to 88.9°, 100 of them beyond
  70°. wall_boards has 57, all recorded sections and square. house_1 and hall_1 have none (their
  timber is whole, joined by `Attached`), and the six brick walls have no grain.
- **Kernel and part law, against the lane's tip (DERIVED).** Stress along the grain parts a fir
  seam at 36 MPa where it read 13.0 at 24°, 9.0 at 45° and 12.5 at 60°; shear along the grain
  parts every seam at 8.9. A pull along a steep seam's normal reads 2.4 to 3.2 MPa, from 2.4 to 2.7.
- **Block law, the ram's level push on an upright trunk (DERIVED).** No shadow is pulled along its
  fibres, so the hold is 1.10 times the lane's, summed over the 126 seams (single cells, eight
  level directions, no preload or friction). The same estimate puts main's one strength at 2.6
  times, where the lane measured about 3.3 (21.2 to 44.6 MN over 6.9 to 12.7).
- **Expectation, to compare a run against.** A rammed fir sheds about as the fix round's does and
  cracks under bending later, in larger pieces. Square, along-grain and grainless seams stay put.
- **The cheapest check.** One kernel test of the class invariant: a grained member cut by one seam
  at several tilts, pulled and bent along its grain, parts at its row's along values at every
  tilt up to atan(along/shear). Its mutant, Hankinson at the normal, parts the 24° seam at 13 of
  36. Then the lane's fir ram from the 0 start, once (`rams.md`), reported beside the fix round's
  3.91 s across, 0.031 s held and largest piece of 7 chunks.

## 5. The owner

Nothing to decide. Only fir_1 moves, the law adds no number and no taste, and by the estimate above
a rammed fir sheds about as the lane's tip does. It goes to the owner only if the run leaves the
believable range: a trunk the tank does not fell, or #438's hold past the slice's 0.094 s.

Sources: USDA FPL Wood Handbook, FPL-GTR-190 (2010), chapter 5, read in a mirror (the publisher's
copy refuses a fetch); EN 1995-1-1:2004+A1:2008, 6.1.7 and 6.2.2 to 6.4.2, in a third-party copy.
