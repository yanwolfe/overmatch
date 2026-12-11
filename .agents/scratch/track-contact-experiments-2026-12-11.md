# Track contact experiments E0, E2 and E4 (#354), 2026-12-11

This report covers game state only: the game's track physics on loose building pieces. Audits A and
B (`track-contact-audit-a-2026-12-11.md` and `-b-`) asked for these runs, and their cross-attack set
the list: E0, E2 and E4, with phase 1b added to E4 for whole timber (#436). E1 and E3 were dropped
before they ran. The base is the slice 2 lane tip (its landing evidence commit, `a093c5423`). E0
also runs once on main's tip (`073dc59dc`). Every arm is uncommitted: the folder
`track-contact-experiments-2026-12-11/` holds each arm's patch, the probes, their readers and the
tables. Speeds are measured against the belt's 0.236 m/s: the creeping pivot's belt speed in every
arm (MEASURED). "x belt" is that ratio. A carry-probe run fails the guard's clauses at a peak over
3 x belt or at a sink of its whole thickness.

## Results

- **E0 supports case (1) of audit A §5: the step is the freeze's cost.** On both tips the peak,
  1,498 to 1,553 candidates, comes at the one step the frozen heap thaws (56 of its 63 pieces on
  the lane, all 63 on main). Over a hundred piece proxies move in that step, and the steps on
  either side count 0 to 66 (MEASURED).
- **E2 refutes audit B's F2 ("(b) ends the rest bounce").** It supports A's reading that (b) mends
  a real defect but moves no kill line. With the gate gone, the board held at rest still bounces
  26 to 30 mm. K1 is delayed past the carry probe's window, not removed: 1.856 m/s (7.9 x belt) at
  10.5 s in one start. K2 stays, at up to 23.9 x belt (MEASURED).
- **E4, the deciding experiment: the runs support B's prediction in phase 1 only.** Under clauses
  (a) and (b), the board held by one end lies dead still once its first step is over: 0.000 m/s
  from tick 8, its end at 0.00 x belt. That refutes A's predicted bounce. Phases 2 and 3 refute B.
  On the bricks, the board is driven 71 to 74 mm into them in its first step and bounces at up to
  3.8 m/s. In the pivot its end reaches 1.4 to 10.8 x belt (MEASURED).
- **Phase 1b, the lightest board piece lying still under the belt's speed.**
  - Stock: by the speed the solver reports, no piece lies still. By position, the half board does
    (1.3 mm in 4 s), but its velocity reads 0.47 m/s (2.0 x belt) at the end of every step.
  - E4: the half board (3.30 m, 14.8 kg) lies still in all three starts. The quarter (1.65 m,
    7.4 kg) does in two; in the third, one kick reaches 0.263 m/s (1.1 x belt) at tick 37
    (MEASURED).

## E0. The one-step broad-phase peak

The landing folder's `bp_probe.rs` ran as it stands: three seeds per drive, 63 coarse pieces, all
frozen at the start (MEASURED). Every seed peaks at the same step with the same count.

| Tip | Drive | Peak candidates (tick) | Moved proxies (pieces', bodies) | Thawed that step | Three steps before | Contacts, step before to peak |
|---|---|---|---|---|---|---|
| lane | creep | 1,498 (139) | 112 (112, 56) | 56 | 48, 0, 52 | 3 to 393 |
| lane | straight | 1,550 (52) | 123 (112, 56) | 56 | 46, 46, 48 | 1 to 393 |
| main | creep | 1,502 (145) | 126 (126, 63) | 63 | 48, 0, 48 | 2 to 396 |
| main | straight | 1,553 (55) | 137 (126, 63) | 63 | 42, 42, 48 | 2 to 397 |

All MEASURED (`e0-broad-phase.txt`; raw runs in `e0-bp-*.jsonl`). It is case (1): the step a whole
island turns dynamic, its proxies moving at once. The other two cases do not fit:

- Case (2), all pairs, would put about 131 moved proxies against 17,030 candidates. Here 112 to
  137 proxies move, but they meet 1,500 leaves, a ninth of all pairs (DERIVED).
- Case (3), one large collider re-inserted, has nothing thawing. Here the island thaws.

Main's thaw falls inside the counted window; it is the peak on both drives. Each thawed body moves
two proxies; which two colliders, I did not trace. The landing report's 17,052 to 17,100 came from
the fine heap; this heap is the coarse bake's 63 pieces (READ `bp_probe.rs`).

## E2. The four-manifold gate removed, alone (`e2-match-gate.patch`)

**What the condition gates** (READ, the vendored `narrow_phase/system_param.rs`). Each step the
narrow phase rebuilds a pair's manifolds; contact recycling is off in the game
(`recycle_distance: 0.0`). It then runs the game's contact source and hook (solid ground: one
manifold per heightfield triangle). Only after that does it call the game's matcher,
`contact_match::match_pair`, and only if the pair holds four manifolds or fewer. The matcher copies
`warm_start_normal_impulse` and `warm_start_tangent_impulse` from the step before, to points with
the same feature ids. A pair over four manifolds copies nothing, so every point of it starts cold.
The count is taken after the hook. Contact reduction runs later and touches only pairs of two
marked non-static bodies, so a piece–ground pair keeps its count. Nothing else carries an impulse
from step to step. The patch deletes the count, and the matcher then runs on every pair.

**The board-across rest window**, as the board probe's phase 1: the run parked across house_1's
board, held by one end, 4 s, three starts. Full rows are in `board-summary.md` and
`board-travel.md`; every tick is in `board-ticks-*.txt`.

| Arm | Peak speed from tick 8 (m/s) | Peak end speed from tick 8 (x belt) | vy flips from tick 8 | Centre height range (mm) | Deepest sink (of thickness) | Ground points started warm |
|---|---|---|---|---|---|---|
| stock | 0.990 to 1.258 | 0.66 to 0.92 | 59 to 78 | 33.9 to 40.3 | 0.02 to 0.04 | 0.7 to 8.3 % |
| E2 | 0.847 to 0.982 | 0.27 to 0.33 | 77 to 79 | 26.3 to 30.4 | 0.23 to 0.25 | 29 to 35 % |

All MEASURED; the sink and warm columns cover the whole window. The board still bounces, and it
sinks deeper. Most of its points still start cold. Its ground manifolds change every tick (for
example 4/13, then 8/31, then 11/41 manifolds and points), and a point with no predecessor of the
same features has nothing to copy (READ).

**The 36-run carry probe** (`carry-36.md`, raw in `carry-*.jsonl`): stock fails 18 runs, E2 17
(MEASURED).

- **K1**, hall_1's lightest brick across, passes inside the 10 s window: 0.225 to 0.233 m/s, where
  stock reads 0.162 to 0.728. It has moved, not gone. In 16 s, the hand-off probe's runs
  (`handoff.md`) put E2's peak at 1.856 m/s (7.9 x belt) in one start, a rattle at ticks 331 to
  339 while the run bears it. The other two starts peak at 0.60 to 0.61 m/s (2.6 x belt) as the
  piece drops off the run's end. Stock reaches 1.34 to 1.48 m/s (5.7 to 6.3 x belt) at ticks 324
  to 328. E2's chunk travels 0.79 to 0.83 m in the window against stock's 0.92 to 0.95, so it
  reaches that place later. All MEASURED.
- **K2** stays and rises: house_1's board across reaches 2.64 to 5.63 m/s (11.2 to 23.9 x belt),
  hall_1's rafter across 2.41 to 3.25 m/s (MEASURED).
- **fir_1 across** falls from 1.12 to 8.83 m/s to 0.57 to 1.96 m/s. **The board on bricks** keeps
  its sink of 2.6 to 4.0 thicknesses (MEASURED).
- In the board probe's phase 2, E2 is bit-identical to stock, because the board's pairs never pass
  four manifolds there (MEASURED).

## E4. Clauses (a) and (b) together (`e2-match-gate.patch` plus `e4-clause-a.patch`)

### How "the law load" per support row is read

The arm is `src/track/contact/carried.rs` in the patch. Each step it runs after Avian prepares the
contact constraints and before the substeps. All of it is READ from the arm.

- **A piece's law load** is a sum over every touching pair of each run (a `SoftRun` collider; a
  run's layers admit loose pieces alone) and over each manifold that holds a law this step
  (`Laws::get(contact_id, manifold)`, set by the belts' settle before constraints are prepared).
  Each point contributes `stiffness x max(penetration + rest, 0)`. That is the law's spring at the
  step's start, damping left out, at the penetrations the narrow phase and the faces' hook left.
- **A touching group** is seeded by each piece with a law load and grown through touching pairs to
  other loose pieces (`DebrisPiece` bodies, through each one's colliders). It never passes through
  a body that is not a loose piece, so never through the tank. Groups form in entity order. The
  group's L_g is the sum of its pieces' law loads.
- **A support row** is a prepared contact constraint with no law, between two pieces of one group,
  or between a group's piece and fixed matter (no body, or a static one, such as a frozen piece).
  Rows against the hull or its stops keep Avian's values.
- **Each point of a support row** takes M = m_eff + L_g / |g|, where m_eff is the point's own
  effective mass as Avian prepared it. a₂ is read back from the row as `mass_scale /
  impulse_scale`, and q = M / m_eff. The row is then written with `mass_scale = q·a₂ / (1 + q·a₂)`
  and `impulse_scale = 1 / (1 + q·a₂)`, its bias unchanged.
- **No split between rows**, as audit B §2 states: a row at a board's free end takes the same L_g
  as a row under its held end.

What the write can change (READ, the vendored `contact/normal_part.rs` solve): a row's softness
acts only in the biased pass of a point that penetrates. A point still apart is a rigid
speculative row in every arm, and the relax pass is rigid in every arm.

### The three phases, three nudged starts each

Phase 1 is the run parked across the board, held by one end. Phase 2 is the run parked over the
board laid on two of house_1's lightest bricks, as the carry probe's case (c) lays them. Phase 3 is
the creeping pivot over the board held by one end. Phases 1 and 3 also ran on the stock lane tip.
Every row is in `board-summary.md`, positions are in `board-travel.md`, and every tick (vertical
speed, end speed against the belt, sink against thickness, ground manifolds, points and points
started warm) is in `board-ticks-stock.txt`, `-e2.txt` and `-e4.txt`.

| Phase | Arm | Peak speed (m/s) | Peak end speed (x belt) | Deepest sink (of thickness) | Ground points started warm |
|---|---|---|---|---|---|
| 1, from tick 8 | stock | 0.990 to 1.258 | 0.66 to 0.92 | 0.02 to 0.04 | 0.7 to 8.3 % |
| 1, from tick 8 | E4 | 0.000 | 0.00 | 0.01 | 65 to 79 % |
| 2, from tick 8 | stock | 0.885 to 1.325 | 0.84 to 1.22 | 2.42 to 2.60 | 99 % (board on brick) |
| 2, from tick 8 | E4 | 1.457 to 3.765 | 0.99 to 2.04 | 1.55 to 2.00 | 77 to 86 % (board on brick) |
| 3, pivot | stock | 2.703 to 2.969 | 3.5 to 3.7 | 0.68 to 0.73 | 2 to 3 % |
| 3, pivot | E4 | 2.422 to 5.598 | 1.4 to 10.8 | 0.41 to 2.62 | 47 to 55 % |

All MEASURED; the sink and warm columns cover the whole window. A predicted 28 kN on the end. The
measured law there is 23.5 to 23.7 kN from tick 8, and the end does not move.

- **Phase 1.** Under E4 the board settles within five ticks, and from tick 8 its centre moves
  0.0 mm. From tick 4 its ground pair holds the same 10 manifolds and 39 points every tick. It
  sinks 0.6 to 0.7 mm (MEASURED); B derived 0.11 mm.
- **Phase 2.** In the first step the press drives the 50 mm board 71 to 74 mm into the bricks:
  71.5 to 73.6 mm on stock, 71.1 to 73.5 mm under E4 (MEASURED). That step barely differs between
  the arms, as the READ above leads one to expect: the board lies 1 mm above the bricks, so its
  rows with them start apart, rigid in both arms. Under E4 the sink then recovers to 41 mm by tick
  26 (start -0.5). After that the board bounces inside the bricks at peaks of 1.5 to 3.8 m/s, on
  rows that are mostly warm (77 to 86 % of its points) and load-referenced, and its centre ranges
  143 to 300 mm (MEASURED). By audit A's own rule ("bouncing on warm, load-referenced rows ...
  transmission follows"), this phase points to transmission. The first-step drive-through precedes
  it in both arms.
- **Phase 3.** Under E4 the held end stays down: its height stays between 2.4 cm below and 1.0 cm
  above lying flat. The board's free length leaves the ground and meets it again: its ground
  manifolds swing between 1 and 17 from tick to tick (between 3 and 16 in start +0.5), and the
  centre's vertical speed reaches 2.4 to 5.6 m/s (MEASURED).

### Phase 1b: the board's pieces, parked as in phase 1

The pieces keep the board's section and material: the half at 3.30 m and 14.8 kg, the quarter at
1.65 m and 7.4 kg. Three starts each (MEASURED). Speeds, flips and moves are read from tick 8;
sink and warm points cover the whole window.

| Piece | Arm | Peak speed (m/s) | Peak end speed (x belt) | vy flips | Centre range (mm) | Largest centre move in a tick (mm) | Deepest sink (of thickness) | Ground points started warm |
|---|---|---|---|---|---|---|---|---|
| half | stock | 0.466 to 0.469 | 0.10 to 0.11 | 0 | 1.3 | 0.0 | 0.01 to 0.02 | 0 % |
| half | E4 | 0.000 to 0.005 | 0.00 | 0 | 0.0 to 0.1 | 0.0 to 0.1 | 0.00 to 0.01 | 73 to 79 % |
| quarter | stock | 0.262 to 0.295 | 0.64 to 1.95 | 3 to 7 | 16.4 to 24.5 | 9.4 to 10.4 | 0.69 to 0.98 | 16 to 40 % |
| quarter | E4 | 0.013 to 0.263 | 0.02 to 0.43 | 0 | 0.5 to 7.4 | 0.3 to 4.4 | 0.14 to 0.24 | 81 to 93 % |

- **The stock half board** reads -0.32 to -0.47 m/s vertically at the end of every step and does
  not move. That speed would carry it about 15 mm a tick, and its centre moves 0.0 mm a tick
  (MEASURED). So the next step's contact correction cancels the velocity: every one of its ground
  points starts cold, on 6 manifolds every tick.
- **The E4 quarter board** lies dead still between single-tick kicks. Its end drops at 0.10 m/s
  at tick 31 in starts +0.0 and +0.5, with no change in its ground manifolds, and again at tick 54
  in start +0.0. In start +0.5 it also jumps at 0.26 m/s at tick 37, as its ground manifolds go
  from 4 to 7 (MEASURED). I did not trace what sets tick 31 in two starts.

### The carry and hand-off probes under E4

These are the same binaries' runs, beside stock's and E2's (`carry-36.md`, `handoff.md`). E4 fails
14 of the 36 runs (MEASURED).

- **Masonry** under E4 passes in the 10 s window: 0.204 to 0.361 m/s, at most 1.5 x belt. In
  16 s, hall_1's brick across hops to 2.642 m/s (11.2 x belt) in one start and to 0.46 to
  0.47 m/s (2.0 x belt) in the other two (MEASURED).
- **The hop's place along the run** is the same in all three arms: z = -2.03 to -2.18 m in the
  hull's frame, 0.4 to 0.6 m before the run last bears the piece. In four of the seven hops, the
  law on the piece steps within a tick between a level and about half of it: 54 to 27 kN under E4
  and 59 to 28 kN in stock's +0.5 start. In the other three it holds at 23 to 30 kN (MEASURED). A
  step in load is what clause (c) addresses; E4 does not build (c).
- **Timber across** still fails all six runs. house_1's board reaches 2.42 to 5.60 m/s (stock
  2.70 to 2.97), and hall_1's rafter 1.59 to 4.74 m/s (stock 1.60 to 2.06) (MEASURED).
- **The board on bricks** fails all six runs at up to 17.8 m/s (75 x belt), and the run lets go of
  the board 1 to 9 times in each (MEASURED); stock and E2 never let go.
- **fir_1** along passes in all three starts; across fails in two (MEASURED).

## Observations the asks did not name

- **The spawn's first step.** Every probe lays its piece under a run that already presses where the
  piece lies, so the run's whole law (24 to 51 kN) arrives in one step. In every arm, E4 included,
  that step gives the whole board 1.25 to 1.29 m/s within its first three ticks (MEASURED). The
  carry probe's rest-window peak for the board across, 1.25 m/s, is that step. So the tables read
  the parked windows from tick 8 as well as whole.
- **The probes reproduce each other.** In every arm, the board probe's pivot reproduces the carry
  probe's house_1 board across to the digit, peaks and sinks. The hand-off probe's ticks 64 to 319
  reproduce its masonry peaks. Adding phase 1b left phases 1 to 3 bit-identical (MEASURED).

## Decisions taken

- E0 ran `bp_probe.rs` as it stands, on both tips, with its own three seeds per drive.
- I wrote the board probe for E2's rest window and E4's phases. It uses the carry probe's placement
  and float order, and reads each point's warm start between the narrow phase and the solver,
  before the solver overwrites it.
- I wrote the hand-off probe, the carry probe's masonry runs held 16 s instead of 10, once E2 moved
  K1's peak out of the window. It ran in all three arms.
- I placed clause (a) game-side, in `src/track/contact/`, not in `src/avian_ext/` where audit B
  names its seam, because it reads the runs, the laws and the loose pieces. The schedule refuses
  two unordered writers of the constraint graph, so the arm runs before `apply_laws` (and so before
  reaction_bound's reader). The rows they write are disjoint, so the order changes no result.
- Each parked window is also read from tick 8 on, beside the whole window, because of the spawn
  step above.
- Phase 1b ran in full, both pieces in both arms; it did not need cutting to the half board. The
  carry and hand-off probes also ran under E4, on the same binary.
- E1 and E3 were dropped and never run.
- The per-tick JSONL runs (0.7 to 1.3 MB each) are left out; their tables are here. The carry and
  broad-phase runs are kept raw.

## How to re-run

1. Start on `a093c5423`'s tree. Copy `carry_probe.rs` and `bp_probe.rs` from
   `track-slice-2-landing-2026-12-11/`, and this folder's `board_probe.rs` and `handoff_probe.rs`,
   into `src/headless_test/track_scorecard/`. Then `git apply` this folder's `wire-probes.patch`.
2. For E2, `git apply e2-match-gate.patch`. For E4, apply `e4-clause-a.patch` on top of E2.
3. Build with `scripts/serial-cargo test --lib --features dev_ui,bitprobe --no-run`. Each build
   took 1 to 3.5 min here.
4. Run the printed test binary with `OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden
   OVERMATCH_MUTE=1`, the filter `board_probe::board_probe`, `carry_probe::carry_probe`,
   `handoff_probe::handoff_probe` or `bp_probe`, and `--ignored --nocapture`. The runs took 11 to
   49 s. Keep the lines tagged `BOARD`, `CARRY`, `HANDOFF` or `BPPEAK`, without the tag.
5. Read them with this folder's readers:
   - `board_table.py summary <label> <file>`, or `board_table.py ticks <label> <file> <phase>`;
   - `travel_table.py <label> <file>`;
   - `carry_compare.py <label>=<file> ...`;
   - `handoff_table.py summary <label> <file>`, and `handoff_peaks.py <label>=<file> ...`;
   - `bp_table.py <label> <file>`.
6. For E0 on main: on main's tip, copy `bp_probe.rs` alone and `git apply wire-bp-main.patch`.
