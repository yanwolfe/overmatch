# Loose-piece strength, count K0: the baseline on the cement-lime row, and the belt-reach arm (2026-12-03)

Subject: the game's physics model of a tank driving over loose building pieces, game state only (a
hull, belts, loose brick pieces, standing construction, ground). This lane ships no code. It runs
count K0 of `.agents/scratch/loose-piece-strength-review-2026-12-03.md` ("The counts, corrected")
on the instrument of `.agents/scratch/tank-held-by-rubble-2026-12-03.md` (DIAG). The owner's
expectation (section 9 of `.agents/scratch/loose-piece-strength-design-2026-12-03.md`) is read
throughout: a tank beached on rubble may be realistic and should be rare, so every table says how
often the hall tank is held, how long, and on what.

## The answer

**K0a.** On the owner's cement-lime row the hall tank is still held on all three trajectories:
38.3 s from 15.7 m on the literal run, three holds of 7.7–10.7 s on the `pp` nudge, 13.1 s and
then 16.7 s on the `pg` nudge. It never reaches its turn. It rests the same way as on main's row:
the hull's underside on five to nine single brick cells of about 160–210 kg (median) carries
47–76 % of the weight, and the belts slip. The row stops the tank earlier than main's on the
literal run, at 15.7 m against 21.5 m. The house tank is never held, on either row.

**K0b.** Letting the belts reach loose pieces one free travel below their rest face, as they reach
the ground, changes a lot, but on the owner's row it does not end the hold.
- On main's row the arm frees the tank on all three trajectories. It completes three legs each
  time; the longest hold is 0.8, 1.0 and 3.2 s, and the 3.2 s one frees itself. That meets the
  review's line.
- On the cement-lime row it meets the line on one trajectory of three (`pp`: 2.6 s, three legs).
  On the literal run the tank is held 4.0 s and then 14.2 s before it frees itself and completes
  one leg. On `pg` it is held 8.0 s and then 21.2 s to the horizon; that second hold lasts 42.6 s in
  all, and the tank frees itself at about 73 s, beyond the horizon.

**Reading.** On the owner's row, where the go lines bind, the belt reach is ruled out as the whole
explanation by a measurement, so the design does not step back. But the documented limit (#354) is
a large share of the hold, and should be counted beside the new law, not after it. Over the three
trajectories the cement-lime row's belly time falls from 38.3 / 18.6 / 34.0 s to 11.9 / 1.7 / 28.1 s
with the arm, and the trajectories held three seconds or more fall from three to two. When the arm's
tank is held on that row, it rests on two to four single cells (median 163–234 kg) whose most-loaded piece
carries about 220–250 kN, the loads DIAG measured.

## Builds and runs

| Build | What it is |
|---|---|
| lane | `a6ac04dc6` (main) + DIAG's instrument (merge of `lane/agent-a08e0fdad866e43a5`) + the reach arm (`cbdb2b910`), dev profile, `--features dev_ui,bitprobe` |
| main row | that build with main's `assets/materials/materials.ron` |
| cement-lime row | that build with the Brick row of `lane/agent-a1bdeb94ea0878529` copied in as a temporary data edit (friction 0.82, cohesion 0.96 MPa, mode-I 5.1 J/m², mode-II 15 J/m²), reverted before the last commit |

- **The drive.** Every run is `scripts/aws/drive/junction-and-house-rubble.json`, local, hidden
  and silent, through `scripts/aws/drive_price.py local` with `HOLDTRACE`. The wrapper and the
  reader are in `.agents/scratch/loose-piece-strength-k0-2026-12-03-tools/` (`run.sh`, `k0.py`),
  and the reader imports DIAG's `load.py`.
- **The trajectories.** The literal run, and DIAG's two near-identity nudges: piece-piece friction
  × 1.0001 (`pp`) and piece-ground friction × 1.0001 (`pg`).
- **The horizon.** Every reading is taken over the first 52.0 s after the drive's first command.
  A trace's end is wall-clock (finding 1), so a fixed horizon in sim seconds is the only one that
  compares.
- **The check.** This build reproduces DIAG's tip on main's row, literal: it stops at 21.47 m,
  and its two holds of 10.5 s and then to the end start 1.6 s later on the clock than DIAG's
  (27.0 and 37.8 s), which is startup. `pp` and `pg` stop at 19.75 and 15.96 m, as in DIAG
  (MEASURED). So main's no-arm rows below are DIAG's three trajectories, read on this horizon.

**Readings, as the reader defines them.**
- *Held*: the hull's ground speed stays under 0.2 m/s while the drive commands motion. A hold
  counts at 3 s or more.
- *Final hold*: from the last step above 0.2 m/s to the horizon.
- *Legs*: completed shuttle legs (command reversals).
- *Belly time*: the hull proxies' net vertical force from pieces exceeds half the weight (DIAG's
  definition).
- *Weight split*: the mean vertical force over the hold, as a share of the weight (559.2 kN).
- *Push*: the runs' forward force on the hull.
- *Hull over ride*: the hull origin's clearance above the terrain, less its median over the first
  2 s of the drive (−0.010 m on every run).
- *Rests on*: the pieces under the hull proxies' upward-pushing face that carry over 1 kN, per
  step.

## K0a. Is the tank held on the cement-lime row?

All MEASURED, lane build, no arm, row and trajectory as named, horizon 52.0 s. Main's rows are the
reference (DIAG reproduced).

| Run | Hall legs | Holds ≥ 3 s: length at d | Belly time | Weight in the final hold: belly / belts / stops / terrain | Belts; runs' push on their load | Delivered | Hull over ride | Rests on: pieces, mass median (range), top load | House tank: legs, longest hold, 9–20 m out / back |
|---|---|---|---|---|---|---|---|---|---|
| cement-lime, literal | 0 | 38.3 s at 15.73 m (to horizon) | 38.3 s | 75.9 / 13.3 / 7.1 / 2.9 % | 1.46 m/s; 53.3 on 75.5 kN | 111.2 kN | 0.317 m | 5.0 single cells, 185 kg (85–290), 252 kN | 5, 1.1 s, 3.47 / 2.18 m/s |
| cement-lime, `pp` | 0 | 10.7 s at 19.49, 8.2 s at 21.37, 7.7 s at 21.80 m (to horizon) | 18.6 s | 47.3 / 16.8 / 14.4 / 18.5 % | 1.01 m/s; 57.7 on 97.1 kN | 187.3 kN | 0.291 m | 6.6 single cells, 163 kg (17–383), 124 kN | 5, 0.9 s, 3.47 / 2.19 m/s |
| cement-lime, `pg` | 0 | 13.1 s at 18.15, 16.7 s at 18.86 m (to horizon) | 34.0 s | 70.4 / 20.0 / 8.6 / 0.9 % | 1.45 m/s; 77.4 on 116.7 kN | 115.2 kN | 0.263 m | 8.5 single cells, 206 kg (34–383), 119 kN | 5, 1.1 s, 3.57 / 2.19 m/s |
| main, literal | 0 | 10.5 s at 21.47, 21.7 s at 21.47 m (to horizon) | 34.0 s | 85.8 / 14.1 / 0.0 / 0.0 % | 4.54 m/s; 47.1 on 81.8 kN | 53.8 kN | 0.273 m | 5.8 pieces (≤ 2 cells, 100 % of the load on single cells), 233 kg (11–344), 283 kN | 5, 1.0 s, 3.76 / 2.19 m/s |
| main, `pp` | 0 | 3.4 s at 19.47, 29.8 s at 19.75 m (to horizon) | 35.4 s | 73.6 / 14.3 / 11.5 / 0.5 % | 1.02 m/s; 53.1 on 86.4 kN | 113.3 kN | 0.264 m | 4.1 pieces (≤ 2 cells, 99.7 % on single), 167 kg (11–383), 222 kN | 5, 1.0 s, 3.72 / 2.19 m/s |
| main, `pg` | 0 | 39.7 s at 15.96 m (to horizon) | 39.4 s | 70.0 / 22.1 / 7.0 / 0.9 % | 2.14 m/s; 75.5 on 122.6 kN | 112.5 kN | 0.328 m | 5.6 single cells, 275 kg (17–292), 166 kN | 5, 0.9 s, 3.76 / 2.19 m/s |

- "Belts" is the mean belt speed with the hull at 0.006–0.018 m/s: the belts slip in every hold.
- "Top load" is the median, over the hold's steps, of the most-loaded piece's load.
- Past the horizon (the reruns cover 80 s): main's literal tank frees itself after a 36.0 s hold,
  reaches its turn, and is held again for 13.3 s to the end. Main `pp` and `pg` and cement-lime
  `pg` are held to 80 s (57.8, 67.7 and 44.7 s) (MEASURED).

Plainly: on the owner's row the hall tank beaches on every trajectory, held for 27–38 s of the
52 s in all, in two of three runs in more than one place. It is held earlier on the literal run
(15.7 m), and lighter on its belly on `pp`, where the belts carry 35 %, half of it on terrain. The
pieces are the same single cells as on main's row. The house tank, whose cells DIAG puts at about
25 kg, is never held; on this row it is slower through the house on the way out (3.47–3.57 against
3.72–3.76 m/s).

## The arm's definition

`HOLDARM=reach=1` (`src/track/soft_run.rs`, `ReachArm` and `Reach`; `src/net/hold_trace.rs`,
`reach_margin`). It lives only on this lane branch, is off without `HOLDARM`, and is never
proposed as a fix.

**What changed.**
- The narrow phase now reports pieces up to one free travel past the run.
  - Each soft run's collider is given Avian's `CollisionMargin`, set to the travel profile's peak,
    0.1726 m (MEASURED, server log; DERIVED 0.173 m in the review; the envelope law logs 172.6 mm).
  - Avian adds the margin to every point's penetration (`narrow_phase/system_param.rs`).
- Each point of a manifold on a rim face is then read at a depth of `penetration − margin +
  reach`, where `reach` is this:
  - **Ground-facing faces** (outward normal below the hull's horizontal): `min(travel(z),
    clearance)`.
    - `travel(z)` is the sampled support's own free-travel profile at the point's foot on the face
      (`TrackGear::travel_knots`, `envelope::wheel_travel_knots`): full droop under the road
      wheels, tapering to zero at the sprocket and idler.
    - `clearance` is how far below the rest face, along the face's normal, the terrain field stands
      (`TrackField`'s `depth_along` from that foot). It is negative where the terrain is inside
      the rest face.
  - **Upward-facing rim faces**: `reach = 0`.
- From those depths the links' law, the sharing among manifolds and the force at the step's start
  are the existing ones.
  - The solver still applies one rest length per manifold to the raw penetrations (`shared`), so
    the manifold's total force and stiffness are the links' own.
- A cap contact keeps the rest face: `rest = −margin`, and it bears only on points past the
  margin.

**What it stands for.** TC's "datum" limit (#354, `.agents/docs/design/track-model/track-contact.md`)
removed for loose pieces:
- A link starts to bear on a piece where it would start to bear on ground, at the droop envelope.
- Where the terrain under a link already reaches inside that band, a piece carries only its excess
  past the terrain. This is the dead band of the "collision margin" build TC names, so a piece
  lying on the ground under the belt does not lift the hull by half a travel.

**What it does not stand for.**
- **Not a law.** It is not the one-displacement law TC asks for. The dead band reads the terrain
  field only, not standing construction or other pieces under a piece. The reach is the travel
  profile along each face's normal, not a suspension displacement.
- **Approximations.**
  - Avian's margin is a sphere-swept dilation, so the reach is rounded at the outline's corners.
  - A manifold whose points have different reaches still distributes force among them by raw
    penetration.
  - Pieces within 0.17 m of the top run or a cap now make inert solver contacts (zero law). Their
    effect on island sleep is not measured.
- **Unchanged.** The hull proxies, the bump stops, the drive, the sampled support and every
  client.

## K0b. Do the belts lack reach against loose pieces?

All MEASURED, lane build with `HOLDARM=reach=1` (the nudges add their factor), row and trajectory
as named, horizon 52.0 s. The line is the review's and the brief's together: belly time and
the longest hold each 0–5 s, and both legs, on all three. The two measures agree on every run.

| Run | Hall legs | Longest hold; holds ≥ 3 s at d | Belly time | Weight in the hold: belly / belts / stops / terrain | Belts; runs' push on their load | Delivered | Hull over ride | Rests on: pieces, mass median (range), top load | House tank: legs, longest hold, 9–20 m out / back | Against the line |
|---|---|---|---|---|---|---|---|---|---|---|
| main, literal | 3 | 0.8 s; none | 1.5 s | no hold | — | — | — | (on the belly, 49 steps) 2.1 single cells, 172 kg (153–383), 292 kN | 5, 0.7 s, 3.78 / 2.19 m/s | meets: hold 4.2 s under 5 s, belly 3.5 s under |
| main, `pp` | 3 | 1.0 s; none | 2.6 s | no hold | — | — | — | (84 steps) 2.6 pieces (≤ 2 cells, 100 % on single), 177 kg (11–482), 246 kN | 4, 0.6 s, 3.68 / 1.92 m/s | meets: hold 4.0 s under, belly 2.4 s under |
| main, `pg` | 3 | 3.2 s at 20.48 m, then frees itself | 0.6 s | 31.1 / 55.9 / 10.1 / 3.2 % | 1.44 m/s; 166.2 on 311.0 kN | 243.0 kN | 0.391 m | 6.2 pieces (≤ 2 cells, 98.6 % on single), 173 kg (17–482), 88 kN | 5, 0.8 s, 3.65 / 2.19 m/s | meets: hold 1.8 s under, belly 4.4 s under |
| cement-lime, literal | 1 | 14.2 s; 4.0 s at 21.23, 14.2 s at 21.68 m, then frees itself | 11.9 s | 50.9 / 37.7 / 11.0 / 0.4 % | 1.36 m/s; 122.8 on 206.7 kN | 180.6 kN | 0.301 m | 2.6 single cells, 163 kg (68–344), 223 kN | 5, 0.6 s, 3.68 / 2.19 m/s | misses: hold 9.2 s over, belly 6.9 s over, one leg short |
| cement-lime, `pp` | 3 | 2.6 s; none | 1.7 s | no hold | — | — | — | (54 steps) 4.0 pieces (≤ 2 cells, 98.9 % on single), 233 kg (46–383), 234 kN | 5, 1.0 s, 3.59 / 2.18 m/s | meets: hold 2.4 s under, belly 3.3 s under |
| cement-lime, `pg` | 0 | 21.2 s; 8.0 s at 18.94, 21.2 s at 19.15 m (to horizon) | 28.1 s | 72.4 / 7.3 / 5.6 / 14.7 % | 1.02 m/s; 31.5 on 46.7 kN | 106.0 kN | 0.321 m | 3.9 single cells, 234 kg (55–383), 251 kN | 5, 1.0 s, 3.68 / 2.19 m/s | misses: hold 16.2 s over, belly 23.1 s over, two legs short |

- "Weight in the hold" is over the longest hold of 3 s or more. With none, "rests on" is read over
  the steps on the belly.
- Past the horizon (80 s reruns): cement-lime literal completes four legs with no further hold;
  cement-lime `pg` is held 42.6 s in all, frees itself at about 73 s and completes one leg
  (MEASURED).

**Read-out, per row.**
- **Main's row: the line is met on all three trajectories.** On this row the hold is the belt
  channel's limit. Held trajectories fall from three to none; the one 3.2 s hold frees itself.
- **Cement-lime row: the line is missed on two of three.** The belt reach is ruled out as the
  whole explanation on the row the go lines bind on.
- **What the arm leaves in a cement-lime hold.** In the literal hold the belts carry 37.7 % and
  push 122.8 kN at μ 0.59 (62 of 135 points at the friction limit). That is short of the 49 % and
  274 kN the review derives for this row's frictions. In the `pg` hold the belly rests on four
  cells at 0.32 m over ride, while the belts carry 7.3 % on pieces and 14.7 % on terrain.

**On the way in** (observations only, MEASURED; from first contact to the first hold of 3 s or
more, or the horizon):

| Run | Runs' mean share of the weight | Most rise over ride | Most pitch | Heave: vertical acceleration p99 / max |
|---|---|---|---|---|
| main: no arm (lit / `pp` / `pg`) | 10.7 / 20.3 / 7.9 % | 0.74 / 0.39 / 0.70 m | 12.5 / 9.7 / 17.0° | 10.7 / 4.9 / 9.8; max 36.0 / 9.5 / 17.0 m/s² |
| main: arm | 44.1 / 40.7 / 39.5 % | 0.72 / 0.65 / 0.58 m | 14.8 / 14.9 / 10.3° | 4.5 / 5.3 / 4.0; max 22.8 / 17.2 / 10.0 m/s² |
| cement-lime: no arm | 9.8 / 20.9 / 21.6 % | 0.32 / 0.67 / 0.54 m | 8.3 / 14.0 / 8.4° | 4.9 / 9.4 / 3.8; max 6.5 / 24.4 / 5.3 m/s² |
| cement-lime: arm | 37.4 / 42.7 / 46.8 % | 0.78 / 0.77 / 0.65 m | 17.7 / 16.1 / 14.0° | 6.1 / 5.8 / 6.8; max 12.4 / 22.6 / 7.7 m/s² |

- **What changes.** With the arm the belts carry two to five times the share on the heap (37–47 %
  against 8–22 %), and the hull rides higher in its holds (0.30–0.39 m over ride against
  0.26–0.33 m), as TC predicts for the datum.
- **Heave does not move one way.** Its p99 falls on two of main's trajectories and rises on two
  of the cement-lime row's. TC's 2026-11-14 measurement, heave 14.9 to 24.1 m/s² on the
  straight drive, was not repeated here.
- **The house tank** is never held, in any of the twelve runs.
  - On the cement-lime row it crosses the house faster on the way out with the arm (3.59–3.68
    against 3.47–3.57 m/s).
  - On main's row, `pp` with the arm, it completes four legs instead of five, and its way back
    falls to 1.92 m/s (from 2.19). That was not looked into.

## What looked wrong

1. **A trace's length is wall-clock.** The runner observes 55 wall seconds. With the machine
   loaded by other work, two runs covered only 31.5 and 45.8 s of sim. They were rerun on a copy
   of the workload with `observe_s` 85, and the reruns match the short traces at every aligned
   tick, 1,009 and 1,468 of them, to 0.0000 m (DIAG's `same.py`, MEASURED). DIAG's "final hold
   to the trace's end" had the same dependence. Every hold here is read on a horizon fixed in sim
   seconds.
2. **"Belly time" is a net force.** DIAG's reader sums every hull-proxy contact with a piece, so
   pieces lying on the deck subtract. On flat ground after the heap, main's literal arm run
   carries −3.4 to −3.8 % of the weight on its proxies, about 20 kN of brick on the deck
   (MEASURED, on its way back over flat ground, 37–47 s on its clock). Belly time is therefore slightly low wherever bricks ride
   on the deck.
3. **The row changes the approach.** On the literal run the cement-lime tank stops at 15.73 m with
   its most rise only 0.32 m, against main's 21.47 m and 0.74 m. It beaches on a lower heap,
   earlier. The mortar report on `lane/agent-a1bdeb94ea0878529` saw its row's tank stop at
   16.2 m, on an earlier build.
4. **Contact detection now reaches 0.17 m.** The arm's margin applies to the whole run collider,
   so pieces near the top run and the caps make zero-law contacts that link islands. Nothing
   measured shows an effect; nothing measured excludes one.

## Unknowns

- **What holds the tank on the cement-lime row with the arm.** The row raises the hull-on-brick
  friction from 0.57 to 0.64 (DERIVED in the review) and strengthens the seam. No arm here
  separates the two.
- **Sample size.** Three trajectories per row and arm, one drive, one hall, all local. Nothing
  ran hosted.
- **The dead band.** It reads only the terrain field. Where a piece lies on standing construction
  or on other pieces under a belt, the arm still double-counts as main does. How often that
  happens in the hall is not measured.
- **The other half of TC's datum.** The straight-drive heave and the creep crossings that TC's
  2026-11-14 build worsened were not measured for this arm.
- **Holds still running.** Some holds are still in progress at 52 s. Their length is a lower bound
  (marked "to horizon").

## Commits and files

- `cbdb2b910` (this lane branch): the reach arm in `src/track/soft_run.rs`,
  `src/track/sim.rs` (`TrackGear::travel_knots`) and `src/net/hold_trace.rs`. It is on the
  instrument merge, and none of it is ever merged.
- `.agents/scratch/loose-piece-strength-k0-2026-12-03-tools/`: `run.sh` (the run wrapper) and
  `k0.py` (the reader).
- The traces, logs and binaries were in the bay's `tmp/` and are not kept. Every number above is
  copied here.
- The cement-lime row was a temporary edit and is reverted.
