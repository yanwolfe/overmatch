# Rubble mass scaling (2026-12-07, #354)

The subject is the game's track and rubble physics, game state only: how a tank's belts bear on
loose building pieces. Is the throw a matter of the rubble's resolution: does the stock solver carry
a tank honestly when loose pieces are heavier? Base `fff770f69` (slice 2, no load-path seam); the
instruments are `c5b10112a`, deleted in `621bfd0df`. Labels: MEASURED (these runs), DERIVED
(arithmetic on named inputs), READ (a cited file). Files are in `rubble-mass-scaling-2026-12-07/`.

## Findings

- **Mass ends the single piece's throw.** A contact's stiffness is its effective mass times ω²
  (READ, slice 2 §12). The throw step is a release in 9 of 18 runs at 1× and in none of 54 at 4×
  and up. At 4× the brick's pivot peaks at 1.00 to 1.19 m/s by §13's shove and tip; at 16× and 64×
  every peak is under 0.33 m/s but the 64× block's tip and fall, 0.58 (MEASURED).
- **At 16× the pivot's drive moves no piece faster than a short drop:** its fastest moves at 1.05
  m/s [0.93, 1.49], max 2.02 (a 0.21 m drop's speed, DERIVED), over 2 m/s in 1 start of 48. At 1×:
  5.91 [4.55, 9.13], max 15.2, in 47 (MEASURED).
- **Over a whole start, the 16× heap's fastest piece moves with the tank driving it:** 3.59 m/s
  (pivot) and 3.28 (straight), max 4.43, against hull speed peaks of 3.32 and 4.77 m/s. At 1×: 9.03
  and 7.23, max 15.2, and 8.12 in the pivot's drive (12 starts) with the belts at 0.236 m/s
  (MEASURED). "Over 2 m/s" counts every start at both scales: at these speeds it tells no throw.
- **So the stock solver carries the tank without throws on pieces 16 times as heavy:** in brick, a
  median piece of a 0.57 m cube against 0.23 m (DERIVED). It speaks to resolution through mass only:
  each scaled piece keeps its shape, at 29,520 kg/m³, which is no material (DERIVED).
- **Heavier pieces carry the tank on the heap, not through it** (MEASURED). In the pivot's drive
  the ground carries none of its weight (23.5 % at 1×), the bump stops 13.6 % (3.0 %); the hull
  rides 0.339 m up (0.133). Crossing, it rises 0.582 m (0.354) and heaves 16.4 m/s² (13.4); the
  fixed heap's, hull colliders off, are 0.94 m and 40.6 (READ, slice 2 §11). The fallen heap
  sleeps in 5.5 s (13.1).
- **Scaling mass keeps every piece's shape, so these counts are not the cost of fewer, bigger
  pieces.** Nor did it keep the count: the crumble law pays cracks from a landing's kinetic energy
  (READ, `src/debris/crumble.rs`), and the heavier groups crumbled further. 573 pieces against 454,
  the largest 1,210 kg (75.6 at 1×) against 467, all from the same material: 201,442 kg against
  12,590 (MEASURED), and 16 × 12,590 = 201,442 (DERIVED).

## Single piece (MEASURED; ranges over nudges 0 and ±0.5 mm)

The throw probe, shipped plugin, flat ground. Under: 2 s at rest under the right run's middle
station, then an 8 s pivot. Straight: the piece ahead on the run's line, the tank at 1 or 5 m/s.
Sink: the piece's deepest ground point in the step's narrow phase. Rn: the throw step (of the peak's
and the two before, the one adding most speed) is a release (the law bore the step before and bears
nothing now) in n of 3. True sizes at 1,845 kg/m³ (READ, `materials.ron`'s brick): 1× READ (§10).

| Peak (m/s); deepest sink in the drive (mm) | 1×: 3.87, 11.1 kg | 4×: 15.5, 44.3 kg | 16×: 62.0, 177 kg | 64×: 248, 708 kg |
|---|---|---|---|---|
| brick: true size (m, DERIVED: × s^(1/3)) | 0.12 × 0.07 × 0.25 | 0.19 × 0.11 × 0.40 | 0.30 × 0.18 × 0.63 | 0.48 × 0.28 × 1.00 |
| under | 3.42–4.53; 133–138; R3 | 1.00–1.19; 64–69 | 0.23; 21–22 | 0.22; 5.7 |
| straight 1 m/s | 3.46–4.34; 159–171; R3 | 0.45–0.78; 45–52 | 0.15–0.17; 23–46 | 0.08–0.15; 19–29 |
| straight 5 m/s | 0.93–4.35; 106–130; R2 | 0.15–0.52; 53–55 | 0.13–0.15; 12–15 | 0.07; 5.6 |
| block: true size (m) | 0.20 × 0.12 × 0.25 | 0.32 × 0.19 × 0.40 | 0.50 × 0.30 × 0.63 | 0.80 × 0.48 × 1.00 |
| under | 0.42–0.52; 105–112 | 0.22–0.24; 17–29 | 0.22; 4.6 | 0.47–0.58; 4.1 |
| straight 1 m/s | 0.36–1.56; 43–134; R1 | 0.03–0.09; 13–17 | 0.07–0.11; 2.2–2.9 | 0.03; 0.6 |
| straight 5 m/s | 0.24–0.59; 74–100 | 0.11–0.15; 17–22 | 0.27–0.32; 4.2–5.7 | 0.02; 0.8–0.9 |

- Sink at rest under a station: the brick 57.0–59.0, 15.0–15.3, 4.0–4.1 and 1.1 mm; the block
  0.61–0.67 down to 0.04–0.05. Under its own weight before the belts: the brick 0.17 to 0.20 mm and
  the block 0.07 to 0.15 at every scale, as a stiffness proportional to mass predicts (DERIVED).
- At 4× four runs still hold a release, adding 0.11 to 0.27 m/s; at 16× and 64× none adds 0.1.
  A true-size piece has s^(2/3) times the scaled piece's inertia (DERIVED: 2.52, 6.35, 16).
- The deepest 16× and 64× sinks in the 1 m/s straight are single steps of the run tipping the
  brick (traced: `brick16-`, `brick64-straight1-sink.txt`). The 64× block's peak is a tip and fall:
  lifted 27.6 mm, then gravity +81.9 J, the ground −0.3 J (`block64-tip.txt`).

## The house heap (MEASURED; median [quartiles] over 48 nudged starts per case)

The 48-start probe on rubble_climb's house heap: approach to the middle and pivot 8 s, or cross;
then brake, park, and wait up to 30 s for tank and heap to sleep. `PIECE_MASS_SCALE` scales every
loose piece's mass and inertia at spawn. At 1× the records equal slice 2's base bit for bit in 95
of 96 starts (`support/probe-support-base.jsonl`); the 96th's fastest comes in the longer wait.

| | Pivot 1× | Pivot 16× | Straight 1× | Straight 16× |
|---|---|---|---|---|
| Loose pieces; kg: median [quartiles], max; median's brick cube (m, DERIVED) | 454; 22.5 [13.7, 32.0], 467; 0.23 | 573; 343 [218, 472], 1,210; 0.57 | the same heap | the same heap |
| Fastest piece, whole start (m/s), max; starts over 2 m/s | 9.03 [6.91, 10.8], 15.2; 48 | 3.59 [3.32, 3.79], 4.43; 48 | 7.23 [6.58, 8.70], 14.7; 48 | 3.28 [2.90, 3.48], 3.87; 48 |
| Its phase (starts) | approach 27, drive 14, stop 7 | approach 48 | drive 48 | drive 48 |
| Fastest piece in the drive (m/s), max; over 2 m/s | 5.91 [4.55, 9.13], 15.2; 47 | 1.05 [0.93, 1.49], 2.02; 1 | as above | as above |
| Hull speed peak (m/s): approach; drive | 3.68; 0.09 | 3.32; 0.08 | 5.01 | 4.77 |
| Hull rise in the drive (m); heave peak (m/s²) | 0.133; 1.21 | 0.339; 1.18 | 0.354; 13.4 | 0.582; 16.4 |
| Weight in the drive (%): ground / runs on pieces / bump stops / underside | 23.5 / 72.8 / 3.0 / 1.7 | 0 / 86.4 / 13.6 / 0 | 55.6 / 39.6 / 3.9 / 0.3 | 52.4 / 34.9 / 8.4 / 0.1 |
| Run constraints, mean (peak) | 40.8 (47) | 67.6 (80) | 24.6 (63) | 23.2 (67) |
| Pieces in the tank's island, mean (peak) | 443 (454) | 504 (513) | 264 (444) | 311 (513) |
| All constraints; touching pairs; broad-phase candidates (means) | 2,290; 1,670; 868 | 1,880; 1,350; 404 | 1,560; 1,130; 773 | 1,230; 869; 625 |
| Heap asleep within 30 s of the stop: starts; at (s) | 4; 23.5 [17.5, 27.8] | 7; 17.4 [7.5, 23.2] | 19; 16.7 [13.7, 22.0] | 39; 16.2 [10.1, 23.2] |
| Awake pieces at the end | 452 | 509 | 330 [0, 437] | 0 |

**What the fastest pieces are** (MEASURED): seeds 0 to 11 rerun with each phase's fastest piece;
all else equals the full run bit for bit, and it is the phase's piece speed peak in 60 of 60 phases
per scale. Cells: speeds, median; run bearing on it after its fastest step; moving down.

| Of 12 starts | 1× | 16× |
|---|---|---|
| Pivot, approach | 5.62–10.91, 7.35; 7; 12 | 2.74–3.99, 3.58; 12; 12 |
| Pivot, drive | 1.88–12.12, 8.12; 9; 8 | 0.75–1.82, 1.32; 9; 10 |
| Pivot, stop | 1.79–13.46, 3.57; 11; 5 | 0.47–1.39, 0.81; 4; 12 |
| Straight, drive | 5.62–14.73, 7.37; 9; 12 | 2.74–3.57, 3.37; 12; 11 |
| Straight, stop | 0.62–2.82, 1.77; 0; 12 | 0.09–0.95, 0.46; 0; 12 |

- At 16× the whole start's fastest is one 140 kg piece in 78 starts of 96, moving down at 2.2 to
  4.2 m/s, at 2.1 to 4.3 the step before; in seeds 0 to 6 the run presses it down with 7 to 19 kN
  against a piece below pushing nearly as hard (`throws-16.txt`). What sets that speed is not
  traced; a fall from the approach's 0.582 m rise lands at 3.4 m/s (DERIVED).
- At 1× the run also bears on most fastest pieces after their step: a release does not mark the
  heap's throws, their speed against the tank's does. In the 16× pivot's drive 10 of 12 move down,
  at up to 1.82 m/s, a 0.17 m drop's speed (DERIVED); its one 2.02 m/s start was not read.

## Not settled

- A true-size piece of the same mass sinks as deep and stands taller: the probe is the harder case
  for a release (DERIVED). Tipping and a true-size heap are not measured. The 16× heap is another
  collapse, with 26 % more pieces, so its counts and sleep compare two heaps.
- Whether the higher ride is right: no loose piece breaks under a belt, only on landing (READ).

## Files

- `throwsum.jsonl` (72 runs) → `throw_read.py` → `throw-table.md`; `sink_steps.py`; three traces.
- `heap-1.jsonl`, `heap-16.jsonl` (96 starts each; `heap_extract.py` keeps a throw step's 8 hardest
  pairs) → `heap_read.py` → `heap-table.txt`; `throw_steps.py` → `throws-1.txt`, `throws-16.txt`.
- `phase-*.jsonl` (24 each) → `phase_read.py` → `phase-*.txt`. `run_*.sh`: the perf test binary run
  directly after the `pgrep` checks; the heap runs predate `c5b10112a`'s per-phase records.
