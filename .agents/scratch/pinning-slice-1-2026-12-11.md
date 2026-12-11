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
   `patch -p1 < .agents/scratch/pinning-slice-1-2026-12-11/wire-probes.patch`, then
   `cp .agents/scratch/pinning-slice-1-2026-12-11/park_probe.rs src/headless_test/track_scorecard/`.
2. **Run one fixture.** Run
   `OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1 scripts/serial-cargo test --lib --features dev_ui,bitprobe park_probe::<test> -- --ignored --nocapture > tmp/<out>.txt 2>&1`.
   `<test>` is one of:
   - `park_probe` for fixture 1;
   - `chunk_probe` for fixture 2;
   - `heap_probe` for fixture 3.

   Each takes 10 to 35 s after the build. Fixture 1 reruns give the same tables, bit for bit
   (MEASURED: two runs of the final law).
3. **Make the tables.** Run `python3 .agents/scratch/pinning-slice-1-2026-12-11/<reader>.py tmp/<out>.txt`.
   `<reader>` is one of:
   - `park_table` for fixture 1;
   - `chunk_table` for fixture 2;
   - `heap_table` for fixture 3.

   The tables of this round are `fixture-1-tables.md`, `fixture-2-table.md` and
   `fixture-3-table.md`.
4. **Unwire before committing.** Undo the patch and remove the copied probe.
