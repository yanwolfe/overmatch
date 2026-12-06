# Pinned piece, the build: the load path seam and its probes (2026-12-07)

Subject: the game's track and rubble physics, how a tank's belts bear on loose building pieces; game
state only. The build of `pinned-piece-build-design-2026-12-06.md` (DESIGN here) on the held track
contact slice 2 lane. REPORT is `track-contact-slice-2-2026-12-05.md`. The files cited are in
`pinned-piece-build-2026-12-07/`. Every number is MEASURED (the run named) or DERIVED (inputs
named).

## Verdict

- **The seam is built and its tests hold.** The guard turns green: the brick under a pivoting
  station peaks at 0.113 m/s against the belt's 0.236 (3.424 before). At rest under a station the
  brick sinks 0.11 mm into the ground (57.9 mm before).
- **P1 meets DESIGN's own kill line.** "The design dies on the brick reading past any absurd end."
  The brick's sink passes its absurd end, 1 mm past its resting overlap:
  - 4.1 mm by the end of the pivot, growing while the brick turns;
  - 1.7 mm in the 5 m/s straight drive;
  - up to 35 mm for single steps in the 1 m/s straight drive, at the belts' rear.

  The small piece at the run's edges is also thrown while loaded, at up to 1.74 m/s against a
  0.13 m/s ceiling. I changed no number to meet a range.
- **P3 is far past its absurd end: the seam makes the heap throw pieces.** In the house heap the
  fastest piece of each start leaves at 50.8 m/s (median, pivot) and 59.1 m/s (straight). The
  lane without the seam reads 8.9 and 7.3 m/s. 15 and 13 of the 48 starts pass 100 m/s, and the
  worst piece reaches 4,105 m/s. The ride itself is no worse: heave is lower, and the straight's
  rise is the same.
- **My recommendation: do not merge.** The lane's code is sound by its own tests, but the probes show the seam
  removes the sink only to turn a wedged piece's squeeze into a throw. I withheld commit 4, the
  prose (DESIGN §4), because it would state the load path as solved.
- **Not measured:** P2, the census, was not built. P3's hall reading (DESIGN §6) was not taken.
  The section on what is not measured says why.

## Commits

| Commit | What |
|---|---|
| `603c16e67` | The seam, its six tests, Settle's calls, the cost record's fields, the fork document's entry, the guard's lower clause gone |
| `1a072368d` | The instruments: P1's throw probe with the straight cases and a summary line, P3's 48-start probe |
| this one | The instruments go, and this report; the tree is `603c16e67`'s again |
| withheld | Prose: `track-contact.md`'s solved claims, the glossary's "load path"; it waits on the owner's call |

Commit 1 adds 2,333 lines and removes 24 over 12 files. The seam is 1,015 lines (`load_path.rs`)
and 272 (`statics.rs`); its tests are 968, 43 % of the new lines.

## Where DESIGN was wrong, and what I decided

- **A run point is a rest, not a load.** DESIGN scaled the run's prepared friction with the law
  and gave a cold point none. That left a wedge unheld on its first loaded step, and the solver
  flung it. A flat box on a level slab under a face turned 25°: 0.68 m and 92° in 2 s, where Avian
  alone held it to 10.6 mm and 1.8° (MEASURED). Over T5's sweep, 255 of 442 points went wrong
  (`tilt-sweep-design-friction.txt`). Now a run point's normal is its law's force, and its friction
  sticks or slips within μ of that force, as a statics reaction. This is DESIGN's own rule, "never
  from the solver's last answer", and its two-face wedge. The same box now holds to 0.12 mm and
  0°, and all 442 points agree (`tilt-sweep.txt`).
- **A free coordinate.** The factor takes the body's inertia at 1e-6 of its rests' stiffness
  (`Resolution`). This holds a free direction whatever its axis, in place of DESIGN's FREE pivot
  floor and its Balance step.
- **The tests' readouts.**
  - T4 reads the kick over the first warm start alone, with gravity's increment added back. The
    integrator's gyroscopic term is not the predictor's to balance.
  - T4's crossing bar slides at μ 0.05. That is under the 0.13 that would tip the box over its far
    edge, with the bar's last patch 10.5 mm inside it (DERIVED).
  - T5 judges the predictor on the first loaded step, the configuration the oracle judges.
- **T7 is not added.** Its mutant cannot turn it red. Option 3's reference, on every prepared point
  (`warm_all`) or on the path's alone (`ref_warm`), leaves a tank parked on 3, 21 or 39 bricks
  asleep after 0.50 to 0.81 s, the same as without it (MEASURED, `mutants.txt`). The loop needs
  the heap, which P3 reads.
- **Two mutants changed.**
  - Unclamping the law's force alone is an equivalent mutant: the walk reads each point's law only
    as bearing or not. T4's run removes the clamp end to end.
  - A forceless root has no direction to walk, so T4's (ii) runs a release root left unwalked
    instead.
- **Smaller decisions.**
  - `Walks.time` is a `Duration`.
  - A path body with a locked axis panics, as one with a constant force does.
  - An end outside the solver is ignored.
  - `Walk.walked` holds the bodies walked this step, for `Walked`.

## The tests, and each mutant's red run

All are in `src/avian_ext/load_path/tests.rs` except T1. All six are green at `603c16e67`, and each
named mutant turns its test red (MEASURED, `mutants.txt`; the mutants are `mutate_1.py` and
`mutate_2.py`).

| Test | Holds | Mutant: red reading |
|---|---|---|
| T1 `a_pivoting_belt_shoves_a_piece_at_about_its_own_speed` | the brick never leaves at three times the belt's speed | bear's body emptied: 3.424 m/s against 0.708 |
| T2 `a_contact_off_every_load_path_is_avians_own` | a stack off every path is Avian's bit for bit for 4 s | every prepared point softened at its prepared impulse: differs at step 1 |
| T3 `a_loaded_rest_sinks_no_further_than_under_its_own_weight` | each loaded rest within its resting overlap plus `g/ω²` | `N_L` left out: 10.78 mm; reference from the warm start: 7.53 mm (bound 0.28 mm) |
| T4 `a_body_on_a_load_path_starts_each_step_balanced` | the first warm start leaves the box within 1.53 mm/s | last step's run points: 25.2 m/s; rest friction left prepared: 1.04 to 9.1 m/s; release root unwalked: 50.1 m/s; law below zero into the walk: 15.5 m/s |
| T5 `the_predictor_agrees_with_the_settled_solver_over_the_tilt_sweep` | predictor, solver and oracle agree at 442 points | no slip rule, the cone at the other face's μ: the held box moves 0.11 m and 44°; the law at the centre: the predictor lets go where the oracle holds |
| T6 `the_walk_ends_at_held_matter_lets_go_once_and_refuses_an_unprepared_neighbour` | the walk's ends, release and panic | delivery into a settled tank; `Walked` keeping a release root; a skip for the panic |

The readings at the tip (MEASURED):
- **T3.** The loaded rests sink 0.18, 1.52 and 0.35 mm, from resting overlaps of 0.17, 1.36 and
  0.34 mm. The allowances are 0.11, 0.43 and 0.11 mm.
- **T4.** A loaded step's kick is at most 5.1e-5 m/s, and each release step's is 0.
- **T5.** The held points' first kicks are at most 1.2e-5 of `F·h/m`, their travel 0.21 mm and their
  turn 0.056°. The points the box should leave start at 0.031, 0.88 m and 3.9°.
  - The flat box holds to 55° and goes at 60°; the oracle's line is 58.69° (DERIVED).
  - The tall box holds to 50° and goes at 55°; its line is 53.30°.

**Section 9's hazards did not fire.**
- `a_short_slab_lifts_the_hull_alike_loose_and_fixed` stays green. The fixed slab lifts the hull
  6.07 mm and the loose one 6.17 mm, the loose slabs sinking 0.11 mm.
- The reaction bound's tests are green.
- The 483 construction, debris, Avian seam and transfer tests give the same results and printed
  readings with `bear` and with its body emptied, on one thread with `--nocapture`. One panic line
  names another thread (`tests-on-off.txt`).

## P1, the throw probe

Every pivot case the probe has (7 placements) and two straight drives, small, brick and block, at
nudges 0 and ±0.5 mm: 81 runs (`p1/throwsum.jsonl`; `p1/p1-table.md` from `p1/p1_read.py`). The
straight drives held 0.88 and 4.83 m/s when the run first bore on the piece.

| Brick | Sink, max (mm) | DESIGN's believable / absurd | Peak speed (m/s) | Release |
|---|---|---|---|---|
| Under a station, at rest (2 s) | 0.11 | 0.22 / 1.1 | 0 | none |
| Under a station, pivot (8 s) | 4.12 | 0.22 / 1.1 | 0.113 | none: the law bears throughout |
| Straight, 1 m/s | 35.41 (27.39, 16.56 at the other nudges) | 0.31 / 1.2 | 0.125 | 0.004 m/s change, 0.8 mm jump |
| Straight, 5 m/s | 1.72 | 0.28 / 1.2 | 0.175 | 0.032 m/s change, 0.1 mm jump |

- **The pivot's sink grows while the brick turns** (`p1/trace-under-brick.txt`).
  - The trace reads 0.11 mm at rest, 0.13 mm at step 150, then 2.05, 3.24 and 4.07 mm at steps
    200, 250 and 300.
  - Meanwhile the brick turns at up to 1.8 rad/s and moves at most 0.11 m/s.
  - Only the run and the ground touch it, and every loaded step is walked: 320 of 320.
  - The block (4.08 mm) and the small piece (3.6 mm) do the same.
  - I did not trace the cause.
- **The 1 m/s sink comes in single steps at the belts' rear** (`p1/trace-straight-1-brick.txt`,
  steps 417 to 421).
  - The brick's lowest corner reads 11, 2, 27, 12 and 9 mm under the ground from step to step.
  - Its end-of-step speed stays at 0.01 to 0.05 m/s, so the motion lives inside the substeps.
  - Every loaded step is walked here too: 174 of 174.
- **The small piece at the run's edges is thrown while the law bears.**
  - At inner-edge it reaches 1.14, 1.74 and 0.60 m/s over the three nudges, and at outer-edge 1.34
    m/s at one nudge.
  - Its release-step change is up to 0.214 m/s, against the 0.13 m/s ceiling, and its jump is up
    to 258 mm.
  - Its spin while loaded reaches 14.3 rad/s.
  - These meet the release's absurd end. The peak comes the step before the release, so the throw
    happens under load.
- **The other readings are within their ranges.**
  - Spin at 5 m/s is 1.3 to 2.1 rad/s; believable is up to about 11.
  - No loaded step has a gap under the piece.
  - The brick's and block's releases are under their ceilings, and their jumps under 1 mm.
- **The walk's cost** (the edit profile, one tank and one piece): 22 to 31 µs a walked step on
  average, at most 59 to 246 µs. A walk covers one body, up to 22 rest points and up to 5 solves.

## P2, the census, and what else is not measured

For the orchestrator to dispatch, if the design goes on:

- **P2 is not built.** It needs instrument hooks inside the seam (each body's faces and the share
  of its load left to its inertia) and a synthetic press. That press is either an applied load
  through a `Prepared` wrapper or a kinematic presser stepped once, and I did not choose between
  them.
  - A lane agent here may not dispatch another agent, so this is for the orchestrator to dispatch.
  - After P1's kill line, its pricing matters only if the design goes on.
  - `load_path_us` reads locally from P1 above.
- **P3's hall reading is not taken.** It needs E3's local drives with the hold trace (`4cca3f7cb`,
  `slice2-probes-2026-12-05.md`) ported to this tree: three drives of 600 s of simulated time.

## P3, the 48-start probe

The probe as `be94580ea` held it, perf profile, 48 starts per case, 1,264 s of wall time. Each
reading is a median [quartiles] (`p3/probe-table.md` from REPORT's `probe_table.py`,
`p3/support-table.txt` from `support_read.py`, records in `p3/softrun.jsonl`). The base is
`support/probe-support-base.jsonl` on the slice 2 lane: the same probe and seeds without the seam.
It is not main.

| | Pivot, base | Pivot, seam | Straight, base | Straight, seam |
|---|---|---|---|---|
| Fastest piece's step (m/s) | 8.9, max 15.2 | 50.8, max 4,105 | 7.3, max 14.7 | 59.1, max 4,105 |
| Starts whose fastest piece passes 100 m/s | 0 | 15 | 0 | 13 |
| Piece speed peak in the drive (m/s) | 5.91 [4.55, 9.13] | 25.5 [9.51, 89.9] | 7.23 [6.58, 8.70] | 56.4 [27.7, 106] |
| The hardest pair on that piece | run 30, piece 9, ground 2 | piece 16, run 10, ground 6, hull 4, stop 1 | run 34, piece 8 | piece 20, run 11, ground 7, hull 4, stop 1 |
| Hull rise max (m) | 0.133 | 0.156 | 0.354 | 0.354 |
| Heave peak (m/s²) | 1.21 | 0.88 | 13.4 [11.2, 16.0] | 8.5 [4.8, 10.7] |
| Underside's share of the lift | 2.1 % | 0.4 % | 0.8 % | 0.8 % |
| Heap asleep after the house falls; awake at the drive | 13.1 s; 0 | 13.1 s; 0 | (same heap) | |
| Tank asleep after its stop within the probe's 15 s (s) | 12.7, in 1 start of 48 | 9.8 [4.3, 12.1], in 17 of 48 | 2.50, 48 of 48 | 2.53, 48 of 48 |
| Points the seam rewrites a step, mean (peak) | 0 | 2,860 (3,440) | 0 | 1,320 (2,980) |

Against DESIGN §6's P3 ranges:
- **The ride is believable.**
  - Rise 0.35 m straight is the loose heap's own.
  - Heave falls from 13.4 to 8.5 m/s².
  - Nothing approaches the fixed heap's 0.94 m and 40.6 m/s².
- **The fast pieces meet the absurd end, a piece leaving a law faster than P1's bound, many times
  over.**
  - Every start's fastest piece passes 10 m/s.
  - The hardest pair on it is most often another piece.
  - The two fastest throws (`p3/fastest-throws.txt`):
    - A 1.87 kg piece leaves at 4,105 m/s. It is 0.26 m into the run's volume and 0.21 m into the
      stop, on the ground, during the approach.
    - A 0.74 kg piece leaves at 1,040 m/s. One of its ground points starts 0.18 m deep and cold.
- **The tank parked on the heap after the pivot** sleeps within the probe's 15 s in 17 starts of
  48, against 1 before. The rest stay awake past that bound. That is no absurd end; DESIGN's is
  the 30 s settle.
- **Standing blocks freed under a path:** the probe cannot tell. It reads loose pieces only.
- **Not traced.** My reading of the two fastest throws is a hypothesis.
  - A piece wedged between a stiffened rest and a contact the predictor cannot see at the step's
    start (a stop, a cold or deep ground point, another piece's moving rest) is squeezed between
    two rigid contacts. Before the seam the soft ground absorbed that squeeze as sink.
  - So DESIGN §8's carried stop, and the deep or cold point, are not residuals. They are
    preconditions: the stop's law, and a reference for a point the predictor's start cannot see,
    would come before the seam, not after it.
- **The walk's cost on the heap**, read from the rewrites above: 1,320 to 2,860 points a step.
  `load_path_us` was not recorded per step in this probe. P1's single piece reads 22 to 31 µs a
  walked step.

## Residuals

- **DESIGN §8's carried pieces stand as built.**
  - A stop or the belly presses with no law. Its pair keeps Avian's reference, and the predictor
    counts its first impulse as a load. The next lane is the stop's law, its rubber's stiffness as
    data.
  - D10: a claim's last step drops a station's load at once, and the predictor follows it in that
    step.
  - The open decision is the owner's: multi-chunk presses in crumble's part solve (B's
    `Origin::Press`). Single-chunk snapping is deferred.
- **New from this build.**
  - A rest point with positive separation (speculative) is still a rest. The warm start writes its
    share of the weight there, and the solver takes it back.
  - P1's pivot sink, its rear-of-belt steps and the edge throw have no traced cause.
