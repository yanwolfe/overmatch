# What launches a freed block, solve by solve (2026-12-10)

Subject: the game's environment destruction model, game state only; a measurement lane, nothing fixed
or tuned. Base 8056a7132; the instrument (b72c38d8c: the wall-ram probe, a trace of every solver phase
in a freed block's first step, four what-ifs) leaves in the lane's last commit. The seed tank
(fixture, 57,000 kg in the trace) rams house_0026, 0.5 m bake, from the wall-release probe's
full-throttle end-2 (32, 128 Hz) and face-0 (32 Hz) poses. V, e-speed, 2V and pair energies are that
probe's; u is the hull's level travel; "held" is a contact's accumulated impulse, what it applies in
a substep; [brackets] are 128 Hz. Readings: `wall-release-trace-2026-12-10/` (`run_batch.sh runs.txt`
on the instrument, then `read_all.sh`).

## Answer

Two laws, neither the overlap. End-on, the 2606 kg block turns about the edge of a buried pier the
bound never limits while the bounded cells ahead let go: a lever, carried substep to substep by the
warm start, which adds 12.6 of its 14.3 m/s along u. Face-on, a sill holds a 118 kg block against a
piece the hull pushes; the sill's budget runs out in a relax pass, the limiter takes back what the
sill held, and the block keeps the piece's whole substep impulse: 0.2 to 12.3 m/s in one pass. All
MEASURED. What-if (c), no strength limit in the first step, removes both and stops the hull instead.

## 1. End-on: a turn about a rigid edge (`case-end-32.txt`, `case-end-128.txt`)

Block 6388, 26 chunks, 2606.3 kg; V 6.40 [6.17] m/s. All MEASURED unless labelled.
- Every contact on the three traced blocks starts cold. Here: the hull's plate, 6 [5] constraints 0.8
  to 1.3 m below the centre, 0.10 to 0.13 [0.02 to 0.04] m deep; 52 on bounded cells ahead, above and
  beside; buried cell 83 (west/pier_2, 210.6 kg; `cells.txt`) under the back edge, 1.7 to 1.9 m below
  the centre, normal 0.61 back and 0.79 up. `bounded::cell` gives a buried chunk no cell (READ).
- The pier holds 8.5, 16.0, 23.5, 26.5, 25.3, 21.8 kN·s in substeps 1 to 6 [to 26.8], friction within
  3 % of its 0.65 cap. With 53.0 [52.2] kJ of work on the bounded cells, the limiter cuts 47 to 86 of
  their 204 points a pass from substep 3 [135 in substep 5].
- The block pitches forward: −0.8, −2.1, −3.6, −5.6, −6.7, −7.4 rad/s about u×up at substep ends. Its
  speed along u is that spin times its centre's 1.8 m over the edge (DERIVED: 10.1 against 10.6 at
  substep 4's end, 13.3 against 14.3 at the end); the plate pushes 0.4 to 1.1 m over it, so the
  centre outruns the face, 10.6 against 3.5 m/s at substep 4's end (DERIVED).
- Over the step the block gains along u: warm starts +12.6 [+11.8], biased passes +8.8 [+11.0], relax
  −7.1 [−8.8], restitution 0 m/s; by contact the hull +75.0 [+70.9], rigid cells −52.0 [−51.5],
  bounded cells −7.8 [−3.7], terrain and its freed neighbour −0.9 [−1.7].
- Each warm start re-applies the substep before's push and hold whole (coefficient 1, READ). The hull
  holds 21.2, 32.7, 38.0, 40.1, 34.3, 29.3 kN·s along u (its own loss is 57,000 kg × 3.33 m/s =
  189.8 kN·s, DERIVED), and the block keeps a third to a seventh of each push (DERIVED).
- At substep 4's end the block moves at 10.6 [9.5] m/s, the plate still closing. In substeps 5 and 6
  the plate ends separating (+1.3, +2.6 [+0.5, +2.6] m/s) while its main constraint holds 31.2 and 23.9
  [30.9, 23.3] kN·s; the passes return 14 and 15 [2 and 13] % of the hull's warm start (DERIVED). The
  block gains 3.7 [4.4] m/s there, only there passing 2V along u, and ends at 14.3 [14.0] m/s with
  454.7 [429.0] kJ. The hull loses 3.2 m/s in 31 ms [3.1 in 7.8 ms]: the impulses match across rates.

Law: rigid contact at a support no strength bounds, beside supports that let go; a lever, not made
energy (over the step the hull's pair absorbs 194 [176] kJ, the standing pairs 179 [125]).

## 2. Face-on: a take-back in the last pass (`case-face-32.txt`, `case-face-32-d.txt`)

Block 6636, chunk 3, 117.8 kg, at +0.094 s; the hull never touches it. All MEASURED unless labelled.
- Behind it a 192.6 kg piece, 0.14 to 0.22 m deep, at 5.0 m/s along u, the hull pushing it (0.8, 1.3,
  1.8 kN·s in substeps 2 to 4); ahead the sill, cell 11 (east/sill_0, 426.1 kg, not buried). Through
  substep 4's biased pass the block stays at or under 0.31 m/s: the piece holds 606, 707, 1155, then
  1401 N·s, and the sill matches it.
- In substep 4's relax pass the sill's budget runs out (82 J left); the limiter cuts its two upper
  points and takes back 1250 N·s. The block goes from 0.2 to 12.3 m/s along u and to −27 rad/s: +10.3
  from the sill, +1.8 from the piece, whose impulse rose to 1615 N·s, so it was solved first (DERIVED
  from the sign). Substep 5's warm start re-applies that 1615 N·s (24.5 m/s); its passes return it.
  It ends at 12.3 m/s along u, 11.5 kJ, 1.86 × 2V, where twice the piece's speed is 10.0 (DERIVED);
  the ledger has the piece's pair making +11.5 kJ.
- In run (d)'s history the same piece (4.4 m/s) and sill meet, but the budget runs out in a biased
  pass (1270 N·s taken back, 13.2 m/s) and the relax after it returns 6.6 m/s through the piece's
  contact: the block leaves at 6.7 m/s along u, 0.89 × 2V.

Law: the bound's take-back in a one-pass solve. `reaction_bound::limit` cuts a point to the impulse
that does what its budget has left, 0 once spent, below what it held; a pass meets each constraint
once, in colour order (READ). The presser's impulse, solved against a held block, lands on a free one.

## 3. What-ifs on every release's first step, one run each (`whatif.txt`, `held.txt`, `second.txt`)

| what-if | e-speed/2V: end 32, end 128, face | hull m/s after the step | hull; standing pair kJ, end 32 | cells freed by 1 s: end 32, 128, face |
|---|---|---|---|---|
| stock | 1.46, 1.47, 1.86 | 3.17 [3.07] | −193.6; −178.9 | 96, 122, 84 |
| (a) warm from the cells' held impulse | 1.46, 1.47, 1.86 | 3.17 [3.07] | −193.6; −178.9 | 98, 119, 78 |
| (b) friction in the biased pass too | 1.42, 1.26, 1.60 | 3.32 [3.41] | −162.6; −214.5 | 92, 100, 59 |
| (c) no limit in the first step | 0.04, 0.04, 0.04 * | 1.18 [1.21] | −1058.9; −54.1 | 47, 47, 38 |
| (d) released at the presser's speed | 1.63, 1.43, 0.89 ** | 3.29 [3.44] | +437.3; −705.9 | 107, 119, 62 |

All MEASURED. * Freed at +1.094 s, the hull at 0.15 m/s. ** Born at rest: (d) gave it nothing.
- (a) has nothing to carry: in each release step the limiter took back all that the presser's contacts
  held on the cells, 6.1 [6.4] kN·s (face 0.43), in the second substep's biased pass, its budget spent;
  the runs matched 8, 8 and 0 points, carrying 0 N·s. Later releases carry some: 2 to 6 cells move.
- (b): stock solves ordinary friction in the relax pass only (READ). The excess stays, 3 to 14 %
  smaller; standing pairs absorb 20 [18] % more; the hull leaves the step 0.15 [0.34] m/s faster (all
  DERIVED); fewer cells go. Face-on one block still passes 2V, at 13.2 m/s.
- (c): the excess goes and the hull stops, 0.23 [0.17] m/s by +0.5 s, its pair absorbing 1059 [947]
  kJ; 62 [60] cells go by 5 s, not 116 [129]; the bound counts 43.1 [40.3] kJ of work on standing
  cells in 0.3 s, not 122.8 [117.9]. Face-on the hull stops before the block leaves.
- (d): the lever stays. Born at 6.28 m/s along u, the block is stopped (0.49 m/s after substep 2's
  warm start), then turns over the same edge (`case-end-32-d.txt`) to 16.0 [13.2] m/s; standing pairs
  absorb 706 [489] kJ, the hull's pair makes 437 [190]. (d) moved 11 of 25, 16 of 34 and 18 of 27
  bound-freed pieces of the first second. Face-on, 4 blocks the hull never touched pass 2V by 1 s, the
  fastest at 4.9 m/s, not 14.0.

Caveats: one start a case and a what-if (the probe's nudged starts not repeated); the pair ledger's
step means are coarse; order inside a pass is DERIVED; a what-if changes every release from the start,
so later blocks meet other histories; (a) matches points within 0.5 m in the presser's frame.
