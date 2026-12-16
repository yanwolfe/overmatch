# Pinning slice 1 (#354), 2026-12-11

Subject: the game's track physics on the loose pieces a building breaks into, game state only.
DESIGN is `pinning-design-2026-12-11.md`, ATTACK `pinning-attack-2026-12-11.md`, EXP
`track-contact-experiments-2026-12-11.md`, BUILD-B `pinned-piece-build-2026-12-07.md`. MEASURED: a
run here. DERIVED: arithmetic here. READ: a cited file. The folder beside this report holds the
probes, their wiring patch, readers and tables.

## Absurd ends, written before the first run

Every fixture starts clear: the run is lowered or driven onto the piece, never spawned pressing
it. Each runs from three nudged starts (0, +0.5, -0.5 mm along world x and z). The kill lines are
DESIGN section 7's; each fixture reads them as below.

**Fixture 1, the parked piece.** The hull is held 0.30 m above its rest over flat ground with the
piece under its right run's middle station, then let down and parked, 4 s from first touch:
(a) house_1's lightest timber held by one end (EXP phase 1), (b) its half, quarter and eighth
(EXP phase 1b; the eighth, 3.7 kg, is the timber cut's lightest shipped piece,
`timber-fracture-design-2026-12-11.md` section 6), each in its own rows, (c) the board on two of
house_1's lightest brick chunks (EXP phase 2), (d) the board of (a) fixed in place of loose, for
the lift. Absurd:
- KL1: a piece judged pinned that, read after the solve, moves other than as its supports do: its
  speed past its supports' by more than its own rest rows' push-out of its sink (7.26/s × sink,
  DERIVED from Avian's 24 Hz, ζ 10 softness, READ `solver/plugin.rs:593, 640`).
- KL2: once the hull is parked, any verdict that changes, or a piece a station bears on judged free.
- KL3: the hull's parked height or pitch over the loose board other than over the fixed board,
  past the parked hull's own step-to-step jitter.
- KL4: any piece past the belt's speed plus 1.25 m/s, read for each material's lightest chunk
  (timber: the board and its half, quarter and eighth; masonry: the brick).
- KL5: at a verdict flip, the hull's vertical momentum stepping by more than one station's law
  over the step (12.4 kN × 31.25 ms = 388 N·s, DERIVED).

**Fixture 2, the chunk on end.** house_1's lightest masonry chunk stood on its smallest face ahead
of the right run, driven onto at the creep. Absurd: the chunk's verdict alternating while it is not
at rest; any speed past the belt's plus 1.25 m/s; the chunk never landing and pinning.

**Fixture 3, BUILD-B's heap probe** (commit `1a072368d`, `soft_run_probe.rs`, rerun on the
pinning tree). Absurd: a fastest piece past the hull's speed plus 1.25 m/s (it read 50.8 and
59.1 m/s, MEASURED there); a rise past the fixed heap's 0.94 m; the heap awake after the tank has
left. Counted beside them: piece-steps free under a footprint, the fast pieces that lie under a
stop, plate or belly, and the pin's stages timed. Cost kill line (DESIGN section 8, proposed):
the pin's mean past 1.6 ms a step for one tank on the house heap.

## Fix round 2 (2026-12-16)

Subject: the game's track physics on loose building pieces, game state only. The second lens
round's fixes (`08c576dbd`), read through `wire-probes.patch` under the `edit` profile. The tables
are in `pinning-slice-1-2026-12-11/fix-round-2-tables.md`. Every number below is MEASURED unless
labelled DERIVED.

**The wake (fixture 4, new).** After each pivot run of fixture 3 the tank parks and sleeps; a
20 kg box dropped 2 cm over it wakes it through the island wake, so its pass is read late, at
Settle. The pin freed its pieces while it slept (a sleeping tank is not read), so its patches on
them are set aside that step. Before the fix its run faces met those pieces unclamped: the clamp
came from the pin, which reads only tanks read at Read. Settle now reads the support's load on the
free pieces for every tank it settles (`FreeLoads`), and the faces' clamps follow Settle:

| run | before: the wake step's hull speed up; run face | then: sink, largest bump stop | after: the wake step's hull speed up; run face (clamp) | then: sink, largest bump stop |
|---|---|---|---|---|
| pivot-0 | +0.048 m/s; 644 kN | 8.8 cm, 680 kN | -0.167; 248 (411) | 1.5, 335 |
| pivot-1 | +0.201; 925 | 6.1, 541 | -0.124; 338 (593) | 2.4, 0 |
| pivot-2 | +0.114; 761 | 8.2, 819 | -0.204; 185 (320) | 2.5, 602 |

The hull weighs 559 kN. Before, the faces pushed past it, the pieces under the hull were kicked
away, and the hull sank onto its bump stops. Now the hull does not rise. What remains is the
wake step's own: its pieces are free that step, because the pin runs before the wake. The support
sets them aside, and the clamped face meets pieces that give. So the hull settles 1.5 to 2.5 cm
until the next steps' pin holds 22 to 36 of them. The fastest piece after the wake reaches 0.52
to 1.51 m/s, against 0.85 to 1.36 before. Judging the woken tank's pieces in the wake step would
need the pin between the wake and the solver's read of rank and velocity
(`SolverSystems::PrepareSolverBodies`): not built.

**The heap (fixture 3).** The order fix first moves the runs at t106 in seed 1, which holds 11
pieces that step where it held 21: the merged touches turn a verdict. Seeds 0 and 2 first move at
t106 and t117, by about a millionth of a speed. The wake fix moves every run first at t77 to t80,
where pieces are first freed under a station, by about a millionth of a speed. The likely
cause is the same loads summed patch by patch at Settle, where the pin summed them piece by piece
(DERIVED: the law and its inputs are unchanged; Avian's force query reads the position, rotation
and velocity the pin read). Past those steps, these are other trajectories:

| reading | after the lens round | after the order fix | after the wake fix |
|---|---|---|---|
| fastest piece, pivot; straight (m/s) | 6.93, 3.65, 2.64; 2.68, 3.65, 2.64 | 2.72, 3.65, 2.64; 2.72, 3.65, 2.91 | 2.33, 3.00, 3.18; 2.60, 3.00, 2.89 |
| KL4: steps past the hull's speed plus 1.25 m/s, pivot | 37, 0, 0 | 0, 0, 0 | 8, 0, 11; one step touched by the tank |
| KL1, worst across, six runs | 46.5 mm | 65.0 | 55.7 |
| KL5, largest kick at any step | 18,882 to 23,684 N·s | 18,473 to 31,079 | 13,984 to 28,095 |
| highest rise | 0.237 to 0.310 m | 0.228 to 0.321 | 0.215 to 0.287 |
| the hull proxies' largest share of the weight; over each run's last second | 1.251; 0.012 | 0.399; 0.008 | 1.038; 0.000 |
| the pin's stage, mean, pivot; straight | 281 to 326 µs; 107 to 115 | 314 to 349; 129 to 144 | 297 to 353; 94 to 154 |

**The order's test.** With the touches ordered per collider pair (a mutant, never landed), the
lid-and-pillars test panics in `chain` ("a pinned body's supports below are pinned and carried
first"), and the pin's other five tests pass.

**The clamp's tolerance.** `free_pieces_under_one_station_meet_one_clamp` reads the run taking
back 2.5969496 N·s, the clamp exactly, for the whole piece; 2.5969498 for the piece cut in two;
10.508 N·s, 4.05 clamps, at the edge's rigid row.

## After the lens round (2026-12-16)

Subject: the game's track physics on loose building pieces, game state only. The fixes of the six
lens reviews (`a3c35e03e`, `db8be4f1c`, `55e1c09ec`, `39f189415`) and the pin's routing
(`001d2d8c3`), read through `wire-probes.patch` under the `edit` profile, as (a)'s were. The tables
are in `pinning-slice-1-2026-12-11/lens-round-tables.md`. Every number below is MEASURED unless
labelled DERIVED.

**What moved.** Fixture 2's kicks at the pin fall about sixteen-fold. The stack parks 2.3 mm lower.
In the heap's pivot the hull turns in place on held pieces, and the probe reads the turn as rest.
KL1 grows. The pin costs 1.8 times (a)'s.

| reading | (a), merged tree | after the lens round | moved by |
|---|---|---|---|
| verdict changes at rest (pivot-0, 1, 2; straight) | 25, 40, 106; 0, 0, 0 | 298, 39, 66; 0, 0, 0 | the turn read as rest |
| of them, in the pivot; at the rest before it and the stop after | 1, 37, 6; 24, 3, 100 | 277, 34, 29; 21, 5, 37 | |
| the hull's median speed in the pivot | 0.143, 0.115, 0.167 m/s | 0.039, 0.001, 0.052 | the held motion |
| pieces held a pivot step | 18.7, 20.2, 20.3 | 26.4, 33.3, 33.0 | the held motion |
| asleep after the stop begins (pivot-0, 1, 2) | 2.81, 0.66, 0.66 s | 3.78, 0.66, 1.84 s | no one term |
| fastest piece released within three steps, by run | 2.57 to 3.43 m/s | 1.89 to 2.39 | no one term |
| highest rise | 0.170 to 0.233 m | 0.237 to 0.310 | the held motion, in part |
| freed under a station at rest | 338, 136, 108 piece-steps | 991, 300, 399 | the turn read as rest |
| the gate print | 6,085 frees, 665 at rest (615 at `answer`, 50 at `fit`); a held piece freed 439 times | 9,070 frees, 3,762 at rest (3,666, 96); 679 | the turn read as rest |
| KL5: a flipping piece's own step | up to 27,297 N·s | up to 17,688 | |
| KL4: steps with a piece past the hull's speed plus 1.25 m/s (pivot) | 75, 14, 84 | 37, 0, 0 | no one term |
| fixture 1, single pieces | held 224 of 224, no change; 0.621 to 0.623 mm over rest | the same | |
| the stack | held 286 of 286, no change; 72.10 to 72.14 mm, 2.561° | the board freed for one step at t178 or t179, at 0.27 m/s, while the hull is lowered; parked, no change; 69.82 to 69.85 mm, 2.550° | the held motion; the free step, either of two terms |
| fixture 2, the chunk | held at t140, released at t349, t357, t358; kicks at the pin 292, 296, 292 N·s, the step after 369, 430, 449 | held at t140, released at t356, t355, t357; 18 N·s each, then 22, 23, 22 | the one station law |
| KL1, with no allowance | past 1 mm at 30 steps in six runs, 16.4 mm at most | 62 steps, 46.5 mm at most | a missing law (below) |
| the pin's stage, mean | 163 to 170 µs a step in the pivot runs, 76 to 84 straight; p99 at most 397 µs, max 488 µs | 281 to 326; 107 to 115; p99 at most 613, max 712 | more held pieces, each dearer |
| the hull proxies' share of the tank's weight | not read | at most 1.251 for one step (straight-2) and 0.605 (straight-0); over each run's last second, 0.012 at most | |

**Each term restored alone.** Four probe builds, never landed, each restore one term of (a): the
old clamp, every row of a station on its spring and damper at its deepest row; the piece's own
reading at Settle, without the held motion; (a)'s push into a dynamic body, the held piece's
momentum change alone; the order by height alone. Three seeds an arm, so chaos is not excluded.
- **Fixture 2: the one station law.** With the old clamp alone, the chunk's kicks are (a)'s to the
  newton-second: 292, 296, 292 at the pin and 369, 430, 449 the step after. A sprung station's rows
  press a free piece only with the support's load on it there; the chunk bears none before the
  support reads it, and is held from then on.
- **The stack: the held motion.** With the piece's own reading alone, the stack parks at 72.38 to
  72.42 mm and 2.571°, with no change: (a)'s pose within 0.3 mm. Settle now meets a held board as
  fixed matter, at its held motion with no give to its shear; (a) gave the belt's shear the
  29.6 kg board's give. The board's one free step goes with either the old clamp or the piece's own
  reading restored: a margin. It falls before the hull parks, so KL2 stays clear.
- **The heap's pivot: the held motion.** The belts grip held pieces as they grip ground, so the
  hull turns in place: its centre's median speed in the pivot is 0.001 to 0.052 m/s, against (a)'s
  0.115 to 0.167, over 26 to 33 held pieces a step against 19 to 20. With the piece's own reading
  alone, the pivot drifts at 0.125 to 0.132 m/s over 17 to 21: (a)'s. It also takes back part of
  the rise, to 0.197 to 0.274 m.
- **So the turn is read as rest.** The probe's rest is the hull's speed under 0.05 m/s. Now 112 to
  243 of the pivot's 256 steps pass it, against (a)'s 11 to 23, and the belts' scrub under a turning
  hull counts as rest: 277 of pivot-0's 298 changes, and most of the frees. At the rest before the
  pivot and the stop after, verdicts change 21, 5 and 37 times, against (a)'s 24, 3 and 100. By the
  probe's reading the refuting line (100 changes at rest in a run) fires in pivot-0, on the turn;
  (a) fired it in pivot-2, on the stop's press.
- **No one term moves the released speeds, KL4 or the sleep.** With any one term restored, the
  fastest released piece reaches 3.37 to 4.44 m/s in some run, and some pivot sleeps later or stays
  awake at 15 s: two stay awake with the old clamp and two with the piece's own reading; with (a)'s
  push one stays awake and one sleeps at 11.19 s; with the order by height they sleep at 5.47, 5.06
  and 0.97 s. These are observations, not obligations.
- **KL1: a held piece carried by the passing hull.** Of its 49 steps past 1 mm, the pivot and
  straight runs' shared approach counted once, 33 are a held piece with a dynamic body among its
  rests, and 15 of the 16 past 10 mm are: 2 to 8 rests where the tank's run face, side plates, bump
  stops or hull proxy touch it, the hull passing at 4.1 to 4.5 m/s. The motion fit carries the piece
  at up to 1.5 m/s, between the hull and its still supports, and it slides up to 46.5 mm across the
  held piece under it in one step. A piece between a passing hull and a still support cannot move
  as all its supports do: the rest on the hull slips. The verdict and the fit treat every rest as
  one that can stick, so a law is missing: the slip of a rest on a body that moves against the
  piece's other supports. (a)'s worst KL1, 16.4 mm, was a held piece at 0.48 m/s under the run face
  and a bump stop; its probe did not read the rests' kinds. With any one term restored, KL1 still
  reaches 44.4 to 57.7 mm. Not fixed here: a law term is the owner's call.
- **The pin's cost.** 281 to 326 µs a step in the pivot runs, against 163 to 170: 22.6 to 26.3
  pieces held a step against 15.3 to 16.5, each held or freed piece 10.5 to 14.5 µs against 8.6 to
  10.8 (DERIVED: the stage's mean over the pieces). The lens round's stage first read 456 to 529 µs;
  routing the stations' shares only along chains that end in an ask (`001d2d8c3`) took 33 to 43 %
  off, with every reading the same, step for step. Before the routing, one job at a time with the
  chains in series read 0 to 8 % above three jobs on the compute pool, so the pool does not inflate
  the stage.
- **`driving-22`'s closing holds on these runs.** No run ends high-centred: over each run's last
  second the hull proxies carry at most 1.2 % of the tank's weight. Driving through, they pass half
  of it for one step in two runs, 0.605 in straight-0 and 1.251 in straight-2.
- **The panic check.** The yield's assert was reachable: the support read a frozen piece (static,
  still `Piece`) as standing construction, and its ask reached the yield, whose owners carry no
  `Piece`. Fixed from the truth: a frozen piece is fixed matter (`a3c35e03e`).

## (a) on the merged tree (2026-12-16)

Subject: the game's track physics on loose building pieces, game state only. The owner's go
(2026-12-16) reverts (b) and keeps (a). (a) runs here on the merged tree (main merged at
`442de684d`, main's plank slice 1 `1e1c7822d` included), as arm A ran: heap_probe's six runs and
fixtures 1 to 3, with the gate print, the pin timed. MEASURED: a run here. DERIVED: arithmetic here.
READ: a cited file.

**Lines, written before any run.** They are arm A's, from the direction note's §4.
- **Refuted if,** with the hull under 0.05 m/s, verdicts change by the hundred (100 or more) in a
  run, pivot-1's six-step clock survives, or a pivot seed is awake at 15 s.
- **Absurd:** a piece released within three steps past 7.07 m/s; a rise past 0.94 m.
- **Against arm A:** arm A's second run read the same as its first, step for step, except the times
  (within 4 %, MEASURED). So a departure past that is the merge's, read against what main's plank
  slice 1 changed.

**The cold restart, written before its runs.** A row between a pinned piece and fixed matter or
another pinned piece has zero effective mass (READ `normal_part.rs:121`). Two runs of the same
fixtures settle whether the restart stays.
- **A1:** (a) as committed, with the restart at both changes of rank.
- **A2:** the restart deleted whole. The note deletes it toward fixed matter and held pieces; here
  the restart toward the hull goes too, so one rule is tested.
- **The probe** also sums what the contact reading (`crate::contact_transfer`) reports through
  rows of zero effective mass each step.
- **A weightless contact keeps what it stored** if A2's sum passes 0.01 N·s in any step. A1's sum
  is the control.
- **Its deletion fails** if A2 reads worse than A1 in every seed on a line the owner feels: changes
  at rest, the fastest released piece, KL5's largest kick at a change, sleep, or the parked pose.
- **Otherwise the restart goes,** as the note says.

**The runs.** They read the lane's tip after the revert (`5dfcb9ba6`) through `wire-probes.patch`,
under the `edit` profile as arm A's did. The tables are in
`pinning-slice-1-2026-12-11/a-merged-tables.md`. Every number below is MEASURED unless labelled
DERIVED or READ.

**(a) reads as arm A, step for step, except the times.** So the line arm A fired fires again:
pivot-2 changes 106 times at rest, in arm A's cycle under the stop's press, (a)'s named gap. No other
line fires. The merge's changes, main's plank slice 1 included, touch nothing these fixtures read:
every reading but KL1 and the times is arm A's to the step. KL1 moved only because (a) deleted the
probe's push-out allowance.

| reading | (a), merged tree | arm A |
|---|---|---|
| verdict changes at rest (pivot-0, 1, 2; straight) | 25, 40, 106; 0, 0, 0 | the same |
| pivot-1's six-step clock | not in its tail: 3 changes in the 21 steps from its stop to its sleep | the same |
| asleep after the stop begins (pivot-0, 1, 2) | 2.81, 0.66, 0.66 s | the same |
| fastest piece released within three steps, by run | 2.57 to 3.43 m/s | the same |
| highest rise | 0.170 to 0.233 m | the same |
| freed under a station at rest | 338, 136, 108 piece-steps | the same |
| the gate print | 6,085 frees, 665 at rest (615 at `answer`, 50 at `fit`); a held piece freed 439 times | the same |
| KL5: a flipping piece's own step | up to 27,297 N·s | the same |
| KL4: steps with a piece past the hull's speed plus 1.25 m/s | 75, 14, 84 | the same |
| fixture 1, single pieces | held 224 of 224, no change; 0.621 to 0.623 mm over rest | the same |
| the stack | held 286 of 286, no change; 72.10 to 72.14 mm, 2.561° | the same |
| fixture 2, the chunk | held at t140, released at t349, t357, t358; the kick after the pin 369, 430, 449 N·s | the same |
| KL1, with no allowance | past 1 mm at 30 steps in six runs, 16.4 mm at most | 9 steps past the sink's push-out, 14.1 mm at most |
| the pin's stage, mean | 163 to 170 µs a step in the pivot runs, 76 to 84 straight; p99 at most 397 µs, max 488 µs | 165 to 172; 77 to 86; p99 at most 400, max 493 |

- **The times** read within 3 % of arm A's (DERIVED), inside arm A's own second run's 4 %.
- **Every pivot heap sleeps,** so the cost of a heap at rest ends within 2.81 s of the stop.

**The cold restart stays, whole.** A weightless contact keeps what it stored, and both deletions
fire both of (a)'s refuting lines, where the restart fires only arm A's one, in pivot-2. A3 was added after A2's runs, to test the
note's deletion alone; no line was written for it but (a)'s.

| | A1: the restart at both changes of rank (kept) | A2: deleted whole | A3: deleted toward fixed matter, held and free pieces (the note's deletion) |
|---|---|---|---|
| reported through rows of zero effective mass | 0 at every step of every fixture | in 2,188 of 2,859 heap steps, up to 15,626 N·s in one; in fixtures 1 and 2 too | in 2,115 heap steps, up to 20,822 N·s in one |
| fastest piece released within three steps, by run | 2.57 to 3.43 m/s | 3.39 to 8.50: faster in all six runs, and past the absurd 7.07 in seed 0 | 1.52 to 5.03 |
| verdict changes at rest (pivot-0, 1, 2) | 25, 40, 106 | **144**, 1, 27 | 21, **745**, 16 |
| asleep after the stop begins (pivot-0, 1, 2) | 2.81, 0.66, 0.66 s | **awake at 15 s**, 0.66, 1.75 | **awake at 15 s**, 0.69, 1.12 |
| fixtures 1 and 2 | as arm A | as A1 | as A1 |

- **A weightless contact keeps what it stored** (MEASURED: A2 and A3). A row between a pinned piece
  and fixed matter or another pinned piece has zero effective mass (READ `normal_part.rs:121`).
  Without the restart, it keeps the impulse it took before the piece was pinned, and the contact
  reading reports it as moved, step after step.
- **Who reads it:** crumble takes every point of a moving group's contacts as a press on the chunk,
  `−impulse / Δt` (READ `debris/crumble.rs`, `landings`). Every loose piece is such a group: it
  carries `Piece`, `Breakage` and `DebrisPiece` (READ `construction/breakage.rs`). So a held
  piece's joints would be judged under presses no body exerts.
- **What the deletion breaks:**
  - By the line written before the runs, A2's deletion fails: its fastest released piece is faster
    in every seed.
  - Both deletions fire (a)'s refuting lines in at least one seed: pivot-0 stays awake to 15 s, and
    verdicts change 144 (A2) or 745 (A3) times at rest.
  - These are three seeds an arm, so chaos is not excluded. But the restart fires one line in one
    seed, as arm A did, and each deletion fires both refuting lines; A2 an absurd end too.
- **Not traced: how a stored impulse reaches the motion.** A warm start applies a row's stored
  impulse at the first substep (READ `contact_transfer.rs`'s module doc), so at a release what a
  row stored acts on the freed piece.
- **So:** no code changes. The rule stays one rule: a step that changes a piece's rank starts all
  its pairs cold. `pin.rs`'s module doc already gives both reasons, the rests that keep a free
  press and the hull's rows on a freed piece.

## Held means held (2026-12-16)

Subject: the game's track physics on loose building pieces, game state only. The owner's go
(2026-12-16) builds parts (a) and (b) of `pinning-direction-2026-12-12.md` (its §2 and §4), led by
arm A, on this lane: main merged first (`442de684d`, main's plank slice 1 `1e1c7822d` included),
then (a) (`9f660e080`), then (b). Part (c), one press by the support's law, is not built: it lands
with DESIGN's slice 2 and takes a sentence out of ADR-0041, which goes to the owner first. MEASURED:
a run here. DERIVED: arithmetic here. READ: a cited file.

**Accepted by the owner, stated before the runs.**
- Heaps ride stiffer, closer to the fixed heap, so beaching may come more often. The owner judges
  the ride by driving.
- The anvil: a held piece does not answer a second tank's strike until every press covers
  strikers. It is a known gap for the drive-through.

**(a) Still** (`9f660e080`).
- `pin::commit` writes `LockedAxes` with the rank: all six axes for a piece pinned this step, none
  for one released. Every loose piece carries the component from spawn (`DebrisPiece` requires
  it; ADR-0014).
- **Gone with the lock:** the pinned piece as a solver body. Its rows on fixed matter and on other
  pinned pieces carry nothing (READ `normal_part.rs:121`), so the equal-rank push-out has no code
  left to delete. The probe's push-out allowances are deleted: KL1 reads a held piece's travel
  past its supports with no allowance. DESIGN §1's "pinned pieces are equals" sentence is gone.
- **Kept, against the brief: the cold restart, at both changes of rank.** A row that carries
  nothing keeps what it stored, changed only by its softness's decay (READ
  `ContactNormalPart::solve_impulse` at zero effective mass), and `contact_transfer` reports it as
  moved at each substep (READ). Without the restart, a pinned piece's rests would keep and report
  the face's press they took while free.
- **Not done: `run_face::bound` taking `SideReading::loads`.** `bound` evaluates a station's law on
  the link at the pair's overlap, and `loads` evaluates it over the patch's area and length (READ
  `forces.rs`, `support_load`). Taking `loads` makes a free piece's press the support's own. That
  is (c), and the sentence it takes out of ADR-0041 is "a link takes `k' × link` whatever the width
  a piece covers". It waits for the owner, with (c).
- `pin::answer`'s cascade stays the split, not the verdict: see (b).

**(b) Every press.**
- **Who is judged:** a piece a station or a stop of a read tank bears on, or one a held piece above
  passes a press.
- **Its presses:** one wrench (the stations, its weight, its momentum against its supports, and
  what held pieces above pass down), and each press of unknown size by its direction. Those are
  the stop's normal at each point the stop touches the piece, and a held piece's share of such a
  press, passed down.
- **Held exactly when** reactions without tension, inside its rests' friction cones, return the
  wrench and each direction at a unit of it. Such reactions form a convex cone (the note's §3,
  formulation 5).
- **An existence test.** The spring cascade (`answer`) splits a press where it can. Where it
  finds no split, the cones' own search (`exists`) decides: each cone is an inscribed pyramid of 8
  edges, searched by the simplex method's first phase. A press's line is read to within 1 mm
  (`MARGIN`, a `Resolution`). The piece moves with the wrench's reactions (`carry`), so those that
  press only rests on a line are refused.
- **Found by the gates, before any run.** The ride test
  (`a_driving_tank_rides_onto_loose_pieces_through_its_belt_support`) went red at first.
  - Braking, the stop met both slabs' top faces. Its points on their edges read 8 µm outside their
    bases, at 9 m from the origin (MEASURED). Each such point is a press of unknown size, and an
    exact test let it tip the slab.
  - So both slabs were freed, and the hull dropped 0.11 m onto its stops (MEASURED).
  - The test was exact and the f32 points are not. (b) now reads a press's line to within 1 mm: at
    a 1.5 km map's edge an f32 ulp is 61 µm (DERIVED). Only the wrench's reactions must fix a
    motion; a press's may lie on the edge. The ride test passes: the hull rises 0.045 m
    (MEASURED).
- **The chain's ends** take their shares from the split.
- **Gaps, stated:**
  1. The anvil (above).
  2. Only the stop's press is read: not the side slices', nor the hull's other colliders'.
  3. The stop's press reaches no chain end: no `Ask` or `Push` comes of it.
  4. The wedge. The cones' search admits a squeeze no press drives, so a piece between upright
     walls holds where Coulomb friction might let it slide (the note's §3, the attack on
     formulation 6).
  5. What a held piece passes down is one set of reactions, not every set (DESIGN risk 2).
  6. Of the stop, only its normal is read, not its friction.

**Lines, written before any run.** Fixture 3 is `heap_probe`'s six runs; fixtures 1 and 2 run
from three nudged starts each. Each is read against the note's §4 lines and arm A's table.
- **Refuted if** verdicts flip by the hundred (100 or more) in a run with the hull under 0.05 m/s,
  or a pivot seed is awake at 15 s. If either line fires, I stop and report what the gate print
  shows. I do not patch.
- **Absurd:** a piece released within three steps moving past 7.07 m/s; a rise past 0.94 m.
- **(b)'s own line.** (b) missed its purpose if any pivot run still frees half or more of arm A's
  piece-steps under a station with the hull under 0.05 m/s: 169, 68 and 54 (DERIVED: half of 338,
  136 and 108).
  - *Reason:* 615 of arm A's 665 frees at rest failed `answer`. That is the one candidate (b)
    replaces with existence, which holds every load the cascade holds. If (b) cannot halve the
    frees, most were not the cascade's misses, and its premise is wrong.
  - The stop's press, read now, can free a piece the cascade held. The frees are counted by gate
    (`fit`, the wrench, a stop's press, a passed press), and the line reads their total.
- **Predicted for (a)** (the note's §4), with arm A's reading in brackets:
  - *Fixture 1, single pieces:* held from touch to the end, 224 steps; the creep and the
    first-step sink read zero; parks 0.621 to 0.623 mm over rest (arm A: all three yes).
  - *The stack:* all three held from touch, 286 steps; the pose moves by tenths of a millimetre
    (arm A: yes, 0.29 to 0.30 mm lower).
  - *Fixture 2, the chunk on end:* topples with no verdict and is held from its first bearing
    until the run leaves, two changes; the kick the step after the pin, 369 to 449 N·s, stays
    (arm A: yes).
  - *Fixture 3, the heap:* no verdict change while the hull and held pieces are still; all three
    pivot seeds sleep; the rise above 0.19 to 0.26 m and under 0.94 m; KL5 fires while driving as
    a ledge does, 2,129 to 2,761 N·s; KL1 reads zero (arm A: 25 to 106 changes at rest; all
    sleep; 0.170 to 0.233 m; up to 27,297 N·s; 9 steps over 1 mm).
- **Predicted for (b):**
  - *Pivot-2's cycle goes.* There, a station's press ended while the stop carried the hull, and
    the chain hanging on that piece left. The stop's press is now read, so a piece the stop rests
    on is judged by it.
  - *The stack may change.* The stop carries the hull on the board's end (11.7 kN·s a step,
    MEASURED, owner go). If the stop's line of press passes outside the board's rests (a brick and
    the ground), a press of any size tips the board, and (b) frees it at the stop's gate.
  - *Fixture 1's single pieces and fixture 2 do not change:* their verdicts were the cascade's,
    and no stop is known to touch them.
- **Cost** (the note's §4, DERIVED there): (b) under 47 µs a step; every press, at most one more
  solve a judged piece, 1.0 ms at worst; the larger item is sleep. I time the pin's stage per run
  and per judged piece-step, and read whether every heap sleeps.

**The runs.** They read (b)'s tree, `643cbab73`, through `wire-probes.patch`, under the `edit`
profile, as arm A's did. The tables are in `pinning-slice-1-2026-12-11/held-tables.md`. Every
number below is MEASURED unless labelled DERIVED or READ. (a) alone was not run on the merged tree;
arm A, its law on the tip before the merge, is its nearest reading.

**Refuted, by both refuting lines, and (b) missed its purpose by its own line.** I stopped there
and patched nothing. On the owner's go, (b) was reverted (`68445d378`).

| line (written before the runs) | (b) | arm A |
|---|---|---|
| refuted if verdicts change by the hundred with the hull under 0.05 m/s | **met in all three pivot runs: 219, 162, 126**; straight 0, 0, 0 | 25, 40, 106; 0, 0, 0 |
| refuted if a pivot seed is awake at 15 s | **met in pivot-1:** awake at 15.03 s, 61 pieces awake, the hull under 0.0002 m/s. Pivot-0 and pivot-2 sleep 2.00 and 5.69 s after the stop begins | none: 2.81, 0.66, 0.66 s |
| (b) missed its purpose: half or more of arm A's frees under a station at rest (169, 68, 54) | **met: 631, 2,086, 1,245** | 338, 136, 108 |
| absurd: a piece released within three steps past 7.07 m/s | no: 5.44, 4.60, 3.63 m/s at most | 3.43 |
| absurd: a rise past 0.94 m | no: 0.140 to 0.176 m | 0.170 to 0.233 m |

**What the gate print shows: the stop's press, read by its direction, frees what it presses, and
its share passed down frees the pieces below.**
- **Frees under a station at rest, by gate:**

  | run | the wrench | a stop's press on the piece | a share passed down | `fit` |
  |---|---|---|---|---|
  | pivot-0 | 276 | 226 | 117 | 11 |
  | pivot-1 | 1,095 | 370 | 606 | 14 |
  | pivot-2 | 702 | 390 | 149 | 3 |

- **A held piece freed at rest:** 97, 65 and 62 times. The most common case is a free at the
  passed gate, with every rest it held on still there and no stop on the piece itself: 52, 30 and
  39 times. A stop pressed a piece above it, and the share passed down is a press this piece
  cannot return.
- **Why the stop frees.**
  - A press of unknown size is read by its direction, so it must be returned at every size, where
    the piece's weight no longer counts.
  - A stop pressing a piece at a slant its rests' friction cannot return, or along a line past its
    base, frees it, however small the hull's real press on the stop is.
  - Over the six heap runs, a stop pressed a judged piece at 16,104 piece-steps. At 4,958 of them,
    the piece was freed at the stop's gate (DERIVED: the sums).
- **The wrench alone frees more at rest than all of arm A's gates did,** in pivot-1 and pivot-2:
  1,095 and 702, against 136 and 108.
  - Reading: these come from other heaps. The existence test holds every load the cascade holds,
    since `split` tries `answer` first (READ). The heaps differ: the stop's frees rearrange them,
    and the tails at rest run longer: 471 steps after pivot-1's stop and 182 after pivot-2's,
    against arm A's 20 each.
  - So (b)'s own line does not isolate the cascade's misses.
- **Pivot-1 does not sleep.**
  - From its stop to the 15 s bound, verdicts hardly change: 8 changes in 471 steps under the line.
  - At each step, 2 pieces are freed at the stop's gate and 1 to 3 under a station, and the
    fastest piece moves 0.07 to 0.14 m/s.
  - In its last 452 steps, that piece touches no tank collider at 272. At 178, it is freed under a
    station with the run face on it.
  - Reading, not traced: a free piece under the run face takes its overlap speed (DESIGN §1, "The
    run's face"), so the pieces under the stop do not come to rest.
- **Pivot-2's chain drop is gone, and a flicker under the stop came instead.**
  - Arm A: a chain of 16 to 19 pieces left with its top; 100 changes in 20 steps.
  - (b): after its stop, 80 changes in 182 steps under the line. They come at 47 steps, 1 to 5 at
    a time. At each step, the stop presses 6 to 9 judged pieces and frees 0 to 4.
- **Where the changes at rest fall.** In pivot-0 and pivot-1, most come in the pivot itself, with
  steering commanded and the hull's linear speed under the line: 184 of 219 and 112 of 162. In
  pivot-2, most come after the stop: 80 of 126. The pivot spends 64, 163 and 79 steps under the
  line (arm A: 21, 23, 11).

**Fixtures 1 and 2: the stop's press reaches them too.**
- **The chunk on end** changes between held and not held 16, 18 and 24 times, from t140 to t356,
  t361 and t387 (arm A: two).
  - From touch, it is freed at the stop's gate at 163, 184 and 203 steps, and by its wrench at 25
    to 27.
  - At a change it moves under 0.21 m/s, and the hull's kick reaches 2,491 N·s, 6.4 times KL5's
    line (DERIVED).
  - The probe's `freed` counts only a piece a station bears on, so `chunk_table` prints a stop-only
    free as "neither". These counts read held against not held (DERIVED from the `CHUNK` lines).
- **The stack's brick 2** is freed at the passed gate for 167 to 169 steps from t181, in all three
  starts. Its press is the board's share of the stop's press, passed down.
  - In the +0.5 start, the board itself is freed once at the stop's gate (t343), while parked.
  - Parked, the stack takes six changes, with hull kicks at their steps of 6,743, 10,594, 2,626
    and 981 N·s.
  - Its parked height jitters by 1.57 mm (sd; the largest step 2.30 mm), against 0.06 to 0.07 mm
    in the other two starts.

**KL1 does not read zero.**
- A held piece's touching point travels 197.6 mm past fixed ground in one step, at t68 in every
  run (the shared approach). The piece moves 2.17 m/s with the run face 6 mm off it.
- 3 to 19 steps a run pass 1 mm. Arm A read KL1 past the sink's push-out, which (a) deleted from
  the probe: 9 steps in six runs, 14.1 mm at most.
- As in arm A, a held piece moves only at the velocity `carry` writes, fitted to its pressed
  supports' motion, and a moving body is among them. Not separated further.

**The note's predictions against the runs.**

| prediction | (b) | arm A |
|---|---|---|
| Fixture 1, single pieces (board, half, quarter, eighth; three starts): held from touch, 224 steps; the creep and the sink read zero; parks 0.621 to 0.623 mm over rest | yes: all 12 held 224 of 224, no change; the worst travel 0.0002 mm; 0.621 to 0.623 mm | yes |
| the stack: all three held from touch, 286 steps; the pose moves by tenths of a millimetre | **no:** brick 2 freed from t181 (above). The hull parks 72.65 to 73.19 mm over rest, rolled 2.51 to 2.52° | yes: 72.10 to 72.14 mm, 2.561° |
| (b): the stack may change at the stop's gate | one level down, at the passed gate, in all three starts; the board itself once | |
| fixture 2, the chunk: two changes; the kick after the pin, 369 to 449 N·s, stays | **no:** 16, 18, 24 changes | yes |
| (b): fixture 1's singles and fixture 2 do not change | the singles do not; the chunk does, since the stop touches it | |
| fixture 3: no verdict change while the hull and held pieces are still | **no:** 219, 162, 126 | 25, 40, 106 |
| all three pivot seeds sleep | **no:** pivot-1 is awake at 15 s | yes |
| the rise above 0.19 to 0.26 m and under 0.94 m | under, and lower than arm A in all six runs: 0.140 to 0.176 m | 0.170 to 0.233 m |
| KL5 fires while driving, as a ledge does (2,129 to 2,761 N·s) | a flipping piece's own step reaches 10,518 N·s; 963 flips pass the line | 27,297 N·s; 464 |
| KL1 reads zero | **no:** 197.6 mm (above) | 14.1 mm |
| (b): pivot-2's cycle goes | its chain drop goes; a flicker of 1 to 5 pieces under the stop runs 5.69 s (above) | |

- **KL4:** steps with a piece past the hull's speed plus 1.25 m/s: 31, 66 and 5 in the pivot runs
  (arm A: 75, 14, 84).

**The cost.**
- **The stage's mean** rose from arm A's 165 to 172 µs a step to 565 to 615 µs in the pivot runs.
  In the straight runs, it rose from 77 to 86 µs to 284 to 380 µs. That is 207 to 443 µs more a
  step (DERIVED).
- **Its p99** is 1,560 to 4,030 µs a run, and its max 7,138 µs.
- **Per judged piece-step** it is 31 to 51 µs (DERIVED: the stage over the piece-steps judged).
  Arm A's 8.8 to 11.0 µs divide by a different count: the piece-steps pinned or freed under a
  station.
- **Against the note's DERIVED lines:** the rise is 4 to 9 times "(b) under 47 µs a step"
  (DERIVED), and every run's p99 passes "1.0 ms at worst".
- **Not every heap sleeps:** pivot-1 runs to the bound awake, so its pin and its solver run on.

**What the owner would feel driving it,** if (b) landed as it is:
- Single pieces under the tracks ride as before.
- A tank stopped on a heap stands still, but the pieces under its stop may keep creeping
  (pivot-1).
- On a heap the hull rides lower than under arm A (above), not stiffer: the stiffer ride the owner
  accepted does not come.
- Parked on a board laid across bricks, one start in three jolts the tank, with hull kicks up to
  10.6 kN·s.
- A chunk the stop leans on toggles between held and free, kicking the hull up to 2.5 kN·s a
  change.
- Driving over a heap, kicks past KL5's line come twice as often as under arm A (963 against 464).
  The largest is smaller: 10.5 against 27.3 kN·s.

**ADR-0041.** Its 2026-12-11 amendment still states (a)'s test: "a loose piece a station bears on
is judged each step by one statics test: pinned where its rests return the load" (lines 15 and
16). With (b) reverted it stays as it is, until (c).

## Arm A (2026-12-12)

Subject: the game's track physics on loose building pieces, game state only. The direction note
`pinning-direction-2026-12-12.md` (main, `6f1294306`) picks "held means held" and names arm A as
the cheapest check that could refute it. Arm A ran on this lane's tip, `46ffa221e`: `pin::commit`
also writes `LockedAxes`, all six axes locked for a piece pinned this step and none for one
released, and every loose piece carries the component from spawn (`DebrisPiece` requires it).
Nothing else in the law changed. It is kept with the gate print as `arm-a.patch` and lands
nothing. "Before" is the same tip without the lock: the owner-go runs below. Every number is
MEASURED unless labelled DERIVED or READ.

**Refuted, by its first line, in one run of six.** With the hull still, verdicts still change in
all three pivot runs, and in pivot-2 past the line. The other two lines hold: every pivot run
sleeps, and pivot-1's clock is gone from its tail, though cycles of its kind remain. Fixtures 1
and 2 read as predicted. In the heap, only the prediction of sleep holds.

| line (READ, the note's section 4) | arm A | before |
|---|---|---|
| verdicts flip by the hundred in a run with the hull under 0.05 m/s | **met in pivot-2: 106**; pivot-0 25, pivot-1 40; straight 0, 0, 0 | 2,326, 632, 182; 0, 0, 0 |
| pivot-1's six-step clock survives | not in pivot-1's tail: 3 changes between its stop and its sleep, 21 steps later. Cycles of its kind run elsewhere (below) | a held piece freed for one step in every six, t932 to t956 (READ, the note) |
| a pivot seed awake at 15 s | none: asleep 2.81, 0.66 and 0.66 s after the stop begins | awake at 15.03 s, awake at 15.03 s, asleep at 3.41 s |
| absurd: a released piece past 7.07 m/s | the fastest within three steps of its release, 3.43 m/s; of any verdict, 5.64 | 7.07, of any verdict |
| absurd: a rise past 0.94 m | 0.233 m at most | 0.262 m |

**Avian, read before any code** (READ, `vendor/avian3d-0.8.0-overmatch/src/dynamics/`).
- **A lock change recomputes no mass or inertia.** `LockedAxes` is a plain component with no
  hooks (`rigid_body/locked_axes.rs:28-32`), and nothing under `rigid_body/mass_properties/` reads
  it: the computed mass, inertia and centre stay as they are. The lock acts where each step reads
  it. Preparing the solver bodies (`solver/solver_body/plugin.rs:246-289`) zeroes the locked
  axes' inverse mass and inertia in every row (`solver/solver_body/mod.rs:428`). The integrator
  zeroes their velocity increments, gravity's included (`integrator/mod.rs:298-322`).
- **A lock neither wakes nor sleeps a body.** `wake_on_changed` wakes on a changed position,
  rotation, velocity, sleep timer, constant force or gravity scale, never on a lock
  (`solver/islands/sleeping.rs:635-661`). A held piece moves at the velocity the pin writes, its
  supports', so it reads at rest when they do. A locked body stays dynamic in its island
  (`solver/islands/mod.rs:150` tests `is_static`).
- **A row between two held pieces, or a held piece and fixed matter, carries nothing.** Both
  inverse masses are zero, and the row's effective mass is `k.recip_or_zero()`
  (`solver/contact/normal_part.rs:121`).

**The gate print: no point drops out.** It is read from the six heap runs' `HEAP-GATE` and
`HEAP-LEFT` lines.
- **The gates.** The pin freed 6,085 piece-steps (DERIVED: the sum).
  - At rest (hull under 0.05 m/s): 665. Of those, 615 fail `answer`, 50 fail `fit`, and in 41 a
    freed support first took rests.
  - Moving: 5,420. Of those, 4,892 fail `answer`, 528 fail `fit`, and in 805 a freed support first
    took rests.
- **A held piece freed:** 439 times.
  - 250 (57 %, DERIVED) fail `answer` with every rest they held on the step before still there,
    by count and kind (85 with more), and no support freed under them. All 10 at rest are of
    these.
  - 158 (36 %) after a support freed in the same pass took rests (2 of them at `fit`).
  - 31 (7 %) with a rest gone and no support freed.
- **So what changes at a free is the press, not the rests.**
- **A chain leaves with its top.** 598 piece-steps held at one step were judged no more at the
  next (DERIVED: the sum). At 368, a held piece was freed in the same step. At 219, none was, and
  a piece a station had pressed the step before left with them. At 11, neither.

**Three cycles remain with the hull still.**
- **pivot-2, from its stop to its sleep:** 100 changes in its 20 steps under the line (t494 to
  t513, hull 0.0008 to 0.031 m/s).
  - A chain of 16 to 19 pieces hangs on one top piece, held on 10 rests on the pieces below it.
  - A station presses that top at 0.161, 0.076 and 0.024 N in the step before each of the
    chain's three drops, then not at all.
  - The stop rests on two pieces of the chain. Re-held at t498, t504 and t512, its rows on them
    carry 1,938 to 3,789 N·s a step (62 to 121 kN, DERIVED). Released at t492, none.
  - When the station's press ends, the chain leaves. 2 to 4 steps later a station presses it again
    and it is held again.
  - The verdict does not read the stop's press. It judges a piece a station bears on, or one a
    held piece above presses (READ `pin.rs`'s module doc).
- **pivot-1, under its pivot:** 37 changes (t390 to t401, hull 0.005 to 0.045 m/s, steering
  commanded).
  - Every 5 or 6 steps a held piece under a 2.1 to 3.1 kN station press fails `answer` with every
    rest it held on still there.
  - The 6 or 7 pieces below it leave with it.
  - It is held again two steps later.
- **pivot-0, from its stop to its sleep:** 24 changes (t495 to t556; hull 0.014 m/s at the first,
  under 0.0005 m/s from t497).
  - A piece a station presses at under 33 N, on 3 to 7 rests on the pieces below it, fails
    `answer` at almost every step.
  - Six times in those 61 steps it is held for one step (once taking 6 pieces below with it).
  - In each held step and the step after, its rests match in count and kind.
  - Not traced: which part of the press moves between those two steps. The momentum part, which a
    hold zeroes (READ `judge`), is not printed.
- **Pieces also lie freed under a station at rest:** 338, 136 and 108 piece-steps in the pivot
  runs (before: 634, 659, 182). One in pivot-0 fails `answer` on its 4 rests at all 91 steps from
  its stop to its sleep, under a station press of 24.7 to 26.1 kN.

**The note's predictions (READ, its section 4) against the runs.**

| prediction | arm A | before |
|---|---|---|
| **Fixture 1, single pieces** (board, half, quarter, eighth; three starts each): held from touch to the end, 224 steps | yes, all 12, no change | yes |
| the creep and the first-step sink read zero | no step past the push-out; the worst travel is 0.0000 mm along the normal and 0.0002 mm across, at touch | past it at 6 to 224 of 224 steps, by at most 0.055 mm |
| parks 0.621 to 0.623 mm over rest, as over the fixed board (absurd: off it by more than 0.0050 mm) | 0.6208 to 0.6234 mm, within 0.0007 mm of the fixed board at each start | within 0.0007 mm |
| **The stack** (three starts): all three held from touch, 286 steps | yes, no change | yes |
| the board no longer sinks 0.33 mm, so the pose moves by tenths of a millimetre | its sink reads 0.0000 mm; the hull parks 0.29 to 0.30 mm lower, at 72.10 to 72.14 mm; roll 2.561°; 84.2 to 84.3 mm sideways | 72.39 to 72.44 mm; 2.571°; 83.6 to 83.7 mm |
| absurd: the 0.64 m shove; a change once parked | neither | neither |
| **Fixture 2, the chunk on end** (three starts): topples with no verdict, held from its first bearing until the run leaves, two changes | yes: held at t140, released at t349, t357 and t358; no step past the push-out | the same changes, released at t349 to t357; past it by up to 0.30 mm |
| the kick the step after the pin, 369 to 449 N·s, stays | 369, 430 and 449 N·s at t141 | the same |
| **Fixture 3, the heap** (six runs): no verdict change while the hull and held pieces are still | **no:** 25, 40 and 106 in the pivot runs | 2,326, 632, 182 |
| all three pivot seeds sleep | yes | one of three |
| the rise lands above today's 0.19 to 0.26 m and under 0.94 m | **under, not above:** 0.170 to 0.233 m, lower in four runs of six | 0.188 to 0.262 m |
| KL5 still fires while driving, as a ledge does (2,129 to 2,761 N·s) | **larger:** a flipping piece's own step reaches 27,297 N·s, 9.9 times the ledge (DERIVED). 464 flips pass the line: 233 support-led (up to 4,988 N·s), 231 solver-led (up to 27,011) | 1,616 past the line; up to 36,784 N·s |
| KL1 reads zero (the note's section 2) | **not in the heap:** past the push-out by over 1 mm at 9 steps in six runs, by 14.1 mm at most, each with the tank's rows on the piece | 853 steps; 132.2 mm at most |

- **The largest KL5 step is the anvil** (the note's risk 3). In straight-0, driving at 4.4 m/s,
  three pieces are held for one step (t152) and freed the next. Held, one hands the hull
  27,012 N·s through the solver, from 11 the step before; freed, 1 N·s.
- **KL1 in the heap:** a held piece moves only at the velocity the pin writes (READ, above), which
  `carry` fits to its pressed supports' motion. A moving body is among them at those steps. This
  is not separated further.
- **KL4, not predicted, rose.**
  - Steps with a piece past the hull's speed plus 1.25 m/s: 75, 14 and 84 in the pivot runs
    (before: 54, 3, 23). Most are in the rest after the approach, and in pivot-2's pivot.
  - At 6 of those 174 steps (DERIVED: the sum), a piece released within three steps is past the
    line. At 162, the fast piece touches no tank collider.
  - Not separated: what moves the rest.
- **No release pops past Avian's push-out.** The fastest piece within three steps of its release
  reads 2.57 to 3.43 m/s a run, under the 4 m/s bound (READ, the note's risk 2).

**The pin's cost.**
- **The stage.** Its mean is 77 to 172 µs a step (wall; p99 at most 400 µs, max 493 µs), against
  75 to 209 µs before.
- **Per piece.** Per piece-step it judged pinned or freed under a station, it is 8.8 to 11.0 µs,
  against 10.1 to 12.9 µs (DERIVED: the stage's time over those piece-steps).
- **A second run** read within 4 %. It had the print's last two fields added.
- **The lock's own share** is two writes for each piece whose verdict changes. It does not show
  apart from those numbers.
- **Sleep is the larger saving.** The pivot runs end 0.66 to 2.81 s after the stop, at 509 to
  576 steps. Before, two of three ran to the 15 s bound, at 957 and 1,002 steps.
- **Conditions** are as before: the `edit` profile, with three worlds at once.

**Guards.**
- The four sleep tests and the pin's four unit tests pass with the lock.
- The second heap run reproduced the first's every reading but the times, step for step, over
  2,409 steps.

**For the note's section 5.**
- **Its fifth item is this case.** The gate print's finding for it: no point drops out; what moves
  is the press. In pivot-2 it is a station's press that ends while the stop carries the hull,
  which the verdict does not read. In pivot-0 and pivot-1, it is the press on unchanged rests.
- **Its second item's condition holds:** arm A leaves pieces freed under a station at rest.

## Owner go (2026-12-12): verdict

The owner ruled that a law may stand aside where another answers the same contact, and approved
`run-face-immovable-2026-12-11.md` (PLAN below). It is built as designed in `af52fd54c`, except
where the build section says. Every number below is MEASURED unless labelled DERIVED or READ.

- **What the design fixed:**
  - **The stack parks on the stack.** Fix round 1's run face shoved the hull 0.64 m sideways off
    it. Now all three pieces stay pinned from touch to the end, the hull moves 84 mm sideways
    (PLAN's believable range: under 156 to 186 mm), and the stop props it on the board.
  - **The chunk no longer alternates.**
  - **The heap no longer launches the hull.** Its fastest is 5.09 m/s, reached as it clears the
    heap, against 10.5 to 27.6 m/s in fix round 1.
- **Kill lines fire in fixture 3, the heap:**
  - **KL2:** with the tank at rest on the heap, verdicts flip 182 to 2,326 times a pivot run.
  - **KL5:** at a flip, the flipping piece's own vertical impulse into the hull steps by up to
    36,784 N·s, 95 times the 388 N·s line (DERIVED). The largest steps are the rigid rows a pin
    gives the pinned side, the stop's where recorded. Most (1,170 of 1,616 past the line) are the
    support's spring stepping in or out, up to 6,555 N·s.
  - **KL1:** a pinned piece's touching point moves up to 30 mm in a step past a pinned support,
    and 132 mm across a fixed one.
  - **KL4**, by its letter, in four runs of six.
- **KL1 also fires by its letter in fixtures 1 and 2:**
  - at a piece's first pinned steps, by at most 0.08 mm and 0.30 mm past the push-out;
  - as a creep of the long board and its half, 0.0027 and 0.0059 mm a step past the push-out,
    which both show while free too.
- **So building stopped** at the design. I decided to finish every reading, and to change no law
  after the build. What the design would need has its own section below.
- **The two reds are found, and both now pass:**
  - **The roll test:** the stance counted the run's droop prism. It is fixed in the build.
  - **The brake test:** a knife-edge first contact in its fixture. Its slab now lies on a layer
    the support does not admit. The bound did not move.

## Owner go: the build (`af52fd54c`)

**The faces' assignment** (`run_face::assign`).
- **What it does:** once Avian has prepared the step's contact constraints, it drops the rows of
  the face that stands aside: a run's rows on a pinned piece or fixed matter, and a side slice's
  rows on a free piece. The contact graph stays as the narrow phase made it.
- **PLAN emptied the manifolds in the pin's commit instead.** Two facts made me move the change
  (READ Avian's `solver/plugin.rs` and `islands/sleeping.rs`):
  - Avian stores an emptied manifold into a sleeping island as it is. Contact waking applies after
    the pin, so a pile woken by a contact would wake free with no run row to meet it.
  - `datum` found its rows through `ConstraintGraph::contact_handles`, whose `local_index` counts
    a color's manifold handles, not its prepared constraints. Any skipped manifold shifts the
    constraints after it (READ `plugin.rs`, `prepare_contact_constraints`). `datum` now finds a
    row by its pair and manifold.
- **Timing and parallel work:** `assign` is timed as the pin's stage. It reads the faces' pairs,
  then filters the colors' rows in parallel on the compute pool, as
  `stop_contacts::prepare_belt_surfaces` walks them.

**The rest of the build.**
- **Layers:**
  - Side slices meet `Debris`, and pieces meet `TrackSide` (`piece_layers`).
  - `debris::freeze`'s refused-layer test now uses `Armor`, a layer that pieces still refuse.
- **The stance** (`TrackColliders::stance_corners`) is now the stops and side plates: the shapes
  that meet the ground. The run's prism hangs at the droop belt and meets loose pieces alone.
  Counted, it deepened the stance by up to the droop travel (0.1726 m at the fixture's middle
  station, MEASURED). That raised every spawn by as much (`terrain_grid::spawn_pos`, READ).
- **Deleted:** `RunFace::stroke`, `datum`'s arm for immovable matter, and `bound`'s body and pin
  checks.
- **Wire:** no replicated type changed, so `PROTOCOL_REV` stays 110. The `net::protocol` tests
  pass.
- **Docs updated:**
  - ADR-0041 (amended by the owner);
  - the glossary's *Run face* and *Pinned piece*;
  - `track-contact.md`'s channel row and boundary rule;
  - DESIGN section 1's premise sentence;
  - PLAN's note of where the build departs.
- **Lens backlog:** the rows naming `debris/freeze.rs` (`destruction-36`, `-38`) stay open. Both
  need a measurement on the hosted allocation, and the build touched only one of that file's
  test fixtures.

**Tests.**
- **What ran:** the targeted run covered `track::`, `debris`, `avian_ext`, `tests::avian_`, the
  tree guards, `construction::breakage`, `cost::`, `net::contact_census`, `net::server_stats`,
  `tank::`, `net::protocol` and `headless_test`.
- **Result:** 870 pass, 0 fail. CI clippy is clean, and the server checks without default
  features.

## Owner go: islands and sleep

- **What the read shows** (READ `avian_ext::island_wake`, Avian's `islands`):
  - `link_resting_contacts` links each contact that starts generating constraints between resting
    sides into their island, without a wake.
  - `assign` changes no pair, manifold or flag in the contact graph. So what the narrow phase
    queues, and what the islands hold, are Avian's own.
  - These pairs all stay island edges: a run's pair with a pinned piece, a side slice's pair with
    a free piece, and the stop's pair with either.
  - **So a pinned piece wakes and sleeps with what it rests on and with what rests on it, the tank
    included.** A pair that slept wakes with the points it slept with. Those points go to the face
    named by the waking step's verdict.
- **Tests that pass on the build:**
  - the four sleep tests: `a_parked_tank_rests_with_its_pile_whatever_carries_it`,
    `a_tank_asleep_on_loose_pieces_wakes_on_drive_demand`,
    `drive_demand_wakes_a_resting_tank_within_its_tick` and
    `a_tank_on_loose_pieces_wakes_for_either_coasting_belt_without_a_command`;
  - `tests::avian_island_sleep`;
  - `net::contact_census`'s sleep tests;
  - `debris`'s wake tests.
- **On the heap:** in one pivot run of three (seed 2), the tank slept with 56 pieces asleep. In the
  other two its verdicts kept flipping to the end (561 and 119 flips in the last 100 steps), and
  it did not sleep within 15 s. In seed 0 the hull still moved at up to 0.39 m/s then.

## Owner go: fixture 1, the parked piece

Tables: `fixture-1-tables.md`. The three starts agree.

**The single pieces** (the board, its half, quarter and eighth).
- **Verdict:** each is pinned from touch to the end, 224 steps with no change.
- **KL3:** the hull parks 0.621 to 0.623 mm over rest, as over the fixed board. Pitch is 0.3054°
  against 0.3053°. Jitter is 0.0050 mm and 0.0046° (sd).
- **KL2, KL4 and KL5 are clear:** no change once parked, no piece faster than 0.0004 m/s, and no
  flip.

**The stack** (the board on two bricks).
- **Verdict:** all three pieces are pinned from touch (t65) to the end, 286 steps, with no change
  and none freed.
- **Where the hull parks:** 72.4 mm over rest, rolled 2.57°, 84 mm sideways (MEASURED at t350).
  The stop carries 11.7 kN·s a step on the board's end.
- **The run face:** its pairs with the three pieces touch, 192 to 354 mm deep, and carry nothing
  (J 0). Their rows never reach the solver.
- **KL4:** 0.0007 m/s after touch. Before touch it reads 1.255 m/s: the loose board settling onto
  a brick and the ground.
- **Against PLAN's prediction:**
  - Parked on the stack, and 84 mm sideways, under the bricks' 156 to 186 mm reach: believable.
  - No sideways row carries anything. Brick 2's run-face pair has a sideways normal
    (0.999, 0.045, −0.003) and carries J 0.
  - "That side" stands higher than the hull's centre (72.4 mm) by its lateral offset times
    sin 2.57°. That passes 0.101 m for any offset over 0.64 m (DERIVED). The bricks lie 1.67 to
    1.93 m out (MEASURED).
- **The static stack does not have the loose stack's geometry:**
  - Loose, the board rests on a brick and the ground, its centre 0.160 m up. Static, it floats
    level on the bricks, its centre 0.276 m up (MEASURED at touch).
  - Each parks the hull on its own board's end. The static one parks it 60.2 to 60.6 mm over
    rest, rolled 2.23 to 2.25°, 52 mm sideways, the stop carrying 9.7 kN·s.
  - So their difference is the geometry, not the pin.

## Owner go: fixture 2, the chunk on end

Table: `fixture-2-table.md`.

- **The course, every start:**
  1. Touched at t96, and toppled with no verdict.
  2. Pinned at t140.
  3. Held until the run leaves (t349 to t357).
  4. No verdict after that, lying at rest with its centre 0.129 m up.
- **No alternation:** two verdict changes, against four in fix round 1.
- **KL4 fires by its letter, through gravity, as in fix round 1:**
  - 1.950, 1.769 and 1.930 m/s in the free topple at t129 to t130, against lines of 1.846, 1.840
    and 1.846 m/s.
  - A free topple gives 1.88 m/s (DERIVED in fix round 1).
- **KL5, read three ways:**

  | reading | pin flip | the step after | release flip |
  |---|---|---|---|
  | the hull's kick, loose (N·s) | 292 to 296 (t140) | 369 to 449 (t141) | 2,174 to 2,702 |
  | the static chunk's kick, same window, no flip (N·s) | 30 at most | 30 at most | 2,129 to 2,761, as the run leaves the same ledge |
  | the chunk's own step (N·s) | 218 to 225 | – | 0 |

  Settled (below), KL5 is clear. By its letter, the step after the pin passes in two starts.
- **The pin is no hand-over at one value here** (+0.0 start).
  - Free, the run's rows on the chunk carried 309 to 374 N·s a step, at 14 to 25 mm overlap.
  - Pinned, the support's stations bore 0 N on it at t140, 20 N at t141, and 2,388 N by t150.
  - The two depths differ: the run's clamp is the support law at the run's overlap with the
    piece, and the support's spring acts at the station's compression (below, what the design
    would need).
- **The largest kick from touch** is 7.6 to 7.8 kN·s, loose and static alike (t509 to t526).
  Fix round 1 read 15.3 to 17.9 kN·s.
- **KL1:** the first 8 or 9 pinned steps (t140 to t148) pass the push-out, by at most 0.017,
  0.120 and 0.301 mm, and by under 0.001 mm at the last. None after, of about 210 pinned steps.

## Owner go: fixture 3, the house heap

Tables: `fixture-3-table.md`. Each seed runs once straight through and once pivoting on the
middle.

| reading | seed 0 | seed 1 | seed 2 |
|---|---|---|---|
| hull's fastest (m/s): straight, pivot | 5.06, 4.05 | 4.95, 3.96 | 5.09, 4.08 |
| highest rise (m): straight, pivot | 0.262, 0.256 | 0.257, 0.228 | 0.188, 0.198 |
| fastest piece (m/s) | 5.05 | 3.12 | 3.70 straight, 7.07 pivot |
| steps past hull + 1.25 m/s: straight, pivot | 2, 54 | 0, 3 | 0, 23 |
| KL2, tank at rest (pivot): steps; flips; freed piece-steps | 414; 2,326; 634 | 527; 632; 659 | 162; 182; 182 |
| KL5: flips past the line (straight, pivot) | 94, 769 | 79, 418 | 91, 165 |
| KL1: steps over 1 mm; over 10 mm (pivot) | 506; 159 | 100; 10 | 101; 8 |
| pin stage mean (µs, wall; straight, pivot) | 75, 143 | 76, 168 | 83, 209 |

**No launch.**
- The hull's fastest, 3.96 to 5.09 m/s, comes from its drive: on the approach (pivot), or as it
  clears the heap's far edge (straight). PLAN's believable bound is the drive speed plus a fall
  from the crest, 4.3 m/s.
- No step changes the hull's speed by 3 m/s: there is no `HEAP-KICK` line.

**The rise is under PLAN's believable band.**
- It reads 0.188 to 0.262 m, against 0.34 to 0.58 m (DESIGN risk 1) and the fixed heap's 0.94 m.
- PLAN's absurd ends bound the rise only from above, so this is not absurd. But it is not as
  predicted: the tank sits lower in the heap than either bound.

**KL4, by its letter.**
- In the pivot runs: 54, 3 and 23 steps. In one straight run: 2.
- Of pivot-0's 54 steps, 15 touch the run face at that step (3 of them the stop too), and 39 touch
  no tank collider.

**KL2 fires** in the pivot runs.
- With the tank at rest (hull under 0.05 m/s), verdicts flip 182 to 2,326 times.
- 182 to 659 piece-steps lie freed under a station.

**KL5 fires.**
- 1,616 flips change the flipping piece's own vertical impulse into the hull by more than
  388 N·s. Of those, 794 are pinned to freed, 742 freed to pinned, 61 none to pinned, and 19
  pinned to none. The median step is 675 to 1,092 N·s, by direction.
- Each step splits into the support's part (its patches) and the solver's part (its rows):
  - **1,170 lead with the support's spring**, stepping in at a pin or out at a release, up to
    6,555 N·s. A free piece loads the hull through the run's rows instead, and those do not take
    the load over at the same value.
  - **250 lead with the solver's rows on the pinned side**, rows a pin makes rigid: 118 to
    pinned, where the solver's part rises and the stop's row carries it (up to 36,784 N·s), and
    132 to freed, where the solver's part falls (up to 28,087 N·s). The probe does not record the
    pinned step's rows for those. With the run's rows set aside, they are the stop's, a side
    plate's or the hull's.
  - **116 lead with the run's rows**, set aside at a pin or taking over at a release at another
    value than the support's.
  - **80 start or end with no verdict.**
- The largest, impulses as (support, solver) in N·s:
  - **pivot-0, t209, freed to pinned:** (0, 463) → (1,611, 35,636). The stop's row carried
    38,180 N·s, its deepest point 8 mm short of touching as the narrow phase read it.
  - **seed 1, t113, pinned to freed:** (108, 28,217) → (0, 238).
  - **seed 2, t130, pinned to freed:** (1,965, 17,465) → (0, 357).
- **R1 (PLAN: a rigid face found inside a piece at a flip) is rare here.** The 254 stop rows at
  flips to pinned have a median overlap of −0.3 mm, and 4 pass 20 mm.

**KL1 fires.**
- The worst step passes the push-out by 17.995 to 29.906 mm in five runs. In each:
  - the support is a pinned piece;
  - the piece moves 0.09 to 0.30 m/s;
  - it touches the run face, whose rows stand aside.
  In four of the five, the piece was pinned the step before; in pivot-1 it was freed.
- In straight-1, a touching point of a pinned piece moved 132 mm across a fixed support in one
  step. The piece ended the step at 0.10 m/s, and touched no tank collider.
- Not separated: what moves a pinned piece past a pinned support. The pin fits a pinned piece's
  velocity to its supports'. But the rows between two pinned pieces are equal-rank rows, so a
  push-out between them moves both. The reader does not list a pinned neighbour above or beside
  the piece as a support.
- **What would separate it:** at the worst steps, every pair of the piece, with its overlap and
  impulse.

**The pin's cost.**
- The pin's stage now covers the pin and `assign`. Its mean is 75 to 209 µs a step (wall; CPU
  alike), with p99 at most 543 µs and max 937 µs.
- Conditions: the `edit` profile, with three worlds stepping at once. Two runs of the same build
  differ by up to 14 % (pivot-2: 184 and 209 µs).
- **The 1.6 ms line is clear by 7.7 times** (DERIVED). Fix round 1's pin alone read 6 to 25 µs
  over every step. `assign`'s share is not separated.

**The sleep line still cannot be read.** All 63 pieces are awake at each run's first step, as in
fix round 1. In the straight runs the tank sleeps beyond the heap with all 63 still awake, so the
line cannot tell whether the tank kept them so.

## Owner go: KL1, the pose reader

**The reader** (`park_probe.rs`, `kl1_at`).
- **What it reads:** per pinned piece and step, each point where the piece touches a support:
  fixed matter, or a pinned body whose centre lies lower (the pin's chain). It leaves out the tank
  and free neighbours.
- **What it compares:** the point moved with the piece over the step, past the same point moved
  with its support.
- **Its allowance:** the push-out of the point's sink over the step, `1 − (1 − mass_scale·bias·h)^6`
  of the sink. That is 0.356 across ranks or on fixed matter, and 0.196 between equal ranks
  (DERIVED, READ `solver/contact/mod.rs`).
- **A construction's piece holds its shapes as child colliders** (`construction::breakage`). The
  reader walks the body's colliders.

**Fixture 1** (+0.0 start; the other starts agree).
- **At the first pinned steps,** every piece passes its allowance:

  | piece | excess (mm) | step |
  |---|---|---|
  | board | 0.0135 | t71 |
  | half | 0.016 | t70 |
  | quarter | 0.043 | t70 |
  | eighth | 0.055 | t70 |
  | stack's board | 0.078 (0.329 mm along the normal, against 0.252) | t65 |
  | stack's bricks | 0.028 and 0.040 | t65 |

  Steps over, all from t65 to t76: the eighth 6, the quarter 7, and the stack 18 to 22 of 858
  piece-steps.
- **By its size, the cause is the cold restart** (not tested apart). A piece whose pairs start
  cold sinks before its rows catch it. The stack's board sank 0.33 mm, near one substep's fall
  from rest as the solver integrates it: `g·h²` = 0.27 mm (DERIVED, h = 5.21 ms).
- **The long board and its half creep** at their worst point in every pinned step: the board
  0.0027 mm a step across the normal (0.086 mm/s, DERIVED) against an allowance of 0.00001 mm,
  the half 0.0059 mm past an allowance of 0.0013 mm.
- **Both creep the same amount while free, before touch** (t10, t60, t68). The creep is their
  resting contact with the ground, and the pin carries it unchanged.
- **Once parked,** the quarter, the eighth and the stack show no excess.

**Fixtures 2 and 3:** above.

## Owner go: KL5, settled

**The reading** is the flipping piece's own step: the change, at the flip, of the vertical impulse
that piece handed the hull. It counts both the support's patches on the piece's colliders and the
solver's rows with it (`into_hull`).

**Why that reading:**
- The hull's second difference mixes the flip with every other contact.
- In fixture 2, the static chunk kicks the hull 2,129 to 2,761 N·s at the ledge, with no flip.
  The loose chunk kicks it 2,174 to 2,702 N·s at its release flip, whose own step is 0.

**By it:**
- fixture 1: no flip after release;
- fixture 2: 218 to 225 N·s at the pin and 0 at the release, so clear;
- fixture 3: up to 36,784 N·s, so it fires.

## Owner go: the two reds

**`contact_law_roll_kick_decays`: the stance.**
- The test parks a freshly spawned tank on the map's ground. With the run's droop prism in the
  stance, the spawn stood up to 0.1726 m higher, and the third-second roll RMS read
  0.00549 rad/s.
- With the stance read from the stops and side plates, it reads 0.00274 rad/s, as on the parent
  code. The bound is 0.003.

**`a_holding_brake_holds_on_a_solver_slab`: a knife-edge first contact.**
- The slab lay on `Debris`, which the sampled support admits since the pinning slice. In the
  fixture's first steps, the support's grip field reads the slab: its digest differs at t0 to t2,
  and the start pose moves 0.48 mm.
- The hold then slips in about six bursts instead of one: 19 ticks of belt motion against 3.
  It travels 40.4 mm against 8.9 mm.
- **From starts nudged 0.5 mm either way,** the `Debris` slab and a slab the support never admits
  give the same travel, bit for bit: 0.0005 to 11.6 mm over the four constructions.
- **The fix:**
  - The test's premise is that the belt face alone meets the slab. The slab now lies on `Default`
    alone, which the support does not admit, so the premise holds by construction.
  - The bound did not move.
- **Fix round 1's claim** that the support reads no contact on the slab held after the first
  steps only.
- **Seen beside it:** across nudged starts, the held brake travels 0.0005 to 11.6 mm. The figure
  is set by how many slip bursts the trajectory meets. The bound of 19.8 mm allows about two
  (DERIVED: against the 8.9 mm of the one-burst hold).

## Owner go: what the design would need

The heap's KL2 and KL5 share one mechanism, read from the `HEAP-FLIP` lines (fixture 3 above).

1. **Under a station, a verdict alternates while the tank rests:** 794 pinned-to-freed and 742
   freed-to-pinned flips past the line.
2. **Each flip swaps what carries the piece's load to the hull.**
   - Pinned: the support's spring, at the station's compression, and the stop's row, rigid
     because the piece ranks as fixed matter does.
   - Freed: the run's rows, clamped at the station's law at the run's own overlap, and the stop's
     row, soft at the piece's mass.
   - Neither pair hands over at one value. The support's part leads 1,170 flips. The pinned side's
     rigid rows lead 250, the largest among them.
3. **So each flip moves the load that the next verdict judges.** That is PLAN's R3 (the stop's
   press on a pinned piece is in neither the pin's wrench nor its deliveries), now measured.

**What would remove them, in the design's own terms:**
- **One stop law across the verdict.** This is the stop as the support law's last slope (PLAN
  section 4): the stop's force on a piece follows its overlap, whichever face answers it.
  - Its rate stays `Unknown` until sourced.
  - The explicit step bounds it: under 233 MN/m for the whole hull (DERIVED in PLAN).
- **The stop's press in the pin's wrench,** so a verdict judges the load that a pinned piece will
  bear.
- **A hand-over at one value wherever a piece lies.** The run's clamp is the support law at the
  run's overlap with the piece. The support's spring acts at the station's compression (READ
  `run_face`'s module doc). The two agree only where those depths do. Fixture 2 pinned its chunk
  with the support bearing 0 N on it, where the run's rows had carried 9.9 to 12.0 kN (DERIVED:
  309 to 374 N·s a step). The heap's 1,170 support-led flips step across the same two laws.
- **A cold restart only for pairs whose ranks change relative to each other.** A piece's rows on
  fixed matter, and between pieces pinned in the same step, keep their meaning across the rank,
  so those rows could stay warm. That is what the first-step sink (KL1 in fixtures 1 and 2)
  would need, if the cold restart is its cause.
- **For the heap's KL1:** the pin's fit holds a piece to its chain, but the solver's rows inside
  the chain are equal-rank rows. The design would need the chain's order in its rows, or a reading
  that shows the motion is something else. This one is not separated.

## Owner go: corrections to earlier sections

- **The first round's brake lead** ("The slab is pinned now…") is wrong. A static slab is never
  judged. The cause is above.
- **Fix round 1's fixture 3 column "tank colliders touched"** read none, and with it the claim
  that the pieces passing the speed line "touch no tank collider".
  - Both used a reader that paired the piece's body. A construction's piece holds its shapes as
    children, so that reader saw no pair.
  - Its KL1 on the heap read nothing for the same reason.
  - Every reader now walks the body's colliders.
- **The tables in this folder are this round's.** Fix round 1's are at `cf66e1248`.

## Fix round 1: verdict

- **Under a weight-bounded press, the stack fires no kill line, but the run face shoves the hull
  0.64 m sideways off it, and the same stack static does the same** (0.58 m). The cause is the
  run face's datum, not the pin.
- **Fixture 2 pins as DESIGN says** (tips free, lands, pins, released at rest). Two lines fire by
  their letter: the speed line, through gravity alone, in 2 of 3 starts; and one alternation in
  every start. KL5 fires by its letter at the flips, but the static control kicks the hull as hard.
- **Fixture 3 launches the hull in every seed**, to 10.5, 27.6 and 16.8 m/s, rising 1.60 m in one.
  The cause is two pinned pieces gripping the run face from either side: DESIGN's risk 3, the
  wedge, in the face's own rows. **The pin's cost is clear**: 86 µs at the worst run's mean
  against the 1.6 ms line.
- **KL1's allowance cannot be derived as asked:** the probe reads a velocity that the push-out
  never leaves. The board's +0.11 mm/s at its first pinned step stays a finding.
- **Tests:**
  - The four sleep tests pass under a stated rest rule.
  - The two solver-carried scenes are settled: one deleted, one rewritten.
  - **The brake and roll tests stay red, causes not found.** Both were within their bounds on
    the build's parent code; the build moved them.
- **The cold restart is a change to DESIGN section 1** (below).
- **Nothing was patched to meet a line, and no number was tuned.**

## Fix round 1: fixture 1 under a weight-bounded press (MEASURED, three starts)

**The crane.** A critically damped 2 Hz spring at the centre of mass pulls toward a target height,
which holds for 1 s and then sinks at 0.1 m/s. Its force is clamped to between zero and the hull's
weight, so it never pushes down and never lifts more than the weight. It lets go when its spring
alone would hold nothing, and the supports then carry the weight.

Two earlier rules were rejected:
- Release when the whole force reached zero: the damper alone zeroed it at a transient and dropped
  the hull, giving KL4 3.97 m/s.
- A ceiling ramped down from first touch: the hull fell at 0.6 m/s.

**The single pieces (board, half, quarter, eighth).** Each is pinned from touch to the end (224
steps, no change). The hull parks 0.622 mm over rest, as over the fixed board (0.622). KL4 is at
most 0.0004 m/s, and KL5 sees no change. The board's KL1 is 0.78 mm/s at t71, its first pinned
step, against 0.67 to 0.68: +0.10 to +0.11. Under the first round's kinematic press it read
0.40 mm/s, so this residual depends on how the hull arrives.

**The board on two bricks.**
- By letter, every kill line is clear:
  - KL1: 0.06 mm/s against 0.14 to 0.15.
  - KL4: 0.152 m/s.
  - KL2: no change once parked.
  - KL5: no change after release.
- KL2 is clear only because the hull no longer stands on the stack. It is shoved 0.64 m sideways
  and parks on the ground (0.042 mm over rest), with the stack in no station's reach (194 steps
  with no verdict).
- **The same stack static** (`bricks fixed`) does the same: shoved 0.58 m, parked 0.042 mm over
  rest, pitch 0.3046° against 0.3029°. The pin is not the cause.

**The mechanism.**
1. A row on a pinned piece or fixed matter starts at the stroke's end: droop 0.1726 m (MEASURED)
   plus `bump_stop` 0.200 m (READ `tiger_1.tank.ron`), 0.3726 m. The rows sat 186 to 276 mm deep
   and took nothing (J 0), as designed.
2. At t167 (loose; t161 static), brick 2's narrow-phase normal turned from (0.03, −1, 0) to
   (+1, 0, 0) at 186 mm (156 mm) of overlap.
3. The stroke's shift is `stroke × max(n·out, 0)` (READ `run_face::datum`). For a lateral normal it
   is zero, so the whole overlap was solved in one step, sideways:
   - brick 2: J 396,489 N·s (283,982), moving the hull 52 mm (41 mm) in that step;
   - then the board: J 598,096 N·s (475,076).

**This is the law's: report, no patch.** The run face's datum lives along the link's outward
normal, while the narrow phase picks the normal. A solid sunk into deeper than its overlap across
the face flips that normal, and the stroke vanishes.

## Fix round 1: fixture 2, the chunk on end (MEASURED, three starts and a static control)

**The chunk** is house_1's lightest masonry: 0.25 × 0.741 × 0.259 m, 88.5 kg, stood on its smallest
face 0.3 m ahead of the belt loop's front under the right run. The tank creeps into it at throttle
0.3. Every start follows the same course:
1. From t96 the stop and run push the chunk over, with no verdict (no station bears on it).
2. It lands lying at t132, its centre 0.129 m up, at rest.
3. The run reaches it 35 mm deep: pinned at t140.
4. At t141 the hull is kicked back and the station lifts off. The chunk is released (no verdict)
   and moves at 0.08 to 0.10 m/s as the run's overlap is pushed out.
5. It is pinned again at t146 and held until the run leaves (t316 to t323), then released at rest.

Each absurd end:
- **The speed line fires in 2 of 3 starts, from gravity.** The fastest speeds are 1.950, 1.769 and
  1.930 m/s against lines of 1.846, 1.840 and 1.846. Each is reached in the free topple (t129 to
  t130), with no verdict.
  - DERIVED: this chunk toppling freely about its edge reaches 1.88 m/s at its centre (I =
    m(a² + b²)/3 about the edge, with a 0.241 m drop).
  - The line sits below what gravity alone gives a piece this tall.
- **The verdict alternates once in every start**: pinned, released, pinned, t140 to t146. The
  chunk is at rest at both pins, and moves only in between, from the push-out.
- **KL5 fires by its letter at the flips**, at 10.8 to 15.5 kN·s.
  - The static control is the chunk lying static where the loose one landed. It kicks the hull
    10.5 to 17.9 kN·s per step as the run climbs it, with no flip at all.
  - Steps over 388 N·s: 89 static against 88 loose.
  - The line cannot tell a flip from a ledge, and the flip adds nothing fixed matter does not.

## Fix round 1: fixture 3, the house heap (MEASURED, seeds 0 to 2)

The heap is BUILD-B's house heap, driven straight through and pivoted on its middle. The pivot's
approach is the straight drive up to the middle, so each seed is one trajectory to there.

| reading | seed 0 | seed 1 | seed 2 |
|---|---|---|---|
| hull's fastest (m/s, step) | 10.48 (t98) | 27.58 (t150) | 16.81 (t214) |
| hull's highest rise (m; fixed heap 0.94) | 0.42 straight, 0.31 pivot | 1.604 | 0.32 |
| fastest piece (m/s) | 17.97 | 7.41 | 23.47 |
| steps the fastest piece passes hull + 1.25 m/s | 107 to 109 | 2 | 168 to 178 |
| piece-steps freed under a footprint | 307 to 842 | 76 | 351 |
| pin's mean over steps that judge (µs, wall) | 12.8 to 86.1 | 50 to 51 | 68 |

**What fires.** A rise past 0.94 m (seed 1) and the speed line (every seed). The pieces that pass
the speed line touch no tank collider at that step: they were flung earlier. All 63 heap pieces
are awake at the drive's first step and at its end, so the sleep line cannot read the tank's
leaving. In the straight runs the tank sleeps beyond the heap.

**The mechanism** (seed 1, t149 to t150, read from `ContactTransfers`):
1. The run face has rows on two pinned pieces, one on either side of it, with normals (±0.99, 0,
   ±0.1).
2. Each carries 0.2 to 0.54 GN, pushing either way.
3. Their imbalance is +44 MN across the hull over the step, which is the +23.3 m/s it gained.

Two facts combine:
- A lateral row carries no stroke shift (as on the stack).
- `run_face::bound` leaves a pinned piece's rows unclamped, by design ("as the stop answers
  ground").

So two immovable pieces flanking the face form a vise that the solver answers with unbounded
force. This is DESIGN risk 3, *the wedge* ("Not excluded. The remedy, if the heap probe shows it:
the stop as the support law's last slope"), here in the run face's own rows. The heap probe shows
it. The remedy is DESIGN's fork, and it is not built here.

**The pin's cost.**
- Mean over the steps that judge pieces: 12.8 to 86.1 µs per run, wall, with CPU time alike.
  Largest single step: 448 µs. Mean over every step: 6 to 25 µs.
- Conditions: the `edit` profile (the crate at opt-level 1), with three worlds stepping at once.
- **The 1.6 ms line is clear by 18 times** at the worst run's mean.

## Fix round 1: KL1's allowance

**What the solver does to a resting overlap** (READ `normal_part.rs:170-193`):
- The biased pass drives the normal speed to the push-out speed, softness bias × overlap. The
  positions then integrate it.
- The relax pass is rigid and unbiased (`-effective_mass * normal_speed`). It takes the push-out
  back out of the velocity before the substep ends.

So the push-out moves a piece's pose at rate × sink, but leaves no velocity after the step.

**The probe reads velocity.** It reads the fastest touching point's speed from `LinearVelocity`
and `AngularVelocity` after the step, where DESIGN's line reads the pose. The old allowance
(rate × sink) therefore bounds a quantity this reading never contains.

**What the board leaves at its first pinned step is something else:** the unconverged residual of
one relax iteration over the piece's coupled points, started cold. I could not bound that from the
solver's coefficients alone, because it depends on the points' coupling. No Resolution is derived,
and the line is not widened. The board's 0.78 mm/s is a finding.

**Next step:** a pose reader (Δpose of the touching point past its supports, per step), which the
push-out allowance fits by construction.

## Fix round 1: the eight tests

**Sleep: four tests, now green** (`27b9d2f54`).
- **The rule:** a tank rests on supports that do not move. A pinned piece is one when its chain
  ends at fixed matter or standing construction alone (`Pins::rests`). A chain ending on a hull is
  not, because that hull is not. Standing construction that gives way still vetoes rest through
  its ask.
- **How they come to rest:** Avian sleeps the tank and the pinned pile together. The run face's
  pairs join them in one island, and the pin holds every pinned piece at its supports' velocity,
  which is zero here.
- **What wakes them:** anything that wakes the island. That means drive demand through the belts'
  hold, a body striking any member, or the construction under a chain end giving way.
- **The verdict need not run while they sleep, and does not.**
  - A sleeping tank has no pass, so no station bears on the pile, and the pin returns its pieces
    to free rank.
  - That neither wakes them nor moves them:
    - Avian wakes on pose, velocity, sleep-timer, force and gravity-scale changes, and a rank is
      none of these (READ `islands/sleeping.rs:635-661`).
    - A sleeping body is not solved.
  - The first awake step judges the pile again before the solver. Its pairs start cold there,
    which is the first pinned step's residual.

**`a_holding_brake_holds_on_a_solver_slab`: still red, cause not found.**
- **It is not the grip cap.** The slab is static, so `held` gives it no cap. The fixture's sampled
  support reads no contact on it at any step (MEASURED, by a diagnostic print), so the solver alone
  carries it, as the test intends.
- **At the build's parent code** (`63588eb73`), the failing arm (15°, friction cleared each
  substep, half the rating) slides its brake too, but travels 8.9 mm, under the 19.8 mm bound.
- **On the build it travels 40.4 mm**, 2.04 times the bound. That is the test's own mutant
  signature: the face's friction solved in the relax pass alone.
- **The build's changes on this path:**
  - the compliant branch deleted from the fork's normal part, which is inert here (compliant was
    false);
  - `reaction_bound::locate` losing its order after the deleted law writer.
- Neither has been shown to be the cause.

**`contact_law_roll_kick_decays`: still red, cause not found.** The third-second roll RMS is
0.00274 rad/s on the parent code, inside its 0.003 bound with little room. On the build it is
0.00549.

**`solver_friction_readout_matches_hull_momentum_on_loose_pieces`: deleted** (`7f9eb8c50`).
- **Its invariant** was the momentum balance of a hull carried by the belts' solver rows alone, on
  loose pieces.
- **Pinning removed that carriage.** A piece that carries a hull is pinned and read by the sampled
  support. A free piece is one that cannot return the load.
- That a delivered exchange is read once stays guarded by
  `track::sim::tests::solver_contact_history_does_not_charge_a_belt_again`.

**`a_retired_piece_ends_its_probe_track`: rewritten** (`7f9eb8c50`). It keeps its invariant, on a
block the belts meet free as the tank creeps into it.

## Fix round 1: a change to DESIGN section 1, the cold restart

**Section 1 today:** "On the step it becomes pinned, its rows with its supports start cold. Rows
with free neighbours keep what they store."

**It should read:** "On any step its rank changes, either way, every pair of the piece starts cold:
what a pair stores, it took under the other rank."

**The evidence** (MEASURED, first round):
- Under DESIGN's rule, the stack's board was freed at t176 under a 193 N load and left at
  6.52 m/s. It still carried the impulses it had stored at rank 1 against the hull's weight.
- With every pair of a changed piece cold, the same scene's fastest piece from touch is 0.56 m/s.

The build keeps this rule (`pin::commit` returns the changed pieces, and `pin` zeroes every warm
start of their pairs).

## First round: stopped at fixture 1

- **Fixture 1(c), the board on two bricks, fires KL1, KL2 and KL5 in all three starts.** Per the
  brief I stopped there: fixtures 2 and 3 are not run and the pin's cost is not measured.
- **Fixture 1(a), the board, fires KL1 by its letter**, by 0.08 to 0.11 mm/s at its first pinned
  step, the size of the board's own resting residual (below). The allowance is not widened.
- **The quarter (7.4 kg) and the 3.7 kg eighth break no kill line, in any start.** Neither does the
  half. Each is pinned from first touch to the end with no verdict change, and the hull parks over
  each as over the fixed board.
- **Eight targeted tests fail** on this build (listed below). The same code without this build,
  `faf1491bd`, passed CI's full suite (READ: `ci.yml` runs `cargo test --workspace`; no commit
  touches `src/`, `vendor/`, `assets/` or `Cargo.lock` between it and this lane's base).
- A piece on a piece pins: the board pinned on pinned bricks through the chain in every start. The
  brief's deletion step is done.

## Fixture 1, the final law (MEASURED, three nudged starts each)

Ranges are over the three starts. Per-start rows: `pinning-slice-1-2026-12-11/fixture-1-tables.md`.
The hull is 57,000 kg (READ: the probe's setup line, fixture data). Each piece is 0.050 × 0.200 m
in section, under a 172.6 mm droop travel (MEASURED, printed by the probe). Verdict steps count
from first touch: pinned, freed, or no station bearing on the piece.

| piece | first touch, release (tick) | verdict steps | changes from touch; parked | KL1: worst speed past supports vs allowance (mm/s) | KL4: fastest from touch (m/s) | fastest before touch (m/s) |
|---|---|---|---|---|---|---|
| board, 6.60 m, 29.57 kg | 73, 141 | 197 / 0 / 0 | 0; 0 | 0.39 to 0.41 vs 0.27 to 0.33: **fires** | 0.0004 | 0.0246 to 0.0248 |
| half, 3.30 m, 14.78 kg | 73, 141 | 197 / 0 / 0 | 0; 0 | 0.00 to 0.03 vs 0.01 to 0.08 | 0.0000 | 0.0181 to 0.0195 |
| quarter, 1.65 m, 7.39 kg | 73, 141 | 197 / 0 / 0 | 0; 0 | 0.01 vs 0.65 | 0.0000 | 0.0011 to 0.0014 |
| eighth, 0.825 m, 3.70 kg | 73, 141 | 197 / 0 / 0 | 0; 0 | 0.20 vs 2.95 | 0.0001 | 0.0022 to 0.0023 |
| fixed board | 73, 141 | never judged | none | none | 0.0000 | 0.0000 |
| board on two bricks, top 0.301 m | 67, 164 | board 113 to 116 / 2 / 108 to 111; brick 1 219 / 7 / 0; brick 2 127 to 129 / 0 / 97 to 99 | board 9, bricks 2 and 29 to 31; **14** | 20.4 to 25.5 vs 19.4 (t168): **fires** | 0.5585 to 0.5603 | 1.2552 to 1.2559 |

| piece | parked height over rest (mm) | jitter: sd; largest step (mm) | parked pitch (°) | KL5: kicks at verdict changes after release (N·s) | largest parked kick (N·s) |
|---|---|---|---|---|---|
| board | 0.623 to 0.624 | 0.0131; 0.0144 | 0.3038 to 0.3039 | no change | 2.1 |
| half | 0.623 to 0.624 | 0.0131; 0.0144 | 0.3038 | no change | 2.1 |
| quarter | 0.622 to 0.624 | 0.0131; 0.0144 | 0.3038 to 0.3039 | no change | 2.1 |
| eighth | 0.622 to 0.624 | 0.0131; 0.0144 | 0.3038 to 0.3039 | no change | 2.1 |
| fixed board | 0.623 to 0.624 | 0.0131; 0.0148 | 0.3038 | no change | 2.1 |
| board on two bricks | 6.51 to 6.89 | 0.22 to 0.37; 0.11 to 0.23 | 0.4245 to 0.4326 | first two 2,046 to 4,864; largest 6,352 to 6,456: **fires** | 57.8 to 622.3 |

**Each kill line:**
- **KL1 fires** on the board, by 0.08 to 0.11 mm/s at t73, its first pinned step, where its sink
  is 0.02 mm (DERIVED: allowance over 13.98/s). This is the size of the board's own resting
  residual. Before any touch, resting under gravity alone, it moved 0.50 mm/s past the ground at
  a 0.063 mm sink, inside that step's 0.88 mm/s (MEASURED in an earlier run of this probe, before
  its touching-point and support filters). The written allowance leaves that residual out.
  KL1 also fires on the stack, below.
- **KL2 fires** on the stack (14 verdict changes once parked). It is clear on every single piece.
- **KL3 is clear.** Over the loose board and over the fixed board the hull parks within 0.001 mm
  and 0.0001° of the same pose, against a jitter sd of 0.0131 mm.
- **KL4 is clear from touch.** The fastest is the stack's 0.56 m/s. The stack's board reads
  1.2552 to 1.2559 m/s before any touch, past the line by 5 to 6 mm/s. That is the fixture
  settling: the board lies by one end on the bricks, spawned level, and its far end falls to the
  ground under gravity, with the run still clear.
- **KL5 fires** on the stack. It is clear on every single piece, whose verdict never changes.

## Fixture 1(c): what happened (MEASURED: per-tick traces of the probe, +0.0 start)

- **t67 to t163:** the crane holds the hull's centre height and lowers it at 0.1 m/s, whatever its
  contacts push. It drives the right run past the end of its travel onto the pinned stack: the
  run rows on the board read 239 to 263 mm deep from t160 to t164, against 172.6 mm of travel.
  The hull's weight alone never makes that press. The crane lets go only when the supports return
  the full weight over a step, and with one side on the stack that comes late.
- **t164, release:** the hull, perched past its stop on one side, rolls off the stack. It drops
  0.23 m to the ground in 0.53 s (t164 to t181), rolling up to 3.7°.
- **While it falls:**
  - The verdicts flip as the stack's load comes and goes; that is KL2.
  - The hull's vertical momentum steps by 2,000 to 6,500 N·s at those flips; that is KL5.
  - The pinned board moves 20 to 26 mm/s past its pinned bricks at t168, four steps after release;
    that is KL1.
  - The stack is squeezed from under the belt at up to 0.56 m/s.

Reading: 1(c) as built does not separate the law from the crane. The crane fixes the hull's
height, so the probe, not the hull's weight, sets the press that perches the hull past its stop.
Before any law change, the next step is to re-read 1(c) with a lowering the hull's weight bounds:
a crane that carries only what the supports do not.

## Two law changes beyond the design: one kept, one reverted

1. **Kept: a step that changes a piece's rank starts all of that piece's pairs cold, in both
   directions** (`pin::commit` returns the pieces whose rank changed; `pin` zeroes every warm
   start of their pairs). DESIGN starts cold only a newly pinned piece's pairs with its supports:
   "Rows with free neighbours keep what they store".
   - Under that rule, the stack's board was freed at t176 under a 193 N load and left at
     6.52 m/s (MEASURED). It still carried the impulses its pairs had stored at rank 1 against the
     hull's weight.
   - With every pair of a changed piece cold, the same scene's fastest piece from touch is
     0.56 m/s (MEASURED).
   - What a pair stores is what it took under the other rank, so a rank change makes it stale both
     ways. No number is involved.
2. **Tried and reverted: only touching points (penetration ≥ 0) as rests, a speculative point
   being air.**
   - On the stack it left no verdict changing once parked (0 against 14).
   - The half was judged free on every step.
   - The board was free for 171 of 198 steps in the +0.5 start and parked 1.69 mm below its
     rest, 2.32 mm below the fixed board, so KL3 fired.
   - A resting piece's points sit a hair either side of zero, and the verdict followed the sign.
     The law keeps DESIGN's letter: every point the narrow phase reports.

## Probe decisions

- **The crane.** The probe sets the hull's centre height each step, lowering it at 0.1 m/s with
  its vertical velocity at -0.1 m/s. It runs at zero gravity scale, with sleeping disabled
  throughout.
  - It lets go on the first step the supports return the full weight (the hull's vertical
    velocity gains g·Δt over the step), and the hull parks for 4 s after.
  - Rejected: a velocity-written crane, which never let go (the hull hung at 82 mm). Also
    rejected: letting go at first contact, which dropped the hull at 1.38 m/s.
  - Sleeping is disabled because the fixed board's tank fell asleep mid-swing (0.029 m/s, 2.71 mm
    over rest), freezing that pose.
- **First touch** is a point past zero penetration, a station's load, or a pin, never a
  speculative point.
- **KL1** reads a pinned piece's touching points against its supports: fixed matter, or a body
  whose centre lies lower, which is the pin's own chain. Its allowance is the push-out rate of the
  pair the piece sinks deepest into: 13.98/s across ranks or against fixed matter, and 7.26/s
  between equal ranks. Both are DERIVED from Avian's 48 Hz and 24 Hz softness at ζ 10 (READ:
  `solver/plugin.rs:640-646`, `solver/contact/mod.rs:182-186`).
- **KL5** reads the second difference of the hull's vertical momentum at each verdict change
  after release. While the crane holds the hull it resets that momentum every step, so a reading
  before release would measure the crane.
- **The parked window** for KL2, KL3 and KL5 is the last 2 s of the 4 s after release.

## Targeted tests: eight red (MEASURED, first round; fix round 1 settles six, above)

The run covers `track::`, `debris`, `avian_ext`, `tests::avian_`, `doc_citations`, `flow_boundary`,
`net_boundary`, `construction::breakage`, `cost::`, `net::contact_census`, `net::server_stats`,
`tank::spawn`, `net::protocol` and `headless_test`: 813 pass, 8 fail, the pin's four tests among
the passes. `overmatch-server` checks without default features. The leads below are READ, not
confirmed.

| test | message | lead |
|---|---|---|
| `track::sim::tests::a_holding_brake_holds_on_a_solver_slab` | a held brake leaks less than its substeps' free slide, 0.0198 m: travel 0.0404, sliding | The slab is pinned now, so the brake holds it through the sampled support at the pin's grip, not through the solver. |
| `headless_test::contact_law_roll_kick_decays` | third-second roll RMS 0.00549 rad/s against its 0.003 bound | None found. |
| `headless_test::track_scorecard::a_parked_tank_rests_with_its_pile_whatever_carries_it`, `a_tank_asleep_on_loose_pieces_wakes_on_drive_demand`, `drive_demand_wakes_a_resting_tank_within_its_tick` | a parked tank with no demand must come to rest | The pass finds a tank at rest only on fixed supports (`track::contact`'s module doc). A pinned piece is a dynamic body, and DESIGN does not say how a pinned pile rests (ADR-0041: a tank at rest sleeps whatever carries it). |
| `…::a_tank_on_loose_pieces_wakes_for_either_coasting_belt_without_a_command` | a tank with no demand must settle into sleep | As above. |
| `…::solver_friction_readout_matches_hull_momentum_on_loose_pieces` | the sampled support carried the hull at tick 0 | Its scene needs the hull carried through the solver on pieces. That is the premise pinning replaces: it needs free pieces, or a readout that includes the pin's grip. |
| `…::belt_friction::a_retired_piece_ends_its_probe_track` | the slab bears the belts | The same premise: the slab is pinned from its first step, so no solver row of the belts bears it. It passed under the reverted touching-point law, which judged the slab free on that step. |

## What was deleted (MEASURED where counted)

- **The fork's compliant contact**: `ContactNormalPart`'s `compliant` and `spring`, their
  initialisers and `solve_impulse`'s two arms, in
  `vendor/avian3d-0.8.0-overmatch/src/dynamics/solver/contact/normal_part.rs`, and its section of
  `OVERMATCH_PATCH.md`.
  - Fork lines, counted by `diff --minimal -ruN` of `src/` against the published crate: 1,271 →
    1,246 in all, and 1,193 → 1,168 in upstream files. The fork-only `stationary_miss.rs` stays at
    78.
  - The 25 lines match the section's own count.
- **The game's seam and guard**: `src/avian_ext/compliance.rs` and
  `src/tests/avian_compliant_contact.rs`, their module lines, the two orderings after
  `apply_laws`, and two test fixtures' `compliant` and `spring` fields.
- **`upstream/avian-compliant-contact.md`**, a record pointing at the archived investigation,
  which stays.
- **The soft run's law**: `soft_run.rs` is now `run_face.rs`, with the station's impulse clamp in
  place of the compliant law. `rubble.rs`'s clause is gone too.

## Other decisions

- **Docs:**
  - ADR-0041 is amended in place.
  - The glossary's *Soft run* becomes *Run face*, *Pinned piece* is added, and *Compliant contact*
    is gone.
  - `track-contact.md`'s channel row is restated, with a pointer above *The soft run*.
- **Backlog row `driving-22` is closed.** Its file and its law are gone. Its question, whether a
  hull should high-centre on a heap that size, is fixture 3's reading; fix round 1 ran it, and
  the run face's vise launch dominates it.
- **The eighth's fixture commit carried a stray pure rename** (`soft_run.rs` → `run_face.rs`) from
  the build. It was rebuilt without it, as `63588eb73`, and the rename moved into the build's
  commit.

## How to re-run the fixtures

1. **Wire the probes.** From the bay, run
   `git apply .agents/scratch/pinning-slice-1-2026-12-11/wire-probes.patch`, then
   `cp .agents/scratch/pinning-slice-1-2026-12-11/park_probe.rs src/headless_test/track_scorecard/`.
   The patch fits this lane's tip after fix round 2 (`08c576dbd`), and wires the gate print:
   the `HEAP-GATE` and `HEAP-LEFT` lines. The probe also prints what the contact reading reports
   through rows of zero effective mass (`weightless`), the hull proxies' share of the tank's weight
   (`belly`), and the rests by kind of KL1's worst piece (`kl1_who`). (a)'s patch and probe are at
   `bdcab4022`, (b)'s at `440ffe293`, the lens round's at `60704b5db`; `arm-a.patch` is arm A's,
   on `46ffa221e`.
2. **Run one fixture**, with no game running (`pgrep -x overmatch-server`, `pgrep -x overmatch`).
   Run
   `OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1 scripts/serial-cargo test --lib --features dev_ui,bitprobe -- --ignored --nocapture --exact headless_test::track_scorecard::park_probe::<test> > tmp/<out>.txt 2>&1`.
   `<test>` is one of:
   - `park_probe` for fixture 1;
   - `chunk_probe` for fixture 2;
   - `heap_probe` for fixture 3, which also prints a `HEAP-FLIP` line at each step where a
     flipping piece's own impulse into the hull changes by more than KL5's line;
   - `wake_probe` for fixture 4, the wake on the heap after each pivot run.

   Each takes 10 to 35 s after the build (MEASURED). Fixture 1 reruns gave the same tables, bit
   for bit (MEASURED in the first round: two runs of its final law).
3. **Make the tables.** Run `python3 .agents/scratch/pinning-slice-1-2026-12-11/<reader>.py tmp/<out>.txt`.
   `<reader>` is one of:
   - `park_table` for fixture 1;
   - `chunk_table` for fixture 2;
   - `heap_table` for fixture 3, with the hull proxies' share of the weight; `held_table` reads
     (b)'s gate print, from (b)'s probe at `440ffe293`;
   - `wake_table` for fixture 4.

   The tables of this round are `fixture-1-tables.md`, `fixture-2-table.md` and
   `fixture-3-table.md`; (b)'s are `held-tables.md`, (a)'s on the merged tree
   `a-merged-tables.md`, the lens round's `lens-round-tables.md`, and fix round 2's
   `fix-round-2-tables.md`.
4. **Unwire before committing.** Restore the patched sources (`git restore`) and remove the copied
   probe.
