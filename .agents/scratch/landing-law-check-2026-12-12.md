# The landing law's refuting check (#436), 2026-12-12

Game state only: Overmatch's building-destruction model, how a released piece is pressed and cracks
where it lands; section 6 of `landing-law-2026-12-12.md`, no game code changed. Numbers are DERIVED
by the script unless labelled or a line names their inputs (*stepped*: the explicit model; *static*:
a form, main Hertz alone, A each patch alone, C `Λ(r)`), ASSUMED: a choice; 12 boards dropped 1–3 m.

## Verdict

- **The frame does not stand as the force.** Part 6 puts the stepped peak at 1.6 to 32 times the
  closure's on every board of 4 to 8 m, outside the 0.76 to 1.40 that A and C differ by: by the
  note's line, rows 1 to 3 wait on destruction-26. Part 1's middle blow misses by 2.6 to 32 too.
- A first strike is Hertz on the struck length alone (to 1 % face, 9 % edge, 44 % a shared brick's
  edge, from 3 m), 2 to 5 ms long; the member swings afterwards (first period 37 to 520 ms for 6 to
  8 m boards) on the momentum left, and the closure reads that swing: the stepped field is 0.74 to
  1.26 times its own there. Two jobs, one force: destruction-26's missing truth, not designed here.
- On the field C's coupling holds where patches share one stop (two ends 45 of 72, shared brick 60
  of 72, two boards 69 of 72), not on flat or end+face. **Row 4 is refuted.** Part 5 reads no share.

## The model, to rerun

`tmp/landing_check.py` in the bay, not committed: Python 3.14 and numpy, `python3
tmp/landing_check.py inputs dt 1 2 4 5 6` from the bay root, about 20 minutes. Inputs: the Wood
and Brick rows, gravity and the ground (E 30 MPa, ν 0.3, Unknown), `wall_boards`, the fine leaf.
- Boards are lengths as rigid nodes (u, w, θ) joined as `joint_edge` joins them (`E_L A/s`,
  `G A/s`, `E_L I/s`; E_L 11.2 GPa Measured, G 47.3 MPa the row's StandIn); contacts `hertz`'s
  spring, push only, a length as `Contactor::chunk` on the plinth chunk under its middle (R 0.415
  m) or the ground; sections the code's verdicts, along the grain; a landing's *field* its largest
  hinge overload. Static reads frame as `Kernel::hold` does and match the slice's compliance to
  three figures (MEASURED); main's peaks sit 2.5 % over its harness's, a board 1.4 % lighter.
- Stepped: symplectic Euler at 0.1 over the fastest ω (1.7e-5 s; 0.2 and 0.05 move peaks under
  0.01 %), lengths with their own inertia `m(L² + d²)/12`, no gravity or damping (ASSUMED, as the
  forms), until every contact is open and the bodies separate, then one slowest elastic period.
- Layouts, ASSUMED: `J = M v` or the rigid board's plastic impulses; bricks 0.125 m in from the
  ends; patches 0.0625 m either side of the middle seam (two equal lengths); end+face at 45°.

## 1. The give

| layout | A/C, face; edge | stepped/C, face; edge | nearer: force (patches); field (landings) |
|---|---|---|---|
| (1) middle, brick | 1; 1 | 18 to 32; 2.6 to 3.9 | equal; equal |
| (2) two ends, brick | 1.28 to 1.38; 1.28 to 1.33 | 33 to 64; 4.3 to 9.1 | A 144; C 45, A 27 |
| (3) flat, ground | 0.038 to 0.33; 0.22 to 0.55 | 1.03 to 4.2; 1.0 to 1.17 | C 360; A 69, C 3 |
| (4) shared brick | 1.37 to 1.40; 0.76 to 1.05 | 8.5 to 30; 1.3 to 3.8 | A 78, C 66; C 60, A 12 |
| (5) end; face patch | 31 to 43, 0.71; 4.8 to 6.3, 0.72 | 31 to 43, 10 to 23; 4.7 to 6.3, 1.8 to 2.7 | A 72, C 72; A 49, C 23 |

- The line refutes on two ends (A nearer, 144 of 144) and the face's shared brick, not on flat, but
  on (2) and (4) both forms sit 1.2 to 64 times under the stepped peak: the nearer is the larger.
  Flat's stepped peak is main's to 1 % (λ = 1); its field is 0.007 to 0.12, A's 0.02 to 0.31, C's
  0.02 to 1.2. The end's stepped peak in (5) is A's to 1 %.

## 2. Two sides

Two free face-down boards crossing at their middles, one-sided; two-sided; stepped: 0.53 to 1.2;
0.41 to 0.81; 5.1 to 18.4 kN, a one-sided read nearer in 36 of 36; fields 0.46 to 1.01; 0.29 to
0.78; 0.26 to 0.93, two-sided nearer in 69 of 72. On the plinth's free 551 kg chunk the block's
read is main (`Λ(0) = 1`, 45 to 90 kN), the board's the two-sided (0.74 to 1.7); stepped 15 to 49,
main nearer in 36 of 36. Refuted by force, the larger again; the field keeps the two-sided read.

## 3. The budget

| fractions of e, 1 and 3 m | split | B: contact; member `λ²r` | stepped contact, force peak | stepped member: force peak; largest |
|---|---|---|---|---|
| middle, brick | 0.986 | 0.0009 to 0.036; 0.96 to 0.999 | 0.11 to 0.42 | 0.003 to 0.73; 0.85 to 0.99 |
| middle, ground | 0.207 | 0.0005 to 0.018; 0.91 to 0.998 | 0.020 to 0.074 | 0.007 to 0.73; 0.88 to 0.99 |
| two ends, brick | 0.986 | 0.0003 to 0.011; 0.99 to 1 | 0.11 to 0.19 | 0.0004 to 0.66; 0.90 to 0.97 |
| shared brick | 0.986 | 0.002 to 0.37; 0.63 to 0.998 | 0.55 to 0.60 | 0.23 to 0.43; 0.81 to 0.93 |
| flat, ground | 0.207 | 0.019 to 0.21; 0.008 to 0.91 | 0.20 to 0.21 | under 0.003; 0.0009 to 0.018 |
| end+face | 0.597 | 0.001 to 0.042; 0.93 to 0.998 | 0.087 to 0.23 | 0.008 to 0.25; 0.43 to 0.49 |

- The member's largest is nearer `λ²r` on the ground's middle (48 of 48: the note's 4.8 times
  stands) and nearer the split on face-flat (22 of 24) and end+face (48 of 48): refuted there.

## 4. The sequence

A free 6 × 6 sheet of 0.175 m cells (the fine leaf's 25.2 m² over 820 chunks), 0.25 m thick, out
of plane, a kernel edge a joint, the Brick row (0.69 and 0.165 MPa, Measured; cracks 0.44 and
1.24 J); five fields (corner, edge cell, centre, two corners, an edge's line) starting 6, 12 or 24
joints overloaded; budgets of 5, 10, 20 and unlimited tension cracks; `PASSES` 16. A crack opens
its joint (the note's premise) or keeps its edge while its cells share a part (the kernel's). The
wait is nearer the truth in 15 of 60, all at once in 17, tied 28 (7.9 against 7.7 joints off);
kernel: 12, 17, 31 (3.6 against 3.8). **Refuted.** The truth's next failure is mostly beside its
last, which the wait defers. Kernel corners, 10 cracks or more to spend: truth 2, batches 3 to 24.

## 5. A fragment's share

Middle on the brick, hinges snapping at strength (their strain dropped, ASSUMED). From 3 m, 11 of
12 boards snap each way, one hinge, 111 to 189 ms (face) and 13 to 26 ms (edge) after first touch,
the contact over at 1.9 to 4.5 ms. The struck fragment (`m_f/M` 0.52 to 0.67) strikes again in 3 of
11 face (11 to 45 kN) and 7 of 11 edge (1.1 to 26.5 kN); the forms read, face; edge, 0.68 to 1.07;
4.7 to 7.0 kN (`m_f/M`), 0.88 to 1.29; 6.1 to 8.3 (3/5), 2.1 to 5.8; 13.7 to 43 (√). None fits: a
lattice board breaks after its stop, so its next touch is a new landing, as row 7 expects.

## 6. Static

| L m (each board's middle L m, on the brick) | first mode rad/s, face; edge | strike ms | stepped/closure peak, face; edge | stepped/closure field, face; edge |
|---|---|---|---|---|
| 2 | 193 to 9,840; 738 to 9,840 | 2.0 to 7.4 | 1.0 to 4.1; 0.95 to 1.4 | 0.82 to 1.71; 1.02 to 1.77 |
| 4 | 48 to 70; 314 to 333 | 1.9 to 4.7 | 5.9 to 13; 1.6 to 2.2 | 0.74 to 1.0; 0.90 to 1.62 |
| 6 | 22 to 25; 159 to 168 | 1.9 to 4.9 | 10 to 18.5; 1.7 to 3.0 | 0.74 to 1.13; 1.08 to 1.26 |
| 8 | 12.1 to 13.0; 91 to 96 | 1.9 to 4.9 | 17.8 to 32; 2.6 to 3.9 | 0.82 to 1.12; 0.98 to 1.21 |

- The peak leaves the band (0.76 to 1.40) on every board of 4 m and more; 9,840 rad/s is a sliver.
  A continuous board's flexural wave reaches 1.2 m (face), 3.3 m (edge) in a 1.5 ms rise (by hand,
  `E_L I/ρA`): a length's order, not the pitch's; bending inside a length is issue A's.

## 7. What the note got wrong

- One force for the strike and the swing (section 2, row 8); row 3's "the contact holds 0.1 % of
  `e_i`" is the static frame's: stepped, one blow's contact holds 11 to 42 % at its peak.
- Flat (section 5): main cuts none for want of budget (0.21 of 176 to 527 J, under one along-grain
  crack's 120 J, its fracture energy Unknown), not of field (up to 4.7 times strength); rows 1 and
  3 give 7 of 12 face-flat landings from 3 m 1.06 to 1.20 times strength and 418 to 489 J, where
  the stepped field stays under 0.06.
- "A committed failure changes the force on exactly its two chunks" (section 2): READ `kernel.rs`
  98–101, 264–286, `joint_edge`, a crack keeps its edge at bulk stiffness until pulled past idle,
  which bending is not: one inside a part moves no force, one that splits a part re-frames both.
- The first note's `√2` for a shared brick holds on the face (1.37 to 1.40), not the edge (0.76 to
  1.05), where the hinge's shear give (the StandIn G) governs and a symmetric pair's cancels.
