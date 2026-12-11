# Timber's cut and its snap (#436), 2026-12-11

Subject: the game's building destruction model, game state only: how a building's timber is cut
into pieces and when a member snaps. A paper design: nothing was built or run. MEASURED: a cited
run, or a source's test value read at the source. DERIVED: arithmetic here from named inputs.
READ: a repo file. ASSUMED: chosen here. PIN is `pinning-design-2026-12-11.md`. WH is the USDA
Wood Handbook, FPL-GTR-282 (2021), chapter 5, read in the Internet Archive's copy of
`fpl.fs.usda.gov/documnts/fplgtr/fplgtr282/chapter_05_fpl_gtr282.pdf` (the live host answers 403).

## 1. Geometry

A member breaks across its grain into lengths. Each cut is a plane square to the element's grain
(its `surface_frame` axis, the member's length), through the whole section. Nothing cuts along the
grain, so every piece keeps the member's section and one member's pieces are a chain. The cut reads
the grain, not `run`: a post's grain stands and a rafter's falls with its slope, where `run` is
level and stays the view's (READ `schema::Element::run`).

- **Where.** A member `L` long takes `n = round(L / pitch)` pieces, at least one. One site is
  drawn uniformly in each `n`-th of its length, seeded by asset, piece and index, and a cut lies
  halfway between neighbouring sites. Every piece is 0.5 to 1.5 of `L/n` long (DERIVED). Each
  member draws alone, so neighbouring boards' breaks do not line up.
- **One number.** `TIMBER_PITCH_M`, 1.6 m (ASSUMED), a `Resolution`: a member snaps only at a cut,
  and the server pays per piece. Lengths and sections are construction facts; the draw and `round`
  are the cut's form; the drawn end's amplitude and wavelength are view `Taste`s (slice 2).
- **Why 1.6 m.** A span shorter than a piece cannot snap. The shortest span one station breaks
  (24 kN, PIN's fixture load, READ) is `4 f W / F`: 1.03 m for the house's board, 2.06 m for the
  hall's course, 4.1 m for a rafter flat (DERIVED, `f` 74 MPa). So some roof boards over spans of
  1.0 to 2.5 m hold where they should snap. Fork: 0.8 m, the masonry's pitch and no new number,
  at twice the timber pieces (section 4): one constant and a rebake.
- **Sizes** (DERIVED from the baked hulls; nominal mass, and the least at half a nominal length):

| member, section (m) | length | pieces, each | nominal, least |
|---|---|---|---|
| house_1 roof board, 0.05 × 0.20 | 6.6 m | 4, 0.83 to 2.48 m | 7.4, 3.7 kg |
| hall_1 roof course, 0.05 × 0.40 | 16.6 m | 10, 0.83 to 2.49 m | 14.9, 7.4 kg |
| hall_1 rafter, 0.10 × 0.20 | 6.34 m | 4, 0.79 to 2.38 m | 14.1, 7.0 kg |
| wall_boards board, 0.025 × 0.20; post, 0.10 × 0.10 | 8 m; 2.45 m | 5; 2 | 3.6, 1.8; 5.5, 2.8 kg |

- **Broken wood, not a cell.** A piece is the full section and 4 to 12 widths long (the house's
  board; 2 to 6 for the hall's 0.4 m course, DERIVED), its length irregular. Its end is drawn torn
  along the grain by the view (slice 2); the collider keeps the square end.
- **Rejected.** `Cells` stretched along the grain, the cut before D1: a site kept by luck (READ
  D1), slanted faces that are no section, loops in the chunk graph. A slanted cut for the look:
  its patch is no section, so the test's strength is not its limit. Each piece its own element:
  139 and 528 parts for the 55 and 113 (DERIVED), refactored on every topology change.
- **Not logical yet.** hall_1's 16.6 m course and wall_boards' 8 m board outrun any sawn board
  (ASSUMED: no stock length read). Butt joints are construction data: a later authoring pass.

## 2. Strength

**Bending already emerges** (READ). `bondsolve::Edge::stress` returns a bond's peak traction over
its patch's corners; on a section `b × h` that is `N/bh + 6M/bh²`, the formula a bending test
reports its modulus of rupture by. A bond over a section's area, limited at that modulus, repeats
the test. So the joint law stands as built: a bond cracks when its peak tension passes its limit,
or its shear passes cohesion plus friction on its compression; a blow must also pay `Σ G A`.

**The missing truth is the dry row's direction.** `"Wood"`'s `tensile` is 2.4 MPa, tension across
the grain, where the green rows and `BulkFacts`' doc put the along-grain strength. At 2.4 MPa a
house board's section holds 200 N·m (DERIVED: W 8.33e-5 m³), and its own weight, carried at the
gables 5.5 m apart, asks 166 N·m (DERIVED: 43.9 N/m). The row becomes (red spruce at 12 %):

| field | value | label and source |
|---|---|---|
| `tensile`, along the grain: a section's | 74.0 MPa | `Measured`: WH Table 5-3a, modulus of rupture 74,000 kPa |
| `across_grain_tensile_strength` | 2.4 MPa | `Measured`: same row, tension perpendicular 2,400 kPa; shipped as "CLAIMED, not read", now read |
| `shear_cohesion` | 8.9 MPa | shipped `Measured`; the row's 8,900 kPa agrees. A section's transverse force shears the wood along its grain (complementary shear), so it is the right truth |
| `fracture_energy`, across the fibres | 23,940 J/m² | `Unknown`: FHWA-HRT-04-097 Table 10 at 12 %, parallel mode I 2.394 MPa·cm (DERIVED: × 10⁴), a model default fitted to post impacts for pine and fir, read at the source. Settled by a measured across-fibre fracture energy of dry spruce |
| the timber's grade | none | `Unknown`: Table 5-3a is clear, straight-grained wood, and WH's tension estimate "is not true for lumber". Settled by a grading rule's strength ratio for the buildings' timber |

- **The work of a snap.** 239 J for a board's section (DERIVED: 0.01 m²), where the shipped 327
  J/m², a split along the grain, gave 3.3 J. WH's work to maximum load, 58 kJ/m³ (MEASURED by WH),
  is 580 J over a metre of that board (DERIVED): the same order.
- **One reader moves with the row.** The scab law reads `bulk.tensile` (`Spall::of`). A scab parts
  a board across its grain, so it reads the least tension, as `fractured_zone` does. The dry row's
  scab stays at 2.4 MPa; Norway spruce's moves from 36 to 2.4 MPa (READ): reported.
- **Not built: the plane's angle.** WH eq. 5-2 (Hankinson), `N = PQ / (P sinⁿθ + Q cosⁿθ)`, with
  `n` 1.5 to 2 for tensile and bending strength (READ WH). Every cut here is square to the grain,
  where `N = P`, so none reads `n`; a split along the grain would. No law reads `Grain::Laid`
  today. fir_1's `Cells` seams all carry the along-grain strength, as its row says: unchanged.
- **Named errors.** Shear is `V/A`, without a rectangle's 1.5. The row's `youngs_modulus`, 118
  MPa, is across the grain (WH: 11,400 MPa along); a chain's statics do not read it. No buckling.
  A joint's stiffness reads its chunk's size (`joint_edge`), so standing load sharing moves.

## 3. Loads: one law, and a case differs only in who computes the wrench

- **Pinned under a station** (PIN slice 3). The pin's test holds every load on the piece before
  the solve: stations, its rests' reactions, weight, momentum. It hands them as chunk loads to
  `Kernel::hold`, the entry a landing calls; the bonds returned cracked part, and next step each
  length is judged alone. A chain is statically determinate, so the kernel's answer is the
  statics sum: no second implementation, and no weight, size or kind read.
- **Expectations at 74 MPa** (DERIVED: `P* = 4 f W / S`, one load at mid-span, at 1 m and 2 m):
  the house's board 24.7 and 12.3 kN; the hall's course 49.3 and 24.7 kN; a rafter flat 98.7 and
  49.3 kN, on edge 197 and 98.7 kN. So PIN's board over 1 m under 24 kN holds, at 72 of 74 MPa;
  over 2 m it snaps and the rafter holds. PIN assumed 30 to 60 MPa: clear spruce is above that,
  and graded timber is the `Unknown` above: the owner's call.
- **Loose and struck** (as built, `debris::crumble`). A landing's blow becomes a peak force on the
  chunks it touches, and every bond is asked through the same kernel; cracks are paid from the
  landing's energy, most overloaded first. A board landing across a chunk snaps there; one landing
  flat does not. A 29.6 kg board falling 3 m holds 871 J (DERIVED): three sections at most.
- **Standing** (as built). A round's cavity cracks the bonds about it (`joint_load`, now against
  74 MPa); a removed chunk sends the member to the kernel (`Assessment::holes`). Between events a
  member is one rigid part (2026-11-05): an overhanging board leaves whole, then breaks landing.
- **Standing, a ram: the gap.** `fracture::bound` prices a pressed length's rigid translation:
  two section faces sliding at 8.9 MPa, 89 kN for a fence board, where bending over the 2 m between
  posts gives at 3.1 kN (DERIVED). Uncut, the board's boundary is its nails (3.24 kPa, READ) and
  rests. So cut standing timber answers a slow push too strongly until the block law has a lever:
  slice 5.

## 4. The bake's change

- `tools/src/construction/fracture.rs`: `Pattern::Lengths(Lengths { pitch_m: Choice<f64> })`:
  sites on the grain line, cut by `voronoi`'s plain metric. Refused on an `Upright` piece.
- `spec.rs`: `TIMBER_PITCH_M`, and `BuildingCut::Lengths` beside `Planar`. Slice 4 deletes
  `BuildingCut::Whole`, `PartCut::Whole`, the carry-law text and, if no spec still names it,
  `Pattern::Whole`: a member under one and a half pitches bakes one piece by the rule.
- `tools/constructions/`: wall_boards' sill, post and board take `Building(Lengths)` (slice 1);
  house_1's plates and roof, hall_1's plates, roof and `roof_frame` take `Lengths` (slice 4).
- FORMAT stays 9: the cut adds chunks and joints and no field. The map digest moves with the
  bytes; `PROTOCOL_REV` stays, as for the coarse bake (READ its landing report).

| | elements | timber elements → pieces | chunks | joints | bytes |
|---|---|---|---|---|---|
| house_1 | 55 | 28 → 112 | 100 → 184 | 245 → about 522 | 84,292 → about 172,000 |
| hall_1 | 113 | 71 → 486 | 458 → 873 | 1,740 → about 2,900 | 465,453 → about 799,000 |
| wall_boards | 19 | 18 → 75 | 25 → 82 | 91 → about 255 | 25,683 → Unknown |

Before: MEASURED, the baked files. After: DERIVED by replaying the cut on them (five draws; a joint
counts once per pair of pieces whose extents along the grain overlap; bytes scale by chunks plus
joints). Slice 1's bake replaces these. Fork 0.8 m: 296 and 1,391 chunks, about 893 and 4,365
joints, least pieces 1.9 and 3.5 kg, hall_1 about 1.2 MB, over `BAKED_BYTES_MAX` (1,000,000, READ).

## 5. Server cost (2 cores, 32 Hz; budget 31.25 ms, mean bar 18.75 ms)

- **Colliders, then bodies.** A chunk is one convex collider (READ `hulls.rs`). A whole member,
  standing or fallen, is one body of `n` colliders; each snap adds a body.
- **The slope.** house_1 at 100, 201 and 1,077 chunks ran one ram's tick at 3.3, 5.5 and 15.6 ms
  mean over the 6.3 s after impact (MEASURED, local, `coarse-chunks-look-2026-12-07.md`): 12 to
  22 µs a chunk a tick (DERIVED). house_1's 84 more chunks cost at most 1.0 to 1.8 ms, every
  piece loose. hall_1's 415 more cost at most 5 to 9 ms; its own collapse was not read: Unknown.
- **The structure law.** Parts stay one an element, so the part factor does not grow; a member's
  kernel is a chain of at most 10 nodes. The pin's snap is one `Kernel::hold` a step for each
  pinned group of two or more chunks: Unknown. Cracks commit in entity order, as PIN section 8.
- **To measure.** The hosted collapse of house_1 and hall_1, whole against cut, three nudged
  trajectories, tick mean and p95; PIN's heap probe and pin stages on the cut bake; load time.

## 6. Order with pinning

- **Beside it, now:** slices 1 and 2. They touch `materials.ron`, `fracture.rs`, `tools/`,
  `fracture.ron` and the view: none of PIN's files and no shipped building.
- **Waits for PIN slice 1's result:** slice 4, whose pieces lie under tracks. Slice 3 is PIN's.
- **Asked of PIN slice 1:** its parked-piece fixture also reports a 3.7 kg length of the house's
  board, the cut's least shipped piece, beside the quarter (7.4 kg, the cut's nominal) and half.
- **Kill lines if light timber does not pin.** If the quarter or the 3.7 kg length breaks a PIN
  slice 1 kill line, slice 4 does not land and the houses keep `Whole`. Neither the pitch nor the
  draw moves to pass: that is a solver limit setting the cut again. The options go to the owner
  unbuilt (#436): a coarser pitch with its stated error, the cut with its named absurd end, or
  PIN's remedy for its risk 2 first. No option changes a strength.

## 7. Slices to the playable build

Each fixture runs from three nudged starts, its absurd ends written down first.

1. **Wood's truths and the cut, on the proving wall.** The dry row, the scab law's least tension,
   `Pattern::Lengths`, wall_boards rebaked, one gate.
   - *Fixture:* a member of two lengths on two supports, pressed at its cut through
     `Kernel::hold`, holds at 0.98 and cracks at 1.02 of `P* = 4 f W / S`. The pin's snap and the
     landing rely on it; a mutant reading the across-grain value breaks it. *Kill lines:* the
     gate off its limit; a timber bond cracked under gravity at load.
   - *Owner, sandbox wall:* a round through a board. Believable: the struck length leaves and its
     neighbours stay nailed. Absurd: the 8 m board leaving whole; every cut of it opening.
2. **Broken ends drawn** (view only). A `dark_planks` row in `fracture.ron`: a grained element's
   open end moves along its grain, a splinter's width across it. *Fixture:* wall_boards, every
   chunk its own piece, through `refuse_folds`. *Kill lines:* a fold at an amplitude that reads as
   torn; the redraw over its budget. *Owner:* from 20 m a snapped end reads as torn wood.
3. **The pin asks the bonds** (PIN slice 3).
   - *Fixture:* #436's. The house's board on two bricks 2 m apart (ASSUMED), a station lowered at
     mid-span; then the hall's rafter on edge over the same gap. Believable: the board cracks at
     the cut nearest mid-span once `6M/bh²` there passes its row's strength; the rafter holds.
   - *Kill lines:* a plank carrying a station across 2 m; the rafter snapping; a member flat on
     the ground cracking; a parked scene cracking a bond; a length thrown past PIN's speed line.
   - *Owner, proving ground:* drive onto a board laid across two chunks. It snaps under the first
     station and its lengths lie under the track. Over 1 m it may hold: the grade question.
4. **The shipped buildings: the playable build** (after slice 3 and PIN slice 1's light pieces).
   house_1 and hall_1 take `Lengths`; `Whole` and D1 go; the design doc takes this narrative.
   - *Fixture:* `run_ram.sh` into house_0026 and the hall; PIN's heap probe on the cut bake.
     *Kill lines:* a bond cracked under gravity at load; the hosted collapse's mean tick past
     18.75 ms where whole timber's was under; a PIN kill line read at wood's least piece.
   - *Owner, driving:* ram a house. Its boards break into lengths of about one to two and a half
     metres where they land across rubble or the hull: no 6.6 m board, no block. On the heap a
     board bridging two chunks snaps under the track, one flat on the ground does not, and the
     hall's rafters hold where its courses snap. No length is thrown or sinks.
5. **The lever in the block law** (after the owner has driven slice 4). A third way to give,
   beside shear-out and shed: the least push at which a bond of the pressed element's kernel
   reaches its limit, at the price of the bonds it cracks; they then bear as push-only and the
   next step prices the block again. Every element's law, masonry too, so every ram moves.
   *Fixture:* a hull creeping into wall_boards, then wall_brick. *Kill lines:* a board fence
   stopping a creeping hull; a brick wall felled by a touch.

**The standing ban.** No contact or bond stops answering, nothing phases, and no size, count, mass
or kind admits anything. The pitch is the one new number; section 6 forbids moving it to pass.

## Decision

**The cut:** every timber member is cut square to its grain through its whole section, at one
site drawn in each `round(L / 1.6 m)`-th of its length, so its pieces are full-section lengths of
0.8 to 2.5 m in a chain, and the view draws their ends torn. **The bond's law:** the joint law
as built, a bond over its section's area, with the dry row corrected to wood's along-grain truth:
74 MPa across a section (red spruce's modulus of rupture, WH Table 5-3a), 2.4 MPa across the
grain, 8.9 MPa in shear. Bending already emerges; what was missing is the row's direction and
someone to ask the bond: the pin under a station, the kernel at a hole or a landing, and later a
lever in the block law. **Slice 1:** the dry row, the scab law's least tension, `Pattern::Lengths`
and `TIMBER_PITCH_M`, wall_boards rebaked and one bending gate; built now, beside pinning.
