# Plank slice 2: the landing reads the member, one crack at a time (#436), game state only

The game's building-destruction model, game state only: how a released piece of a building
cracks where it lands. F1's slice 2 (`plank-fracture-premise-2026-12-12.md` §4), from main at
`1e1c7822d`, one commit an item:

1. `bb9a7e1fb`: a landing's blow peaks through the give of the part it strikes.
2. `2d1d48c77`: a landing pass leaves to the next solve each failure beside a crack it has just
   made.

The tables are in `plank-slice-2-2026-12-12/` (`drops.md`, `strikes.md`, `masonry.md`,
`drives.md`). The harnesses read three arms: **main**; **give**, item 1 alone; **slice**, both
items. The drives read main and the slice.

## The absurd ends

**Drops: neither.** R2's harness (`drops.md`), MEASURED, 36 landings a row (12 boards, 3 starts).

- *A face-down landing from 3 m that opens two cuts:* none of 36 on the slice. Each opens one
  cut, 0.18 to 1.00 m from the blow. Give alone: 15 of 36 open two, the second as far as 1.10 m,
  as R2 read them; main: all 36 open three or more, out to 3.06 m.
- *Anything that opens flat or end first:* none of 324, in every arm.
- Where cuts open now: on the brick, face down 24 of 36 from 2 m and 36 from 3 m, edge down 3 from
  2 m and 27 from 3 m, all one cut; nothing from 1 m. Main cut every landing on the brick from
  1 m. Face down on the brick the peak is 0.75 to 1.71 kN where the contact alone gives 44.6 to
  89.4 kN: the board's give there, 3.62 to 6.19 × 10⁻⁴ m/N, takes nearly all the energy.

**Strikes: neither.** Section 5's harness of the premise check (`strikes.md`), MEASURED, 36 a
speed.

- *A board that snaps at 10 km/h:* none. Its most stressed section reads 16.3 to 20.7 MPa against
  graded spruce's 27.5 MPa in pull and 40.2 MPa in bending.
- *None that snaps at 40 km/h:* all 36 snap (65.2 to 82.9 MPa), 3 with two cuts (board_1, 0.34 m
  then 1.38 to 1.39 m, from each start). At 20 km/h 3 snap (board_9, 0.18 m, 41.4 MPa).
- These are the premise check's numbers, read again exactly. Give alone: the same, but all 36
  cut twice at 40 km/h. Main snapped none at 10 km/h only because the energy could not pay for a
  section: its Hertz peak, 27.4 to 28.9 kN, read 781 to 1,203 MPa there; at 20 and 40 km/h all 36
  cut twice.

## Masonry landings, before and after (an observation)

`masonry.md`, MEASURED: 441 landings, every shipped breakable element of masonry (at least two
unburied chunks, none grained) released whole and dropped 1, 2 and 3 m upright, on a corner and
on its face. Operations are DERIVED counts.

| kind | landings | fragments main / give / slice | passes mean | passes max | operations main / give / slice |
|---|---|---|---|---|---|
| house_1 | 135 | 266 / 266 / 240 | 2.04 / 2.04 / 2.61 | 5 / 5 / 8 | 1.2 M / 1.5 M / 2.1 M |
| hall_1 | 225 | 2,148 / 2,138 / 1,347 | 3.52 / 3.53 / 5.47 | 11 / 11 / 15 | 46 M / 65 M / 103 M |
| wall_brick | 9 | 169 / 167 / 103 | 5.00 / 5.00 / 9.11 | 9 / 9 / 14 | 4.8 M / 6.7 M / 11.1 M |
| wall_brick_coarse | 9 | 37 / 37 / 27 | 3.11 / 3.11 / 4.22 | 4 / 4 / 5 | 0.16 M / 0.19 M / 0.23 M |
| wall_brick_corner | 18 | 174 / 174 / 126 | 4.44 / 4.44 / 7.83 | 8 / 8 / 14 | 3.7 M / 4.7 M / 7.5 M |
| wall_brick_double | 18 | 364 / 365 / 214 | 5.00 / 5.00 / 8.39 | 9 / 9 / 13 | 9.7 M / 14 M / 22 M |
| wall_brick_fine | 9 | 1,481 / 1,475 / 1,008 | 2.67 / 2.67 / 7.00 | 6 / 6 / 11 | 553 M / 2,998 M / 3,816 M |
| wall_brick_long | 9 | 321 / 322 / 170 | 5.00 / 5.00 / 8.67 | 7 / 7 / 10 | 6.7 M / 12 M / 20 M |
| wall_boards | 9 | 47 / 47 / 36 | 3.67 / 3.67 / 4.00 | 4 / 4 / 4 | 0.14 M / 0.19 M / 0.20 M |
| all | 441 | 5,007 / 4,991 / 3,271 | | | 625 M / 3,104 M / 3,982 M |

- No landing reaches main's 16 passes in any arm. The slice's most is 15, a `hall_1` element;
  main's 11.
- The give moves masonry little and costs five times the operations. Fragments 5,007 to 4,991. A
  brick part's give at its lowest course is 3.0 to 5.7 × 10⁻¹⁰ m/N (MEASURED, the crumble tests'
  house element), and it moves that element's onset from a 0.465 m drop to 0.466 m. Its reads
  take 625 M operations to 3,104 M, 98 % of the rise in the fine wall's three face-down landings:
  742 patches, each one solve of the leaf's 742-chunk kernel, 1.09 M operations a read (DERIVED:
  (854.5 M less main's 47.7 M) over 742).
- The wait leaves 34 % fewer fragments than the give alone (4,991 to 3,271), passes 1.1 to 2.6
  times as many, and 28 % more operations (to 3,982 M): each pass cracks fewer bonds, and every
  pass factors again each part that no longer matches its design, which every part of a released
  masonry element is.
- One landing turns over: the fine wall face down from 2 m. Main cracks 1,648 bonds and parts
  none: its one pass spends the landing's energy, and no later pass solves the field around those
  cracks, so the leaf leaves whole. The slice cracks 1,601 over six passes, each solving the field
  around the last one's cracks, and parts 1,129 joints into 190 fragments.

## Drives

`drives.md`, MEASURED: five ram drives, each from three starts 0.5 mm apart, on main and on the
slice, as local rehearsals (server and client on one M4, dev build; never a hosted price).

- **Timber: the same course.** The fences and the fir read the same least speed in both arms, the
  fir start for start, and their openings and displaced chunks overlap main's. The fir's trunk
  stays in longer pieces: its largest loose piece holds 12 to 20 chunks against main's 11 to 12,
  as the drops predict.
- **Masonry: within the starts' spread, but for one reading.** The fine wall's opening (8.77 to
  9.21 m² against 8.73 to 8.90) and the tank's least speed (1.45 to 2.25 m/s against 1.50 to
  1.55) overlap main's. The wall_brick ram's opening reads 14.5 to 15.7 m² against 16.0 to 19.4,
  the spreads apart, and its least speed 0.04 to 0.61 m/s against 0.34 to 0.78. Main's own
  opening spreads 3.4 m² over its three starts: three starts cannot tell a shift from chance here.
- **The landing law's cost stays a small share of the tick.** Its operations over a drive rise
  from 0.31–0.46 M to 1.03–1.58 M on the fences, 0.72–0.79 M to 2.88–4.20 M on the fine wall and
  6.9–10.4 M to 9.4–14.2 M on the fir; on the wall_brick ram they stay at 13 to 56 thousand. Its
  worst tick rises from 0.26–0.29 to 0.52–0.65 ms on the fences, 1.15–1.19 to 2.33–2.79 ms on the
  fine wall and 0.49–1.05 to 0.88–1.64 ms on the fir, in a 31.25 ms tick. The fine wall's tick
  mean overlaps main's (6.97 to 7.75 ms against 7.32 to 7.44); its 99th percentile moves from
  20.9–21.8 to 22.0–22.4 ms.
- The wall_brick ram's landing time rises from 9.8–11.6 to 14.3–14.9 ms over the drive with its
  operations flat, about 8 µs a landing (DERIVED): a fixed cost a landing that this lane did not
  isolate. One candidate is the reads' dispatch to the pool, nested in the landings' own.

## Findings for the owner

1. **Each patch's give is read as if it struck alone** (F1's model, as ported; ASSUMED in the
   design). Patches that strike together bend their part together: a flat landing stops its part
   nearly whole, so each patch's true give is smaller than it reads alone and its peak higher.
   Face-flat boards peak at 0.59 to 2.58 kN where their contact alone gives 10.9 to 25.0 kN
   (MEASURED); they cut nothing either way. One solve under the landing's whole pattern of blows
   would read that give, at one solve a landing rather than one a patch. It changes the model, so
   it waits for the owner.
2. **The give's price is one kernel solve a patch.** A whole fine-wall leaf landing face down
   costs 0.95 to 1.04 G operations on the slice (DERIVED counts; main 0.05 to 0.10 G), 0.45 to
   0.49 s of one thread at the premise's 0.47 ns an operation (DERIVED). Levers, none built: the
   pattern solve of finding 1; a selected inverse, the same model at about one factorization for
   every patch at once; and a pass reusing the last pass's kernel for each part it did not
   change, main's cost, which the wait's extra passes multiply.
3. The holes law (`Assessment::holes`) still cracks every failing joint of a pass: the wait is the
   landing's alone, as the slice scoped it.

## Decisions

- **The give is read inside the landing's first pass, from the kernels that pass judges with.**
  `Assessment::landing` chooses every part's kernel first and hands them to the caller's forces
  (`Struck`): an intact board reuses its design's factor, a released masonry part the one the pass
  factors anyway. Rejected: a read before the pass, a second factor of every changed part.
- **Read once a landing.** Later passes scale the first pass's forces by the fragments' mass
  shares, as before: the impact is one.
- **A part of one chunk is rigid**, as its part law holds it: its chunk's give is its contact's.
- **The landing asserts its group is loose**, every part unanchored: the invariant that lets the
  kernels be chosen before the part law settles its contacts, which open only interfaces between
  parts.
- **The reads run apart over the patches** in worker-sized batches, as the parts' kernels do.
- **The wait covers every failure beside a crack**, partings included, as parked; a pass's first
  failure is never left.
- **Ported by hand**: the parked wait priced cracks by `crack_work`; here by `Failure::work`. The
  parked compliance test read a free body of the whole group; here `Kernel::of` over the chain.
- **The far-drop test** reads each overloaded bond as cracked or waiting beside a crack; the
  energy-law test models the wait and requires one.
- **destruction-26 stays open** (parked by the owner); no other backlog row names a file this lane
  edits. No replicated type changed: no wire pin, and `PROTOCOL_REV` stays 110.

## Gates

Both commits: `cargo fmt --all --check` and CI clippy clean; `check --no-default-features --bin
overmatch-server` clean (its two unused-field warnings are main's, in builds without audio).
Item 1: `construction`, `debris`, `contact_law`, `headless_test` and the three tree guards, 416
passed. Item 2: `debris`, `construction::fracture::parts`, `headless_test` and the tree guards, 153
passed. This report: `cargo fmt --all --check` and `tests::doc_citations` clean.
