# Timber's cut and its snap (#436), 2026-12-11

Subject: the game's building destruction model, game state only: how a building's timber is cut
into pieces and when a member snaps. A paper design, revised after its attack; nothing was built or
run. MEASURED: a cited run, or a source's test value. DERIVED: arithmetic from named inputs. READ:
a repo file. ASSUMED: chosen here. PIN is `pinning-design-2026-12-11.md`; ATT is
`timber-fracture-attack-2026-12-11.md`. WH is the USDA Wood Handbook, FPL-GTR-282 (2021), chapter
5, in the Internet Archive's copy. W179 is Ranta-Maunus, Denzler and Stapel, VTT Working Papers
179 (2011), `publications.vtt.fi/pdf/workingpapers/2011/W179.pdf`; its Table 5 was read here.

## 1. Geometry

A member breaks across its grain into lengths: each cut is a plane square to the element's grain
(its `surface_frame` axis) through the whole section, so one member's pieces are a chain. The cut
reads the grain, not `run`, which is level and the view's (READ `schema::Element::run`).

- **Where.** A member `L` long takes `n = round(L / pitch)` pieces, at least one: under 2.4 m it
  stays whole. One site is drawn in each `n`-th of its length, seeded by asset, piece and index;
  a cut lies halfway between neighbouring sites. A piece is 0.5 to 1.5 of `L/n`, and `L/n` runs
  1.2 to 2.0 m at `n = 2`: **0.6 to 3.0 m** by the law (DERIVED, ATT), 0.8 to 2.4 m as `n` grows.
- **The pitch.** `TIMBER_PITCH_M`, 1.6 m (ASSUMED), a `Resolution`: a member snaps only at a cut,
  and the server pays per piece. Its reason is cost and look: at 0.8 m, 933 more chunks are 11 to
  21 ms a tick by section 5's slope, past the mean bar alone, and the hall's course pieces are 1
  to 3 widths long (DERIVED, ATT). Its error is section 3's loose length.
- **The draw.** `wander`, a `Taste` in the spec beside `keep_share`, 1.0 (ASSUMED): the share of
  its `n`-th a site may lie in, of the timber break look. At 0, house_1's 26 roof boards cut on
  three straight lines across the roof (DERIVED, ATT); at 1.0 the least piece is half the nominal.
- **Sizes** (DERIVED from the baked hulls; nominal mass, and the least at half a nominal length):

| member, section (m) | length | pieces, each | nominal, least |
|---|---|---|---|
| house_1 roof board, 0.05 × 0.20 | 6.6 m | 4, 0.83 to 2.48 m | 7.4, 3.7 kg |
| hall_1 roof course, 0.05 × 0.40 | 16.6 m | 10, 0.83 to 2.49 m | 14.9, 7.4 kg |
| hall_1 rafter, 0.10 × 0.20 | 6.34 m | 4, 0.79 to 2.38 m | 14.1, 7.0 kg |
| wall_boards board, 0.025 × 0.20; post, 0.10 × 0.10 | 8 m; 2.45 m | 5, 0.8 to 2.4 m; 2, 0.61 to 1.84 m | 3.6, 1.8; 5.5, 2.8 kg |

- **The read.** A piece reads as broken wood only once the view draws its end torn along the
  grain (slice 2; the collider keeps the square end), so the shipped buildings wait for slice 2.
  The hall's courses, 0.40 m wide and 16.6 m long, are no sawn board: their pieces are slabs 2 to
  6 widths long, 320 of hall_1's 486 (DERIVED, ATT). Decided: they ship cut, and the owner's eye
  judges them in slice 5; the remedy is construction data, the roof as 0.20 m boards with butt
  joints, at 320 more pieces, 4 to 7 ms by the slope (DERIVED).
- **Rejected.** Stretched `Cells` (READ D1); a piece per element: 139 and 528 parts (DERIVED).

## 2. Strength

**Bending already emerges** (READ; ATT recomputed it). `bondsolve::Edge::stress` returns a bond's
peak traction over its patch's corners; on a section `b × h` that is `N/bh + 6M/bh²`, the formula
a bending test reports its strength by. So the joint law stands as built: a bond cracks when its
peak tension passes its limit, or its shear passes cohesion plus friction on its compression.

**The missing truths are the dry row's direction and its grade.** `"Wood"`'s `tensile` is 2.4 MPa,
tension across the grain, where the green rows put the along-grain strength: a house board's
section then holds 200 N·m (DERIVED: W 8.33e-5 m³) where its own weight, on gables 5.5 m apart,
asks 166 (DERIVED). Village timber is graded, knotty sawn timber, not clear wood (decided):

| field | value | label, source and named error |
|---|---|---|
| `tensile`, along the grain: a section's | 40.2 MPa | `Measured`: W179 Table 5, "All above": mean bending strength of ungraded Norway spruce sawn timber from seven countries, Sweden to Ukraine, EN 408, adjusted to 150 mm depth; CoV 0.32, n 2,776, country means 34.8 to 43.7; sections 38 × 100 to 44 × 200 mm (READ ATT). A population mean: its 5th percentile is 22.9 MPa (DERIVED, ATT); clear red spruce is 74.0 (WH Table 5-3a). An anchor: the owner may move it by feel, and every expectation here is a formula in it. Error: it also serves a pure pull, 27.5 MPa in W179's Table 7 (READ ATT), overstated 1.46 times |
| `across_grain_tensile_strength` | 2.4 MPa | `Measured`: WH Table 5-3a, red spruce at 12 %, tension perpendicular 2,400 kPa; shipped as "CLAIMED, not read", now read. The row so mixes graded Norway spruce with red spruce's clear values, and its label says so |
| `shear_cohesion` | 8.9 MPa | shipped `Measured`; WH's 8,900 kPa agrees. A section's transverse force shears the wood along its grain (complementary shear), so it is the right truth. Error: shear is `V/A`, without a rectangle's 1.5 |
| `fracture_energy`, across the fibres | 23,940 J/m² | `Unknown`: FHWA-HRT-04-097 Table 10 at 12 %, parallel mode I 2.394 MPa·cm (DERIVED: × 10⁴), a model default fitted to post impacts for pine and fir. Settled by a measured across-fibre fracture energy of dry spruce. A house board's section takes 239 J (DERIVED: 0.01 m²), where the shipped 327 J/m², a split along the grain, gave 3.3 J |

- **The scab law moves with the row; the trees' move is wanted.** It reads `bulk.tensile`
  (`Spall::of`). A scab parts a face from the matter behind it, and on a board's face or a
  trunk's side that plane lies along the grain: it reads the least tension, as `fractured_zone`
  does. Dry wood's scab stays at 2.4 MPa. The three green rows' trees move from 36, 46 and 63
  MPa to their 2.4 (READ `materials.ron:496-604`, an `Unknown` analogue): a trunk scabs at 15 to
  26 times less stress (DERIVED). Error: end grain reads it too (WH eq. 5-2 is not built).

## 3. Loads: one law, and a case differs only in who asks the bond

**Expectations are section stresses, never members.** A load `P` at the middle of a gap `S` asks
`σ = P S / 4W` of the section there, and a bond cracks where `σ` passes its row's strength `f`.
At 40.2 MPa (DERIVED: `P* = 4 f W / S`, and the gap `4 f W / P` that a side's 280 kN breaks):

| section | W, m³ | P* over 1 m, 2 m | gap at 280 kN |
|---|---|---|---|
| house board, 0.05 × 0.20, flat | 8.33e-5 | 13.4, 6.7 kN | 0.05 m |
| hall course, 0.05 × 0.40, flat | 1.67e-4 | 26.8, 13.4 kN | 0.10 m |
| rafter, 0.10 × 0.20, flat; on edge | 3.33e-4; 6.67e-4 | 53.6, 26.8; 107, 53.6 kN | 0.19; 0.38 m |

A roof board's own weight asks 5 % of its 3,350 N·m (DERIVED). The first draft's 24 kN is not the
pin's load: it was MEASURED on the contact pinning deletes (READ ATT: `carry-36.md`, row c), and
PIN's hull climbs a piece until its stop bears, up to a side's 280 kN (DERIVED, ATT). Under that,
every shipped section across 0.4 m is past its strength, and snaps if a cut lies near the load.

- **Pinned under a track** (PIN slice 3). The pin's test holds every load on the piece before the
  solve (stations, rests, weight, momentum) and hands them as chunk loads to `Kernel::hold`, the
  entry a landing calls. `hold` fails every bond over its limit from one solve (READ
  `kernel.rs:241`): the pin cracks the worst and solves again, within the step, until none is over.
- **Landing: a named error** (as built, `debris::crumble`). A member is rigid, so a blow peaks at
  its contact's stiffness alone: 122 kN for the house's 29.6 kg board at 7.67 m/s on a brick
  chunk, where 4.1 kN at its middle snaps it (DERIVED, ATT). Every bond is far over its limit, so
  the fall's energy over `G A`, an `Unknown`, counts the snaps: one cut from 0.85 m, two from
  1.7 m, all three from 2.55 m; end first, none under 3.4 m (DERIVED, ATT). Missing: the member's
  bending compliance, from Young's modulus along the grain, 11,200 MPa (MEASURED, W179 Table 5);
  the row's 118 MPa is across it. *Believable* (DERIVED: all the fall's energy into bending,
  spread evenly, `v √(3Eρ)`, or as a board draped over a chunk at its middle): the middle reads
  17 to 41 MPa from 1 m, 24 to 57 from 2 m, 30 to 70 from 3 m (wall_boards' board: up to 48, 63,
  76), so it may snap there, once; a cut at a quarter reads a quarter of that and holds; flat on
  level ground, and end first (17 MPa along the grain from 3 m, 38.2 to crush, WH), nothing
  opens. *Absurd:* a cut away from the blow opening; any cut opening flat or end first.
- **The loose length: the pitch's error.** A length is one chunk with no bond: it never snaps
  again. *Absurd, and it will show:* a length across a 2 m gap carrying a side's load, 1,680 MPa
  in a house board's section, 42 times its strength (DERIVED); a 3 m length whole after falling
  3 m across a chunk. A chain over a gap `S` has no cut in it about `1 − S/1.6` of the time
  (DERIVED, `S` under 1.6 m). A cut made at run time is not proposed: chunks are baked (READ).
- **Struck by a round.** `Load::lame` is `3E/(8πd³)(1 − 3cos²θ)` (READ `fracture.rs:1401`): a
  section's bond in line with the hit reads −2, compressed at any strength; only a hit nearer the
  cut than 0.7 of its offset across the board pulls it (DERIVED: θ over 54.7°). It leaves a hole.
- **Standing, a ram: the block law lacks two ways.** `fracture::bound` takes the least of its ways
  to give (READ `give_along`). Both, shear-out and shed, move the pressed cells with every bond
  around them yielding, their bonds to their own part included. Whole, a fence board gives at its
  nails, 324 N (DERIVED, ATT: 3.24 kPa × five 0.02 m² faces). Cut, a pressed length slides off its
  two sections at 89 kN (DERIVED: 2 × 0.005 m² × 8.9 MPa), and six hold 534 kN, over the 503 kN a
  57 t hull pushes (DERIVED, ATT): the owner's objection, built.
  - *The bonds hold* (slice 1). Each way is priced again with the pressed cells' bonded part as
    its plug: the part moves whole and its interfaces yield. A cut member then prices as its
    whole did: the same boundary faces and areas, in a price linear in area and preload up to its
    clamp at zero (DERIVED from READ `holding`, `translation_resistance`). A least-of-ways law
    only falls as ways are added. No number, no kind; masonry reads it too.
  - *A bond bends* (slice 6). The least push at which a bond of the pressed part's kernel reaches
    its limit: 1.67 kN for a fence board over the 2 m between posts (DERIVED: W 2.08e-5 m³). It
    only lowers a price, where interfaces outlast a section: no nailed member's do, at 3.24 kPa
    (READ). *Absurd until then:* a member built into masonry carrying a push its section could not.

## 4. The bake's change

- `tools/`: `Pattern::Lengths(Lengths { pitch_m, wander })` in `fracture.rs`, sites on the grain
  line, cut by `voronoi`'s plain metric, refused on an `Upright` piece; `TIMBER_PITCH_M` and
  `BuildingCut::Lengths(wander)` in `spec.rs`. wall_boards' sill, post and board take it in slice
  1; house_1's plates and roof and hall_1's plates, roof and `roof_frame` in slice 5, which
  deletes `BuildingCut::Whole`, `PartCut::Whole`, the carry-law text and an unused `Pattern::Whole`.
- FORMAT stays 9: the cut adds no field. wall_boards is on kalinovo (READ `prototypes.ron:27`),
  so slice 1 moves the map digest; `PROTOCOL_REV` stays, as for the coarse bake (READ its report).

| MEASURED baked → DERIVED by replaying the cut, five draws | elements | timber elements → pieces | chunks | joints |
|---|---|---|---|---|
| house_1 | 55 | 28 → 112 | 100 → 184 | 245 → about 522 |
| hall_1 | 113 | 71 → 486 | 458 → 873 | 1,740 → about 2,900 |
| wall_boards | 19 | 18 → 75 | 25 → 82 | 91 → about 255 |

## 5. Server cost (2 cores, 32 Hz; budget 31.25 ms, mean bar 18.75 ms)

- **The slope.** A chunk is a convex collider (READ `hulls.rs`), a member one body, a snap one
  more. house_1 at 100, 201 and 1,077 chunks ran one ram's tick at 3.3, 5.5 and 15.6 ms mean
  (MEASURED, local, `coarse-chunks-look-2026-12-07.md`): 12 to 22 µs a chunk a tick (DERIVED).
  house_1's 84 more chunks cost at most 1.0 to 1.8 ms and hall_1's 415 at most 5 to 9 ms.
- **Unknown, to measure.** The hosted collapse of house_1 and hall_1, whole against cut, three
  nudged trajectories, tick mean and p95. The part graph's edges, settled per push-only change
  (ATT). The second pricing on a many-chunk part. The pin's solves a step. Load time.

## 6. Order with pinning

- **Beside it, now:** slices 1 and 2. They share no source file with PIN's lane (READ ATT: its
  diff is `src/track/contact/run_face.rs`; slice 1 adds `fracture/bound.rs`) and one instrument:
  wall_boards, the carry law's proving arm (READ its spec's header). Its cut board lengths, 1.8
  to 5.4 kg (DERIVED), lie under the track on the contact PIN deletes: PIN reports name the bake.
- **Waits for PIN:** slice 4 is PIN's slice 3. Slice 5 waits for PIN slice 1, whose parked-piece
  fixture also reports a 3.7 kg length of the house's board, the houses' least piece. If that or
  the quarter (7.4 kg) breaks a PIN kill line, slice 5 does not land and the houses keep `Whole`:
  neither the pitch nor `wander` moves to pass. The options go to the owner unbuilt (#436): a
  coarser pitch with its error, the cut with its absurd end, or PIN's remedy for its risk 2.

## 7. Slices to the playable build

Each run is from three nudged starts, its absurd ends written first. A *test* holds an invariant a
mutant breaks; a *report* is an observation judged against its range, and leaves no test.

1. **Wood's truths, the cut and the bonds that hold, on the proving wall** (now): the dry row,
   the scab's least tension, `Pattern::Lengths`, the second pricing, wall_boards rebaked.
   - *Tests:* pressed cells hold no more than their bonded part (a mutant without the second
     pricing breaks it on the cut wall). Every shipped element's kernel holds its own weight on
     its interfaces: the reader "a bond cracked under gravity" lacked.
   - *Reports:* `bound`'s price for each pressed length, both ways through the wall, whole against
     cut. The baked board through `crumble`'s harness, across a chunk at its middle, flat on the
     ground and end first, from 1, 2 and 3 m: which cuts open. A blast by a trunk, before and after.
   - *Kill lines:* a creeping hull stopped by a board fence; a pressed length priced above the
     same press on the whole wall. A landing's absurd end starts slice 3; it does not stop this.
   - *Owner, proving ground:* creep nose-to into the fence, from each side. Believable: boards
     come off their posts at the touch a whole fence took, as chains, and part where they land
     across the plinth. Absurd: the fence slowing the hull; a pushed board parting at every cut.
2. **Broken ends drawn** (view only): a `dark_planks` row in `fracture.ron` moves a grained
   element's open end along its grain. *Kill lines:* a fold (`refuse_folds`) at an amplitude
   that reads as torn; the redraw over budget. *Owner:* from 20 m a snapped end reads as torn.
3. **The landing reads the member** (if slice 1's drops show an absurd end, as ATT derives): the
   blow's peak bounded by the member's bending at the touch, Young's modulus along the grain a
   row fact; its own paper round. *Kill lines:* section 3's absurd ends; a masonry landing moved.
4. **The pin asks the bonds** (PIN slice 3). *Test:* the stress the kernel reads at each cut of a
   pinned chain is the statics of the pin's reported loads and rests, `N/A + M/W`; a mutant
   handing the clamp for the load, or dropping a rest or the momentum, breaks it. *Report:* a
   member across two chunks at gaps of 0.5, 1 and 2 m (ASSUMED), the hull driven on: each cut's
   stress by step and the step it cracks; then one length across the same gaps, which holds:
   the pitch's error, shown. *Kill lines:* a bond holding a step over its limit, or cracking
   under it; a member flat on the ground cracking; a length thrown past PIN's speed line.
   *Owner:* drive onto a board laid across two chunks: it parts at the cut nearest the track.
5. **The shipped buildings: the playable build** (after slices 2 and 4, slice 3 if it started,
   and PIN slice 1). house_1 and hall_1 take `Lengths`; `Whole` and D1 go; the design doc takes
   this narrative. *Reports:* `run_ram.sh` into house_0026 and the hall, hosted; PIN's heap probe
   on the cut bake. *Kill lines:* a creeping hull held by standing timber; an element's kernel
   not holding its own weight; a landing's absurd end; the collapse's mean tick past 18.75 ms
   where whole timber's was under; a PIN kill line at wood's least piece. *Owner, driving:* ram a
   house. Its boards come down as chains and part where they land across rubble. Where a track
   has crossed the heap, no board that bridged a gap with a cut in it is whole, and one flat on
   the ground is. No length is thrown or sinks. Judge the hall's slabs and the lengths that hold.
6. **A bond bends in the block law** (after the owner drives slice 5; its own paper round): every
   ram moves. *Kill lines:* a push priced above slice 1's; a brick wall felled by a touch.

**The standing ban.** No contact or bond stops answering, nothing phases, no size, count, mass or
kind admits anything, and nothing is damped, decays or waits on a threshold or a grace period. The
new numbers are the pitch, a `Resolution`, and `wander`, a `Taste`; section 6 forbids moving
either to pass. The grade is a `Measured` fact, not a number tuned.

## Decision

**The cut:** every timber member is cut square to its grain through its whole section, at one
site drawn in each `round(L / 1.6 m)`-th of its length: full-section lengths of 0.6 to 3.0 m in a
chain, their ends drawn torn by the view. **The bond's law:** the joint law as built, a bond over
its section's area, with the dry row corrected to graded timber's along-grain truth: 40.2 MPa
across a section (W179's mean bending strength of ungraded Norway spruce, an anchor the owner may
move), 2.4 MPa across the grain, 8.9 MPa in shear. Bending already emerges; what was missing is
the row's direction and someone to ask the bond: the pin under a track, the kernel at a hole or a
landing, and in the block law first the way where the bonds hold, later the way where one bends.
**Slice 1:** the dry row, the scab law's least tension, `Pattern::Lengths` with its pitch and
`wander`, the block law's second pricing and wall_boards rebaked, with two tests and three reports
that can fail; built now, beside pinning. No shipped content gets harder to push.

## Changes from the attack

| ATT | answer |
|---|---|
| 1: the law's range; a length never snaps again | taken: section 1 and the decision; section 3, shown in slice 4 and judged in slice 5 |
| 1: the draw an unlabelled `Taste`; the read; the hall's 0.40 m courses | taken: `wander`, sections 1 and 4; slice 5 waits for slice 2; the courses ship cut, their remedy priced |
| 2: the ram | taken and reshaped: section 3, slice 1; refuted in part below |
| 2: the landing decided by an `Unknown`; the missing compliance | taken: section 3, slice 1's drops, slice 3 |
| 2: the round's look-for | taken: derived in section 3, replaced by the push in slice 1. A hit beside a cut can part it (DERIVED), which ATT's "at any strength" leaves out |
| 3: the grade; 24 kN; a pass by member name | taken: sections 2, 3 and 7 |
| 4: the pitch on cost and look; the edges Unknown | taken: sections 1, 3 and 5; no byte reason or column remains |
| 5: a kill line with no reader; `hold` cracks all at once | taken: slice 1's kernel test; the pin cracks the worst first, section 3 |
| 5: slice 1 is not "no shipped building"; its fixture cannot fail | taken: section 4 (the digest), section 2 (the trees' scab, wanted); the gate is dropped, its limit already held on a disk (READ `parts/tests.rs:207`), for slice 1's tests and reports |
| verdict 1 to 5 | taken; 3's nose-to push is slice 1's kill line, no longer a known absurd end |

**Refuted in part: bending in the block law before any shipped cut.** What keeps a cut from being
harder to push than its whole is the way where the bonds hold: it prices the cut member at its
whole price (DERIVED from READ `give_along`, `holding`, `translation_resistance`), and it lands in
slice 1 with the first shipped cut. Bending only lowers a price further, where interfaces outlast
sections, and no nailed member's do (READ: 3.24 kPa), so it stays after the playable build. **Not
taken: slice 1 kept off shipped content.** The cut would land with no user, and the second pricing
makes the rebake safe; if slice 1's kill line fires, the rebake does not land.
