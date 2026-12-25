# Does the game need pinning? Verdict from the two-arm run (2026-12-25)
Subject: the game's tank driving physics, how tracks push loose rubble (game state only).
Source: commit `b00028bc7` (unmerged), its results under `tmp/orchestrator/out/pin-need-b00028bc7/`, and the push probe's log
of `fb0adc4cd`. Every cell is read from the per-step files: shipped rule | no pinning, three starts an arm. MEASURED means read
from those files. Speeds m/s, lengths m. Runner: two cores, opt-level 1: read tick ratios, not sizes.

## Decision
**Remove pinning**, in one lane with one repair to the path that stays: a free body's rows must return the support law's whole
load on that body (§2b). Removal as measured, without the repair, leaves three faults (§1: squat, stack jump, plank buzz). No
measured fault needs a held-or-free verdict to answer it.

## 0. Where the probe's own columns mislead
- `creep` includes braking: MEASURED 800–4500 mm in both arms. Ignored. `hold` in rams and drives starts at the spawn drop:
  MEASURED 3.3–4.4 s is the wait before driving; after the first drive the longest stall is MEASURED ≤ 0.47 s in both arms.
- chunk-on-end printed MEASURED 0.24 × 0.25 × 1.03: the chunk lay flat. heap-pivot's fast/up/rigid/rests repeat heap-through's
  approach; pile-turn's fast (MEASURED 3.84–3.91) and up (3.13–3.14) are one first contact, alike in both arms: no verdict.

## 1. The rule applied, and which faults return (Q1)
| scene | shipped leaves a range | no pin leaves a range | letter | judgement |
|---|---|---|---|---|
| board-end | none: rest 0.66 s, bump 0.007 | never rests, 3/3; board 0.09–0.18 m/s, period 2 steps, 15 s | pin earns | agree |
| board-on-bricks | rests 0.021, 0.064 (2/3); bump 0.123, 0.159 (2/3) | rests 0.060–0.066, fast 4.61–4.97, up 4.30–4.62, 3/3 | not counted: shipped leaves too | pin earns: shipped parks on the stack (+0.047) |
| chunk (flat) | none: up 0.022–0.025 | none: up ≤ 0.010, chunk crushed in ~1 s | none | agree; untested for a piece that cannot crush |
| slab-pivot | none: turn 0.885 | none: 717.5 kg slab crushed in ~0.75 s, turn 0.823 | none | agree |
| layer-pull | none: fast 0.006 | none: fast 0.155–0.238 | none | pin earns on ride height (§2b) |
| layer-pivot | bump 0.147–0.149, 3/3 | none: fast 0.337/1.25/1.38, bump ≤ 0.015 | no pin better | mixed: ride height |
| pile-turn | bump 0.211 (1/3) | none | none | none |
| yard-through | hop 2.44, 2.53 (2/3) | rigid 0.149, 0.170 (2/3) | both leave | no pin rides lower: rise 0.33–0.49 vs 0.50–0.76 |
| heap-through | rigid 0.196 (1/3) | rise 0.047–0.057, 3/3; 8–10 chunks crushed (shipped +1 to −3) | pin earns | the path's and press's, not a pin merit (§2b, §2d) |
| heap-one-track | none: rigid 0.014–0.027 | rigid 0.075–0.080, 3/3; 7 crushed | pin earns | same as heap-through |
| heap-pivot | bump 0.104–0.186, 3/3; drift 0.27–0.41 | none: bump ≤ 0.010, drift 0.05–0.06 | no pin better | agree |

All cells MEASURED. By the letter the pin earns its place in board-end, heap-through and heap-one-track. By judgement: in
board-end, in board-on-bricks, and on ride height in every scene with pieces that do not crush. What pinning was built to stop:
1. **A light piece sunk into its supports and thrown** (before pinning, a claim of its design: 71–74 mm). Returns in
   board-on-bricks: MEASURED 60–66 mm and 4.3–4.6 m/s upward, 3/3, just after a brick under it is crushed. DERIVED from v²/2g:
   a hop of 0.94–1.09 m. In play: creep onto a plank lying on bricks and the stack jumps about a metre, then lies still.
2. **A piece that never rests under a parked tank.** Returns in board-end, 3/3: the 29.6 kg board under the run moves about
   5 mm a step (DERIVED: 0.14 m/s mean × 1/32 s) back and forth for the whole watch, and the tank never sleeps; rest-phase tick
   MEASURED 3.0–3.1 vs 2.3 ms. In play: a faint buzz seen only close up.
3. **A tank carried on rubble at its sprung height.** Returns: parked on the box layer the hull stands at MEASURED +0.324
   without the pin and +0.473 with, 3/3; heap-through rise 0.05 vs 0.23; the no-pin test tree's driving test settles MEASURED
   −0.086 over 0.1 m pieces. In play: on loose rubble that does not crush, the tank squats 0.15–0.19 m (DERIVED from those
   pairs) and rides on rigid faces (rigid overlap up to MEASURED 0.17).
4. Not returning, MEASURED: the rear hand-off hop (up ≤ 0.010; untested for timber); a tank held on trapped rubble (belly load
   > 0.5 for ≤ 0.09 s in rams, both arms); a heap that never sleeps, drifts or bumps a woken hull (bump ≤ 0.018; all asleep).

## 2. Whose fault each is (Q2)
a. **Stack jump: a piece too strong to break, and contact stiffness.** The board has no bending or press law (timber has no
   unit format; #436); the pin's own design DERIVED 72 MPa asked of ~40 MPa. The solver's contact softness follows the piece's
   mass: the 29.6 kg board sinks MEASURED 60–66 mm where the 0.24 m³ boxes (DERIVED: 0.8 × 0.5 × 0.6) under the same tank sink
   MEASURED 1–9 mm. The pin passes the load round the solver; it is not the owner, and shipped leaves this scene's ranges too.
b. **Squat and rigid overlap: the free path under-delivers.** Read in `run_face.rs` (`rows`, `bound`): a station's clamp exists
   only where Avian's manifold has a point; a body spanning several links has points under a few, and the other links' loads in
   `FreeLoads` reach no row. DERIVED: a 0.6 m box spans four to five links with points under two, so its rows return under half
   the law's load and the hull sinks to rigid rows. Evidence: the heights in §1.3; at spawn the hull starts at its sprung
   height and still sinks at about 2 m/s² (DERIVED from two samples 8 steps apart). Not traced in a run. The pin hid it: under
   the pin a long piece beneath a slow tank is seldom free. (Shipped also ends the layer pivot at MEASURED +0.307.)
c. **Plank buzz: not traced.** A period of 2 steps points at the clamp (explicit, one step old) on a light body, or at b; not
   at sleeping: the same board sleeps for MEASURED 108 steps before the pivot.
d. **Flattened heaps: the press law**, which never asks a pinned chunk (`press.rs`): MEASURED 7–11 chunks crushed without the
   pin, 0–3 with. Pieces that break under a tank is the approved direction. Telling d from b needs the repair.

## 3. Better and worse (Q3)
Better without:
- Turning. The owner's scene (#463): shipped holds the piece MEASURED 89 % / 37 % / 90 % of steps by a 1 mm start and turns
  0.92 / 1.00 / 0.92 of clear ground; no pin drags it MEASURED 0.25–0.26 of the sweep and turns 1.00, 3/3. Layer pivot:
  MEASURED 0.806–0.830 rad vs 0.823 on clear ground; shipped 0.927–0.929. Stack: MEASURED 1.00 vs 0.86.
- Wake bump MEASURED ≤ 0.018 vs 0.10–0.21. Verdict changes in the shuttle: none vs 7.6–17.3 a second (DERIVED from counts).
  Hop, MEASURED: shuttle tank 0 0.26–0.33 vs 0.39–1.16; house ram 0.27–0.39 vs 0.48–0.60. Long holds: none in either arm (§0).
- Contact pass, MEASURED: shuttle mean 0.86–1.18 vs 1.50–2.29 ms, p95 1.55–2.98 vs 3.19–5.03; heaps 0.59–0.78 vs 1.10–2.10 ms.
Worse or mixed:
- Whole tick on the box layer MEASURED +16 % (pull), +27–28 % (pivot): Avian solves 14 boxes the pin held.
- Shuttle, 150 s, MEASURED: tick p95 21.3 / 15.7 / 25.4 vs 27.9 / 23.8 / 19.5 ms; over budget 88 / 13 / 177 vs 186 / 45 / 53
  steps; worst 48 / 69 / 104 vs 70 / 89 / 69 ms; path −0.7 % (DERIVED mean). Inside the spread between starts.
- Pieces above 6 m/s, MEASURED steps: 81 / 43 / 24 vs 18 / 30 / 21; above 10: 14 / 0 / 0 vs 0 / 1 / 0. One start beyond the spread.
- Hall crossing, MEASURED: shipped 7.56 s / none / 6.50 s; no pin none / 9.75 / 8.69 s. Path −18.4, +0.4, −12.5 m. Tick p95
  14.1 / 16.4 / 30.8 vs 17.0 / 17.0 / 18.9 ms; over budget 0 / 4 / 39 vs 6 / 9 / 16 steps. One no-pin start ploughs at
  1.2–3 m/s with 50–75 pieces awake and ~2 s of 28–34 ms ticks. The ranges overlap: three starts neither show nor exclude a
  slower hall. The squat (b) is a candidate cause. House ram, MEASURED: no difference (crossing 2.25–2.34 s both arms).

## 4. Recommendation and the next experiment (Q4)
Remove it. Left as measured: the squat (§1.3), the stack jump (§1.1), the plank buzz (§1.2). The repair adds no number and
admits by nothing: each free body's rows share the support law's load on that body's own patches, every link of them, where
today a row has only the load of the link nearest its point. Smallest next experiment: a third arm in the same probe, no pin
with that clamp, over the same scenes and the hall ram, three starts each. What settles it:
- Layer parked height within 0.02 of shipped's +0.473 and the driving test's rise above zero: b is the cause, and the pin
  goes. The hall then inside shipped's spread says the ploughing was the squat.
- Board-end sleeps and board-on-bricks keeps the probe's ranges (up < 3, rests < 0.02): nothing is left. They fail with the
  ride restored: the pin still goes, and the stack jump and the buzz stay until timber breaks (#436); the owner is told so.
- The ride stays low: the free path needs its own design first, and the pin stays until then.
- Feel is the owner's: the same build, lever on and off, on their pivot scene and in the hall.

## 5. If it goes (Q5)
Leaves:
- `src/track/contact/pin.rs`, whole: MEASURED 1466 lines (1142 law, 324 tests). `Loose` (required at `src/debris.rs:105-107`)
  stays as the run layer's marker, in `run_face.rs`, without its `Dominance` and `LockedAxes` requirements.
- `src/track/contact.rs`: module doc 3–4 and 14–28; lines 43, 80; `held` and `unpinned` at 931–946 (every loose body's patch
  is set aside and counted in `FreeLoads`); the rest test's `Pin::rests` near 1010; `commit`'s `pins.asks()`, `pins.pushes()`
  and the chain fan-out, 1054–1108; the resource and the system, 1169–1190.
- `forces.rs`: `Footing` and `judge`'s grip and motion arm (790–850) reduce to setting a loose body's patch aside.
  `run_face.rs`: `Answer.pins` (142–164) and the module doc's pinned bullet. `rubble.rs`: doc 9–11 and 447.
- `src/debris/press.rs` 16–17, 51, 110–118, 128, 390–391 (`Others::pinned`): the press law then asks every chunk.
- `Stage::Pin` / `pin_us` (`src/cost/stages.rs:47-49`, `src/net/server_stats.rs:45`, `src/net/contact_census.rs:228`,
  `scripts/perf/pile_park.py:92`) is renamed for the face assignment it still times (`run_face.rs` 328–337). The experiment's
  own code (the watch, the load probe, both probes, its scripts) never lands.
Tests (the no-pin tree: MEASURED 519 pass, 2 fail, 19 ignored):
- Go: `pin::tests` (6); `track::sim::a_pinned_chains_ends_take_what_its_rests_return`; press's "a pinned chunk gives no
  verdict" (`press/tests.rs` 510–524); `the_belts_account_for_hull_momentum_on_a_pinned_slab` (one of the 2 failures: it
  states the pin's contract; restate it on a free slab or drop it).
- Change claim: `a_driving_tank_rides_onto_loose_pieces_through_its_belt_support` (the other failure) becomes "the run's rows
  carry a driving tank onto loose pieces; the sampled support bears on none", the repair's acceptance;
  `a_shoe_edge_answers_a_held_piece_and_the_run_a_free_one` and `press/tests.rs` 289–299 lose their pinned case;
  `the_pin_decides_who_takes_the_reaction_and_a_hull_takes_all_of_it` becomes "a loose body is set aside, a hull takes all";
  `free_pieces_under_one_station_meet_one_clamp` keeps its invariant (two halves take the load once) under the per-body clamp.
ADR-0041: a dated amendment supersedes those of 2026-12-11 (from line 14) and 2026-12-12 (from line 32). Every loose piece
meets the run's face at the support law's load on it; the sampled support, the stop and the side slices meet fixed matter and
standing construction only; the rejection of a custom piece reaction law in *Why* stands again. It records the reasons (the
alternation, the wake bump, the cost) and each fault left, with its owner. `.agents/GLOSSARY.md` loses "Pinned piece";
`track-contact.md` restates its 7 mentions (MEASURED count); #354, #446, #463 close as superseded; #436 gains the plank scene.

## 6. The third arm (commit `b73468fc3`, unmerged): the pin can go
Shipped | no pin | no pin with the repair (§4). MEASURED on hosted runners, middle of the starts; three starts a scene, nine of the
hall crossing. The arms of one start ran on one machine.
| what settles it | shipped | no pin | repair | verdict |
|---|---|---|---|---|
| hull height parked on the box layer, m | 0.485 | 0.336 | 0.479 | restored: b was the cause |
| driving test's rise over 0.1 m pieces, m (one run) | – | −0.086 | +0.032 | above zero (the test still fails: it asserts the pin's own support) |
| hall crossing, middle s; starts that never cross, of 9 | 8.44; 2 | 8.97; 5 | 8.67; 3 | the repair is inside shipped's range, no pin is not |
| board-end comes to rest | yes | no | no | waits for breaking timber (#436) |
| board-on-bricks, fastest upward, m/s | 1.7–1.9 | 4.3–4.6 | 1.2–4.5 | the same |

By §4's rule the pin goes with the repair, and the two board faults stay until timber breaks.
Also MEASURED, repair against shipped: contact pass −31 % (hall), −41 % (shuttle), −57 % (heap pivot); turn on the layer 0.834 rad
against 0.929 (clear ground 0.823); wake bump at most 0.022 m against 0.211; no verdict changes. The hull rides lower where pieces
crush (heap 0.08 against 0.23 m of rise, yard 0.47 against 0.69), and in the hall it stands on the ground where it stood 0.05 to
0.07 m up. Worse in some starts: fastest piece 11.2 m/s against 6.5 (heap), rigid overlap 0.24 m against 0.08 (yard), ticks over
budget in the shuttle 8.5 against 7 in the middle and 143 against 66 at most. Whether it feels right is the owner's to say.

The figures behind the ride and the tick, least to most over the starts (MEASURED: three starts a fixture scene, nine of the hall
crossing; height is the hull's mean while it touches a loose piece, over its height on clear ground):
| what | repair | shipped |
|---|---|---|
| height through the heap, m | 0.009–0.026 | 0.101–0.114 |
| height through the yard, m | 0.164–0.228 | 0.228–0.342 |
| height over the last 5 s at rest after the heap pivot, m | −0.002–0.003 | 0.105–0.131 |
| height through the hall, m | −0.004–0.005 | 0.024–0.076 |
| share of the law's load on free pieces the rows returned, heap | 0.57–0.76 | – |
| the same, hall | 0.93–1.24 | – |
| whole tick, pull over the box layer, ms | 4.39–4.40 | 4.09–4.14 |
| whole tick, pivot on the box layer, ms | 5.64–5.67 | 5.11–5.15 |
