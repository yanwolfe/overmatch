# The drivetrain's interval is the solver substep

Lane `drivetrain-interval`, branch off `main` at `11fb4102`. A deliberate behaviour change.

## What states the interval

`SIM_STEP` (`src/sim_tick.rs`) owns it: `SimStep::solver_interval()` is the timestep over the
substeps, divided as Avian's schedule runner divides it (`SimStep::solver_interval`,
`Duration::div_f64`). At 64 Hz x 6 it is 2,604,167 ns (DERIVED). Five readers, no other source:

| Reader | Before | Now |
|---|---|---|
| Load gate, `check_derived` torque slope and `free_bound` | whole tick | solver interval |
| `roundoff_torque_scale` (the Driver's margin M) | whole tick | solver interval |
| Driver's candidate price, `candidate_pull` | whole tick | solver interval |
| Resting trial, `wake_driven_tanks` | tick x physics relative speed / installed count | the owner's count and `SIM_STEP.solver_dt()` |
| Arithmetic fixture, `drive_fixture::step` | whole tick | the owner's count x solver interval |

Awake tanks already read `Time<Substeps>`; a test now holds that clock to the owner's interval.

## The gate's moved admissions

The inequality is `h * max|dT/domega| <= J`, monotone in `h`, so nothing that passed now fails.

| Data | Slope sum (N m/rpm) | J needed, whole tick | J needed, solver interval | J | Before | Now |
|---|---|---|---|---|---|---|
| Shipped tank | 26.20 | 3.909 | 0.652 | 4.0 | pass | pass |
| Lab fixture | 33.31 | 4.97 | 0.828 | 6.0 | pass | pass |
| Steep-branch fixture, 55 N m/rpm knot on the shipped curve | 61.91 | 9.24 | 1.54 | 4.0 | refused | admitted |

All DERIVED by hand from `tiger_1.tank.ron`, `engine.ron` and the gate's formula. The shipped
tank's binding term is the idle catch (1300 N m over a 50 rpm droop). At a 31.25 ms tick the
whole-tick gate needs 7.82 kg m2 and refuses the shipped 4.0; the solver-interval gate needs 1.30.
The steep-branch test's fixture is now derived from the gate: a knot rising twice the slope this
crank resolves.

`free_bound` (crank energy overflow) moves no shipped or fixture verdict.

## Composition cannot disagree with the gate

`certify_step` (`src/net/physics.rs`) refuses, before startup and in `FixedFirst`:

- a `Time<Fixed>` timestep other than the owner's (as before);
- a `SubstepCount` other than the owner's, coarser or finer;
- a `Time<Physics>` relative speed other than 1.

It moved from `FixedPostUpdate` (before `PhysicsSystems::First`) to `FixedFirst`, because the
resting trial reads the step in `FixedUpdate`, ahead of physics. The test counts runs of a
`FixedPreUpdate` probe: zero in every refused arm, more than zero for the unchanged composition.

The first commit admitted a finer count. Review round one refused that, correctly: only tests
installed one, the Driver's price and the roundoff scale stayed at the owner's interval while
delivery ran at the finer one, and a count large enough rounds the interval to zero. The
certificate is now exact, and `wake_driven_tanks` and `commit_drivetrains` read the owner, not
the `SubstepCount` resource. `drive_fixture::app_substeps` is deleted.

Substep sweeps. "Independent of the substep count" is no longer reachable in any composition, so
no test installs a count; each is restated at the owner's:

| Test | On `main` | Now | Witnesses |
|---|---|---|---|
| `scheduled_substeps_replay_contact_prepare_finish_and_publish_only_after_the_loop` | 1, 6, 11 | installed | bit-exact replay of the motor call sequence the substep loop runs |
| `a_holding_brake_holds_on_a_solver_slab` (was `..._at_any_substep_length`) | 1, 3, 6, 12 | installed | a held brake constrains the hull through solver contacts, cached friction or fresh |
| `free_belts_gain_force_times_tick_duration_over_inertia` | 1, 6, 11 at a 0.125 s fixture tick | `step` at the owner's tick | a tick's intervals sum to `F*t/I`; an interval advanced for the whole tick, or skipped, fails |
| `an_unsampled_contact_exchange_publishes_only_after_the_loop` | inserted `SubstepCount(2)` | installed | publication waits for the loop |
| `parked_solver_slab_creep` (ignored observation) | 3, 6, 12 | installed | observation only |
| `the_shared_composition_refuses_an_uncertified_step_before_any_fixed_reader` | timestep only | timestep, coarser count, finer count, scaled clock, unchanged | the refusals and their order |

## The drag stop as built

`free_crank_impulse(tp, omega, fuel, drag, dt) -> f64` replaces `bounded_drag`. In f64:
`decrement = (drag * dt / J).clamp(-|omega|, |omega|)`, impulse `= fuel * dt - J * decrement`.

- Symmetric because `engine_drag` is odd in crank speed (verified: `rise` reads `|omega|`, the
  sign is `signum`). At exactly zero `signum(+0.0)` is +1, so drag is not zero there; the stop's
  width is zero there, which leaves nothing.
- Exact: `J * omega` of two f32 values has at most 48 significant bits, so it is exact in f64,
  and with no fuel the solver's free speed `omega + impulse / J` is exactly zero.
- `block::Speed::value` stays the interval-start crank speed; only `free_impulse` carries the
  stop. `coupling_budget`, `prepare_rows` and `advance_rows` take the impulse, not a torque.
- `candidate_pull` (the Driver's price) calls the same function.

MEASURED on two mutants of that function, each run once and reverted:

| Mutant | `free_crank_drag_stops_without_crossing_zero` | `emptied_declutched_engine_runs_down_under_construction_drag` |
|---|---|---|
| `main`'s f32 torque-coordinate stop | fails: -0.0398 rad/s lands at -1.47e-9 | fails: the crank ends at -4.09e-18 rad/s, not 0 |
| forward-only stop | fails: -0.0398 rad/s lands at +0.0398 | passes |

The second column of the first row is the residual `main` leaves in play: a stopped engine's
crank never reads exactly zero.

## Roundoff share

`roundoff_torque_scale` is `J * omega_over / h` at the solver interval: the same accessor the
gate reads. The share was re-measured by the method its label records
(`headless_test::drive_load`, the two `sensed_resistance_and_landing_gaps_*` runs, every settled
same-instant sample's residual).

| | Samples | Residual (N) | Span (N) | Scale (N) | Span / scale | Share | M on the shipped tank (N) |
|---|---|---|---|---|---|---|---|
| Label on `main` | 524 | -1.546875 to 1.062500 | 2.609375 | 33,567,936 | 7.774e-8 | 1e-7 | 3.36 |
| `main` today, whole-tick scale | 520 | -1.562500 to 2.031250 | 3.593750 | 33,567,936 | 1.071e-7 | (1e-7) | 3.36 |
| Tip, solver-interval scale | 520 | -1.718750 to 1.343750 | 3.062500 | about 201,407,600 | 1.52e-8 | 2e-8 | 4.03 |

Residuals MEASURED; scale, quotient and M DERIVED. The tip row was measured twice, at the old
share and at the new one, with identical residuals. The second row is an observation about
`main`: its residual span had already outgrown the labelled one, and its quotient rounds upward
to 2e-7, not the 1e-7 it ships.

The label's "independent-weight rigs verify this separate scale" sentence is gone: no such rig is
in the tree. The rejected weight-based bound stays, with its source record.

A composition finer than the owner's divides the crank's speed change by a shorter interval than
M's scale states. No shipped composition is finer.

## Before and after, once

A deterministic headless drive of the shipped tank on the offline composition, 91 s at 64 Hz,
one trace row per tick: idle 2 s, full pedal 25 s, full pedal with wide steer 8 s, release 8 s,
full reverse 12 s, release 8 s, neutral pivot 8 s, release 4 s, 0.3 pedal 10 s, release 6 s. Run
at `main` (`11fb4102`) and at the tip with the instrument in a temporary test, not kept.

**In play nothing a player can perceive moved.** MEASURED:

- Every discrete event lands on the same tick: launch gear at tick 128, upshifts at 215, 282,
  404 and 653, the reversal at 2853, its launch gear at 2873, the return to forward at 4800 and
  4820, every park latch, 2 m/s at tick 203, 8 m/s at tick 844.
- Largest differences over the run: hull speed 4.2e-5 m/s, belt speed 4.3e-5 m/s, yaw rate
  2e-6 rad/s, crank 0.0053 rpm.
- Launch times on the six declared grounds (to 0.5 and to 2 m/s) are identical to the tick.

The rounding-level differences start at tick 162, in the last digit of one belt force: the crank's
free impulse is now `fuel*dt - J*decrement` in f64 where it was an f32 torque times `dt`.

What the change can move in play, and whether this drive reached it:

| Change | Where it acts | Reached by the drive |
|---|---|---|
| Drag stop | the last interval of a crank running down to rest with no fuel (engine out of action, or a backward crank) | no: the engine ran throughout |
| Roundoff share, M 3.36 to 4.03 N | a gear choice whose spare lies between the two margins | no gear event moved |
| Driver's candidate price at the solver interval | a candidate whose crank guard or clutch capacity binds within one interval | no gear event moved |

Shift points, launch and engine braking are unchanged for the owner's feel.

**In fixtures** every `drive_fixture::step` call now advances six solver intervals, so every
arithmetic witness moved from the whole-tick regime to play's. Of 398 `track` and `net::physics`
tests, two failed on the regime change and are restated below; the rest held.

## Tests

Rewritten, with the invariant each now witnesses:

- `a_pivot_without_combustion_spends_only_stored_crank_energy`: with a running engine, over every
  solver interval that starts at or above the steering rev target, fuel plus catch is exactly zero
  and belt-plus-crank energy does not grow; the first interval that starts below the target is
  fuelled. A seed at the target crosses it inside its first tick (asserted), which is the arm a
  whole-tick fuel decision fails. The pivot check reads only checked intervals. Energy allowance
  `(1 + eps/2)^2` (DERIVED: only the end state is published to f32; premise, the f64 solve's own
  rounding is below the pivot's losses), where it was `1e-5` relative plus `1e-5` J. Closes
  sim-step-18.
- `held_reversal_waits_at_rest_and_pays_exactly_one_cut`: rest is the Driver's own exact belt rest;
  once stopped the belts stay stopped; the swap arrives after exactly `hold + 1` such ticks. It
  failed because the old proxy for rest was "below the park speed": on the compact fixture's 10
  degree grade one tick now starts below that speed with the belts still moving (34 against 33).
- `rev_match_across_upshift_is_continuous`: belts carried from tick to tick instead of reset to
  a held speed; the slew bound holds per solver interval from that interval's own torques, in
  f64 with half an epsilon of the published end speed (DERIVED) as its only allowance; the
  closed clutch is locked through the last tick and the crank matches the belts to one
  `f32::EPSILON`. It failed because the fixture's per-tick belt reset needs about 12.9 kN m of
  clutch torque within one interval (DERIVED) against 2.86 kN m of capacity, so the first
  interval of every tick slipped.
- `free_crank_drag_stops_without_crossing_zero`: the solver's free speed is exactly zero from both
  sides of rest, at speeds derived to lie inside one interval's Coulomb drag.
- `affine_ground_energy_account_covers_launch_staff_and_latched_states`: the dissipation
  inequality per solver interval. Drag's impulse is the applied input, taken from
  `free_crank_impulse`; the inequality is the independent claim. Its `64*eps` allowance is not
  derived (sim-step-30).
- `unused_steering_rating_cannot_reduce_a_powered_launch` and
  `redundant_stops_keep_held_and_driving_independent_of_the_warm_seed`: their raw row solves ran
  a whole tick; they run one solver interval.
- `drag_release_and_driver_read_the_command`: the probe assertions read the first interval, the
  one that starts at the fixture's crank speed.
- `a_steep_torque_branch_is_refused_by_its_slope`: fixture knot derived from the gate.
- `construction_admits_finite_scales_and_refuses_unrepresentable_arithmetic`,
  `unresolved_crank_inertia_is_refused`, `construction_refuses_an_unresolved_idle_catch`:
  thresholds restated at the solver interval through one helper.
- `the_shared_composition_refuses_an_uncertified_step_before_any_fixed_reader` (was
  `..._refuses_another_fixed_step_before_simulating`): three refusals, one admission, the order.
- New: `the_substep_clock_advances_by_the_owners_solver_interval`.
- The sweeps in the table above.
- `drive_load`'s residual guard asserts the label's quantity, the residual span of a drive
  against M, where it asserted each residual's magnitude.

Deleted: none. `drive_fixture::substep_tick` is gone; `step` is the one stepping path, and
`step_each` is `step` with a per-interval witness.

`top_gear_wide_steer_preserves_the_outer_belt_differential` passes unchanged under the
subdividing fixture.

## Backlog

Closed: sim-step-10, sim-step-15, sim-step-16, sim-step-17, sim-step-18, sim-step-23, and the
`transmission/tests.rs` part of sim-step-25 (both loops are stated as durations and now carry a
`Fixture` label).

Left open in files this lane edits, each a separate decision or a separate body of work:

- sim-step-06 (`drive_load.rs`, the course residual at the alternate step): the margin's scale now
  follows the solver interval, which is the row's fix, but nothing here ran the alternate step.
- sim-step-11 (`shift_secs` rounds to the nearest tick), sim-step-20 (idle-settling activation
  tick): timing-contract decisions.
- sim-step-14, 19, 24, 26 (`sim_tick.rs` duration parsing).
- driving-19, 20, 21 (`track_scorecard.rs` oracles), driving-23, 24, 25 (`track/sim.rs` missing
  truths): this lane touched one ignored sweep and one interval read in those files.

Added: sim-step-27, `TransmissionInput.dt` does two jobs; sim-step-28, the stop ignores fuel
below Coulomb drag near rest; sim-step-29, the resting trial under a paused physics clock and two
unwitnessed registrations; sim-step-30, the energy account's underived allowance.

## Review round one

Fixed as asked: the exact certificate and its wording at every site; the pivot test's mid-tick
arm; the energy account's applied input; the derived allowances; the two whole-tick test
advances; `free_bound` on `SIM_STEP.solver_dt()`; a named finite-crank assert before the stop's
clamp; the lab fixture's stale minimum (about 0.83); the share's label (the interval dependence is
DERIVED, the scale names its construction); the span guard; `main`'s re-measure and the
historical independent-weight instrument in the design doc; one `kinetic_energy` test fn; the
gated probe capture.

The before/after drive was run again at this tip: its trace is byte-identical to the first
tip's, and the residual instrument repeats (520 samples, -1.718750 to 1.343750 N). Nothing moved.

One judgment differs in detail from the request: the pivot test's non-vacuity check stays
"every running seed pivots", because the seed at the target does pivot inside its one unfuelled
interval (MEASURED by the first run of the new arm).

## Review round two

- `drive_load` asserts both guards: every same-instant residual's magnitude inside M (as on
  `main`), and the label's quantity, the span pooled over every drive of each
  `sensed_resistance_and_landing_gaps` instrument, inside M, once, with a non-zero sample count.
  MEASURED at this tip, M 4.03 N (DERIVED): declared grounds 480 samples, pooled span 2.500000 N,
  largest magnitude 1.265625 N; the course 40 samples, span 3.062500 N, largest magnitude
  1.718750 N. Both guards hold on both instruments. The label's 520 samples are the two
  instruments together; they are separate tests, so no one assertion pools all 520.
- `check_derived`'s interval went from the f64 seconds of the `Duration` to the f32
  `SIM_STEP.solver_dt()` widened, the value the drivetrain integrates with. DERIVED: the
  threshold moves by at most half an f32 ulp, about 6e-8 relative; no shipped or fixture verdict
  is that close.
- `drive_fixture::solver_dt` and the free `sim_tick::solver_interval` are deleted: every caller
  passed the owner's tick, so each reads `SIM_STEP.solver_dt()` or `SIM_STEP.solver_interval()`.
  `finish_tick` lost its threaded `dt`; the sandbox's `commit_drivetrain` reads the owner's count
  as its production twin does.
- Added sim-step-31, the brake test's underived 64-ulp allowances.

## Not verified

- The pivot test's new arm against a mutant: a once-per-tick fuel decision is not a one-line
  change, so the arm's failure under it is argued, not run.

- The stop, the new margin and the solver-interval price in a game session: the trace is a
  headless test and reached none of the three.
- A 31.25 ms tick: the gate's figure for it is DERIVED, no test ran at that step.
- The full suite; it runs on CI. Run at the first commit: the `track`, `net`, `headless_test`,
  `tests`, `sandbox` and `sim_tick` filters (MEASURED 2843 passed, 0 failed, 43 ignored). Run at
  this tip: `track` and `net::physics` (398 passed), `headless_test::drive_load` and
  `headless_test::track_scorecard` (23 passed, 11 ignored), CI clippy, the format check and the
  server check (two dead-code warnings in `src/tank/model.rs`, a file this lane does not touch).
- Timing isolation: another lane's capture launched game processes while the baseline trace, the
  first tip trace and possibly the first commit's test run executed; the second round's runs
  started with no game process alive. Those runs are deterministic fixed-step
  tests, and the tip residuals repeated exactly on a second run, so no reported number depends on
  wall time; the rule was still broken.
- `parked_solver_slab_creep` is ignored and was not run.
