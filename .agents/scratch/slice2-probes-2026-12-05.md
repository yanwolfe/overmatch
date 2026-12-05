# Slice 2 probes: the join on heaps, and admission against island growth (2026-12-05)

Subject: the game's track model, how a tank's belts bear on ground, standing construction and loose
building pieces. Game state only (hulls, belts, loose brick pieces, standing construction, ground).
Two probes asked by the track contact build design before its slice 2 is briefed: risk 2 (probe A)
and risk 3 (probe B). Counts only; no tick time is read or reported.

Short names. DESIGN = `.agents/scratch/track-contact-build-design-2026-12-04.md`. E3 =
`.agents/scratch/e3-held-or-working-2026-12-04.md`. REVIEW-354 =
`.agents/scratch/belt-one-displacement-review-2026-12-04.md`. The folder =
`.agents/scratch/slice2-probes-2026-12-05/`. Numbers are MEASURED (on this lane's nine drives
unless a source is named), DERIVED (inputs named) or READ (from a named document, not rechecked).
In the tables every figure is MEASURED unless its column says DERIVED, and every ratio (×) is
DERIVED from the table's own columns.

## The answers

**Probe A: the join and the trial's addition differ by tenths of a percent of the weight.** Over
the stretch where main's hall tank is held, the per-station bound on the difference is 0.05–0.16 %
of the tank's weight on average, 0.35–1.35 % at the 95th percentile tick and 2.9–5.3 % at the worst
tick, on three trajectories (DERIVED from MEASURED loads, bound below). It is small because standing
construction under the belts carries 0.06–0.19 % of the weight there while the runs carry 38–41 % on
loose pieces, 0.17–0.22 % of it through lateral normals (MEASURED).

**Probe B: no, admission does not remove the island growth.** Dropping run pairs that bear nothing
brings the house tank's run constraints back to main's level (14.6–15.4 a step against main's
11.5–17.7 and the trial's 27.2–28.2, MEASURED). But its island stays at ×0.95, ×2.09 and ×3.13 of
main's against the trial's ×1.60, ×2.16 and ×2.90 (DERIVED). The island grows because the reaching
runs bear on more pieces with more load, and with how much of the house comes down; the inert pairs
are not its main cause.

## What it means for slice 2 (DESIGN section 6.2)

Nothing in 6.2 is dropped or rebuilt. What changes is what slice 2 expects: 6.2's "Results that
move" gains the measured stake, and section 8's slice-2 row, its third known line and risk 3 in
section 12 are rewritten.

- **First commit, the 48-start probe: keep.** These probes neither replace nor inform it.
- **`contact::join`, `SolvedClaim`, `settle` taking claims: keep.** Against the trial's addition the
  join moves heap results by tenths of a percent of the weight on average, but the double count it
  removes is real in play: up to 5.3 % of the weight at the worst tick (DERIVED, probe A). It is the
  law DESIGN 3.4 states, and REVIEW-354's row (d) is the case it fixes.
- **`contact::admit`, `CollisionMargin`, the hook's take-back and the `false` return: keep.**
  Admission does what DESIGN 3.4 says. Under the trial, 45–50 % of the house tank's touching run
  pairs bear nothing; the admit arm drops all of them, and the run constraints fall from 27–28 to
  15 a step (MEASURED). The margin's own cost stays: the house tank's run pairs queried each step
  are ×1.50–1.73 of main's under the trial and ×0.96–2.15 with admission (DERIVED), as section 8
  already expects ("narrow phase up near tanks on heaps").
- **"Results that move": keep, and add the measured stake.** (a) The join and the trial differ by
  at most 0.05–0.16 % of the weight on average on heaps; no drive will tell them apart. So the owner's hall
  junction drive judges the reach (the runs bearing on loose pieces), not the join; the 6.2 sentence
  "the junction result is an observation" stands. (b) "A tank on a heap rides on its belts" has a
  reference in these runs: the trial's tank, over main's held stretch, rests 38–41 % of its weight
  vertically on runs on pieces, 50–55 % on terrain, 5.9–7.5 % on bump stops and −1.6 to +1.8 % on
  its belly; main's tank at the same times rests 69–85 % on its belly (MEASURED). A reference, never
  a target. (c) "Frozen piles thaw a little earlier near a moving tank" is not seen in these counts:
  frozen islands woken by reach number 4,214–7,524 a run on main, 3,939–5,020 on the trial and
  2,946–6,083 with admission (MEASURED). The count also follows how many piles are frozen, so it
  neither confirms nor rules the sentence out; keep it as written.
- **Tests: keep all four.** The first ("a station bears its law once whatever lies under it") is the
  only guard of an error that no drive shows: the mutant, shares added, differs from the law by
  at most 0.05–0.16 % of the weight on average on these heaps.
- **Section 8, slice 2's row: change.** "Solver and islands near main's, not the trial's" holds for
  the tank's run constraints and fails for islands. Write instead: run constraints near main's;
  a tank on a heap keeps more of the heap awake than on main, about as the trial did (the house
  tank ×0.95–3.13 of main's on three trajectories). Slice 2's report counts, per tank on a heap,
  the island, the pieces touching the tank and the chunks fallen beside it, since the island
  follows them. The hosted step time prices it after the push.
- **Section 8's third "known" line and risk 3 in section 12: change.** E3's island growth was put
  down to "margin contacts that bore nothing". Probe B does not support that as the main cause: the
  growth is the reach's. Risk 3 becomes the cost of the reach itself, priced after the push, not a
  cost admission removes.

## Builds, arms and drives

| Arm | Build | What it is |
|---|---|---|
| M | E3's build (READ, E3: main `4cdbe6a65`, the hold instrument and reach arm, E3's census split; dev profile, `--features dev_ui,bitprobe`) plus this lane's instrument | main's track model |
| R | the same binary, `HOLDARM=reach=1` | the belt-reach trial: runs carry a `CollisionMargin` of the largest free travel, 0.17256 m (MEASURED, server log), and bear from the droop envelope |
| Ra | the same binary, `HOLDARM=reach=1,admit=1` | R, and the collision hook clears every manifold of a run pair with no bearing point, so it returns `false`: no constraint, no island link |

Source paths below are the measured build's. Since slice 1 landed, main holds `soft_run.rs` and
`stop_contacts.rs` under `src/track/contact/`. The probes ran on the trial's build as briefed, before
slice 1.

- **The admit arm (an instrument, never a fix).** In the world collision hook
  (`src/track/stop_contacts.rs`), for a pair with a run collider, a point bears when its depth from
  the droop envelope is above zero, as DESIGN 3.4's `admit` defines it: on a ground-facing rim face,
  penetration less the margin plus the trial's free travel at that point; on any other face,
  penetration less the margin; with no arm, penetration. The hook counts bearing and non-bearing
  pairs per tank in every arm and, under the admit arm only, drops the non-bearing ones.
- **The rest of the instrument reads only.** The hold trace adds, per side of each tank, the sampled
  support's load on standing construction and the runs' normal force on loose pieces, both binned by
  station (run perimeter / 48 = 0.268 m, MEASURED from the run's shape), and per tank its run pairs:
  pairs, asleep, queried this step, touching, and the hook's counts. A `QUERIED` flag in the vendored
  narrow phase marks a pair whose geometry query ran this step. The instrument sits in the commit
  before this report (`4cca3f7cb`) and never merges.
- **The instrument changes nothing it reads.** M and R reproduce E3's six runs to the digit: hall
  tank held 81.0, 139.0 and 316.4 s on M; legs 3, 39 and 24 on M and 52, 55 and 53 on R; house
  islands 95.5, 172.0, 64.4 (M) and 206.4, 275.6, 186.7 (R); tank islands and mean awake equal;
  driven distance within 0.1 m (MEASURED against E3's `readings.json`).
- **The drives.** E3's workload (`scripts/aws/drive/e3-junction-shuttle.json`) with `observe_s` 720,
  read over 600 s of simulated time after the hall tank's first command. Local, hidden, silent, one
  at a time after `gate.sh` found no game process and normal memory pressure (`run.sh`, `batch.sh`).
  Trajectories: the literal run and E3's two nudges, piece–piece friction × 1.0001 (`pp`) and
  piece–ground friction × 1.0001 (`pg`). All nine covered the 600 s.
- **Readings** as E3 defines them: held (ground speed under 0.2 m/s while the drive commands
  motion, 3 s or more), away (more than 30 m from the drive's origin), working (neither); island (the
  awake pieces in the tank's own island). A recorder tick k sits at (k − 1)·dt − 4 s on the drive's
  clock (E3's alignment).

## Probe A: the join against the trial's addition

**What is read.** Arm R's hall tank over the time spans where arm M's hall tank is held on the same
trajectory (81.0, 139.0 and 316.4 s, MEASURED). R's tank is never held there; at those times it is
working the heap at 2.2–2.3 m/s mean (MEASURED). Per side and per station: the sampled support's
load on standing construction (D) and the runs' normal force on loose pieces (L).

**The bound (DERIVED).** Spring terms of one linear law per metre of belt, dampers following the
springs. Both laws are the running gear's one calibrated law, the sampled support's own (READ,
`src/track/soft_run.rs` module doc; DESIGN 3.4):
- The trial's dead band reads the terrain under the belt, not standing construction, so a piece on a
  stub is borne by both laws: the sampled support bears the stub by its depth g, and the run bears
  the piece by its depth d.
- The join bears max(g, d) once over the footprint.
- Where both lie, the trial exceeds the join by the integral of min(g, d) over their overlap. That
  is at least zero and at most both D and L. So per station the difference lies in
  [0, min(D, L)], and reaches the top when the piece covers the stub's whole footprint.

The tables give min(D, L) summed over stations and sides, on the worse of two grid offsets
(aligned, and shifted half a station), as a share of the tank's weight (559.2 kN, MEASURED from the
trace's mass). Two-station bins, a coarser bound, give 0.10, 0.18 and 0.06 % on average and peaks
of 2.9, 4.1 and 5.8 % (DERIVED). The per-side bound, the lesser of the two summed per side, is the
coarsest; it equals the standing share, because L is 200–640 times D (DERIVED).

### Per trajectory, % of the hall tank's weight

| Trajectory | M held (s) | Standing load, left / right | Runs on loose pieces, left / right | of it lateral | Join vs addition, per station (DERIVED): mean (p95, max) | Per side (DERIVED): mean | Trace rows with standing / with a station holding both / with loose |
|---|---|---|---|---|---|---|---|
| literal | 81.0 | 0.10 (0.10 / 0.00) | 38.9 (20.0 / 18.9) | 0.22 | 0.10 (0.50, 2.9) | 0.10 | 344 / 331 / 2138 of 2590 |
| `pp` | 139.0 | 0.19 (0.06 / 0.13) | 41.0 (20.0 / 21.0) | 0.17 | 0.16 (1.35, 4.0) | 0.19 | 790 / 720 / 3477 of 4448 |
| `pg` | 316.4 | 0.06 (0.04 / 0.03) | 38.3 (20.7 / 17.7) | 0.21 | 0.05 (0.35, 5.3) | 0.06 | 1471 / 1383 / 8994 of 10126 |

### Context

| Trajectory | R, whole 600 s: standing | R, whole: join vs addition (DERIVED), mean (p95, max) | M over its own holds: standing | M over its own holds: runs on loose pieces | R over M's holds, world-vertical: standing / runs on pieces / terrain / stops / belly |
|---|---|---|---|---|---|
| literal | 0.31 | 0.27 (2.59, 4.4) | 0.00 | 15.1 | 0.08 / 38.6 / 55.4 / 5.9 / −1.6 |
| `pp` | 0.11 | 0.09 (0.60, 4.0) | 0.08 | 14.6 | 0.17 / 40.8 / 49.9 / 6.8 / 1.8 |
| `pg` | 0.08 | 0.06 (0.47, 5.3) | 0.10 | 13.8 | 0.05 / 38.1 / 53.1 / 7.5 / 0.7 |

**Spread.** Mean bound 0.05–0.16 % over M's holds and 0.06–0.27 % over R's whole run; worst tick
2.9–5.3 % (DERIVED). The standing share is 0.06–0.31 % on R and 0.00–0.10 % on M at its own holds
(MEASURED). In 91–96 % of the trace rows with any standing load, some station bears both standing
construction and a loose piece (DERIVED: 331/344, 720/790, 1383/1471): the stub under a piece is the
usual case, but the stubs carry little.

**Answer.** Where standing stubs lie under pieces the join would differ from the trial's addition by
at most a few tenths of a percent of the weight on average, a few percent at the worst tick. The
lateral share agrees with E3's step A (0.1–0.2 %, READ): REVIEW-354's sides question meets a few
tenths of a percent here too.

## Probe B: does admission remove the island growth?

### Islands and the hall tank's state (means over 600 s)

| Trajectory, arm | Hall: working / held before away / away (s) | Hall island (while working) | House island | House island against M | Chunks fallen, house / hall | Tank islands | All awake |
|---|---|---|---|---|---|---|---|
| literal, M | 39 / 81 / 480 | 72 (205) | 95 | ×1.00 | 460 / 491 | 168 | 210 |
| literal, R | 600 / 0 / 0 | 280 (280) | 206 | ×2.16 | 508 / 608 | 489 | 715 |
| literal, Ra | 600 / 0 / 0 | 238 (238) | 199 | ×2.09 | 558 / 537 | 441 | 633 |
| `pp`, M | 461 / 139 / 0 | 218 (203) | 172 | ×1.00 | 520 / 596 | 393 | 549 |
| `pp`, R | 600 / 0 / 0 | 235 (235) | 276 | ×1.60 | 696 / 524 | 514 | 676 |
| `pp`, Ra | 84 / 4 / 512 | 58 (360) | 164 | ×0.95 | 486 / 737 | 224 | 308 |
| `pg`, M | 284 / 316 / 0 | 334 (402) | 64 | ×1.00 | 403 / 724 | 402 | 520 |
| `pg`, R | 597 / 3 / 0 | 321 (321) | 187 | ×2.90 | 476 / 642 | 511 | 627 |
| `pg`, Ra | 580 / 20 / 0 | 391 (395) | 202 | ×3.13 | 692 / 682 | 597 | 794 |

The house tank is the clean comparison: it works its shuttle for all 600 s in all nine runs. The
hall tank's state differs by arm, and with it the world's counts.

### The house tank's run pairs (mean per step over 600 s)

| Trajectory, arm | Run pairs (bounds overlap) | Queried | Touching (constraints) | Hook: bearing / non-bearing | Pieces touching the tank | Runs' normal force on pieces (% weight) |
|---|---|---|---|---|---|---|
| literal, M | 79.6 | 73.7 | 12.5 | 9.5 / 3.0 | 23.4 | 14.8 |
| literal, R | 112.9 | 112.9 | 28.1 | 15.3 / 12.8 | 32.0 | 24.6 |
| literal, Ra | 114.7 | 114.7 | 15.4 | 15.4 / 14.4 | 32.0 | 23.7 |
| `pp`, M | 104.2 | 96.0 | 17.7 | 13.5 / 4.3 | 27.6 | 16.5 |
| `pp`, R | 143.7 | 143.7 | 27.2 | 13.8 / 13.4 | 37.1 | 21.2 |
| `pp`, Ra | 92.4 | 92.4 | 14.6 | 14.6 / 13.9 | 24.5 | 22.7 |
| `pg`, M | 67.4 | 62.3 | 11.5 | 8.6 / 2.9 | 19.3 | 12.5 |
| `pg`, R | 107.8 | 107.7 | 28.2 | 14.0 / 14.2 | 46.1 | 21.0 |
| `pg`, Ra | 134.3 | 134.3 | 15.2 | 15.2 / 14.3 | 29.0 | 25.9 |

Under Ra the hook's non-bearing pairs are counted before it drops them; touching equals bearing.

### The hall tank's run pairs while working (mean per step)

| Trajectory, arm | Working (s) | Run pairs | Queried | Touching | Hook: bearing / non-bearing | Island |
|---|---|---|---|---|---|---|
| literal, M | 39 | 70.6 | 61.7 | 13.0 | 10.4 / 2.6 | 205 |
| literal, R | 600 | 81.6 | 81.6 | 19.5 | 13.6 / 5.9 | 280 |
| literal, Ra | 600 | 71.1 | 71.0 | 13.4 | 13.4 / 6.2 | 238 |
| `pp`, M | 461 | 62.8 | 56.5 | 11.2 | 9.6 / 1.6 | 203 |
| `pp`, R | 600 | 63.9 | 63.8 | 17.0 | 9.9 / 7.1 | 235 |
| `pp`, Ra | 84 | 121.4 | 121.1 | 19.4 | 19.4 / 12.6 | 360 |
| `pg`, M | 284 | 73.2 | 61.8 | 14.9 | 12.7 / 2.2 | 402 |
| `pg`, R | 597 | 64.9 | 64.8 | 18.0 | 11.5 / 6.5 | 321 |
| `pg`, Ra | 580 | 100.6 | 100.4 | 15.3 | 15.3 / 7.7 | 395 |

### The house tank's island by 100 s (island mean / house chunks fallen at the bin's end)

| Trajectory, arm | 0–100 | 100–200 | 200–300 | 300–400 | 400–500 | 500–600 |
|---|---|---|---|---|---|---|
| literal, M | 123 / 458 | 108 / 459 | 97 / 459 | 86 / 460 | 82 / 460 | 77 / 460 |
| literal, R | 199 / 477 | 193 / 500 | 228 / 503 | 199 / 503 | 222 / 506 | 197 / 508 |
| literal, Ra | 159 / 486 | 188 / 517 | 204 / 528 | 219 / 528 | 211 / 531 | 215 / 558 |
| `pp`, M | 160 / 477 | 175 / 485 | 180 / 511 | 177 / 518 | 172 / 519 | 168 / 520 |
| `pp`, R | 221 / 676 | 300 / 696 | 248 / 696 | 300 / 696 | 266 / 696 | 318 / 696 |
| `pp`, Ra | 154 / 479 | 183 / 485 | 160 / 485 | 169 / 485 | 147 / 485 | 168 / 486 |
| `pg`, M | 80 / 398 | 70 / 401 | 60 / 402 | 55 / 402 | 56 / 402 | 65 / 403 |
| `pg`, R | 175 / 460 | 185 / 464 | 199 / 466 | 171 / 475 | 193 / 476 | 197 / 476 |
| `pg`, Ra | 153 / 494 | 186 / 691 | 236 / 691 | 201 / 691 | 220 / 691 | 214 / 692 |

### The world (mean per step over 600 s; thaws and reach queries summed over the run)

| Trajectory, arm | Broad-phase candidates | Pairs | Queried | Touching | Constraints | Stationary queries | Pieces thawed | Frozen islands thawed by reach | Reach queries |
|---|---|---|---|---|---|---|---|---|---|
| literal, M | 1,391 | 2,859 | 1,932 | 605 | 753 | 10.7 | 21,883 | 6,492 | 4,080,182 |
| literal, R | 2,062 | 10,745 | 8,124 | 2,330 | 3,100 | 13.0 | 18,079 | 3,973 | 13,763,740 |
| literal, Ra | 2,044 | 8,677 | 6,422 | 2,073 | 2,715 | 14.6 | 23,011 | 3,785 | 12,201,395 |
| `pp`, M | 1,775 | 8,167 | 5,987 | 1,809 | 2,285 | 16.1 | 19,614 | 4,214 | 10,585,274 |
| `pp`, R | 2,096 | 9,050 | 6,804 | 2,219 | 2,815 | 17.3 | 30,883 | 5,020 | 13,044,317 |
| `pp`, Ra | 1,300 | 4,623 | 3,198 | 991 | 1,228 | 11.0 | 14,700 | 2,946 | 5,941,047 |
| `pg`, M | 1,390 | 7,871 | 5,873 | 1,728 | 2,177 | 14.2 | 26,190 | 7,524 | 10,040,156 |
| `pg`, R | 2,018 | 9,269 | 6,648 | 2,038 | 2,744 | 12.9 | 15,156 | 3,939 | 12,076,948 |
| `pg`, Ra | 2,409 | 11,996 | 9,169 | 2,549 | 3,291 | 19.9 | 26,859 | 6,083 | 15,293,602 |

Pairs, touching, constraints, stationary queries, thaws and reach queries are the engine's and the
freeze's own counters (server log); "Queried" is the instrument's flag over the world's awake pairs.
World counts follow how many pieces are awake, which follows the hall tank's state (Ra `pp`'s hall
tank leaves the heap at 88 s; What looked wrong). Read the house tank's rows for the arms.

**Spread (house tank).**
- Run constraints: M 11.5–17.7, R 27.2–28.2, Ra 14.6–15.4 a step (MEASURED). Admission removes the
  trial's extra constraints on all three trajectories.
- Queried run pairs: R ×1.50–1.73 of M, Ra ×0.96–2.15 (DERIVED). Under the margin every pair whose
  bounds overlap is queried (queried over pairs 1.00 against M's 0.92–0.93, DERIVED): admission acts
  after the query and removes none.
- Island: R ×1.60–2.90 of M, Ra ×0.95–3.13 (DERIVED). Ra is below R on two trajectories and above
  it on one.
- What the runs bear on: pieces touching the tank M 19.3–27.6, R 32.0–46.1, Ra 24.5–32.0; the runs'
  normal force on pieces M 12.5–16.5 % of the weight, R 21.0–24.6 %, Ra 22.7–25.9 % (MEASURED).
- The house's collapse differs by arm: chunks fallen M 403–520, R 476–696, Ra 486–692 (MEASURED).
- The hall tank while working: island R ×0.80–1.37 of M's working island, Ra ×0.98–1.77
  (DERIVED); its run constraints M 11.2–14.9, R 17.0–19.5, Ra 13.4–19.4 (MEASURED).

**Answer.** No, not as a rule. Admission removes the inert pairs' constraints and island links, and
the house tank's run constraints return to main's range on all three trajectories. Its island
returns to main's on one trajectory (`pp`, ×0.95, where the house's collapse also matches main's:
486 against 520 chunks) and stays at ×2.09 and ×3.13 on the other two. Why (DERIVED from the
counts above): a tank's island is the heap it touches. One bearing pair links the tank to a whole
heap, so dropping the 14 a step that bear nothing leaves the link through the 15 that bear. Under
the reach the runs bear on more pieces than on main (R ×1.34–2.39, Ra ×0.89–1.50) with more load
(R ×1.28–1.68, Ra ×1.38–2.07), and the house comes down further: on all three trajectories under
the trial and on two with admission (DERIVED). In the first 100 s of the literal run, before the
collapses diverge (458, 477 and 486 chunks), the island reads M 123, R 199, Ra 159: there admission
takes off about half the trial's excess (DERIVED). Three trajectories cannot separate the reach's
share from the collapse's.

## What looked wrong

- **Ra `pp`: the hall tank drives away.** It is turned about 45° further on the heap between 65 and
  80 s (yaw −63° to −108°, MEASURED), reverses out from 81 s, is past 30 m from 88 s and stands
  about 390 m from its start, with reverse commanded, from 257 s to the end (MEASURED). This is the
  drive script's blind spot that E3 named (its item 1; issue #408): a tank turned on the heap reverses
  away for good. Its 343 s held while away are excluded from "held before away" (the table) but
  counted in `held_s` (the folder's readings). The hall's falls on that run (737) are the highest of
  the nine, and its world counts are, with main's literal run (whose hall tank also leaves), the
  lowest; neither is a read of admission.
- **Main's held tank rests on its belly.** M's hall tank over its own holds bears 69–85 % of its
  weight on the hull's underside on pieces (MEASURED), as E3 found. That is DESIGN 6.2's absurd end
  ("carried mostly by its underside"), on main, not on any reaching arm.

## Not done, and unknowns

- **No tick time.** As briefed: counts only. The island growth is priced by the hosted step time
  after slice 2's push.
- **The reach's and the collapse's shares of the island growth are not separated.** Three
  trajectories, with the house's collapse moving under each arm, cannot do it. A probe that could: the
  house tank on a pre-collapsed, fixed heap (the same chunks down in every arm), on three nudges.
  Not run; it needs a fixture that does not exist.
- **Probe A reads R's tank at M's held times, not at M's held spot.** R's tank is never held, so
  "where main is held" is a time window; R's tank works the heap then. The whole-run reading and M's
  own holds give the same picture (standing 0.00–0.31 % of the weight on average).
- **The bound is a spring-term bound.** The sampled law's engage ramp and closing-speed damper, and
  the run's reading of one depth for a whole link, are outside it; it holds as far as both laws
  read the same depth across the shoe. Not checked tick by tick.
- **Hosted not run.** Not asked; the local trajectories are the briefed ruler.
- **Frozen-pile thaws near a moving tank** are not resolved by these counts (see the slice 2 list).

## Files

In `.agents/scratch/slice2-probes-2026-12-05/`:
- `gate.sh`, `run.sh`, `batch.sh`: the wait, one drive, the nine drives.
- `extract.py`: one drive's compact per-step readings from its trace and server log.
- `probes.py`: probes A and B, and the check against E3's readings.
- `tables.py`: this report's tables from `readings.json`.
- `readings.json`: every figure above (`A`, `B`, `check`).

The nine traces and server logs are not kept (each over 1 MB); the instrument commit and
`batch.sh` rebuild them.
