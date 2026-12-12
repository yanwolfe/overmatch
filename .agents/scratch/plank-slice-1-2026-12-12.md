# Plank slice 1: sections out of the block law (#436), 2026-12-12

Scope: the game's building-destruction model, game state only. Slice 1 of F1
(`.agents/scratch/plank-fracture-premise-2026-12-12.md`, section 4), which
`.agents/scratch/plank-premise-check-2026-12-12.md` did not refute. Code: `94f5da184`, with the
broken ends on it as `6acdd4db3` (view only, `.agents/scratch/broken-ends-2026-12-12.md`); the lens
fix round on top, `474d8f92e` and `4df8f038d` (Fix round, which moves the fir's verdict). Tables:
`plank-slice-1-2026-12-12/rams.md` (the runs, with R1's references) and
`plank-slice-1-2026-12-12/pieces.md` (what each run released, and the fir's first second).

## Verdicts, absurd ends first

- **Fence creeps: no stall, so the absurd end is not met; believable.** Six starts, three a side
  (MEASURED). The least forward speed is 0.748 m/s from the north and 0.888 m/s from the south in
  every run, R1's to the thousandth. The hull is across in 2.6875 s north and 2.71875 to 2.75 s
  south, and 70 to 73 of the fence's 82 chunks leave their place. Boards leave as chains: each run
  ends with 10 to 12 pieces of five lengths, a board's chain, beside single lengths and pairs (a
  post is two lengths).
- **Fine wall at 10 km/h: no leaf leaves whole.** Three starts: 290 to 298 of its 741 unburied
  chunks leave, the largest piece released holds 52 to 67, and the opening is 8.76 to 9.03 of
  21.6 m². Main read 286 to 300 and 8.65 to 9.00 m² over seven runs (R1's base and today's);
  R1's plug took the whole leaf. The worst tick is 28.4 to 32.9 ms, at the first tick of contact
  (the block law 14.0 to 16.7 ms of it, the structure 9.2 to 10.4), within main's 28.6 to 47.0 ms;
  R1's plug made 44.5 to 47.5.
- **wall_brick at 10 km/h: no leaf leaves whole.** 23 to 27 of its 31 unburied chunks leave, at
  most 5 to 7 together, 26 to 29 as single bricks; the opening is 15.8 to 20.2 m² (main 13.8 to
  18.9 over six runs, R1's plug the whole 21.6). One start of three (−) holds the hull for 0.19 s:
  inside the first second of contact its forward speed falls from 2.6 to −0.11 m/s as the wall
  gives 22 cells, and it is across at 4.4 s. Main stops too: R1's three never did, but today one
  start held the hull for 0.16 s and another fell to 0.006 m/s. A tank at 10 km/h stopped for a
  fifth of a second by a brick wall it then crosses is inside the believable range, and a stall is
  an absurd end only for the fence: an observation.
- **The fir's creep is main's.** fir_1 has no section (its nearest seam lies 24° off the grain,
  MEASURED), so the block law's code is main's on it. Its two pressed cells hold 33 to 43 MN by
  shedding, as R1 measured on main, and the blocks after its first cell leaves 21 to 45 MN
  (`pieces.md`). The hull is held under 0.21 m/s and rebounds at −0.187 m/s (a stall of 0.094 s),
  and the tree goes as its bonds' work is spent: 18 cells freed in the second second of contact,
  all 37 chunks displaced, the largest piece 13 to 17, across in 4.94 to 5.06 s. R1's base read
  the same (−0.187 m/s, 0.094 s, across in 5.06 s). R1's plug, which this slice never adds, took
  the tree whole at 135 to 137 kN and was across in 2.78 s. Under the fix round's grain law it is
  main's no longer (Fix round).

## Before and after, on main

MEASURED: the two walls' rams again on main at `d0da0963d`, whose code is R1's base's (`rams.md`).
A 10 km/h ram repeats tick for tick on no code: its driver is the client, which holds 2.8 m/s on
the hull's replicated speed, a few ticks old (`net/harness.rs`, `SimulateInput::hold`), so the
throttle follows packet timing. Main's 0 start run twice parts at tick 178, a throttle of 0.989
against 1.0 on the same hull state; lane and main part the same way at ticks 136 to 192 on every
start, all before contact at 516 to 519. What repeats is the law at rest: every joint's gravity
preload, and each standing unburied cell pressed alone along ±x, ±y and ±z through
`Standing::give_along` and `give_to_belt` (a test build on each side, not kept). The lane moves
both walls': all 186 of wall_brick's presses and 4,447 of the fine wall's 4,452 price
differently, at 0.94 to 1.07 and 0.97 to 1.21 times main's force (median 1.00), and one
wall_brick press sheds where main's shears out. All of it is the joint law's lever, an F1 keep in
slice 1: with that one line set back to main's `cbrt(V) / 2`, the lane's census is main's bit for
bit. A side's compliance is now its centroid's distance to the joint over its modulus, where it
was half the edge of a cube of its volume; the two agree on a cube and part on the bake's
irregular chunks. That is a law for all matter, not a bug, so nothing is fixed. The stall is
main's too (above).

## Decisions

- **The walk closes over sections too.** F1 kept `fracture/bound.rs` main's line for line and
  closed only the gather. Its own test refuted that letter: with the gather's closure alone, a
  shear-out from the plinth pressed upward parted the sill and boards above it at their sections,
  and a belt at 10 m/s on a board parted the posts behind it, in 78 of the ways the test's 1,476
  presses gave (MEASURED). A plug now takes each cell's run as it takes the cells behind it
  (`Standing::walk`, `Standing::joins`): one predicate and one condition, no number. Mutated back
  to F1's letter, the test fails.
- **One owner for a run.** The gather's closure lives in `fracture::bound::Standing::blocks`, which
  replaces `connected`, so the gather and the walk read one predicate. F1 placed it in
  `breakage/bounded.rs`.
- **A section is the bake's record** (the fix round's P3-14; the slice read one off the geometry,
  within a tilt of the grain): a joint between two lengths of one member, which the cutter cuts
  square to its grain. Only wall_boards has any, 57 of its 262 joints on level ground; no other
  shipped kind has one (MEASURED), so every other kind meets the block law's code unchanged. Its
  prices still move with the joint law's lever (Before and after, on main).
- **The landing's series compliance waits for slice 2.** F1 keeps it, and slice 2 changes where it
  reads that compliance from (the struck part's kernel), so landing it now would add code slice 2
  rewrites. Its test, `a_free_members_compliance_is_the_energy_its_bending_stores`, waits with it.
- **Kill line 2 and DESIGN's slice 6 go** with the second pricing, as F1 says. DESIGN
  (`.agents/scratch/timber-fracture-design-2026-12-11.md`) stays a dated record; the premise
  records what superseded it.
- **Backlog.** destruction-01 closes: the cutter refuses a cell with a crease the collision library
  would flatten (`tools/src/construction/fracture.rs`, `creased`).

## Checks

- `the_block_law_parts_no_intact_section`, both mutants run once. The gather open fails it at
  chunk 7, pressed alone (`[[7]]` against its run, `[[7, 8, 9, 10, 11]]`). The walk open fails it
  at chunk 0, the plinth, pressed up at 0.1 m/s and shearing out through the sill's section 30.
- Gates at `94f5da184`: fmt check and CI clippy clean. `construction`, `substances`, `debris`,
  `headless_test`, `doc_citations`, `flow_boundary` and `net_boundary`: 433 passed, 19 ignored.
  The tools' tests, the bake's included: 54 passed. `net::protocol`: 18 passed. The server-only
  check passes; its two warnings are main's, in `tank/model.rs`. No replicated type changed, so
  there is no `PROTOCOL_REV` bump. The broken ends' gates are in their report.

## Observations

- The fence's block law costs 14 to 33 µs a tick (MEASURED, its five uncontended runs), against
  15 to 19 for R1's whole fence and 18 to 21 for its plug: the walk now carries whole members. The
  fine wall's costs 902 to 1,001 µs a tick, main's 881 to 1,051 over its seven runs.
- Two worst ticks were the machine's, not the law's (`rams.md`).
- The fence releases groups of up to 60 chunks, boards still nailed to posts, which part where
  they land. R2's lane released the same (MEASURED, its north and south starts).

## Fix round

The six lens reviews of `park/plank-slice1-review` found no new P1, 3 P2 and about 25 P3, each on
an item this lane edits. They are fixed on top of the slice, in `474d8f92e` (the grain's
strengths) and `4df8f038d` (the record and the rest); the slice's and the broken ends' commits are
untouched. Two findings are not this lane's: the trunk stall, an older P1, is #438, and
destruction-26 stays open, parked by the owner on 2026-11-28.

| finding | disposition |
|---|---|
| P2-1 | The crease test's premise draws the sites its bake draws, the hall's id for both. Its mutant, `kept_cells` without `creased`, fails it, run once, in the game's load gate: the footing step's assert (`breakage::footed`) meets a joint on no face of its part. |
| P2-2 | A grained seam's pull, bending and opening work take Hankinson's form at n = 2; its shear is the row's at every angle (`Material::seam_toward`). No shipped grained chunk meets a ground seam (MEASURED: 717 placements on kalinovo, 25,713 grained chunks, 0 grained seam feet; the fence at (100, −50) stands on its brick plinth). |
| P2-3 | `Standing::joins` states the condition its closure rests on: a member's fixings give before its sections bend (the fence's five nailed faces 324 N, a board's section 1.67 kN over 2 m, DERIVED in the premise). No law moves. |
| P3-4, 5, 6b, 7, 10f, 11 | As the reviews asked, in `474d8f92e`. |
| P3-6a | `TIMBER_PITCH_M` names F24, keeps its cost and its named error, and names the law its look waits on: a collider for each intact run. |
| P3-8 | A seam's tension is EN 1995-1-1 eq. 6.17's interaction of pull and bending, reading the sourced 27.5 MPa pull (W179 Table 7) beside the 40.2 MPa bending. One-strength seams, masonry among them, read bit for bit what they did. |
| P3-9 | The cutter refuses a stretched cut holding a crease, naming the piece and the fix. The test's fixture, fir_1's trunk cut at 0.12 m, creases (MEASURED). |
| P3-10a–e, P3-20 | The brevity edits as named. |
| P3-12 | The load gate refuses a joint whose two chunks lie on one side of it (`breakage::Layout::of`), and the lever's assert names that gate. |
| P3-13 | The torn-relief refusal names both ways out: a grain in the element's frame, or a Rough relief. |
| P3-14 | The bake records each section (`schema::Bond::Section`, construction FORMAT 10, every construction rebaked); the law reads `fracture::Bond::Section`, the view `relief::Cut::section`. `SECTION_TILT` goes, and so does the view's end-normal reading of `ON_PLANE_MIN_COS`. The rebake moves only the format line, and wall_boards gains 57 sections, as many as the tilt read (MEASURED). |
| P3-15 | The member test's masonry exclusion names #437's cause, the kernel's loads from the rigid part field, and widens to every element when that law lands. |
| P3-16 | `oblique`'s settled demand subtracts the pair's friction, read from `bondsolve::pair_friction`, on the settled compression. |
| P3-17 | The relief test's premise asks that a substance draw the house's rough visual, not that exactly one does. |
| P3-18 | The block-law test names the buried exception, takes its corpus by class (every shipped kind with a section), and a fixture post tests a run, its buried foot and an unrecorded seam. Four mutants fail it, each run once: the gather open and a run joined into buried matter at the post's section arm, a seam read as a section by its angle at its seam arm, and the walk open at wall_boards' plinth, pressed up at 0.1 m/s, through the sill's section 30. |
| P3-19 | The uplift test's fixing is stated as what it is, 1/500 of its two-sided rest. |
| P3-21 | `Prefix::run` states its walk's bound. |
| Reports 22 and 23 | Below. |

### Decisions

- **Hankinson over the linear form.** The 2026-11-18 cutter note rejected Hankinson for a baked
  plane, which cannot follow the grain ("a baked plane is not free"), and chose a strength linear
  in cos²θ (`staged-breakdown-cutter-2026-11-18.md`). The wood beside a slanted plane can follow
  it: it parts along the grain at Hankinson's stress before fibres cross the plane, so the linear
  form made a cut stronger than the wood around it, which no source states. At the note's
  |n·g| = 0.56 the Wood row's pull reads 3.4 MPa, where the linear form would read 10.3 (DERIVED
  from its 27.5 and 2.4 MPa).
- **A recorded section, not a tolerance.** A section is what the cutter makes, a cut square to a
  member's grain (`Pattern::Lengths`); the bake writes it down and the runtime reads the record. A
  seam square to a grain by chance stays a face (the post's seam arm). It is a variant of the
  fracture `Bond`, not a flag beside one: the joint law reads it as `Bonded`, and only the block law
  and the view ask the difference.
- **The view keeps one `ON_PLANE_MIN_COS` reading:** whether an edge runs along the grain, a
  direction the record cannot answer.
- **The crease is refused, not denied** (P3-9): a stretched cut does crease, so a doc saying it
  cannot would be false.
- **The sides are a load-gate check** (P3-12): a bake whose joint has both chunks on one side is
  refused before play, naming the joint and its chunks.

### What moved, MEASURED once each

Each fix-round run from the 0 start against the slice's (`rams.md`, the fix round's table), the
first difference found tick by tick, hull and blocks, bit for bit.

- **The fence: item 8 alone moves its law** (DERIVED). Its own wood meets its own wood only at its
  57 sections, along the grain, where Hankinson's form and the linear form both read the along
  value, and the record marks the joints the tilt did (as many, each square to its grain within
  1e-6 by the tools' bond test); its other joints, brick and attachments, read bit for bit. From
  the south the run is the slice's bit for bit, all 417 ticks. From the north it is the slice's
  through tick 165, four ticks after contact; at 166 the landing runs two
  passes where it ran one, and two single pieces leave beside the twelve boards of the released
  group: the displaced chunks gain the plinth's chunk 6 and the sill's middle length, chunk 9. The
  run then displaces 75 chunks, not 73, and opens 0.65 m², not 0.34, at the same least speed
  (0.748 m/s) and crossing (2.6875 s), and ends at its deadline rather than at rest. Boards still
  leave as chains: 11 pieces of five lengths at the end, within the slice's 10 to 12.
- **The fine wall: no law moves** (DERIVED). A grainless seam reads its row (`seam_toward`'s
  `Grain::None` arm), the interaction reads a one-strength seam bit for bit, and the wall has no
  section. Its run parts from the slice's at tick 192 in the hull alone, 325 ticks before contact:
  the driver's packet timing (Before and after, on main). It displaces 283 chunks and opens
  8.62 m², just under the slice's three starts (290 to 298, 8.76 to 9.03 m²) and main's seven runs
  (286 to 300, 8.65 to 9.00 m²); its least speed (1.480 m/s) and crossing (3.41 s) lie inside both,
  and its largest piece released holds 67 chunks (the slice's 52 to 67). No leaf leaves whole.
- **The fir moves most, by item 2 with P3-7's moduli** (DERIVED: its row's pull and bending are
  one strength, and it has no section), so the slice's verdict that its creep is main's no longer
  holds: its oblique seams now bear near their across strength. The runs part at
  tick 7, the hull settling against the trunk at spawn, where a shedding cell holds 6.4 MN against
  21.3. In the first second of contact its shedding blocks hold 6.9 to 12.7 MN, where the slice's
  held 21.2 to 44.6, and 16 cells leave in that second, where 1 left in the first and 18 in the
  second. The hull rebounds at −0.035 m/s against −0.187, is held 0.031 s against 0.094, and is
  across at 3.91 s against 4.94; all 37 chunks leave in both, and the largest piece at the end
  holds 7 chunks against 17. #438's hold is shorter, and #438 stays open.

### The blast by a trunk (Report 22)

R1 measured it (`timber-slice-1-2026-12-11.md`, "Blast by a trunk"): fir_1 under the breakage
tests' 1.47 MJ burst 1 m up, from +x. This lane reproduces it to the digit, 0.01184 and 0.00399 m³
removed at 0.05 and 0.25 m with 3 chunks worn and none at 0.5 and 1 m, and measured the other three
sides: 0.0072 to 0.0097 m³ at 0.05 m, 0.0008 to 0.0037 at 0.25 m, at most 0.0056 at 0.5 m and none
at 1 m, 1 to 3 chunks worn (MEASURED, a test build not kept). No chunk falls and no joint cracks
from any side. The trunk's scab reads 2.4 MPa, its row's across value, where it read 36 MPa; the
pine and birch rows (46 and 63 MPa) have no shipped tree. R1's run stands.

### Gates

At each commit: the fmt check and CI clippy clean; the targeted modules, the wire pin
(`net::protocol`) among them, 378 then 437 passed (`map` and `scatter`, readers of the bake, added
at the second); `headless_test` 54; the server-only check; the tools' tests, the bake's included,
54 then 55. FORMAT 10 is the construction file's; no replicated type moved, so there is no
`PROTOCOL_REV` bump.

## Next

Slice 2, the landing reads the member one crack at a time, waits. It edits `Assessment::landing`
and `debris/crumble.rs`, as does the gable fix in `.agents/scratch/part-kernel-loads-2026-12-12.md`,
section 9; the coordinator orders the two.

Slice 5 goes to the owner before it starts. It puts house_1 and hall_1 on `Lengths`, and the block
law's closure rests on fixings that give before sections bend, DERIVED for the fence alone; a
member fixed harder than its sections bend would part at a section in place, which no law here
asks (P2-3).
