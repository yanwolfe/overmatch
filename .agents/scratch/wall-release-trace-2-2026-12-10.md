# Buried cells bounded, no take-back in a relax pass: the wall release, second round (2026-12-10)

Subject: the game's environment destruction model, game state only; a measurement lane, nothing fixed
or tuned. Follows `wall-release-trace-2026-12-10.md`; the instrument (cb4ebbfa4: its, plus what-ifs
(e), (f), (g), a 1.1 s window, an audit of released bodies) leaves in the lane's last commit. The seed
tank (fixture) rams house_0026 (0.5 m bake, 32 Hz) from the wall-release probe's end-0/1/2 and
face-0/1/2 starts, one run each an arm; a what-if acts from the start, so later pieces meet other
histories. V, e-speed, 2V and untouched (no hull contact in a piece's first step) are that probe's; a
path is a piece's final direction. Readings: `wall-release-trace-2-2026-12-10/` (`run_batch.sh
runs.txt`, then `read_all.sh`). All MEASURED unless labelled.

## Answer

(g) removes both of the first round's launches: end-on nothing passes 2V; face-on five late pieces do,
pushed by pieces, at most 6.11 m/s and 1.47 × 2V (stock 18.68 and 14.00 m/s). Alone, (f) moves the
face-on take-back to the next biased pass, where the sill block still reaches 2V (7.70 m/s), and keeps
the end-on lever; (e) removes the lever, but the sill launch grows (18.93 m/s, 2.50 ×). Under (e) and
(g) freed buried matter is born up to 0.59 m inside the terrain, which holds it or pushes it out.

## Decisions

- (e): `bounded::cell` gives a buried chunk a cell, pressed, priced and freed like any other; buried
  matter behind a pressed cell still ends a walk; a leaving piece sheds its chunks' burial
  (`bounded::depart`). Built first without that, its pieces kept their burial (`Live::group` shares
  the structure, READ) and left no body: in those 12 (e) and (g) starts 24 to 62 cells the bound freed
  by 1 s were never held by a piece in the probe's 5 s, 0 in every start reported here; audited at
  end-2 (e), each such body is retired (`RetirePiece`) in the tick that spawned it, before any physics
  step, why not traced (`vanish.txt`). A buried chunk the bound frees must leave its burial behind.
- (f): in a relax pass the limiter keeps at least min(found, held) at a point: it may refuse an
  increase, never take back; the next biased pass cuts what the work overspent.
- All on every body and cell from the run's start; 32 Hz only. Stock and (f) ran before the audit
  and the unburial; a stock repeat on cb4ebbfa4 matches every decimal of probe and trace
  (`same.txt`). A take-back is the limiter's own cut, min(found, held) − kept; the first round's
  held − kept added the solver's own falls (its face-on 1250 N·s stands: 1249 here).

## 1. Against stock (`table.txt`; each cell starts 0, 1, 2)

| arm, pose | first block, m/s (× 2V) | fastest untouched, m/s (× 2V) | over 2V: pieces (highest ×) | hull m/s at +0.25 s; +1 s | cells freed by 1 s (buried) |
|---|---|---|---|---|---|
| stock end | 16.95 (1.36), 7.15 (0.57), 18.68 (1.46) | 6.15 (0.68), 5.41 (0.66), 5.90 (0.93) | 1 (1.36), 0, 1 (1.46) | 4.11, 3.99, 2.86; 1.91, 3.01, 1.87 | 109, 52, 96 |
| (e) end | 10.60 (0.85), 7.15 (0.57), 7.56 (0.59) | 6.78 (0.87), 7.58 (0.75), 11.38 (1.19) | 0, 0, 2 (1.19) | 3.38, 4.34, 4.50; 2.02, 3.30, 3.27 | 131 (15), 101 (12), 94 (10) |
| (f) end | 16.95 (1.36), 7.15 (0.57), 18.43 (1.44) | 4.68 (0.52), 4.82 (0.62), 5.94 (0.94) | 1 (1.36), 0, 1 (1.44) | 4.13, 4.04, 2.73; 2.30, 2.34, 1.13 | 113, 66, 102 |
| (g) end | 9.69 (0.78), 7.15 (0.57), 7.56 (0.59) | 3.24 (0.83), 5.09 (0.63), 6.44 (0.69) | 0, 0, 0 | 3.79, 3.65, 4.07; 2.24, 3.43, 3.00 | 105 (12), 78 (11), 134 (12) |
| stock face | 8.42 (0.65), 7.06 (0.54), 5.08 (0.39) | 14.00 (1.86), 9.58 (1.17), 4.63 (0.94) | 3 (1.86), 1 (1.17), 0 | 1.23, 1.91, 1.67; 2.15, 1.86, 2.16 | 84, 92, 55 |
| (e) face | 7.92 (0.61), 9.66 (0.74), 5.19 (0.40) | 18.93 (2.50), 4.95 (2.73), 17.29 (2.13) | 2 (2.50), 6 (7.98), 2 (2.13) | 2.60, 0.28, 2.01; 2.07, 0.93, 1.89 | 135 (20), 101 (12), 103 (17) |
| (f) face | 8.42 (0.65), 7.06 (0.54), 5.46 (0.42) | 7.70 (1.03), 5.77 (0.71), 7.82 (1.01) | 3 (1.20), 2 (1.17), 1 (1.01) | 1.21, 1.84, 1.47; 2.20, 1.91, 1.99 | 82, 100, 56 |
| (g) face | 7.92 (0.61), 7.00 (0.54), 5.75 (0.44) | 6.29 (0.92), 6.51 (0.93), 6.93 (0.94) | 1 (1.12), 0, 4 (1.47) | 2.41, 2.33, 1.48; 2.33, 1.59, 1.96 | 168 (26), 130 (23), 157 (25) |

Over six starts (DERIVED): cells freed by 1 s average 81.3 in stock, 110.8 (e), 86.5 (f), 128.7 (g);
pieces over 2V number 6, 12, 8 and 5, in 4, 4, 5 and 2 starts. At face-1 (e) the hull stalls (§3).

## 2. Through which contact and pass (`over.txt`, `first.txt`, `sill.txt`)

Each from the piece's first step, its gain along its path by contact group and by pass.
- Stock, as in the first round: end-on the hull's push (+77.9, +76.2 m/s) turns the first block about
  rigid buried cells 83 and 92 (−38.1, −53.4); face-on the 118 kg sill block (chunk 3) leaves at
  14.00 and 9.58 m/s as the limiter takes back 1249 and 476 N·s on sill cell 11 in a relax pass.
- (f): the same lever. The sill lets go a pass later (1435, 782 N·s on cell 11, substep 5's biased
  pass): 7.70, 5.75, 7.82 m/s (1.03, 0.70, 1.01 ×); pieces push the rest over 2V (3.25 to 5.16 m/s).
- (e): no rigid cell. End-2's first block presses the pier itself (10,418 N·s taken back on cells 83 to
  86 and 88, substep 4's biased pass), 7.56 m/s; over 2V there a piece pushes a 58 kg one (11.38 m/s),
  the hull a 74 kg one (9.72), both mostly in warm starts. Face-on 1684 and 1445 N·s are taken back on
  cell 11 in substep 4's relax pass, the presser giving +46.7 and +45.9 m/s (stock +34.7).
- (g): no rigid cell, no relax take-back. The sill block leaves in a 799 kg piece with five buried
  chunks (8, 9, 107 to 109), 5.70 to 6.93 m/s, at most 0.94 ×. Of the five over 2V (+0.156 to +0.625 s,
  V 1.84 to 2.41), pieces push four in warm starts and biased passes; the fifth, 251 kg with two
  buried chunks, gains most from the terrain (+2.6 m/s, substep 1's biased pass).

## 3. Freed buried matter is born in the ground (`hold.txt`, `sill.txt`)

Under (e) and (g), 13 to 45 pieces holding a buried chunk are born by 1 s a start (splits included),
up to 0.55 to 0.59 m into the terrain, which no budget bounds. In 11 of 12 starts the hull's largest
one-step impulse on one comes at +0.062 or +0.094 s: 25 to 200 kN·s on a 2.0 to 5.5 t piece 0.49 to
0.53 m in, the hull losing 0.5 to 3.1 m/s that step. There the terrain gives −35.9 to +22.2 m/s along
the piece's path. At face-1 (e) it holds (hull +76.3, terrain −35.9, cells −40.0): the 2447 kg piece
leaves at 0.47 m/s, and the hull, 5.66 to 2.57 m/s, stalls among the pieces ahead (0.28 at +0.25 s):
face-1's six over 2V are slow (1.29 to 4.95 m/s). At end-1 (g) it pushes out (+22.2, 3.81 m/s). (g)'s
sill piece, 0.585 m in, takes its largest gain from it (+3.2 to +4.5 m/s in an early biased pass) and
rises at 3.26 to 4.32 m/s: up to 0.95 m (DERIVED, v²/2g).
