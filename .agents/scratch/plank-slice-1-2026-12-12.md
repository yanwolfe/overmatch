# Plank slice 1: sections out of the block law (#436), 2026-12-12

Scope: the game's building-destruction model, game state only. Slice 1 of F1
(`.agents/scratch/plank-fracture-premise-2026-12-12.md`, section 4), which
`.agents/scratch/plank-premise-check-2026-12-12.md` did not refute. Code: `94f5da184`, with the
broken ends on it as `6acdd4db3` (view only, `.agents/scratch/broken-ends-2026-12-12.md`). Tables:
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
  the tree whole at 135 to 137 kN and was across in 2.78 s.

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
- **A section at the bake's resolution.** A seam inside one element whose normal lies within
  `SECTION_TILT` (1e-4, a Resolution) of the grain its chunks are laid along. Only wall_boards has
  any, 57 of its 262 joints on level ground; no other shipped kind has one (MEASURED), so every
  other kind meets the block law's code unchanged. Its prices still move with the joint law's lever
  (Before and after, on main).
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

## Next

Slice 2, the landing reads the member one crack at a time, waits. It edits `Assessment::landing`
and `debris/crumble.rs`, as does the gable fix in `.agents/scratch/part-kernel-loads-2026-12-12.md`,
section 9; the coordinator orders the two.
