# Timber slice 1: wood's truths, the cut and the bonds that hold (#436), 2026-12-11

Subject: the game's building destruction model, game state only. The design is
`timber-fracture-design-2026-12-11.md` (DESIGN), slice 1 of its section 7; ATT is
`timber-fracture-attack-2026-12-11.md`. MEASURED: a run or command in this lane. DERIVED:
arithmetic here on named inputs. READ: a cited file or source. The tables are in
`timber-slice-1-2026-12-11/` beside this file; the reports' harnesses were test modules in the
lane's `tmp/`, not kept, and the rams are `scripts/perf/collapse.sh` local rehearsals.

## Verdicts

- **Kill line 1, a creeping hull stopped by the board fence: holds.** Three nudged starts a side in
  each arm (MEASURED, `rams.md`): from the north the least forward speed is 0.748 m/s in all six
  runs, across in 2.6875 s cut and 2.6875 to 2.71875 s whole; from the south 0.888 m/s in all
  six, across in 2.71875 to 2.75 s cut and 2.71875 s whole. No stall. 70 to 75 of the cut fence's
  82 chunks leave their place (17 of 25 whole), its largest piece five chunks, a board's count of
  lengths (MEASURED).
- **Kill line 2, a pressed length priced above the same press on the whole wall: the law holds it,
  the rest field does not. The orchestrator's call.** With the rest preload set aside no press of
  the cut wall is priced above the same press on the whole wall (MEASURED: 150 presses, the most
  1 + 1.4e-8). With it every board press is, by 2.7 to 8.4 % (MEASURED: 120 of 150; the posts'
  0.6 to 0.8 % below, the sill's up to 19 % below). Gravity settles differently on the cut wall, 4
  to 13 % more compression across a board's faces (MEASURED, `preload.md`, boards 0 and 7), and
  the shed way reads that compression as friction. The expectation written before the run calls
  this believable ("up to the gravity preload's redistribution"), so I read the line as held and
  kept the rebake; by its letter it fires on the boards. In play the creeps read the whole fence's
  speeds (above).
- **Outside the kill lines: a 10 km/h ram fells a whole brick wall.** On wall_brick_fine, in 3 of
  3 starts, the whole unburied leaf, 741 chunks, leaves in the second tick of contact and lands as
  loose bricks; at the base 286 to 300 chunks left, an opening of 8.7 to 9.0 of its 21.6 m²
  (MEASURED). The 70 pressed cells' bonded part is that leaf, and shedding it costs 393,906 N, under
  the 535,766 N shear-out the old law took for the 71 cells it pressed at the base (MEASURED, the
  runs' blocks). DESIGN prescribes this plug for masonry (section 3: "masonry reads it too"). What
  is missing is the leaf's bending: a push on 70 cells at its middle would part the leaf before it
  reached the whole 8 m of its base (not built, so not measured), DESIGN's slice 6, "a bond
  bends", placed after the playable build. The shipped wall_brick falls whole too, in 3 of 3
  starts: all 31 unburied chunks, its whole 21.6 m² face, where 13.8 to 18.9 m² fell at the base;
  the hull keeps more of its speed, least 0.66 to 1.14 m/s against 0.28 to 0.64 (MEASURED). A
  creep fells neither arm's fine wall (3 of 3 starts each: 292 to 305 chunks leave), so slice 6's
  line "a brick wall felled by a touch" does not fire. A house face (house_0046) and the hall's
  wall read the same in both arms, inside their spreads: the house's opening 5.8 m² in all three,
  5.8 to 7.6 at the base; the hall nearly stops the hull at its inner wall in both, least forward
  0.008 to 0.511 m/s and −0.078 to 0.557 at the base (MEASURED, three starts each).
- **Trees: a creeping hull pushes a fir over whole.** fir_a_0144's trunk is one bonded part on
  its root plate, which it sheds at 135 to 137 kN (MEASURED), about its anchors' lateral cohesion:
  1.0 MPa, an `Unknown` stand-in (READ `attachments.ron`), over their 0.132 m² (READ the bake),
  132 kN (DERIVED). The old law held the trunk's sections at 33 to 43 MN (MEASURED). At the base a
  creep stopped the hull for 0.09 s and crossed in 5.06 s; now it crosses in 2.78 s, its least
  forward speed 0.588 m/s (MEASURED, one start each). The tree falls in both arms, its largest
  piece 17 of its 37 chunks.
- **The drops reach ATT's absurd end: slice 3 starts.** Across a brick chunk at its middle every
  board snaps at its cut nearest the blow from 1 m (12 of 12), at its two nearest from 2 m, and at
  three or four from 3 m, as far as 2.71 m from the blow (MEASURED, `drops.md`): ATT's rigid
  landing (one cut from 0.85 m, two from 1.7 m, all from 2.55 m). Flat on the ground and end first
  nothing opens from 1, 2 or 3 m (MEASURED): believable.
- **The blast by a trunk is believable.** A burst at 0.05 m from fir_1's face removes 0.0118 m³
  where it removed 0.0069 m³, at 0.25 m 0.0040 where 0.00004, at 0.5 and 1 m nothing either way;
  three chunks worn at the two nearest, none fallen, no joint cracked (MEASURED, `blast-*.md`).
- **Cost: the mean tick holds; the worst tick rises where a wall falls whole.** On the fine wall
  at 10 km/h the mean tick is 7.6 to 8.0 ms, 7.4 to 8.2 at the base; the worst 44.5 to 47.5 ms,
  32.7 to 34.9 at the base, the whole leaf crumbling in one step; p99 24.9 to 32.3 ms, 21.6 to
  24.6; 1 to 3 overruns, 1 to 2 (MEASURED, local, three starts each). The bound stage itself
  costs 123 to 134 µs a tick, 881 to 975 at the base.

## The contact

Every track-facing run here, the rams, used today's track contact at the lane's base, `ed457c645`:
the contact pinning replaces (`pinning-design-2026-12-11.md`). No pinning slice is in this lane.

## Expectations, written before the runs

- **Kill line 1, the ram.** The rest contact creeps the hull nose-to into wall_boards from each
  side, at most 1 m/s from 0.1 m (READ `tmp/ram-runs.sh`'s recipes). Before, on the whole fence
  (MEASURED, this lane, both passes exited 0): the north pass met the plinth's face at 0.6275 m/s,
  its least forward speed after 0.7475 m/s, no stall, across in 2.6875 s; the south pass met
  board_2 at 0.7787 m/s, least 0.888 m/s, no stall, across in 2.71875 s. *Believable:* the same,
  boards leaving their posts as chains at the touch the whole fence took. *Absurd, and the kill
  line:* any stall, a least forward speed at or below zero, or no crossing before the deadline.
- **Kill line 2, the prices.** *Believable:* each pressed length priced at its whole member's price
  through the wall, up to the gravity preload's redistribution over the cut faces (DESIGN section
  3: the same boundary faces and areas, in a price linear in area and preload up to its clamp at
  zero). *Absurd, and the kill line:* a pressed length priced above the same press on the whole
  wall. Without the second pricing (the old law on the cut bake) a length is expected to hold its
  two sections, about 89 kN, against the whole board's nails, about 324 N (DERIVED, DESIGN section
  3).
- **The drops** (crumble's harness, each baked board released alone). *Believable* (DESIGN section
  3): across a brick chunk at its middle a board may snap there, once, from 1 to 3 m; a cut at a
  quarter holds; flat on level ground and end first nothing opens. *Absurd:* a cut away from the
  blow opening; any cut opening flat or end first. The rigid landing derives the absurd end (ATT:
  one cut from 0.85 m, two from 1.7 m, all from 2.55 m; end first none under 3.4 m). A landing's
  absurd end starts slice 3; it does not stop this slice.
- **The blast by a trunk** (fir_1, GreenNorwaySpruce, the breakage tests' 1.47 MJ burst at 0.05 to
  1 m from its face, 1 m up). The scab now reads the least tension, 2.4 MPa across the grain where
  it read 36 MPa (READ the row): a trunk scabs at 15 times less stress (DERIVED). *Believable:* a
  burst at its face scabs and wears it more than before; at 1 m, little or nothing either way.
  *Absurd:* a trunk cut through or felled by a burst 1 m off; a burst at its face that removes less
  than before.
- **The second pricing's cost.** Every way walks a second plug, a part's whole. *Believable:* on
  the shipped houses and the fence, within the block law's cost before; on the fine brick wall
  (one part of about two thousand chunks), a whole part walked per way, its ram's `bound` stage
  several times its cost before. *Absurd:* a mean tick past the 18.75 ms bar where it was under.

Corrected after the runs: the fine brick wall is 820 chunks, 742 unburied (MEASURED, the census),
not about two thousand.

## Tests

- **`pressed_cells_hold_no_more_than_their_bonded_part`** (`fracture/bound/tests.rs`): along any
  way, pressed cells hold no more than their bonded part pressed whole, over every shipped
  construction at rest (eight cells a part, six axes, every side). The old law fails it: on the
  cut wall a length holds its two sections against its board's nails (the prices below). So does
  a way with only
  DESIGN's two plugs, on hall_1 (MEASURED: the test's first run). Its fixture counts the presses
  where a part's own plug holds less than both a cell's plug and every cell's part's, so it can
  fail.
- **`every_member_holds_its_own_weight_at_chunk_scale`** (`fracture/parts/tests.rs`): each part of
  a laid member, judged by its kernel under its weight and its interfaces' settled loads, holds.
  Mutant: a member's bond holding by friction alone; the fixture counts the bonds that bear a
  pull, or a shear past their friction, at rest. All 20 laid members hold (fir_1's trunk and
  wall_boards' 19). Masonry is outside it: hall_1's `inner_north/gable_0` cracks two bonds in
  tension at rest at chunk scale, joints 874 and 879 at 780 and 709 kPa over 690 kPa (MEASURED,
  `kernels.md`), a mortared course over an opening its lintel does not carry. In play it cracks at
  the first hole beside the gable: masonry's question, for its own lane.
- Fixtures moved: a pressed brick leaf's shear-out now takes the leaf whole, so the leaf test
  reads its courses inside the plug; the dearer-way census counts a win for each plug that moves
  parts whole; the bound tests' shipped owners include the cut wall. In the tools: a member is cut
  square to its grain into a chain of lengths, and refused when upright; a planar cut leaves no
  crease the collision library flattens.

## Reports

### Prices, whole against cut (`prices.md`, `preload.md`)

Each of the 75 lengths pressed both ways through the wall (±Z), by the old law on the whole bake,
the old law on the cut bake and the new law on both (MEASURED):

| member | presses | whole, old law, N (median) | cut, old law / whole (median; most) | cut, new law / whole (least; median; most) | the same, no preload (most) |
|---|---|---|---|---|---|
| sill | 10 | 168,246 | 1.47; 1.6 | 0.807; 1.000; 1.000 | 0.999999 |
| post | 20 | 1,248 | 54; 108 | 0.992; 0.993; 0.994 | 1.000000 |
| board | 120 | 1,781 | 40; 223 | 1.027; 1.068; 1.084 | 1.000000 |

The old law on the cut bake is the owner's objection, built: a length held by its two sections at
40 to 223 times its board's price. The new law prices the whole bake as the old did, 150 of 150.

### Drops (`drops.md`)

Crumble's harness, each baked board released alone (MEASURED):

| case | 1 m | 2 m | 3 m |
|---|---|---|---|
| middle on a brick chunk | one cut a board opens, 0.18 to 1.00 m from the blow; none separates | two a board, to 1.46 m; none separates | three or four a board, to 2.71 m; all 47 separate |
| flat on the ground | none | none | none |
| end first | none | none | none |

The cuts open in order of their distance from the blow, the nearest first.

### Blast by a trunk (`blast-before.md`, `blast-after.md`)

fir_1, GreenNorwaySpruce, the breakage tests' 1.47 MJ burst 1 m up; its scab reads 2.4 MPa where
it read 36 MPa (READ the row):

| standoff, m | removed before, m³ | removed after, m³ | chunks worn, before and after |
|---|---|---|---|
| 0.05 | 0.00694 | 0.01184 | 3, 3 |
| 0.25 | 0.00004 | 0.00399 | 3, 3 |
| 0.5 | 0 | 0 | 0, 0 |
| 1 | 0 | 0 | 0, 0 |

MEASURED. No chunk falls and no joint cracks at any standoff, before or after.

### The second pricing's cost (`census.md`)

Every unburied chunk of every shipped construction at rest, pressed alone along six axes, one
thread, the edit profile (MEASURED): a press costs the old law 0.7 to 20.3 µs and the new 1.0 to
23.7 µs, at most 4.0 times (wall_brick_double, 3.6 to 14.3); reading an owner's bonded parts costs
0.3 to 42.3 µs, once an owner a pressed tick and again where a belt presses it. The new law prices
lower every fir_1 press (the tree leaves whole), 346 of the cut fence's 492, 3 to 200 of each
masonry kind's, and none of the fine wall's at rest; it prices none higher. In play the bound stage
costs the fence 18 to 21 µs a tick, 15 to 19 at the base, and the fine wall's ram less (Verdicts).

### Rams (`rams.md`)

Every run's end, speeds, displaced chunks, opening and tick, the base against this lane: the
fence's creeps and the fine wall's ram from three nudged starts (±0.5 mm sideways) each, the fine
wall's creep and the 10 km/h rams into wall_brick, a house face and the hall's wall from three
each, the fir's creep and ram from one.

## The bake

| wall_boards | chunks | joints | bytes |
|---|---|---|---|
| whole (`ed457c645`) | 25 | 91 | 25,683 |
| cut (this lane) | 82 | 255 | 64,941 |

MEASURED, the baked files; the loaded structure adds 7 ground joints to each. DESIGN derived 82
and about 255. 75 lengths, 0.90 to 2.34 m, the lightest 2.103 kg (MEASURED, the bake). FORMAT
stays 9 and `PROTOCOL_REV` stays; the map digest moves.

## Decisions

- **Three plugs a way, not two.** DESIGN prices each way again with the pressed cells' bonded part
  as its plug and leaves open what the cells behind that part take. Taking their parts whole too
  (`Moves::Parts`) is not monotone: on hall_1 a cell held more than its part (MEASURED, the test's
  first run), whose own plug, the part whole with the cells behind it taken alone, held less than
  both. That plug is `Moves::Part`, priced between them; a cell's plug from its part is then its
  part's own, so no cell holds more than its part, by construction.
- **A boundary is summed in its faces' order**, so a plug's price is a function of its matter, not
  of the walk that found it, and the test compares exactly.
- **Parts are walked whole** through an owner's bonded parts and their outer faces (`Bonded`),
  read from the state each tick the owner is pressed. Not cached: the assessment graph is rebuilt
  after the bound and can be stale there. Two exact skips: no part plug when each pressed cell is
  its own part, and no every-part plug after a part plug that took no cell alone; each would
  repeat the plug before it.
- **The kernel test reads laid members only**: masonry fails it on hall_1's gable (Tests).
- **The rebake lands with the law.** If kill line 2 is read as fired, the law lands without it by
  restoring wall_boards' spec and bake from `ed457c645`; `bound/tests.rs`'s `owners` and F24 then
  name a whole fence, and `Pattern::Lengths` has no user until slice 5.
- **The grade and the pitch are playtest forks** F23 and F24. The nonexistent `Material::bearing`
  citations in `substances.rs` and `fracture.rs` now name what bears.
- **Backlog**: destruction-01 is closed (the cutter drops a cell holding a crease the collision
  library flattens, at its 1.5°). destruction-26 names `spec.rs` but is the landing law's, parked
  by the owner, and stays.

## For other lanes

- hall_1's gable at chunk scale (Tests).
- Slice 6's bending, if masonry falling whole at 10 km/h is outside the believable range
  (Verdicts).
