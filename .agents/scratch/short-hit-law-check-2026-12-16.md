# The short-hit law's refuting check (#441), 2026-12-16

Game state only: Overmatch's building-destruction model, how a split-second hit loads the bonds of
a loose piece. Section 4 of `short-hit-law-2026-12-16.md` (main `eaf91adba`), run on the landing
check's bench. No game code changed, no cargo, no game runs. Every number is DERIVED by the bench
(`short-hit-law-check-2026-12-16/`) unless labelled; MEASURED ones are the note's, from play. A
*field* is a part's largest joint overload over the hit; "over B" is a candidate's field divided by
the stepped reference's on the same case.

## Verdict

**C is refuted, by two of its own three conditions; (c) holds.**

- **(a), the other side of a two-part hit.** A board dropped 1 or 3 m onto a free masonry slab
  reads the slab's field at 1.64 to 2.27 over B, onto a standing wall at 3.47 to 5.67 (2.09 to 4.21
  with the second shape), where B reads 0.57 to 1.79 of strength. C's patch mass is the striking
  board's whole rigid mass and it rebounds whole: C hands across 253 to 256 N s where the stepped
  board hands 102 to 104 (m v 132 to 137); the second shape moves the knock, not the impulse.
- **(b), and (a) again: an in-plane slab landing flat on its bottom row**, on brick or a rigid face,
  reads 0.13 to 3.95 over B (0.44 to 3.96 with the second shape), where B reads 1.1 to 11.2 of
  strength: a wave up the slab and back, which one shape cannot hold. In-plane corners read 1.00 to
  1.13. Literally, (a) is also met on flat boards (0.41 to 3.51, both fields under 0.2 of strength).
- **(c) holds**: on every class of static sequence C4's mean distance to the crack-a-solve truth is
  at most the all-at-once commit's (section "Each line").
- Elsewhere C held: 0.58 to 1.36 over B on every other board case, 0.82 to 1.58 on out-of-plane
  slabs, 1.02 to 1.50 on the whole leaf; the ramp returns the static answer to 0.04 %; no swing
  exceeds its landing's energy. By the note's rule no closed candidate passes, and the finding goes
  to the owner with B's price: 0.3 to 34 M operations a board, 3.2 to 28 G a whole fine leaf.
- **The reference is outside the believable range on masonry, before any candidate.** Once every
  cell can touch, B reduces every out-of-plane corner landing to single cells (1 to 3 m, every
  surface, tilt 3 to 30°), and from 0.1 m still cracks 110 of 144 joints (36 with the fracture work
  paid; field 13.6 times strength). The note's "2 to 6 joints, the split unloads the rest" holds
  only while the corner is the slab's one contact (2 on the bench). L4's absurd end is B's answer,
  so slabs cannot referee a candidate until the missing truth is named (On paper, 5 and 6).

## Each line's reading

| Line | Reading |
|---|---|
| L1 | C clears: no board cut flat (0.5 to 3 m), at 10 km/h or from 0.5 m; 12 of 12 cut at 40 km/h, 12 face down and 8 edge down from 3 m; one cut a board at most. B itself crosses the last end: at 40 km/h face down it cuts one board three times (8 more twice). |
| L2 | C clears: every case where B cuts none C cuts none; where B cuts 11 or 12, C cuts 8 to 12. A fails: 2 of 12 from 1 m, where B cuts none (and 6 to 9 at 20 km/h, where B cuts one). |
| L3 | C fails: the two places of the verdict. Out of band literally: 31 of 708 board rows, all flat, both fields under 0.2 of strength; 18 of 216 slab readings (first read and through the landing), all in-plane flat-edge, 14 with a field over 0.5 of strength. |
| L4 | First half: C's first read leaves whole three in-plane slabs B splits (6 cells, corner on the ground, 1 m, B 13 pieces; 6, flat edge on a rigid face, 1 m, B 4; 12, flat edge on brick, 1 m, B 9); tick by tick, three flat-edge ones (B 4 to 9). Second half: first read and tick by tick keep 81 to 100 % of cells in pieces of three or more on every case; C carried through the landing with a read at every touch keeps under half on 26 of 135, B on 45 (every corner but in plane on the ground), B with the fracture work on 40. |
| L5 | Clears: C 1.0004 of static at 10 and 20 periods, B 1.0001 to 1.031. |
| L6 | C clears: its swing at most 1.0095 of `½ Σ J v` on slabs; on boards 1.018 at the note's step 0.1, 1.005 at 0.03 and 1.0015 at 0.01, the integrator's. A fails: up to 3.8 on boards, 13.4 on in-plane slabs, 3.2 on the whole leaf. |
| L7 | C fails on the whole fine leaf: its first read on a corner is 3.75 M (1.76 ms, factor from load), on an edge 19.3 M (9.1 ms: eight passes, each strip's factor in the tick); tick by tick over the whole landing its worst tick is 42 to 396 M (20 to 186 ms), every fragment paying its factor the tick it is next read. |
| (c) | Static sequences, mean cracked-set distance to the truth, C4 against all at once: out of plane, main's rule 0.03 and 0.03, every crack open 5.27 and 8.33; in plane 10.44 and 12.04, open 8.67 and 10.83; a board 0 and 0, open 0 and 1.00. C4 is worse in 4 and 5 of 48 in-plane cases. Beside it, in the stepped C a new solve after every crack moves the cracked set by 6 to 89 joints against C4's. |

## On paper, against the bench

1. **The gauge.** `c_i = d_i·u` and `μ = uᵀMu` depend on where the kernel's free solve is gauged,
   its first node. Read literally, C gives no swing when the struck chunk is the gauge: zero field
   on every slab run; on boards 0.08 to 0.79 over B on a struck middle, 3.5 to 76 flat, 0 to 388 on
   knee windows. The bench makes `u` M-orthogonal to the part's rigid motions (the Ritz vector's own
   step, one 6 × 6 solve a part); every C figure here is that. The sphere inertia beside the hull
   tensor moves C by a median 2 % on boards (30 % on 2 m windows face down), under 2 % on slabs
   that read a field.
2. **Splits.** Main keeps a cracked seam's edge at bulk stiffness until pulled past `IDLE`. A bending
   crack (a board's, a leaf's out of plane) pulls nothing, so under main's rule it never opens and
   C4 can never split a part by bending. The bench opens every crack for C4's split and runs (c)
   under both rules.
3. **Time within a tick.** The note's patches carry no time: a tick's touches start together and C
   restarts from rest each tick. The bench reads C three ways: the first touch's patches (first
   read); each tick's rigid contact, stopping plastically as the solver's patches do, read at once
   (tick by tick, as it would ship); and through the landing with a read at every new touch (a
   bench construct with timing the shipped C lacks).
4. **The patch mass** `m_i = J_i/v_i` is the part's whole rigid effective mass, so a slow part's
   patch stops and rebounds whole: 2.5 times the stepped impulse across every two-part hit run.
5. **B takes no fracture work** (the note says so). A board's hinge stores more at strength than its
   crack takes, so snapping is right for wood; a masonry joint stores 0.07 J bending, 0.21 J pulled
   and 0.03 J sheared at strength against 0.44, 0.44 and 1.24 J of work. The bench's Bw softens a
   joint past strength to nothing where it has taken its work. It moves in-plane slabs (cells in
   pieces of three or more 8 to 95 % against B's 0 to 77 %) and low drops (36 joints at 0.1 m, not
   110), not out-of-plane corners (0 to 11 %).
6. **What shatters the stepped slab is the slab landing after its corner.** With every cell able to
   touch, B's field is 20 to 280 times strength over the landing against 10 to 103 at the corner
   alone; tilting 3 to 30° changes nothing. No damping is in B, and the ground's 30 MPa is an
   Unknown; either, or the joint's softening, is where the missing truth is likeliest.
7. **Energy** holds by construction: C's stepped swing is a closed system with its patches.
8. **A held load.** Applied within one tick and held, a load on a slow board reaches 1.6 to 2.0
   times its static field in B and in C's swing alike (period 63 to 489 ms); C reads a press as
   static by its rule, half the stepped answer for a sudden weight on a long board.

## Anchors

- B's knock across a brick from 3 m: 31.5 to 45.6 kN face down, 23.8 to 41.9 edge down (the note
  31.5 to 42); it is the run's largest touch, the swing's later touches included.
- Flat on the ground, 1 to 3 m: B's field 0.007 to 0.119 of strength (the note 0.008 to 0.097, its
  table 0.007 to 0.12).
- From 3 m across a brick: 11 of 12 boards snap face down at 111 to 189 ms, 11 of 12 edge down at
  13.3 to 25.8 ms, as the note.
- The whole leaf as the note's 5 m square (29 × 29 cells), 2 m on a corner: C 1.44, A 1.90, main
  1.90 over B's corner-alone field, as the note.

## Section 3's cases, refilled

Fields over B's unless said. Boards: the check's 12, five chunks each, 0.5 to 3 m. Slabs: the fine
leaf's cells (0.175 m, 0.25 m thick), 6, 9 and 12 a side, dropped 1 to 3 m on the ground, a brick
under each touching cell or a rigid face; C's first read over B's corner- or edge-alone field.

| Case | B | A | C | Main |
|---|---|---|---|---|
| Board, middle on a brick | 1 (0.38 to 1.44 of strength) | 1.03 to 1.56 | 0.78 to 1.21 | 6.1 to 76 |
| the same, boards cut of 12 at 1, 2, 3 m, face down | 0, 3, 11; one cut | 2, 11, 12 over strength | 0, 8, 12; one cut | every bond over |
| the same, edge down | 0, 4, 11 | 2, 10, 12 | 0, 0, 8 | as above |
| Two ends on bricks | 1 | 1.38 to 1.86 | 0.72 to 0.97 | 13 to 121 |
| Flat on the ground: field over strength | 0.006 to 0.119 | 0 | 0.008 to 0.103 (0.41 to 3.51 over B) | 5 to 9 boards over strength face down; none cut of 216 in play (MEASURED, the note) |
| A shared brick (the check's part: two chunks) | 1 | 1.49 to 1.79 | 1.00, one shape exact | 1.5 to 45 |
| End then face, the end leading | 1 | 1.02 to 1.54 | 0.77 to 1.18 | 6.0 to 72 |
| The knee: windows of 2, 4, 6 m on a brick | 1 | 0.47 to 1.55 | 0.58 to 1.36 | 0.59 to 48 |
| Struck at 10, 20, 40 km/h: boards cut | 0, 1, 12; one to three at 40 | 0, 6 to 9, 12 | 0, 0, 12, one each; field 0.76 to 1.22 | every bond over (6.3 to 90) |
| Two boards crossing | 1 | | upper 0.93 to 1.04, lower 0.88 to 1.22 | lower 44 to 64 |
| The knock on the other side: on a brick, a board, a free slab, a standing wall | 1 | main's | 1.57 to 2.04; 1.02 to 1.33 with a second shape | 2.09 to 2.74 |
| the struck part's field | 1 (0.26 to 1.79 of strength) | | board 0.88 to 1.22; free slab 1.64 to 2.27; wall 3.47 to 5.67 (second shape 1.07 to 1.31, 2.09 to 4.21) | slab and wall 1.8 to 2.8; board 44 to 64 |
| Slab out of plane, corner or edge | 1 (2.8 to 103 of strength) | 0.70 to 2.41 | 0.82 to 1.58 (on the ground 0.98 to 1.10) | 0.70 to 4.70 (ground 0.80 to 1.07) |
| Slab in plane, corner | 1 (3.9 to 107) | 1.00 to 1.44 | 1.00 to 1.13 | as A |
| Slab in plane, flat on its bottom row | 1 (0.01 to 11.2) | 0, compression only | 0.13 to 3.95 | 0 |
| Whole leaf, 2 m, corner: 46 × 18 cells; the 5 m square | 1 (59; 69 of strength) | 2.19; 1.90 | 1.50; 1.44 | 2.19; 1.90 |
| Whole leaf, 2 m, edge | 1 (39) | 0.82 | 1.02 | 0.82 |
| Slabs: joints cracked | out of plane every joint on a corner, single cells; one strip a column on an edge; in plane 0 to 77 % of cells in pieces of three or more | as main | first read: the struck cell's 2 on a corner, 8 to 29 on an edge (strips), 14 to 59 in plane; tick by tick 1 to 14 pieces, 81 to 100 % of cells in pieces of three or more | out of plane every joint on a corner (single cells), the column joints on an edge (strips); in plane 20 to 82 % on a corner; flat none. In play 97 to 100 % single cells (MEASURED, the note, destruction-26) |
| A slow squeeze, 10 to 20 periods | 1.0001 to 1.031 of static | | 1.0004 | static |

## Cost, counted

Operations by main's own rules (`Factor::eliminate`'s count, minimum degree on node blocks, a free
part gauged; the replica gives house_1's `west/pier_2` 16,408 and 2,256, as the design doc reads).
A pass of main: the factor and two solve columns. C adds one column a pass (`u`), and steps only
while a patch is closed, at 26 operations a patch a step; B, 73 a joint, 15 a chunk and 31 a
contact a step. The bar: 9.97 M (4.69 ms at 0.47 ns, the premise note's rate).

| Case | Main | A | B | C |
|---|---|---|---|---|
| A board, five chunks, one patch | factor 3.3 k, two columns 1.4 k: 4.7 k, 2.2 µs a pass | 5.4 k | 0.4 k a step, 0.8 to 86 k steps to rest: 0.3 to 34 M, 0.15 to 16 ms | 3.3 k, three columns 2.1 k, 44 to 141 steps 1.4 to 4.4 k: 6.8 to 9.8 k a pass; a cut adds its fragments' smaller passes |
| house_1's 26 boards in one tick | 0.12 M a pass | 0.14 M | 8 to 890 M | 0.18 to 0.25 M a pass |
| hall_1's largest element, `west/pier_1`, 49 chunks | factor 0.43 M, a column 30 k; 0.60 to 1.18 M at 3 to 7 passes (MEASURED, plank slice 2) | a column more a pass | 11 k a step (121 joints): 2.9 M a ms of hit at the leaf's 3.8 µs step | first read 0.09 to 0.43 M (1 to 7 passes); worst tick of the landing 0.45 to 1.36 M (0.21 to 0.64 ms) |
| hall_1's walls, 59 to 67 chunks (F3) | factor 0.45 to 0.74 M, a column 33 to 46 k; 0.62 to 2.0 M a landing, the element's MEASURED 0.60 to 1.18 M scaled by the factors | a column more a pass | 12.9 to 15.0 k a step, 3.4 to 3.9 M a ms | first read 0.14 to 0.48 M (1 to 9 passes); worst tick 1.0 to 2.0 M (0.47 to 0.94 ms) |
| The whole fine leaf: 820 chunks, 2343 joints as main's `wall_brick_fine` bakes it (the note's 742) | factor 56.4 M (26.5 ms), a column 1.25 M; 47.7 to 97.4 M at 742 chunks (MEASURED) | a column more a pass | 0.21 M a step: 3.2 to 7.8 G from the first touch to rest, 10 to 28 G the whole landing (1.5 to 13 s) | first read, factor from load: corner 3.75 M (1.76 ms), edge 19.3 M (9.1 ms); the factor in the tick adds 56.4 M; tick by tick, the landing's worst tick 42 to 396 M (20 to 186 ms) |

hall_1's rows run on bench sheets of 7 × 7 and 8 × 8 cells with their factors scaled to the
counted ones; the leaf's on its two shapes scaled to the real leaf's factor. C clears the bar on
every board and hall_1 row, and on the leaf's corner first read only.

## What moved against the note

The note's figures, then the bench's:

- C's boards cut from 2 m face down: 3 of 12, now 8; C at 40 km/h one or two cuts, now one each.
- A: boards cut at 1, 2, 3 m face down 4, 12, 12, now 2, 11, 12; at 20 km/h 10, now 6 to 9; a struck
  middle 1.15 to 1.71 over B, now 1.03 to 1.56; end then face 1.14 to 1.28, now 1.02 to 1.54.
- C: a shared brick 0.86 to 1.10, now 1.00 (the part is two chunks, one shape exact); end then face
  0.78 to 1.06, now 0.77 to 1.18; struck field 0.89 to 1.21, now 0.76 to 1.22; two boards crossing
  0.76 to 1.28, now 0.88 to 1.22.
- The knock on the other side: C 0.9 to 3.2, now 1.57 to 2.04 (1.0 to 1.55 with a second shape, now
  1.02 to 1.33); main 1.1 to 4.2, now 2.09 to 2.74. New: the struck part's own field, to 5.67.
- Slabs out of plane: C 0.99 to 1.05 and main 0.80 to 1.06, on the ground only; on the ground here
  0.98 to 1.10 and 0.80 to 1.07, off it C to 1.58 and main to 4.70. New: the in-plane flat landing,
  0.13 to 3.95.
- B on a slab's corner: 2 to 6 joints, now every joint once the slab can land after its corner (2
  with the corner alone; an edge alone 12 to 24, the note's 12 to 36).
- Costs, main's own count against the note's DERIVED ones: a board's pass 10 k, now 4.7 k; A 20 k,
  now 5.4 k; C 24 k, now 6.8 to 9.8 k; B 1.5 to 21 M, now 0.3 to 34 M. The fine leaf on main is 820
  chunks and its factor 56.4 M (742 and 46.6 M). C's first read on the leaf, 0.5 to 1 ms on a corner
  and 2.5 to 4.5 on an edge, now 1.76 and 9.1 ms (an edge's strips' factors 11.7 M, the note's 3 to
  7); the landing's later ticks, not in the note, 20 to 186 ms.
- As the note: B's cuts and times, the knee (C 0.58 to 1.36 against 0.61 to 1.30), the whole leaf's
  fields (1.44 and 1.90 on its 5 m square), two ends, flat fields.

## The looks the owner will judge

- **Boards.** C cuts each board once, at its swing's first peak: 67 to 87 ms after a 3 m face-down
  touch, 12.5 to 15.5 ms edge down, 44 to 53 and 8 to 10 ms struck at 40 km/h. B cuts later (111 to
  189 ms, 13 to 26 ms), and at 40 km/h cuts 9 boards face down and 2 edge down two or three times. Both cut at the same place
  on 10 of 11 boards from 3 m face down, 4 of 8 edge down, 6 of 12 and 10 of 12 at 40 km/h.
- **Masonry slabs.** B shows main's look in play: every out-of-plane corner landing in single cells,
  an edge landing in one strip a column, an in-plane corner on brick or a rigid face mostly in single
  cells (0 to 28 % of cells in pieces of three or more). C as it would ship (tick by tick) leaves 2 to
  5 pieces out of plane, shedding 0 to 4 single cells at a corner and snapping an edge landing along
  one to four lines; in plane 2 to 14 pieces on a corner, 1 or 2 landing flat. It keeps
  slabs in pieces for a reason B does not share: it reads a tick's touches at once and from rest,
  so the slab's slap-down after its corner arrives as a spread press, not the running front that
  breaks every joint in B.

## The bench

`.agents/scratch/short-hit-law-check-2026-12-16/`: `landing_check.py` (the landing check's model,
its base), `short_hit.py` (this check) and `tables/` (every run's rows, tab-separated). Python 3.14
and numpy, from the repository root, single-threaded (`OMP_NUM_THREADS=1` and its kin): `python3
.agents/scratch/short-hit-law-check-2026-12-16/short_hit.py boards strikes knee order slabs ramp
pairs tick leaf cuts cost cost_hall extras`, about an hour; `summary` prints the ranges above
from the tables.

- B: the check's stepper made generic and sparse (a board's knock, field, end and step match the
  check's to every printed digit), slabs as out-of-plane (w and two slopes) or in-plane (two
  displacements and a turn) cell lattices with `joint_edge`'s springs, every cell able to touch
  (Hertz, push only). Bw: B with the fracture work paid (On paper, 5).
- C: the note's equations, `u` from the kernel's framed solve under main's peaks, M-orthogonal, the
  hull tensor; the free swing stepped, not closed form (the same peak). A two-part hit steps one
  contact against both parts' swings. A standing part is anchored along its bottom row.
- ASSUMED: a corner or edge landing tilts 10° (3 to 30° changed nothing that is read here); knee
  height 0.5 m; a brick under every touching cell takes main's chunk sphere; B and C carry no
  gravity or damping.

## The lines, as read before the runs

Written and committed before any run of section 4's items. Each line is read as an absurd end; the
reading fixes what counts, nothing else.

- **B, the reference**: the check's lattice stepped with Hertz contacts, no gravity or damping, a
  bond past strength snapping with its strain dropped; its *field* is the same run without breaks,
  the largest bond overload over the run. **C**: the shape from the kernel's static solve under
  main's Hertz peaks, framed as main frames it, made M-orthogonal to the part's rigid motions (the
  load-dependent Ritz vector's own step), with the hull tensor; the sphere and the literal gauged
  solve reported beside it. **A**: per bond the lesser of the two reads. **Main**: the static
  field under main's Hertz peaks, every bond over strength cracking.
- **L1.** Over 12 boards, face and edge apart: laid flat from 0.5 to 3 m, struck mid-length at
  10 km/h, and dropped from knee height (0.5 m, ASSUMED) middle across a brick, no board cuts; at
  40 km/h and from 3 m across a brick at least 7 of 12 cut; no board is cut 3 or more times by one
  drop or strike.
- **L2.** Per case (layout, way down, height or speed): where B cuts 0 of 12 the candidate cuts 0;
  where B cuts 11 or 12, the candidate cuts at least 7.
- **L3.** Per board or slab, every case run: the candidate's field over B's within 0.5 to 2. The
  literal reading decides; the cases that leave the band with either field over 0.5 of strength
  are reported beside it.
- **L4.** Per slab case (corner and edge, out of plane and in plane, ground, brick, rigid face): if
  B splits off any piece, the candidate splits the slab too; and more than half the cells end in
  pieces of 3 cells or more. C is read over the whole landing, every cell able to touch, as well as
  on its first read.
- **L5.** A load ramped over 10 and 20 periods of the part's first elastic mode, then held: C's
  peak field within 5 % of main's static field, and B's too.
- **L6.** Per case, the swing energy the candidate gives a part is at most the landing's
  `½ Σ J v` (1 % numerical tolerance).
- **L7.** The worst shipped landing, the whole fine leaf, counted: at most a quarter of the
  18.75 ms mean bar, 4.69 ms, 9.97 M operations at 0.47 ns each (the premise note's rate). C is
  judged as the note would ship it, slices 1 to 3 (the factor cached from load); the factor paid
  in the tick is reported beside it. hall_1 is priced per element (49 chunks) and per wall (59 to
  67 chunks, F3).
- **Refuted, (a)**: C's field leaves 0.5 to 2 of B's on any board or slab case (L3's literal
  reading). **(b)**: one shape leaves 0.5 to 2 on any in-plane slab case. **(c)**: on the sheet's
  sequences, C4's mean distance to the factor-after-every-crack truth (cracked sets' symmetric
  difference) exceeds the all-at-once commit's, under main's own crack rule (out of plane a crack
  keeps its edge, in plane it opens when pulled); the open rule (every crack opens) is reported
  beside it.
