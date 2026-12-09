# Wall-ram spring: where a rammed wall's energy comes from, 2026-12-09

Subject: the game's environment destruction model, how a masonry wall's chunks move when a tank
rams it; game state only. Driving the coarse-chunk build (`coarse-chunks-look-2026-12-07.md`), Yan
saw a wall rammed along its length "spring out", mostly upward, and walls under compression look
"explosive". On `8056a7132`, `98aabaced` adds the probe and `9b9ce7582` deletes it. MEASURED: these
runs (unmarked numbers under a MEASURED heading too); DERIVED: inputs named; READ: code or a file.

**Answer.** We see both, in every bake, and neither is believable. What launches the blocks is how
a freed block starts life, not the ram's speed: a cell spent inside a step stops answering while the
hull drives on into it, so the block freed after the step holds that overlap (at the wall's foot the
ground's too), pinched against standing cells 1 mm off, and the solver resolves it all in one step.
It is playtest fork F22's watch item 2 (READ): "blocks appearing inside the hull's nose and squirting out".

## What ran (MEASURED unless marked)
Bakes today's (wall pitch 0.21 m, READ), 0.5 m and 0.8 m; house_0026 alone; full throttle held by
the server. End-on: along the west wall's centreline into its north end; face-on: into the north
gable's window. Three deterministic starts each, two nudged 2–3 cm (`make_drives.py`); the tank
meets the wall at 6.48–6.51 m/s (a held W, 23.1 km/h, READ). Pair energy: a contact's impulse on a
piece times the step's mean relative velocity at the point, at most zero if it only stops or pushes.
Ceiling: a much heavier body at V gives a piece at most 2mV² (elastic, DERIVED): energy speed
√(2·KE/m), spin included, under 2V = 13.0 m/s. Verdicts use it; a spinning piece's far chunk can outrun 2V.

| bake, drive, 3 starts | first block, step | its fastest chunk / rise, m/s | energy speed, m/s | born overlapping hull / ground, m | tank's rise, first 8 steps, m/s |
|---|---|---|---|---|---|
| today, end-on | 210–328 kg, +1 | 14.1–21.8 / 1.2–6.8 | 10.5–15.0 | 0.112 / – | 0.14–0.69 |
| today, face-on | 153–198 kg, +1 | 6.4–7.2 / ≤ 0.06 | 6.3–7.0 | 0.109–0.110 / – | 0.45–0.50 |
| 0.5 m, end-on | 125–2606 kg, +1 | 7.1–33.0 / 0.1–3.5 | 7.1–18.7 | 0.111–0.112 / 0.033 or – | 0.43–1.02 |
| 0.5 m, face-on | 975 kg, +1 | 7.0–11.4 / 0.0–1.3 | 5.1–8.4 | 0.110 / 0.207 | 0.92–1.03 |
| 0.8 m, end-on | 1647 kg, +3 and +4 | 6.0–6.3 / 2.6–3.4 | 3.8–4.4 | 0.39–0.51 / 0.441 | 1.25–1.28 |
| 0.8 m, face-on | 1828 kg, +1 | 9.2–10.6 / 2.8–4.1 | 5.7–6.9 | 0.110 / 0.526 | 1.65–1.77 |

## Against the believable range (MEASURED unless marked)
- **Today's: outside.** End-on, the end block leaves its first step spinning at 13.5–15 rad/s; in
  two starts its centre rises at 4.8 m/s, 1.6 times the 3.0 m/s the hull's push, 25° above level,
  gives at the tank's speed (DERIVED from the hull's impulse); in the third it carries 1.34 times the
  ceiling's energy (37.0 against 27.6 kJ, DERIVED). Face-on the first touch is a shove at the tank's
  speed, inside, but three 13–23 kg fragments later leave at 22–26 m/s energy speed (face-0).
- **0.5 m: outside, the furthest.** End-on, 1.25 and 2.6 t blocks leave along the push at 13.7–14.3
  m/s, with 1.7 and 2.1 times the ceiling's energy (179 against 105, 455 against 219 kJ, DERIVED);
  the third frees a lone 125 kg chunk, inside. Face-on: inside, then a 118 kg fragment at 14.0 m/s.
- **0.8 m: under the ceiling (at most 6.9 m/s), outside in direction and source.** The first block
  rises at 2.2–3.1 m/s while the hull presses it down, thrown out by the ground it was freed in
  (35–107 kJ of work), and the tank leaps 1.25–1.77 m/s. The hull then pays 53 kJ a step into pieces
  0.21–0.51 m inside it (end-0, +5, +6); 30–146 kg pieces pushed up the pile rise 8.0–8.8 m/s by 0.3 s.
- Debris kinetic energy peaks at 4–56 % of what the tank has lost by then: no total shows the gain.

## Where the energy comes from (MEASURED unless marked)
In all 18 starts the first piece to outrun the tank or rise past 1 m/s is a block freed from the
structure that same step: born at rest (spawn velocity and spin 0, still 0 as the solver starts),
every contact new (2,216 of 2,216 points) and cold (warm starts 0); holding the hull 0.109–0.112 m
deep, about half the 0.20 m the tank moves in a step (DERIVED), its travel after the cell was spent
(0.39–0.51 m at 0.8 m end-on, the hull having sat in standing cells two steps), and, below grade,
0.03–0.53 m of ground; pinched, its standing neighbours 1 mm off (−0.001 m) and its largest contact
impulse 3.3–23 times the net (1.4–3.3 in the shoves: today's face-on, the lone 0.5 m chunk); moved
by nothing else (external acceleration and unexplained velocity change 0 on all 499 traced
piece-steps). Its launch is what the solver leaves after resolving overlap and pinch at once. Energy
enters at the hull (today's end-on: +3.9 to +4.0 kJ of pair energy, a third of what the two 11.5 kJ
blocks hold), at the ground (+5.7 to +10.4 kJ at 0.5 m end-on, +35 to +107 kJ at 0.8 m), or as the
pinch's residue (0.5 m end-on: the hull's impulse, 102 and 202 kN·s, is 6 times the 2mV of an
elastic hit, and the standing cells cancel four fifths of it, DERIVED). The tank's leap is that pinch
seen from the hull: 81 kN·s back from a block between hull and ground is +1.42 m/s on 57.0 t
(DERIVED), against +1.47. Later, 7 of the 10 fragments over the ceiling (the rest at it, or falling)
began their step holding 0.11–0.14 m of what drove into them: 6 freshly made, 1 as its wall gave.

## The other candidates, read in the code (`src/construction/breakage.rs`, `breakage/bounded.rs`)
- Velocity written at release: `depart` launches with no loads (`bounded.rs:707–734`), which
  `launch_mass` makes v 0, ω 0 (`src/debris/launch.rs:39–61`); measured 0. Out.
- A stored impulse carried on: a new entity, its cell's collider made a sensor with an empty filter
  (`breakage.rs:2811–2820`), warm starts only from the same pair (`avian_ext/contact_match.rs:1–15`).
- A split: a child takes its parent's rigid field (`breakage.rs:2900–2905`, measured to 5 mm/s). Out.
- The wall buckling: its root is static (`src/construction.rs:365`), a standing cell answers only
  through the bound and leaves at rest (`bounded.rs:24–31`); it cannot bend or store energy. Out.
- A chain springing back: no compliance law on 2,180 hull, standing, ground and piece points; the
  track runs' 36 spring points (0.8 m end-on) took 2.9–3.5 kJ. Out. Plates wedging: the hull pushes
  the first block clearly up only in two of today's end-on starts, elsewhere near level or down.

## What it calls for
- **A step, at the release seam.** F22 runs the breach as a `Resolution` of the step: a spent block
  answers nothing for the rest of it and leaves at rest after it, and a body's overlap with fresh
  fragments follows the tick (READ, `bounded.rs:24–31`; "What the tick decides" in
  `strength-limited-contact-design-2026-11-21.md`). The solver pays that overlap back as speed. The
  fix belongs at that seam alone: a freed block must not start inside what spent it, or must leave
  it without gaining speed. A faster tick halves the overlap and keeps the pinch (DERIVED); parting
  inside the step was costed at 2.8–4.8 ms per ramming tank (READ). No constant to tune; F22 is Yan's.
- **A fact, the wall's foot.** The soil holds a chunk only while its centroid is below grade
  (`breakage.rs:107–127`, `GRADE_M` 0, READ), so a chunk freed up to half in the ground is thrown out.
- **Not measured: the pinch alone.** If a block freed with no overlap still leaves a hull–wall pinch
  over the ceiling, the missing truth is the pinched block crushing: a law.

## Caveats and files
Work and pair energy use the step's mean velocities: work summed over a body's contacts is exact (on
three first blocks it matches their kinetic energy within 1 %), split between kinds approximate. The
traced bound (`max`) is read before the substeps deal it, so it is not cited; `table.txt`'s `given`
counts a track spring's release half only. One house, one speed. In `wall-ram-spring-2026-12-09/`:
`table.txt` a line per start; `first.txt` each first crossing by contact kind; `peaks.txt` each
fastest chunk and rise and the step it was gained in; `steps/` every step, 0.5 s before the touch to
3 s after; `pieces/` the tank and each piece over 0.5 m/s, every step (a chunk: v + ω × r). Raw probe
lines (2–13 MB a start) are not kept: `run_wall.sh` at `98aabaced` writes them, `read_wall.py` reads.
