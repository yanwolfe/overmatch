# Simulation step ownership

This lane concerns Overmatch, the multiplayer tank video game. References to its damage model,
rounds, structures, crew stations and HP pools describe game state only.

## Owner and certificate

DERIVED from the previous Bevy fixed interval and vendored Avian default: shipping remains
64 Hz with six solver substeps. `sim_tick::SIM_STEP` owns both values. `SimStep::solver_interval`
uses Avian's rounded duration division: DERIVED 15.625 ms per tick and 2.604167 ms per solver
substep. `net::physics::extensions`, reached by offline physics, network physics, both sandboxes
and bitprobe, installs the fixed clock and subdivision together. Lightyear reads the same owner;
the server and UDP harness duplicate constants are gone.

Source verification: `track::sim::prepare_surface_speeds` reads `Time<Substeps>` and calls
`DriveTick::prepare_contact`, which calls `transmission::prepare_advance`; the resting trial in
`wake_driven_tanks` likewise advances the crank over each solver interval. The torque-slope
gate therefore certifies the solver interval. The shared seam refuses a different fixed clock
or fewer solver substeps, before startup simulation and at frame/tick/physics entry. It also
refuses non-unit `Time<Physics>` speed, which would enlarge the actual integration interval;
slow motion uses `Time<Virtual>`, and pausing remains admitted. Finer subdivision remains
admitted, including the integration test sweeps.

MEASURED admission: the shipped drivetrain data loaded before and after without retuning.
The previous synthetic steep-curve fixture changed from refusal to admission: DERIVED slope
55 N m/rpm and fixture inertia 4 kg m². Its test now chooses inertia below the analytical
solver-interval resolution bound; it no longer obliges the conservative whole-tick refusal.

## Tick-number inventory

Unless explicitly called out below, durations in this inventory are DERIVED unit restatements
of shipping counts. Inline fixture values remain fixture data; no game timing taste was retuned.

Converted to seconds or a rate, then quantized at the owning edge:

- Cosmetic fire-cue age: `stale_fire_s`, 0.25 s, checked at the build gate and quantized against
  the owner. Cosmetic catch-up horizon: 1.5625 s. Visual transport TTL: 0.25 s.
- Grip contact-loss dwell: 0.125 s, with a compile-time representation check for its byte counter.
  Freeze switching work: 512 pieces/s, rounded up to a whole per-step budget; whole islands keep
  their existing admission rule.
- Harness grammar: `duration_s`, `fire_at_s`, `fire_interval_s`, `fire_until_s`, `throttle_s`.
  Defaults: run lead 4 s; held-fire warmup 3 s; arc throttle 4 s; straight throttle 15 s;
  arc capture 9.375 s; straight capture 20 s; first primary click 4.6875 s; spacing 4 s.
- Sandbox harness: `warmup_s`, `duration_s`, `switch_at_s`; default settling 3 s and recording
  10 s. The tracked friction bed uses the same grammar.
- Recorder warmup: `SPIKE_COST_WARMUP_S`, default 6 s. Receive-stall recurrence:
  `SPIKE_BURST_PERIOD_S`; the diagnostic field-link fixture is 0.515625 s.
- Bitprobe stimulus endpoints: 2, 4, 28, 36, 40, 44 and 48 s. Replay phase boundaries and
  snapshots, weapon cycle fixtures, integration/settling windows and transport test windows
  likewise state seconds and read the owner.
- Shell/Python runners author seconds, including capture tails, cost runs, hosted client
  lifetimes, ram/park throttle and release smoke. Transmission analysis now selects DERIVED
  four/six-second windows from trace `fixed_dt`; steering selects DERIVED one-second settling,
  two-second minimum coverage and 0.125-second course-exit dwell. Shot/steering/frame analyses use trace
  timing metadata and refuse missing/invalid timing. No rate is parsed from Rust source and
  no `or 64` fallback remains. Missing, boolean, non-finite or nonpositive timing is refused;
  shot joins and frame captures additionally refuse mismatched rates. Reading the harness's
  run-lead declaration reads seconds only.
- Tooling limit decision: the hosted harness's effectively-unbounded counter sentinel becomes
  an explicit Resolution limit of DERIVED 24 hours (one day) for an abandoned client. Normal
  teardown still ends it first. This is a tool lifetime bound, rather than a unit restatement;
  a longer hosted workload is outside the verified coverage.
- Additional fixtures: connection and replication waits, the short delivered-disconnect window,
  headless settle/stimulus windows, construction observation windows and the raw engine clocks
  read the owner. The spec's invalid-duration fixture derives out-of-horizon seconds
  from the owner rather than assuming a particular rate.

Readers of the owner:

- Fixed physics installation and both Lightyear compositions; server battle spans and UDP
  test floors; bitprobe rate and stimulus; track envelope and sandbox belt interval.
- Headless clocks and elapsed-time counts; manual fixed-step fixtures in physics, construction,
  driving, game damage-model flight/repair, servo, view, UI and network tests. Independent
  frame periods and deliberately varied integration intervals remain authored seconds.
- Trace, shot trace and cost metadata read the installed clock. Frame-cost metadata exposes
  the owner to capacity analysis. The scene census samples one quantized simulation second.
- Gear-shift and weapon timing already authored in seconds keep their existing rounding laws.

Per-tick by nature, retained with their reason:

- Session/authority/view counters, deadlines, wrapped signed differences, sequence numbers,
  tick identities in traces and protocol fixtures: discrete positions or arithmetic boundaries,
  not authored elapsed durations.
- Replicon's checkpoint window (DERIVED 64 checkpoints from its contract), the Driver's
  two-sample statistical floor and per-message/per-tick visual byte/batch ceilings: bounded
  history, statistical rank or work/transport granularity.
- Shot-loss protocol workload: `SUSTAINED_RELIABLE_TICK` remains Fixture tick 31, a vacant slot
  in its rotating weapon schedule; converting that identity into a duration collided with an
  automatic slot at the alternate step. Its Fixture twelve automatic facts per tick are stress
  work per tick, not elapsed time. The contact-only commit fixture retains its two manual
  exchanges as the declared subdivision of its synthetic loop.
- Network HUD warning/alarm thresholds (DERIVED one/two excess tick budgets from style data):
  they deliberately compare performance against the current tick budget, rather than wall age.
- View-clock bandwidth and quantization/pacing fixtures expressed relative to authority sample
  spacing: sampling-resolution laws, not a second elapsed-time owner.
- Raw tick-span codec, wrap, pause/resume, deadline-ceiling, hash-discrimination and load-share arithmetic fixtures:
  their chosen integer boundaries test counter arithmetic independently of rate. In particular,
  the loading codec's Fixture 32-tick bases, paused-gate sample counts and neighbouring hash
  inputs distinguish discrete representations; they do not specify a wall duration.
- Numerical coverage and bounded observation counts remain counts where their consumer is a
  sequence of operations or a per-tick price sample: repeated recoil-stop kicks, finite
  convergence/rounding sweeps, scheduler/frame transitions, and the ignored loose-piece pricing
  bed's Fixture 640 samples. These are not elapsed-time pacing or gameplay deadlines.
- Frame-capture `step_s: 0.015625` is already seconds and controls capture sampling. The
  pen-cam probe's 16 ms display frame is likewise an independent frame period. Neither installs
  a simulation interval.
- Other sweep hits are spatial/angular sample counts, integer bit/limb widths, raster extents,
  bisection iterations, cryptographic lengths, byte budgets, physical fixture values or recorded
  examples, rather than tick durations.

## Additional readers: laws unchanged

- Servo: `speed * dt` stopping reserve moves with the tick; the braking law is unchanged.
- Game damage-model projectile motion: gravity/drag splitting and endpoint-velocity position
  integration produce rate-dependent numerical trajectories; the flight law is unchanged.
- Contact reduction: the next-step gap includes closing normal speed times the tick, so retained
  contacts can move with the step; its selection law is unchanged.
- Construction: slow-contact impulse budgets depend on the outer interval; fast crossings cap
  at remaining work. Solver allocation depends on the substep count, including the existing
  per-substep work floor. These laws are unchanged.
- Gear shift: authored seconds are rounded to the nearest tick independently of the Driver's
  sensing window; realized shift duration can move. Rounding is unchanged.
- HUD: excess-time warnings scale with the current tick budget. Their tick-budget law is unchanged.

## Evidence

MEASURED shipping verification:

- `cargo fmt --all --check`: passed; `git diff --check`: passed.
- `scripts/serial-cargo clippy --locked --workspace --all-targets --features dev_ui,bitprobe -- -D warnings`: passed.
- Targeted library tests: 2,380 passed, zero failed, 41 ignored, 511 filtered out. The selection
  covers every edited module and its timing readers, including protocol, spec, guns, trace,
  game-state replay, raw physics, view effects, all headless fixtures and the shared compositions.
  The unchanged immutable-geometry `ballistics::field_casts` tests were excluded; ignored
  measurement beds were not run. The full suite remains CI's responsibility.
- `scripts/serial-cargo check --no-default-features --bin overmatch-server`: passed. The feature-off
  build retains its unused sound-data field warnings; the CI clippy feature set is warning-free.
- Python shot tests: 45 passed; performance tests: 134 passed; cost tests: 14 passed.
  The AWS selection initially passed 90 cases and failed two prerequisites; after regenerating
  the embedded host script and installing the pinned backend dependencies, both failed cases
  passed on rerun. No AWS case remains failing.
- Backend type checking and generated-host verification passed; EC2 adapter tests: 126 passed.
  Changed Python files parse; shell syntax checks pass. ShellCheck found a stale smoke-runner
  variable after its rename; it was fixed, and that script's ShellCheck passes. The transmission
  analyzer's metadata windows were also checked at independent fixture cadences and missing
  timing was refused.

The shipping Rust selection was:

```sh
OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1 \
 scripts/serial-cargo test --lib --features dev_ui,bitprobe -- \
 sim_tick:: net:: track:: track_sandbox:: ballistics:: shooting:: aim:: tank:: \
 construction:: debris:: collider_rehome:: contact_transfer:: command:: cost:: \
 crew_ui:: dev_capture:: frame_cost:: headless_test:: terrain_grid:: sandbox:: \
 scatter:: rounds:: shot_trace:: bitprobe:: vfx:: easing_tests:: drive_row_tests:: \
 damage::repair:: damage_cam:: spec:: guns:: trace:: avian_ext:: world::boundary:: \
 tests::avian_ tests::doc_citations tests::ui_ascii \
 --test-threads=1 --skip ballistics::field_casts::
```

### One before/after comparison

MEASURED deterministic headless bitprobe captures, before editing at base `768b4c7e` and after
restoring the shipping owner: 1,809 named startup values and all 3,072 ticks in all seven seams
are raw-bit identical. The scenario is DERIVED 48 simulation seconds. No comparison test or
recorded-output obligation was added.

Both runs used `OVERMATCH_UNATTENDED=1 OVERMATCH_WINDOW=hidden OVERMATCH_MUTE=1`; process
censuses refused a concurrent game. The after capture additionally held `scripts/build-lock`
across the run. Builds used `scripts/serial-cargo build --features dev_ui,bitprobe --bin bitprobe`
(the after build also used `--locked`). Comparison:

```sh
python3 scripts/bitprobe/diff.py /tmp/sim-step-before.gz /tmp/sim-step-after.gz
```

MEASURED decompressed SHA-256, equal for both dumps:
`0bd9886ea4e5e8f5f0a7254a1b0c552ca942816b3c8cc7eeea24fe75dec3dc46`.
The local captures, build logs, `/tmp/sim-step-comparison.txt` and
`/tmp/sim-step-shipping-tests.log` retain the evidence.

### Alternate-step flush

DERIVED temporary step: 50 Hz with seven solver substeps. It was restored before the shipping
verification and is absent from the commit. MEASURED initial broad selection: 1,961 passed,
30 failed, 40 ignored. Follow-up selections measured 350 passed / four failed / one ignored,
then 40 passed / one failed, and 94 passed / one failed in the additional duration readers.
These counts are separate overlapping selections, not an aggregate pass claim.

The flush corrected hidden assumptions in raw-engine and bare-view clocks, contact-phase
fixture placement, swept-body velocity, absolute reload/HUD/harness counts, respawn rounding,
fractional-cap debt, settling windows and the spec's signed-horizon fixture. It also replaced
first-step recorded steering ratios and exact sensing-sample counts with their actual
invariants. The synthetic steep-curve refusal fixture now derives an unresolved curve from
the certified interval. A mistaken owner substitution for the manual two-exchange fixture was
reverted to its discrete operation count. The reliable-shot slot identity stayed discrete.

The final spec horizon rewrite followed its alternate-step failure. Shipping tests verify it;
an independent float/ceiling calculation also verifies it at the alternate interval (DERIVED
42,949,676 seconds quantizes beyond the signed counter horizon). That final fixture rewrite
and some last seconds-only fixture-window rewrites were not rerun as a complete alternate-step
suite. All edited modules and readers were subsequently covered by the shipping selection.

Remaining MEASURED alternate-step observations, left without law or data tuning:

| Test/reader | Observed difference and disposition |
|---|---|
| `ballistics::contact_classes::a_volley_along_a_long_face_flies_out` | The recorded replay no longer reaches its membership-disagreement witness. The invariant remains; a future cadence lane needs a new witness. |
| `ballistics::recording_tests::a_moving_face_decides_a_skid_in_its_own_frame` | The moving-face case records two bounces where the fixture expects one. Flight/contact law unchanged. |
| `construction::breakage::bounded::tests::a_body_pushed_out_held_or_resting_does_no_work` | The pushed-out fixture accumulates 0.0595047 J instead of exact zero. Contact/work law unchanged. |
| `tests::avian_reaction_bound::a_body_at_rest_or_held_still_does_no_work` | Rest adds 0.000417215 J over one second, beyond its current rounding bound. Reproduced after the clock fix; no tolerance tuning. |
| `headless_test::contact_law_roll_kick_decays` | Third-second RMS is 0.00301664 rad/s against its declared 0.003 bound. No damping or acceptance tuning. |
| `headless_test::drive_load::sensed_resistance_and_landing_gaps_on_the_course` | Its same-instant residual exceeds the current owned numerical allowance. Exact numerical cause remains unverified; no drivetrain tuning. |
| `net::view_clock::udp::bounded_eighty_ten_udp_has_no_settled_holds` | Cursor delay is 0.0625 s outside the fixture's derived phase band. Pacing law unchanged. |
| `net::view_clock::udp::loaded_server_compute_distribution_has_no_settled_holds` | One settled read hold, 0.0078125 s. Pacing law unchanged. |
| `net::view_clock::udp::sixty_ms_udp_bursts_are_covered_after_the_window_settles` | Two settled read holds, 0.015625 s total. Pacing law unchanged. |

The shipping selection passes every case above. Alternate logs are retained as
`/tmp/sim-step-nonshipping.log`, `/tmp/sim-step-50-recheck.log`,
`/tmp/sim-step-50-final-tests.log` and `/tmp/sim-step-50-extra-readers.log`.

No replicated type layout or `WIRE_TYPE_DEFS` changed. Protocol tests, including both wire pins,
passed; `PROTOCOL_REV` and its pins therefore stay unchanged.

## Retained lens backlog

This lane promises no simulation behavior change. The user's instruction permits logging why
rows were retained. These pre-existing findings concern different laws, representations or
unrelated test oracles; fixing them here would expand that promise. No row is claimed closed:

- `view-26`: construction view geometry inference and asset-format work.
- `dev-23`, `dev-25`, `dev-26`: unrelated diagnostic switches, shuttle braking-overrun behavior,
  lever-name/error/test cleanup. The seconds conversion does not settle them.
- `destruction-04`, `destruction-12`: resting contact loads and terrain's missing inside law.
- `destruction-22`, `destruction-24`: the existing work-floor witness and rounding allowance.
- `destruction-33`, `destruction-34`, `destruction-35`: frozen-piece reach coverage, its missing
  margin witness and ascending-group representation.
- `destruction-36`, `destruction-38`, `destruction-39`: unpriced dispatch/order and the existing
  disabled-child assertion. The freeze rate conversion preserves these paths.
- `driving-19`, `driving-20`, `driving-21`: scorecard oracles and parked-rubble behavior.
- `driving-23`, `driving-24`, `driving-25`: hull compliance, grip direction and prior-step capacity.

## Limits

No hosted allocation, native archive-smoke game run, GPU/device capture, multiplayer owner play,
external CI run or full-suite claim is made. The orchestrator's independent six-lens review is
still required before landing. The deterministic comparison covers the existing bitprobe stimulus.
The shipping rate is restored before commit. No push, merge, protocol-layout change or asset retuning occurs.

## Review corrections
The game's damage-model changes concern game state only. All T1–T5, B1–B6 and P1–P7 findings were verified in source and addressed; no disagreement.
The arithmetic drivetrain fixture now uses the shipped six-substep composition and its rounded solver interval. The wide-turn fixture starts engaged, as a rolling drivetrain does. Reversal counts the Driver's own decrements exactly. Energy and crank-torque witnesses read each substep's state; the rev-match fixture feeds its integrated belts forward instead of resetting them each tick. The emptied free crank exposed a negative rounding residual: the existing drag stop now acts in free-speed coordinates before coupling impulses, which may still back-drive it. No acceptance bound was widened.
`SIM_STEP.dt()`, `dt_f64()` and `sim_tick::ticks(Duration)` replace long reads; repeated test reads use local `DT`. Production battle/link constructors read the owner. `RespawnWait::at_step` remains for the 10 ms respawn arithmetic fixtures, which genuinely vary it. Authored seconds parse as f64, including script, weapon and sandbox edges.
Cosmetic catch-up stays 100 evaluations per tick; freeze stays eight switches per tick, allowing one oversized island through alone. Their jobs bound work. The field-link period stays 0.515625 s: DERIVED from the MEASURED ~33 ticks at 64 Hz recorded in commit `6a9b80ee`, not a new measurement. Aim delivery/freezes stay discrete tick counts. Omitted Ram throttle means until session end; `fire_interval_s: None` polls readiness each tick.
The Python readers share checked metadata; missing metadata refuses visibly. AWS session planning refuses beyond the client's one-day cap. Warmup refusal names `SPIKE_COST_WARMUP_S`. The old grammar docs and fourteen requested backlog rows are updated.
### Duration decisions at 64 Hz
DERIVED counts below use ceiling quantization. These are authored capture/fixture durations, not physical-law targets.
| Use | Seconds before → after | Ticks before → after |
|---|---|---|
| default fire time / settle limit | 4.6875 → 5 | 300 → 320 |
| default arc capture | 9.375 → 10 | 600 → 640 |
| MG capture | 10.9375 → 11 | 700 → 704 |
| Turret-cursor capture | 53.125 → 53 | 3400 → 3392 |
| short settle | 0.46875 → 0.5 | 30 → 32 |
| post-ground settle | 0.9375 → 1 | 60 → 64 |
| contact/leave window | 0.3125 → 0.3 | 20 → 20 |
| flight window | 3.125 → 3.1 | 200 → 199 |
| view settle | 3.125 → 3 | 200 → 192 |
| settle/checkpoint | 1.875 → 2 | 120 → 128 |
| script fire | 3.4375 → 3.5 | 220 → 224 |
| script steer end | 6.5625 → 6.5 | 420 → 416 |
| drive window | 3.75 → 4 | 240 → 256 |
| script span | 5.625 → 5.5 | 360 → 352 |
| connect limit | 31.25 → 30 | 2000 → 1920 |
| replication limit | 7.8125 → 8 | 500 → 512 |
| tight steer settle | 6.25 → 6 | 400 → 384 |
| UI/VFX cyclic fixture | 0.078125 → 0.08 | 5 → 6 |
| observer delay / sandbox warmup | 0.1875 → 0.2 | 12 → 13 |
| paused-work fixture | 0.15625 → 0.15 | 10 → 10 |
| sandbox duration | 0.53125 → 0.5 | 34 → 32 |

The turret-cursor fire cutoff retains ceiling quantization: DERIVED cutoff 3211 → 3212 at 64 Hz for its angular-clearance limit. The new final demand tick is 3211, still before the authored clearance instant. This is reported, rather than disguised as an unchanged window.

### Review verification

- `cargo fmt --all --check`: passed.
- CI clippy (`--locked --workspace --all-targets --features dev_ui,bitprobe -- -D warnings` through `scripts/serial-cargo`): passed on the final Rust tree.
- Broad module/reader selection: MEASURED 2,379 passed, 41 ignored, one failed. The failure witnessed the f64 sandbox parse path omitting the offending value from its refusal; the parser now reuses `parse_number`, preserving that value. The final affected selection passed all 15 checks: sandbox parsing, crumble readers, the two headless `DT` readers, and reversal. The twelve corrected solver/guard/deadline witnesses had also passed separately. Counts describe separate overlapping selections, not a combined suite total.
- `scripts/serial-cargo check --no-default-features --bin overmatch-server`: passed; its existing two dead-code warnings remain.
- Python: shot 45, performance 134, cost 14 and AWS 92 passed. The performance suite's final repeat held `scripts/build-lock`, after one unlocked repeat hit another bay's occupied port. Changed Python AST and shell syntax checks passed. Additional smoke checks imported both track readers with their declared NumPy dependency and verified metadata refusals, both turret readers' missing-meta refusals, and session-cap refusal before planning/network calls.
- Built the final dump binary through `scripts/serial-cargo build --locked --features dev_ui,bitprobe --bin bitprobe`. A machine-locked, hidden, unattended, muted capture refused concurrent game/probe processes. Compared `/tmp/sim-step-review-after.gz` once against the preserved pre-lane `/tmp/sim-step-before.gz`: MEASURED raw-bit identical, 1,809 startup values and all 3,072 ticks in seven seams. The decompressed SHA-256 remains `0bd9886ea4e5e8f5f0a7254a1b0c552ca942816b3c8cc7eeea24fe75dec3dc46`. No recorded-output test was added.

Logs: `/tmp/sim-step-review-{fmt,clippy,readers,final-tests,server,bitprobe-build,after}.log`, `/tmp/sim-step-review-python-{shot,perf,cost,aws}.log`, and `/tmp/sim-step-review-comparison.txt`.

The broad selection was not repeated after the localized diagnostic and test-only corrections; the affected readers were. No new alternate-step sweep, hosted/device/player run or external CI result is claimed. The previously observed alternate-step failures remain explicit backlog work.

MEASURED whole lane against `main` (`768b4c7e`): net +830 lines.
