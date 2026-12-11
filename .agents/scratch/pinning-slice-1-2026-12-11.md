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

## Verdict: stopped at fixture 1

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

## Targeted tests: eight red (MEASURED)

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
  hull should high-centre on a heap that size, is fixture 3's reading, which has not been run.
- **The eighth's fixture commit carried a stray pure rename** (`soft_run.rs` → `run_face.rs`) from
  the build. It was rebuilt without it, as `63588eb73`, and the rename moved into the build's
  commit.

## How to re-run fixture 1

1. From the bay: `patch -p1 < .agents/scratch/pinning-slice-1-2026-12-11/wire-probes.patch`, then
   `cp .agents/scratch/pinning-slice-1-2026-12-11/park_probe.rs src/headless_test/track_scorecard/`.
2. `OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1 scripts/serial-cargo test --lib --features dev_ui,bitprobe park_probe::park_probe -- --ignored --nocapture > tmp/park.txt 2>&1`
   takes about 20 s after the build. A rerun gives the same tables, bit for bit (MEASURED: two
   runs of the final law).
3. `python3 .agents/scratch/pinning-slice-1-2026-12-11/park_table.py tmp/park.txt`.
4. Undo the patch and remove the copied probe before committing.
