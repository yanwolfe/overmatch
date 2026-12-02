# Awake rubble under working tanks: a second look (2026-12-02)

Subject: the game's building-destruction model, game state only. Loose pieces of felled buildings
live on the server as bodies that are awake (simulated every tick), asleep, or held static
("frozen"). This is a paper design: nothing was built and nothing was run.

**Labels.** Every number is MEASURED (the report it comes from, or "read" with the source file for
a value read in code) or DERIVED (inputs named). INFERRED marks an explanation nobody has measured.
Reports, all in `.agents/scratch/`:

| tag | file |
|---|---|
| COUNT | `rest-per-piece-counts-2026-12-02.md` |
| DESIGN | `rest-per-piece-design-2026-12-02.md` |
| RERUN | `capacity-rerun-2026-12-02.md` |
| CAP | `capacity-runs-2026-12-01.md` |
| SITES | `shattering-sites-diagnosis-2026-12-02.md` |
| BENCH | `rubble-bench-2026-12-01.md` |
| LAND | `landing-energy-share-report.md` |
| SHELL | `resting-shell-overload-diagnosis-2026-12-02.md` |
| BLOW | `release-and-blow-measurements-2026-12-02.md` |
| PATCH | `vendor/avian3d-0.8.0-overmatch/OVERMATCH_PATCH.md` |

Avian paths are under `vendor/avian3d-0.8.0-overmatch/src/`. The server runs 32 ticks a second with
six solver substeps (MEASURED, read `src/sim_tick.rs`); the budget is 31.25 ms a tick and the bar is
a mean of 18.75 ms.

## The answer

1. **The target stands.** Under two working tanks, 0.72 of the awake pieces at any tick have lain
   still for half a second and touch only still or fixed things (DERIVED: 0.822 × 0.870, COUNT).
   The count did not fail the target. It failed one term of the rule: the test of how much the push
   on a piece changes from tick to tick.
2. **That term was twice as strict as its own reason.** The design named Avian's
   `total_normal_impulse` as the push, and the count followed it; that figure is about twice the
   impulse a contact really delivered in the tick. With the unit put right, the count's own table
   says the rule would have qualified about 0.49–0.57 of the awake pieces, not 0.39 (DERIVED,
   below). Whether that survives as held pieces needs the hold simulation run again; it cannot be
   read off the table.
3. **A pile that looks still is not still.** It creeps 3–6 mm a second downhill and its loads move
   between contacts. Most of that is the kind of solver this is. Part is our configuration (32 ticks
   a second, every contact rebuilt each tick). One part may be a flaw in Avian's friction warm
   start, which I read in source and nobody has measured.
4. **A pile is slow to sleep because the engine sleeps a touching group only when every member is
   still on the same tick.** The chance falls exponentially with the group's size: about 110 pieces
   sleep almost at once, about 800 take half a minute (DERIVED, below). A working tank is one more
   member that never rests, and the pieces it pushes are others.
5. **Recommendation: hold still pieces one by one, judged by motion and support alone, with no push
   test.** Forecast: it removes 0.40–0.55 of a working tank's 12.5 ms, so two working tanks among
   30 tick at 16–20 ms instead of 29.7 ms (DERIVED). It is built only behind three measurements; the
   first is a re-count on the existing counting lane, with the go line stated below.
6. **It does not carry a battle alone.** Four working tanks need 0.72 of the cost removed to meet
   the bar (DERIVED). The landing law's defects (SHELL, BLOW) come first in order because they are
   true and in flight, but the reports do not price them for rubble that tanks make: my range is
   none to a third. Two exact savings in the narrow phase are worth 4 % and 8–15 % and need no
   decision.
7. **One question for the owner**, at the end of "Recommendation".

## Premise check

### What the count measured, and the unit that was wrong

MEASURED (COUNT, W1 = two tanks shuttling through junction rubble, 528 awake pieces a tick; W3 = the
one felled house that still lands in about 800 pieces, no tank):

| share of awake piece-ticks | W1 | W3 |
|---|---|---|
| rested: still for `TimeToSleep` (0.5 s) | 0.822 | 0.916 |
| passing the rest test this tick | 0.936 | 0.955 |
| every design term but the push test | 0.605 (0.52 early, 0.66 late) | 0.850 |
| every design term, push summed per contact pair | 0.39 | 0.46 |
| every design term, push as one net vector | 0.506 | 0.643 |
| held in the simulation of the rule as written, budget of 8 a tick | 0.27 | 0.19 |

The simulation changes nothing in the world: a "held" piece stays dynamic there (COUNT). The sets
also ask a piece to touch fixed matter directly; an upper layer would qualify once the layer below
it is held, which a count cannot show (0.070 of W1's rested pieces fail on that term alone).

The push test asks whether the push on a piece changed by more than its mass times the rest speed,
0.15 m/s; DESIGN's reason is that a smaller change, "applied to the piece free, it would leave it
inside the rest test". DESIGN names the push as `ContactPair::total_normal_impulse`, and the
counting code (`src/net/rest_count.rs` on `lane/agent-a827473922e45fd2a`) reads it so, unscaled
(MEASURED, read). The count was faithful; the error is in the term. That figure is the sum of
`ContactPoint::normal_impulse`, which `store_contact_impulses` copies from
`ContactNormalPart::total_impulse`; and `solve_impulse` adds the whole accumulated impulse to
`total_impulse` on every call, twice per substep (MEASURED, read `dynamics/solver/contact/
normal_part.rs`, `dynamics/solver/plugin.rs`). Over six substeps a steady contact therefore reads
12 substep-impulses where it delivered 6: twice the truth. The game's own `src/contact_transfer.rs`
says the same in its module doc and exists to correct it. Avian's doc comment on
`total_normal_impulse` promises a force after division by the step; that comment is the bug.

Consequences, all DERIVED from COUNT's table of push change:

- A tick of a piece's weight is 2.04 × mass × rest speed (9.81 / 32 / 0.15). The threshold the
  reason gives is 0.49 of a tick's weight; it was applied at 0.245.
- The band where 0.81 of push thaws fell (1–2 in the count's units) is **a quarter to a half of a
  tick's weight, not half to one**. The typical change is smaller: the median rested piece's push
  changes by 0.06 (net) to 0.13 (summed) of a tick's weight.
- At the intended threshold the push test fails 0.18 (summed) or 0.065 (net) of rested-among-rested
  piece-ticks in W1, against 0.34 and 0.17 as counted; in W3, 0.24 or 0.073 against 0.44 and 0.24.
- Interpolating between "no push test" and the counted sets, the rule at its intended unit would
  have qualified about 0.49 (summed) to 0.57 (net) of W1's awake piece-ticks (±0.03, a straight line
  through two points). The design's go line was 0.52; re-derived on RERUN's prices it is 0.44
  (below).

**What is inference in the count's explanation.** "Holds end because load moves between a resting
piece's contacts" is half measured: the summed test fails twice as often as the net one, so half
the failures are a re-split with the total unchanged. Why the split moves was not measured. The
next section gives the mechanism from source; the census under "Recommendation" would settle which
part is ours.

### Why a pile that looks still keeps moving its loads

Each step below names what it relies on.

1. **Every contact is solved 12 times a tick, one pass at a time.** Per substep the order is:
   integrate velocities, `warm_start`, `solve_contacts::<true>` (with a position bias), integrate
   positions, `solve_contacts::<false>` (relax) (MEASURED, read `dynamics/solver/schedule.rs`).
   Each pass visits each point once, in the constraint graph's colour order. Friction is solved
   only in the relax pass, after positions have moved (`ContactConstraint::solve`, the `!USE_BIAS`
   arm).
2. **A contact is a stiff spring in the biased pass.** `update_contact_softness` sets its frequency
   to `contact_frequency_factor` (1.5) × min(1 / (2·dt), 0.25 / h), which at 32 Hz and six substeps
   is 1.5 × min(16, 48) = 24 Hz between two moving bodies and twice that against a fixed one, with
   `contact_damping_ratio` 10 (MEASURED, read `plugin.rs`; `ContactSoftnessCoefficients`). There is
   no allowed overlap (`normal_part.rs` carries the slop as a TODO). DERIVED: a contact bearing one
   piece's weight rests g / ω² = 0.43 mm deep, 0.11 mm against fixed matter, and settles there with
   a time constant of 2ζ / ω = 0.13 s, four ticks. So load follows depth at one piece-weight per
   0.43 mm: a relative shift of 0.1 mm between two ticks moves 0.23 of a piece's weight from one
   contact to others. BLOW measured this spring independently (overlap shrinking by 0.63–0.66 a tick
   against 0.646 DERIVED), so the coefficients are as read.
3. **A pile has no single right split of its weight.** A piece on more than three points, or a pile
   with more contacts than freedoms, balances under many splits. Twelve sequential passes land on
   one that depends on visit order, on the warm start and on last tick's depths. SHELL measured the
   same fact on a resting shell: the total is 1.00 of the weight while 90 % of it sits on 2–6
   points.
4. **The pile is in fact moving, and nothing puts it back.** SITES: the median body of the 800-piece
   pile creeps 3.4–5.8 mm/s (0.11–0.18 mm a tick) down a 0.18 slope, and about half of that travel
   is not in the velocities at the end of a step. Friction here drives sliding *speed* to zero; it
   keeps no memory of where the contact was, so any movement made between the biased pass and the
   relax pass stays. Step 2 turns that drift into moving loads. The sizes match (0.11–0.18 mm a tick
   against 0.43 mm a piece-weight covers the counted changes); that the creep *causes* the load
   changes is INFERRED, as SITES also says of its own reading.
5. **Three things that may feed the drift**, read in source, none measured:
   - *Friction warm start in a turned basis.* `ContactConstraint::generate` takes the friction
     directions from `compute_tangent_directions`, whose first axis is the direction of the two
     bodies' relative velocity (any perpendicular when that is exactly zero). The stored friction
     impulse, `ContactPoint::warm_start_tangent_impulse`, is two numbers in last tick's axes, and
     `warm_start` applies them along this tick's. For bodies nearly at rest the relative velocity's
     direction is noise, so a held friction load is re-applied in a turned direction once a tick,
     and positions move before the relax pass repairs it. DERIVED: on the measured slope a ground
     contact's worst case is 0.10 mm a tick, and a randomly turning basis averages 1.5 mm/s
     downhill, the same order as the measured creep that is not in velocities (1.7–2.7 mm/s). The
     published 0.8.0 crate has the same lines (MEASURED, diff this session), so this is Avian's, not
     the fork's.
   - *Cold points on contacts that persist.* The game sets `NarrowPhaseConfig::recycle_distance` to
     0.0 (`src/net/physics.rs`), so every manifold is rebuilt every tick and its points re-matched
     (`ContactManifold::match_contacts`, the game's `avian_ext::contact_match::match_pair`). A point
     with no match starts at zero impulse; `prune_points` (four points a manifold) and the game's
     `avian_ext::contact_reduction::reduce_contacts` can change which points exist. Avian's narrow
     phase names both as its own TODOs ("persist the manifolds", "apply any leftover impulses").
   - *The solver's push-out itself.* The biased pass moves bodies along contact normals and the
     relax pass removes the speed but not the travel; in a pile the normals do not cancel. This is
     SITES' reading, INFERRED there and here.

### Why about three pieces keep failing the rest test

- `update_sleeping_states` asks the `RestTest` hook once per body per step. The game's hook,
  `avian_ext::rest_test::at_rest`, passes a body under the velocity thresholds or under the same
  bound on kinetic energy. A pass adds `dt` to `SleepTimer`; a fail sets it to zero. The test reads
  one instant: one tick over the line costs the full 0.5 s again.
- The margin is thin at this tick rate. One tick of gravity is 0.31 m/s, 2.04 rest speeds (DERIVED),
  so support mislaid for half a tick is a fail.
- **It is not the same three pieces.** SITES, 10–90 s after the felling of a pile of about 790: 737
  different pieces failed the test at some point and 639 took a turn at holding the pile awake;
  6–19 fail within any one second, and a median of 7 hold at once (p90 17). They are single chunks
  on the ground at the pile's rim, 69 % on its uphill half, over the line for a median of one tick
  at 0.98 rad/s, their velocity reversing on 16 of 32 ticks. COUNT's "3.3 bodies failing" is the
  same population seen at one instant.
- **The island's vote turns a rare event per piece into "never" for a big pile.** An island sleeps
  only on a tick where no member's timer is short (`AwakeIslandBitVec`, `sleep_islands`). If
  holders arrive independently, a median of 7 at once means a quiet tick has chance e⁻⁷ = 0.0009:
  2.6 quiet ticks expected in 2,885, and SITES measured 4. So the model fits, and it scales as
  e^(−N / 113) for N pieces (DERIVED: 790 pieces / 7). Expected ticks until the first quiet one:

  | pieces in the island | 110 | 215 | 430 | 790 |
  |---|---|---|---|---|
  | ticks (DERIVED) | 3 | 7 | 45 (1.4 s) | 1,100 (34 s) |

  RERUN measured 34–73 s for that pile. The law is fitted to one pile at its mid-settling rate, so
  read it as an order of magnitude: halving either the pile or the rate of disturbance takes the
  wait from half a minute to about a second.
- A pending split also blocks sleep (`constraints_removed > 0` in `sleep_islands`; `split_island`
  handles one `PhysicsIslands::split_candidate` a step). SITES saw that twice in 90 s; it is minor.
- What makes a rim chunk rock is not known. SITES suggests the pile slides out from under its
  uphill rim and marks the link as not measured. A reversal every other tick is also the signature
  of a contact set that alternates between two states, which would be the second bullet of step 5
  above; that is my inference, equally unmeasured.

### Why a tank on one edge keeps the whole pile awake

- An island is the set of bodies joined by touching, constraint-making contacts between bodies that
  are not static: `apply_contact_status_change` calls `PhysicsIslands::add_contact`, which calls
  `merge_islands`. A static body carries no `BodyIslandNode` and never links. There is no notion of
  distance or of force in it.
- A driven tank never rests: `track::sim::commit_drivetrains` zeroes its `SleepTimer` on every tick
  its drivetrain is not at rest (ours, and necessary: a driven tank must not sleep). Even without
  that write, the pieces under its tracks move.
- So one touch joins tank and pile, one unrested member keeps the island's bit set, and every piece
  in it is solved every tick. MEASURED (RERUN, E3): 215 awake pieces per working tank in the islands
  that hold one, 12.5 ms a tick each (DERIVED there), for as long as the tank works.
- The game's freeze could cut the island, since a frozen piece is static, but its unit is the whole
  island and it waits for Avian's sleep (`src/debris/freeze.rs`, FREEZE). A parked tank lets the
  pile sleep in about 20 s (MEASURED, CAP).

### Whose property each one is

| fact | this kind of solver | our configuration | our code | status |
|---|---|---|---|---|
| loads re-split every tick in a pile | yes: sequential passes over an indeterminate pile | – | – | read; measured by COUNT and SHELL |
| friction keeps no position, so drift is never undone | yes | – | – | read |
| contact spring at 24 Hz, 0.43 mm per piece-weight | the form | the value: 32 Hz caps it at half what 64 Hz gave | – | read, DERIVED |
| manifolds rebuilt every tick, unmatched points cold | – | `recycle_distance: 0.0` | `match_pair`, `reduce_contacts`, the fork's bearing-first pruning | read; effect unmeasured |
| friction warm start in a turned basis | no: Avian 0.8.0 as published | – | – | read; effect unmeasured |
| sleep voted by the whole island, timer unbroken per body | yes | – | – | read; fits SITES |
| one tick of gravity is 2.04 rest speeds | – | 32 Hz and the rest speed | – | DERIVED |
| the tank's timer is zeroed while driven | – | – | `commit_drivetrains`, necessary | read |
| the freeze waits for the whole island | – | – | `freeze`, a choice | read |
| the pile is about 800 single chunks | – | – | the landing law (SHELL, BLOW) | measured there |
| the push term's unit | – | – | DESIGN's term, and the count that followed it | read |

"This kind of solver" means an engine with soft contacts solved in sequential passes and sleep by
island; Avian's island module names Box2D's design as its source. I did not check other engines
this session.

### Verdict

The premise is right and better supported than the count made it look: most of what a working tank
keeps awake is lying still among still neighbours. Two amendments:

- "Rested" is the engine's word for slower than 0.15 m/s for half a second. Those pieces creep and
  their loads move. Any rule that asks their *forces* to be steady is asking the solver for
  something it does not provide; a rule can ask for motion.
- The premise has a ceiling. With the push test gone entirely the eligible share is 0.60–0.66 under
  working tanks (COUNT), which carries two working tanks at the bar, not four.

## Candidates

A working tank costs 12.5 ms a tick and 30 tanks on open ground 4.70 ms (RERUN). So n working tanks
tick 4.70 + 12.5 · n · (1 − s) ms when a share s of that cost is removed (DERIVED). The bar needs
s ≥ 0.44 for two, 0.63 for three, 0.72 for four; one needs nothing (17.2 ms).

| | candidate | share s of a working tank's cost removed | two working of 30 | decided by, with its go line | owner decision |
|---|---|---|---|---|---|
| a | hold rested pieces one by one, by motion and support | 0.40–0.55 (DERIVED) | 16–20 ms | re-count, arm M holds ≥ 0.50; then the two switch gates | yes |
| a2 | the same with the push test at its intended unit | 0.34–0.48 (DERIVED) | 18–21 ms | re-count, arm P holds ≥ 0.50 | yes, smaller |
| b | fix a cause of the drift or of the rim rocking | 0 directly; shortens tank-free piles and lifts a2 | 29.7 ms | census: the cause is present at ≥ half of the events | no |
| c | sleep in parts inside Avian | 0.25–0.40 (DERIVED) | 20–23 ms | only if (a)'s switch cost proves inherent | yes |
| d1 | narrow phase keeps its parallelism | 0.04 of E3's mean, and 42 % of its late ticks sit in the affected bins (MEASURED; cause unknown) | 28.6 ms | a hosted profile of the slow bins | no |
| d2 | skip geometry queries for pairs provably still apart | 0.08–0.16 (DERIVED) | 25.7–27.7 ms | count of skippable queries ≥ half | no |
| e | fewer pieces at the source | 0 to 0.33 (DERIVED, group size assumed) | 21–29.7 ms | tally of separations by cause, in the source lane | not mine |
| f | nothing more | 0; four cores cut 13–25 % at best (RERUN) | 29.7 ms, 23.6 ms on four cores | the reports of a, d and e | the choice itself |

The shares do not add: a, c and e act on the same pieces. An illustration, DERIVED: e at 0.2, then a
at 0.45 of the rest, then d2 at 0.1, leaves 5 ms a working tank, so four working tanks tick 24.5 ms.

### (a) Hold rested pieces one by one, judged by motion and support

**Truth.** A piece that has not moved for half a second, among bodies that have not moved, is at
rest until something moving reaches it or what holds it up goes. That is Avian's own sleep law
applied to the piece instead of the island, and the game's own freeze applied before the whole
island agrees.

**Mechanism.** DESIGN's rule with its push term removed from both sides, and one definition
changed.

- *Hold*, where `freeze` runs today: DESIGN's freeze terms 1, 2, 3, 5 and 6. A loose piece that is
  at rest (`SleepTimer` at `TimeToSleep`), whose every touched body is fixed, held or at rest, of
  which at least one is fixed or held, that no mover's reach meets and that nothing wrote since the
  step, turns static. Term 4, "its push is steady", goes.
- *Thaw*, where `thaw` runs today: DESIGN's causes 1, 3 and 4. A mover's swept bounds meet it
  (`Reach::swept`, narrowed from "any awake body" to movers); game code pushed it (`Loads::pushed`);
  a recorded support goes or moves. Cause 2, "its push is not steady", goes.
- *The changed definition.* DESIGN's mover is a body whose velocity fails the rest test. Here a
  **mover** is a body that is not static whose `SleepTimer` reads zero: it failed `at_rest` in the
  last step, game code wrote it, it has just entered the world or been woken, or it is a driven
  tank, whose timer `commit_drivetrains` holds at zero at any speed. The builder checks that this
  zero is the value the thaw and the freeze read.
- A piece the thaw frees is not a mover unless it then moves, as in DESIGN. Avian zeroes its timer
  as it rejoins an island (`wake_on_enable_rigid_body`), but the mover set is read before the
  thaw's own switches, and a freed piece that passes the rest test in the step that follows no
  longer reads zero. So a thaw does not run through the pile by touch, as today's does.
- Held pieces are static, so Avian's islands split at them by its own rule, and the far part of a
  pile can then sleep and freeze whole as today. Section "Why about three pieces" says how much
  that helps: islands of a hundred sleep at once.

**What replaces the push test's job.** DESIGN's own words: the push test "is what frees an anchor",
because a held piece cannot show by its velocity that it is being pushed. Its cases, from DESIGN's
event table:

| DESIGN's event | DESIGN | here |
|---|---|---|
| a tank arriving under the rest speed, or pulling away from rest in contact | push test | reach: a driven tank is a mover at any speed |
| the piece behind one pushed at speed | reach, or the push test | reach, one tick after the pushed piece moves |
| a tank awake but at rest on rubble, its load shifting | the push test keeps those pieces dynamic | they are held; the tank stands on them as on terrain |
| a neighbour pressed into it, pinned and slower than the rest speed | push test | **nothing** |

- So a blow or a shove arrives as motion, one piece a tick: about 8 m/s (DERIVED: a 25 kg chunk,
  LAND, is about 0.24 m across at an assumed 1,800 kg/m³; times 32). Loss of support arrives
  through the support cause, and a push from the damage model through `Loads`.
- **Not replaced:** a press that moves nothing. A body squeezed slower than the rest speed between
  a pusher and held rubble does not free it. This is the visible cost, and it is the owner's
  question. If a capture shows it matters, the principled cover is the support cause extended to
  "a body it touched when held has since moved by more than `contact_tolerance`", a length Avian
  already owns; I would not build that before seeing the capture.

**What a player sees change.** A pile under a working tank stops creeping where it is held. A blow
travels into held rubble a piece deeper each 1/32 s instead of at once. A tank riding over a pile
finds it firmer below the layer its own bounds reach. Very slow presses meet fixed rubble. Today's
frozen piles already behave this way once the whole pile has slept; the change is that it happens
in part and sooner, and that a tank arriving at a frozen pile frees what it reaches, not all of it.

**Cost to build and hold.** One module, `src/debris/freeze.rs` (946 lines before its tests,
MEASURED, read): its unit moves from island to piece. My estimate, not a measurement: 100–250 net
lines there, three to five review rounds and the six lenses, one hosted price run (E3, the junction,
house-and-hall, E1), one capture for the owner's eye. New state: each held piece's support list,
which `FrozenIslands` holds per island today. No fork change. No authored number: it reads
`TimeToSleep`, the rest thresholds and `FREEZE_PIECE_BUDGET`. Wire and rollback: none. Clients
receive a piece's pose only, written when it changes; body type and `Frozen` are server state (the
module's ADR-0014 exception), and nothing here rolls back. The switch order rule (pose bits, then
entity) carries over per piece.

**Forecast.** Eligible share 0.605 over W1's window, 0.52 early and 0.66 late, 0.85 in W3 (MEASURED,
COUNT). COUNT's hold simulation thawed 1.16 times per held piece-second: 0.657 by push, 0.233 by
reach, 0.128 because the island slept. Without push thaws a hold lasts about 3.7 s against 1.0 s
(DERIVED: 1 / (1.16 × 0.233) and 1 / (1.16 × 0.89)). A thawed piece needs 0.5–1.0 s to be held
again (the rest window, then the budget's queue; the upper end assumed). So 0.79–0.88 of eligible
time is held: 0.48–0.58 of awake piece-ticks, from 0.79 × 0.605 to 0.88 × 0.66 (DERIVED). The same
model gives 0.49–0.66 for the rule as written, where COUNT measured 0.62–0.69 (0.315 / 0.506 and
0.27 / 0.39), so it does not flatter. A held piece still costs its awake neighbours their pairs
with it; I assume 0.85–0.95 of its cost goes, unmeasured. Hence s = 0.40–0.55.

**Go or no-go before building**: under "Recommendation".

**How it fails.**
- A body-type switch rebuilds the piece's contact pairs (the module's ORDER note: Avian "finds a
  switched body's new pairs"), so its awake neighbours' contacts with it start cold. If that
  unsettles them, holds make movers and movers end holds. The count cannot see this: its simulation
  did not change the world.
- A tick that freezes anything costs about 5 ms in `publication_ecs` whatever the number of pieces
  (MEASURED, RERUN, cause not chased). Per-piece holds switch on most ticks, so this alone would
  spend the saving.
- Each sleep or wake moves an owner's 424-byte row twice; freezes and thaws were not counted
  (`quiet-scan-report.md`).
- A fast tank outruns the one-piece-a-tick thaw front and meets a layer that is fixed for one tick.
- `FREEZE_PIECE_BUDGET` (8 a tick) binds under the rule as written: COUNT saw 27.5 entries a tick in
  W1 and 53 in W3, and W3 held 0.19 with the budget against 0.42 without. With holds lasting 3.7 s
  the re-holds fall to about 2.4 a tick (DERIVED: 0.27 thaws per held piece-second × 280 held / 32),
  under the budget; the first holding of a fresh pile still takes it 8 a tick.
- The boundary between held and creeping parts shows as a slow shear line.

### (a2) The same, keeping the push test at its intended unit

DESIGN's rule whole, with the unit fixed and the push taken as one net vector. Force reaches a held
piece within a tick, so the slow press is covered and the owner's concession is smaller (the creep
stopping and the one-piece-a-tick travel remain).

Cost over (a): a reading of the contacts between each held piece and its awake neighbours every
tick, last tick's push kept per held piece, and a threshold that sits at the edge of the solver's
own noise (0.065 of rested piece-ticks exceed it in W1), so how long a hold lasts would be set by
solver noise, which nobody can explain to a player or a reviewer.

Forecast: push thaws fall to 0.19 of what was counted (0.81 lay under the intended threshold), holds
last about 2.4 s, and 0.71–0.83 of the 0.57–0.62 that qualify is held: 0.40–0.51 of awake
piece-ticks, s = 0.34–0.48 (DERIVED, same model). It is the alternative of record: built instead of
(a) only if the owner declines the slow press and its arm of the re-count clears the go line.

### (b) Fix a cause of the drift, or of the pieces that never rest

No fix here lowers a working tank's cost by itself: the tank's island stays awake whatever the pile
does. What a fix buys is elsewhere. A tank-free pile sleeps exponentially sooner (the table above),
and (a2)'s push test moves out of the noise.

- **b1, friction warm start in the solved basis.** Store the basis with the impulse, or the impulse
  in world space, and re-express it at `generate`. About 20 lines in `contact_types/mod.rs`,
  `solver/contact/mod.rs` and the game's `contact_match.rs`. Kind: a bug fix upstream would adopt
  (a stored vector applied in axes it was not solved in); it stays a patch with a draft in
  `upstream/`. Whether upstream's head still has it is unchecked. Its effect on the pile is
  INFERRED, so it is measured first, not built first.
- **b2, cold points on persisting contacts.** If the census finds them at the push changes, the fix
  is upstream's own TODO, carrying an unmatched point's impulse to the point that replaces it, or
  hysteresis where the selection is ours. Kind: upstream-adoptable if it lives in `match_contacts`;
  game-side if in `contact_match` or `contact_reduction`.
- **b3, the rim chunks.** If their rest failures coincide with a change of ground contact points,
  the cause is point selection and the fix is where the points are chosen.
- **Not proposed.** Giving friction a position anchor would remove the drift at its root, and it is
  a new solver law inside Avian: a divergence with no direct saving under tanks. Re-tuning the
  contact frequency is a solver constant settled with the 32 Hz decision; its sign here is unknown
  (stiffer contacts drift less and convert drift to load more).

Player sees: piles settle sooner and creep less. Wire: none; worlds differ from today's, and no
client derives rubble. Go line and measurement: the census under "Recommendation".

### (c) Let Avian's islands split or sleep in parts

- **By configuration: nothing exists.** Avian 0.8.0 offers the rest thresholds, `TimeToSleep` and
  per-body opt-outs; `update_sleeping_states` and `sleep_islands` vote by island and no setting
  changes the unit.
- **By patch.** Per-body sleep means an island link that depends on rest: a contact whose two sides
  are both rested stops linking, and links again when either moves. The decision could sit at the
  existing seam, `avian_ext::island_wake`, but the mechanics are in the fork: links are made only
  when a contact starts (`apply_contact_status_change`), and `split_island` takes one island a step.
  Kind: a divergence. Avian's islands follow contact topology by design, and the fork is 1,209
  lines (PATCH) kept small on purpose.
- **Against (a):** no body-type switch and no cold contacts, and Avian's own contact wake replaces
  the reach test. But a sleeping piece keeps every pair that overlaps it in bounds, which is why
  the freeze exists (`freeze.rs`, WHY), so the narrow phase's 31–39 % of the tick (DERIVED: 7.8 of
  25.0 ms and 11.1 of 28.5 ms, RERUN) stays until the pieces freeze anyway. Hence s = 0.25–0.40
  (DERIVED: (a)'s share less most of the narrow phase's).

A player sees what (a) shows. Wire: none. It fails by upkeep: every Avian bump would re-carry a
change to the island and sleep code against upstream's direction. It becomes the only form of the
idea if (a)'s switch cost proves inherent. I would not start it.

### (d) Make an awake piece cheaper

Where a piece's time goes under working tanks, 43.0 µs a tick each (RERUN):

| stage | µs | source |
|---|---|---|
| narrow phase | 13.5, and 19 in a third of the run | DERIVED: 7,400 pairs × 1.06 or 1.5 µs / 580 awake (RERUN) |
| contact solver | about 14 | MEASURED (CAP: 8.0 ms over 573 awake; BENCH 14.1) |
| the game's rules on awake pieces | about 10 | MEASURED at 64 Hz (BENCH: bound and release 3.4, structure 2.3, crumble 1.3, freeze and thaw 1.3, contact reading 1.2, belts 0.8) |
| broad phase, tree, rest of step, unattributed | about 6–9 | BENCH; the remainder |

- **d1, the narrow phase's lost parallelism.** In 18 of 57 ten-second bins of E3 it costs 1.5 µs a
  pair against 1.06 with the same pairs, 3.4 ms a tick, and those bins hold 42–43 % of all late
  ticks (MEASURED, RERUN, "not chased"). Mean effect 1.1 ms. Exact; one hosted profile to find the
  cause; the fix is unknown until then.
- **d2, a motion budget on the miss cache.** 12.8 collider pairs per awake piece (DERIVED: 7,400 /
  580, RERUN) against 2.6–3.2 that touch (MEASURED locally, PATCH), so three in four geometry
  queries find nothing. The fork's
  `stationary_miss` cache skips them only when both sides are exactly still, which a creeping pile
  never is. The exact extension: when a query finds nothing within an enlarged distance, skip the
  pair until the two bodies' summed travel and turn could have closed that distance. The skipped
  query's answer is known, so the world is unchanged. PATCH names this as "one design with that
  cache". Avian's own recycling halved queries locally (9.4–12.2 to 4.7–6.9 per awake piece,
  MEASURED, PATCH) and cannot be switched on for the reasons PATCH lists. Forecast: a quarter to a
  half of the narrow phase, 2–4 ms of E3's 26 ms (DERIVED). Kind: an extension of the fork-only
  module, with its draft in `upstream/avian-still-pairs.md`. Count first: the share of non-touching
  queries whose separation exceeds the tick's travel by the enlarged distance; go at half or more.
  Fails by costing more in bookkeeping than it skips near tanks, where everything moves.
- **The solver** has nothing exact left: it costs per constraint per substep (BENCH), and
  `reduce_contacts` has already cut the constraints. Fewer substeps is not proposed (see "What I
  would not do").
- **The rules' 10 µs** belong to `destruction-law-cost-design-2026-12-01.md`; a held piece pays none
  of them.

d1 and d2 are exact: a player sees nothing, the wire is untouched, and each is proved by the same
world tick for tick, as RERUN's harness already checks. Effort, my estimate: d1 one hosted profile
and then a fix of unknown size; d2 one count, then two to three review rounds in the fork module.

### (e) Fewer pieces at the source

Not mine to design. What the new reports allow me to say about rubble that tanks make:

- **They measured felled houses only.** Neither SHELL nor BLOW ran the junction drive or E3. The
  defects are: the landing law reads the solver's per-point split of a resting group's weight as
  the ground's bearing (247–1,977 joints over strength on intact shells, against 0–23 with the same
  weight spread by area); and it shares a gentle knock out inside a part at stresses that are not
  physical in size (a 44 J knock cracking 63–102 joints a median 5.8 m away, where a physical
  estimate gives 9–13 kPa against 165 kPa of strength).
- **Where they could act on tank-made rubble.** Only on loose groups of several chunks, at rest or
  at a gentle knock. The junction drive runs the landing law 32 times a tick (55,511 landings in
  1,732 ticks, LAND), and almost every fallen chunk ends as its own piece: about 0.9 pieces per
  chunk (DERIVED: 794–872 pieces, LAND, over 897–958 fallen chunks, RERUN; local pieces over hosted
  chunks, so rough). So the fragmentation is nearly complete, and the question is which law did it.
- **Three sources, and no report splits them.** Chunks the tank frees one at a time at its contact
  (the standing building's laws, not these defects); panels that topple from height and
  legitimately break up (SHELL keeps hundreds of pieces from a wall landing flat at 3–4 m/s inside
  the believable range); and groups that land gently and then come apart at rest or at gentle
  knocks (the defects).
- **The one measurement there is points low.** The first fix of this family, the landing share, took
  the felled houses that shattered from 571–883 pieces to 14–28, one to 212 (RERUN, E2), and moved
  the junction's pieces by 9 % and its peak awake by 7 % locally (LAND). On the host E3's pieces
  per working tank went from 209 to 215 and its tick from 26.80 to 26.16 ms (RERUN).
- **My bound.** The pieces a tank is itself working are legitimately single: 76 of the 274 awake in
  a tank's island are within its reach at a tick (COUNT). If the other 0.7 lay in groups of k chunks
  instead of singly, bodies there fall by 1 − 1/k while colliders do not, and about three quarters
  of a piece's cost follows the body. For k = 2, s = 0.26; for k = 3, s = 0.35 (DERIVED; k is
  assumed, and nothing says it would exceed 1). So: **none to a third**, unmeasured.
- **What would settle it.** On the existing junction drive, tally each separation by the law that
  made it; for the landing law's, by SHELL's signature (the joint was already over strength under
  last tick's per-point bearing) and by blow energy. One local measurement, in the source lane.

**What this does to the ranking.** It does not displace (a): the ceiling is lower, unmeasured, and
the one data point says the working-tank count barely moves. It does set the order. The source law
lands first because it is a truth fix already being designed and because every other forecast is
made on the pile it leaves; (a)'s count is taken now and taken again on the first build that carries
it. It also lowers the value of (b) for tank-free piles: an 800-piece pile that no longer forms
never meets the island's exponent.

### (f) Do nothing more, and bring the owner the choice

Two working tanks stay at 29.7 ms and a third of their ticks run late. A four-core server cuts
13–25 % at best: 23.6 ms for two and 43.5 ms for four (DERIVED, RERUN; no four-core run exists). So
a larger server does not carry working tanks. "Simplify" means coarser chunks in the buildings'
data: fewer, larger blocks from every wall, visible everywhere, and a data change, not a limit. It
is a real option and it is premature: the source law, the re-count and the two exact savings report
within a few measurements, and each changes the price of that choice.

## Recommendation

**Path: (a), hold rested pieces one by one on motion and support, behind three gates.** The source
law lands first and is not mine. d1 and d2 run beside it on their own counts, since they are exact
and need no decision.

**First measurement: the re-count.** One counting build on the existing never-merged lane, moved
onto main's tip, two local drives (W1 and W3 as COUNT ran them), each twice.

1. *Unit.* The push is read from `contact_transfer`'s momentum reading, or as half of
   `total_normal_impulse`, as one net vector per piece, against mass × rest speed.
2. *Hold simulation, two arms on the same recorded world.* Arm M: no push test; movers are bodies
   whose `SleepTimer` is zero; thaw by reach of movers, by support, by load. Arm P: arm M plus the
   push test of item 1. Report for each: held share of awake piece-ticks (whole window and each
   half), hold length (median, p90), switches per tick (mean, p99), share of ticks with any switch,
   thaws by cause, and held share with the budget lifted.
3. *Census of causes*, on rested pieces: for each matched contact point, the angle between last
   tick's and this tick's friction axes and the friction impulse re-applied wrongly because of it,
   over the point's substep weight; the points on a persisting pair that start with no impulse, and
   what they end the tick with; for every timer reset of a rested piece, whether its point set
   changed on that tick or the one before, whether a cold point was present, and whether it is a
   single chunk on the ground.

**Go lines, stated now.**

- *Build (a)* if arm M holds 0.50 or more of W1's awake piece-ticks over the whole window. DERIVED:
  the bar needs s = 0.44 for two working tanks, divided by an assumed 0.9 for a held piece's
  remaining cost.
- *Stop* if arm M holds under 0.40: no per-piece hold is built in any form, and the answer is (e),
  (d) and then (f).
- *Between:* wait for the source law's junction numbers and count again on that build.
- *Arm P* is the fallback only if the owner declines the slow press, and only if it holds 0.50.
- *b1, b2, b3:* a cause earns a fix if it is present at half or more of the push changes over the
  intended threshold, or of the rested pieces' timer resets. Under that, it gets an upstream draft
  if it is a defect and no patch.

**Second and third gates, only if the first clears**, one lane, before any design is written out:

- *The switch tick.* Find what in `publication_ecs` costs about 5 ms on any tick that freezes. Go:
  a tick that switches eight pieces costs at most 1 ms more than its neighbours on the host. If the
  cost is inherent to a body-type switch, (a) is not built.
- *The switch probe.* In W3, at one tick, really switch a tenth of the rested pieces to static in
  the freeze's order and compare their neighbours' timer resets over the next 16 ticks with the same
  ticks of an untouched run (runs repeat tick for tick, SHELL). Go: at most twice the untouched
  rate. Over that, holds unsettle their neighbours and the saving the count shows is not real.

**The owner's question.** One, in plain words:

> While a tank is still working one part of a rubble pile, may the pieces elsewhere in that pile
> that have lain still for half a second become fixed in place, as a whole pile already does today
> once all of it has come to rest, and come loose again only when something moving reaches them or
> what they rest on gives way?
>
> You would see three things. Such a pile stops its slow slide downhill (3–6 mm a second today). A
> blow travels into held rubble one piece deeper every 1/32 of a second instead of all at once. And
> something pressing on held rubble slower than about half a kilometre an hour does not shift it.

**Recommended answer: yes**, provisionally, judged on a capture of a tank driving into and over a
held pile beside the same drive on main. It is asked now so the gates are not run for a rule the
owner would refuse.

### What I would not do, and why

- **Build anything before the re-count.** The count that said no tested a term twice as strict as
  its own reason, and its simulation has never been run without the push test.
- **Start (c).** A divergence in the fork for a smaller saving than (a), unless (a)'s switch cost
  proves inherent.
- **Patch the friction basis on my reading alone.** A fork patch needs its measured justification;
  the census gives it or does not.
- **Cut substeps from six to four.** BENCH derives 8 % of the tick; settling gets worse with fewer
  solves (BENCH), which lengthens exactly the awake time this work is about; and the owner asked to
  feel that lever before it moves.
- **Bring (f) to the owner now.** Three cheap measurements change its price first.
- **Fix house_0074's long settling by itself.** The source law removes that pile.

## Rejected candidates

Each needs something the owner has banned.

| candidate | why it is rejected |
|---|---|
| raise the push threshold until it clears the solver's noise | a number tuned to make a test pass; mass × rest speed is derived and stays |
| judge rest over a window, forgive a one-tick failure, or sleep an island on a majority | a grace period or threshold on the rest law; SITES lists force-sleeping an island whose members fail the test as banned |
| raise the rest speed or shorten `TimeToSleep` | numbers tuned to an outcome; the test would then pass bodies that are moving |
| add damping or velocity decay to resting pieces | damping added to stop a cascade |
| merge pieces that rest together into one body | the contacts between them stop answering, and it invents a bond the materials do not have |
| stop tank contacts from linking islands, or exempt pieces near tanks | an admission rule by body type; it would also not work, since the pieces a tank pushes keep the island awake |
| cap awake pieces, remove pieces on a timer, or simulate far piles more coarsely | a count or size limit that changes behaviour |
| let held pieces ignore loads above some size | a contact that stops answering |
| turn Avian's contact recycling on | not banned, but PATCH's reasons stand (belts, the turret proxy, contact reading); d2 is its exact form |

## Unknowns, and what would settle each

| unknown | what would settle it |
|---|---|
| held share with the unit fixed, with and without the push test | the re-count, items 1 and 2 |
| whether a real switch unsettles the neighbours | the switch probe |
| why a freezing tick costs 5 ms whatever its size | a profile of `publication_ecs` on one freezing tick, then one hosted drive |
| how much of a held piece's cost remains at its boundary (I assumed 0.05–0.15) | the first hosted E3 of a build that holds |
| what drives the creep and the moving loads | the census, item 3, and an A/B of b1 in the counting build on W3 |
| what makes rim chunks rock every other tick | the census's timer-reset rows |
| whether the friction basis is still so at upstream's head | reading upstream's repository (no web this session) |
| the share of junction and E3 pieces owed to the landing law's defects | the tally by cause on the junction drive, in the source lane |
| whether larger pieces change the eligible share | the re-count repeated on the first build with the source law |
| why the narrow phase loses parallelism in a third of E3 | a hosted profile of those bins |
| how many tanks work rubble at once in a 30-tank battle, which sets how much is enough | the owner, or the first playtest's logs |
| what four cores really buy | a four-core run; every four-core figure here is a best case DERIVED from the serial share |
| whether the island law e^(−N / 113) holds beyond one pile | the same holder count on E1's and the junction's piles |
