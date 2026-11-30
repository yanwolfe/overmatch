# The simulation at 32 Hz × 6: switch report (2026-12-01)

Brief: `.agents/scratch/hz32-switch/prompt.md`. The step owner, `sim_tick::SIM_STEP`, now states
32 Hz and six solver substeps; nothing else states the rate. Every number below is labelled
MEASURED (read from a run in this lane or a named report) or DERIVED (computed from the owner's
step and the stated inputs). Damage-model prose in this report speaks of game state only: doses,
HP pools, knocked-out modules.

## Decided dispositions, and where each landed

| Disposition | Where |
|---|---|
| Step switched to 32 Hz × 6, with the reason the interval is what it is and that contacts are made once per step | `src/sim_tick.rs` `SIM_STEP` doc |
| Peers at another step refuse each other: the step (timestep ns, substeps) is folded into the wire term of the compatibility record, the one seam the handshake tag reads; `PROTOCOL_REV` 108 → 109. A peer at another step at the same revision and version is refused as `Incompatibility::Wire` ("different builds of one version"). `WIRE_TYPES_HASH`/`WIRE_SURFACE_HASH` unchanged (no wire type changed); both coupling arms (substeps, timestep) witnessed in `fingerprint_couples_every_pinned_wire_manifest_value` | `src/net/protocol.rs` (`PROTOCOL_FINGERPRINT`, `wire_manifest_fingerprint`) |
| The certified step logged once per process (`sim step: fixed timestep 31.250 ms, 6 solver substeps of 5.20833 ms`), read back from `Time<Fixed>` and `SubstepCount`, so the smoke and hosted journals name the step they ran | `src/net/physics.rs::log_step` |
| Track belt law per tick; shear floor labelled `Resolution` with what follows the tick (dt²) and what does not, the grounds it overrides and the MEASURED consequences | `src/track/forces.rs::step_shear_on` doc |
| Load-time log names the grounds the floor governs: `concrete 16.5 mm over its 0.0 mm, dirt 11.5 mm over its 10.0 mm, gravel 19.6 mm over its 10.0 mm, sandy loam 15.8 mm over its 10.0 mm` (MEASURED, test log). No ground data change, no refusal | `src/track/sim.rs::TrackGear::from_construction` |
| Wall yield: `Resolution` paragraph in the module doc (a breach advances one generation of blocks per step; cells freed per second follow the tick; each block's force, work and give do not) | `src/construction/breakage/bounded.rs` module doc |
| One line in the step owner's doc on contacts made once per step | `src/sim_tick.rs` |
| The independence claim corrected in the narrative ("What the tick decides", and a correction note in §3) | `.agents/scratch/strength-limited-contact-design-2026-11-21.md` |
| Playtest fork F22: default 32 Hz × 6, alternative 64 Hz × 6 at its hosted price, revert = one constant + a `PROTOCOL_REV` bump, five overturning symptoms | `.agents/scratch/playtest-forks/README.md` |
| Structure law `blow / step` unchanged, labelled `Resolution` (an uncapped pulse's force halves at 32 Hz; 16 of 165 shots crack fewer bonds, none changes what falls, MEASURED `.agents/scratch/blow-32hz-measure-2026-12-01.md`); backlog destruction-47 points at both design documents | `src/construction/fracture/parts.rs::loads_of`; `.agents/lenses/backlog.md` |
| Collapse pacing labelled `Resolution`: one support stage per tick, 31.25 ms apart | `src/construction/fracture/parts.rs::advance` |
| Contact softness: audit row only | below |
| Fast small pieces against each other: backlog destruction-48, two 25 mm pieces miss each other above 1.6 m/s (DERIVED 0.05 m / 31.25 ms), pointing at `hz32-round2-review/verdict.md` | `.agents/lenses/backlog.md` |
| Recoil: audit row; the two comments that stated a tick count and a 64 Hz peak restated | `assets/tiger_1/tiger_1.tank.ron` |
| `drive_price.py`'s whole-period bound derived from the stats period and the longest frame | `scripts/aws/drive_price.py::analyse`, `STATS_PERIOD_S` |

## Audit of tick readers

Dispositions: (a) already derives from the owner, in seconds; (b) a duration in ticks, restated in
seconds through the owner; (c) a law whose outcome reads the tick, kept and labelled `Resolution`;
(d) a test fixture, made to read the owner. "Comment" marks a stale 64 Hz figure restated at 32 Hz.

| file:line | reads | disposition |
|---|---|---|
| `src/sim_tick.rs:135` `SIM_STEP` | the owner | 32 Hz × 6 |
| `src/net/server_runner.rs:128`, `src/net/client.rs:515` | lightyear `tick_duration` | (a) `SIM_STEP.timestep` |
| `src/net/physics.rs:35`, `certify_step` | `Time<Fixed>`, `SubstepCount`, physics speed | (a); refuses any other composition, unchanged |
| `src/net/protocol.rs:42-48` | step in the handshake | new: step folded into the wire term |
| `src/tank/servo.rs:564` stopping reserve | `v·dt`, `|error|/dt` | (c) labelled: the reserve and the arrival speed follow the tick; torques, stall and `v²/(2a)` do not; resolution-limit comment restated at 32 Hz |
| `src/ballistics.rs:206` `freeflight_step`, `:237`, `:3027` integration | gravity-before-drag split, first-order path error | (c) labelled; the range table steps at the same `dt`, so aim and shell agree |
| `src/avian_ext/contact_reduction.rs:61` `BEARING_GAP` | a length weighed against per-step closing | (c) doc restated: 2 mm does not follow the tick; gravity adds 4.8 mm per step and the rest-speed closing is 4.7 mm at 32 Hz (DERIVED) |
| `src/construction/fracture/bound.rs:245` `reaction` | force × dt, or give/closing | (c) the law is in force and work; only the sampling follows the step; audit row |
| `src/avian_ext/reaction_bound.rs:558` `deal` | `group.most / substeps` | (c) per-substep share of a per-step budget; audit row |
| `src/construction/fracture/parts.rs:1199` `loads_of` | `blow / step` | (c) labelled (above) |
| `src/construction/fracture/parts.rs:1283` `advance` | one stage per tick | (c) labelled (above) |
| `src/construction/breakage/bounded.rs` module doc | contacts once per step | (c) labelled (above) |
| `src/track/forces.rs:205` `step_shear_on` | shear floor `G (dt/x)²` | (c) labelled (above) |
| `src/track/forces.rs:119` `ROLLING_FADE_SPEED` | `rolling·g·dt/band` ratio | (c) comment restated: ratio about .21 at 32 Hz (DERIVED), still under one |
| `src/track/forces.rs:250` `GRIP_ELEMENT_LOSS_DWELL_TICKS` | grip-loss dwell | (a) 125 ms → 4 ticks (DERIVED) |
| `src/track/transmission.rs:394` `shift_secs` | rounds to the nearest tick | (a) through the owner; shipped 0.31 s → 0.3125 s at both rates (DERIVED); rounding direction is backlog sim-step-11 (file not edited here) |
| `src/shooting.rs:479` `apply_recoil`; `assets/tiger_1/tiger_1.tank.ron:384,410` | recoil spring stepped per tick | audit row; comments restated: main gun's one-shot peak 0.53 → 0.40 m, MG sustained peak 0.113 → 0.070 m, a kick every 3 ticks (DERIVED, the same semi-implicit integration); both stay under their stops |
| `src/spec.rs:660` cyclic interval | `TickSpan::from_secs(60/rpm)` (ceiling) | (a); 750 rpm fires every 3 ticks = 93.75 ms = 640 rpm, the same as 6 ticks at 64 Hz (DERIVED) |
| `src/debug_hud.rs` thresholds via `src/presentation_authored.rs`, `assets/ui/style.ron:12-13` | `net_warn_excess_ticks` 1, `net_alarm_excess_ticks` 2 | `Taste` in tick units: now 31.25 / 62.5 ms (DERIVED); left as authored tastes |
| `assets/vfx/fire_cues.ron:3` `stale_fire_s` | seconds | (a) 0.25 s → 8 ticks |
| `src/net/shot_transport.rs:27` `VISUAL_TTL_TICKS` | 250 ms | (a) 8 ticks |
| `src/net/shot_transport.rs:25` `VISUAL_COPIES`, `:36` `VISUAL_TICK_WIRE_LIMIT` | per-tick counts | per tick by nature; the per-second wire capacity of visual batches halves (DERIVED) |
| `src/ballistics.rs:255` `MAX_COSMETIC_CATCH_UP_TICKS` | 100 ticks of work | `Resolution`, a work bound: admits cues up to 3.125 s old at 32 Hz (DERIVED) |
| `src/net/client.rs` `SeenShots::CAP` | sized from 100 ticks at 64 Hz | (b) now derived in a `const` from the owner and the catch-up bound: 2,400 ids → 4,096 (DERIVED). Found by `seen_shots_retains_the_full_accepted_thirty_player_fire_horizon`: at 2,048 a duplicate the catch-up gate still accepts fell out of the ring under the 30-player envelope |
| `src/net/client.rs` `PendingFireEvents::CAP`, `src/net/cursor_queue.rs` `CAP` | 256, compared with the dedup cap | comment points at `SeenShots::CAP` instead of a stale figure |
| `src/shot_trace.rs:175`, `src/trace.rs:246`, `src/cost.rs:428`, `src/frame_cost.rs:193`, `src/bitprobe.rs:37` | trace meta `tick_hz` | (a) read `Time<Fixed>` or the owner |
| `src/net/input_arrival.rs:602` | held controls at most once per fixed timestep | (a) |
| `src/net/view_clock.rs:272` target; `:492` bandwidth | median stamp interval + max lateness; `ω = v/(κT)` | (a) see cadences |
| `assets/net_timing.ron` | view, uplink, interpolation | (a) all seconds |
| `src/construction/breakage.rs:2274` `LOOSE_GAP_M` | gravity cast reach | comment restated: 5.6 mm at 32 Hz × 6 against the 1 mm gap (DERIVED `g dt² (n+1)/(2n)`) |
| `src/ballistics/armour_set.rs` `Composed` | chord-to-arc gap per tick | comment: 0.37 mm at 3 m, 1 rad/s over 1/32 s (DERIVED) |
| `src/damage_cam/recorder.rs:61` `CLEAR_MARGIN` | tank travel per tick | comment: 0.34 m at 11 m/s (DERIVED), still under 0.5 m with the round's radius |
| `src/map/play_area.rs:12` `WALL_THICKNESS_M` | 100 m/s per tick | comment: 3.125 m per tick, under 20 m (DERIVED) |
| `src/net/contact_census.rs:38` `SEAM_IMPULSE_NS` | weight × tick | comment: 3.3 g over a 32 Hz tick (DERIVED) |
| `src/net/frontier.rs:106` | a hundredth of a tick | comment: 0.31 ms (DERIVED) |
| `src/ballistics/resolve.rs` cursor lean | gravity bend per tick | comment: 103 µm (DERIVED) |
| `src/net/construction.rs` hole wire test | varint tick range | comment: past eight minutes at 32 Hz (DERIVED 16,384 ticks = 512 s) |
| `src/track/view.rs:85` phase heal | ripple across one sample | comment: about 5 % at a four-frame gap, 0.20 m/s of 4 m/s (DERIVED, the bound `worst_rate_error` holds) |
| `src/terrain_grid.rs` fixture `GAP_M` | free fall over three ticks | comment: 4.3 cm at 32 Hz (DERIVED), still over the 1 cm gap |
| `src/contact_transfer.rs`, `src/net/view_clock/pacing.rs`, `src/track/view.rs` test docs | "64 Hz" in fixture prose | comment |
| `src/net/server_stats.rs` line test | 15625 µs, 640 ticks | fixture of a formatter, labelled as a 64 Hz server's period; the line reports what it is given |
| `src/net/harness.rs:45`, `src/net/view_clock/udp.rs:39` | the field burst period, 0.52 s | seconds; a MEASURED field signature of its time; residue logged in backlog sim-step-25 |
| `scripts/capture/**/*.ron` (19 plans) `step_s: 0.015625` | the capture's render frame | seconds, a render cadence, not the sim's; frames now alternate ticks |
| `scripts/shot/pencam_latency.py`, `scripts/track/analyze_steer.py`, `scripts/shot/run-combat-start.py`, `scripts/perf/collapse.py`, `scripts/cost/analyze.py` | trace meta | (a) read `tick_hz`/`fixed_step` from each record |
| `scripts/aws/test_harness.py:334,371`, `scripts/shot/test_*.py`, `scripts/cost/test_analyze.py` | 64 Hz fixtures | fixture data for readers that take the rate (or `bin_ms`) from the record |
| `scripts/aws/drive_price.py:263` whole-period bound | `observe_s - 2` | (b) `floor(observe_s / (period + longest frame)) - 1` |
| contact softness (Avian's default contact spring) | stiffness relative to the substep | audit row only, per the brief |

## Netcode cadences (DERIVED, at 32 Hz)

| Cadence | 64 Hz | 32 Hz | Source |
|---|---|---|---|
| Server replication send | 15.6 ms | 31.25 ms | one send per tick, lightyear `tick_duration` from the owner |
| Client input (held controls) | 15.6 ms | 31.25 ms | at most once per fixed timestep; fresh edges at once |
| View delay target, its stamp-interval term | 15.6 ms | 31.25 ms (+15.6 ms) | median stamp interval + maximum lateness |
| View pacing bandwidth ω = v/(κT) | 14.6 /s | 7.3 /s | v 0.2, κ ≈ 0.875 |
| Interpolation, view and uplink windows | seconds | seconds | `assets/net_timing.ron` |
| Visual cue TTL | 250 ms (16 ticks) | 250 ms (8 ticks) | `VISUAL_TTL_TICKS` |
| Cosmetic catch-up horizon | 1,562.5 ms | 3,125 ms | 100-tick work bound |
| Debug HUD warn / alarm | 15.6 / 31.25 ms | 31.25 / 62.5 ms | 1 / 2 excess ticks (`Taste`) |

No cadence was tuned.

## Tests changed or deleted

| Test | Change and reason |
|---|---|
| `net::protocol::fingerprint_couples_every_pinned_wire_manifest_value` | two arms: a different substep count and a different timestep each change the handshake |
| `net::protocol` call sites | pass the step to the fingerprint |
| `ballistics::motion::a_re_enable_in_update_frames_before_the_next_step_reaches_its_history` | fixture: installs the owner's `Time<Fixed>` (it relied on Bevy's default 64 Hz equalling the owner) |
| `ballistics::recording_tests::the_presented_march_includes_the_birth_to_muzzle_prefix` | fixture: the bore path is half the round's first tick, not 5 m |
| `ballistics::recording_tests::a_third_body_arriving_at_contact_uses_the_same_sampled_scene` | fixture: the arriving plate moves a metre per tick, not 64 m/s |
| `ballistics::recording_tests::an_instant_contact_burst_moves_with_its_carrier_before_delivery` | the slack's tilt term derived from the owner's step (`r·g·dt/v`, under 0.16 mm at 32 Hz) instead of a flat 0.1 mm derived at 64 Hz |
| `command::a_knockout_latched_in_a_tick_neutralizes_the_frames_later_ticks` | emergent pin restated: the latching tick reads the gathered (positive) throttle; its value depends on how long three-tick frames held the key against the tap window |
| `debris::freeze::*` | fixtures: tick-count loops (640, 256, 320) read `sim_tick::seconds`; the fast push is derived so the mover overlaps the piece at the step's end (40 m/s tunnelled at 32 Hz); the thaw test's gap is 1.5 × Avian's contact tolerance from `NarrowPhaseConfig` (the old 0.02 equalled the 0.02 tolerance) and the growth closes it to half the tolerance |
| `debris::freeze::a_sleeping_island_in_a_movers_reach_does_not_freeze` | cause traced: its "4 s" settle loop counted 256 updates, 8 s at 32 Hz, past the bar's pass; now `seconds(4)` |
| `headless_test::drive_load::a_rearward_shot_uphill_reads_as_falling_resistance` | fixture: the shot's index and the last gear read the owner, not 64 and 127 |
| `net::battle::mode_spans_outside_the_signed_horizon_are_refused_by_field` | fixture: one tick of the owner's step past the horizon (67,108,860 s was past it only at 64 Hz) |
| `track::transmission::top_gear_wide_steer_preserves_the_outer_belt_differential` | emergent pin restated: the differential equals the steering coupling's `steer_crank_ratio·ω_e` to f32 rounding; `κ·m` lags it by a share that follows the tick (2.7 % at 32 Hz, MEASURED) because the fixture's clutch does not hold the mean to the crank |
| `tests::avian_contact_reduction::an_island_split_keeps_pairs_reduced_to_nothing` | fixture: settles 0.3125 s (inside Avian's 0.5 s time to sleep) instead of 20 ticks, which at 32 Hz put the slabs to sleep before the read |
| `net::server_stats::the_line_is_a_prefix_then_one_json_object` | label only: its 64 Hz period is fixture data |
| `scripts/aws/test_drive_price.py::test_periods_that_close_a_frame_late_are_whole` | new: 96 whole periods of 33 ticks in a 100 s 32 Hz drive are valid |
| `debris::freeze::a_sleeping_island_that_meets_a_frozen_one_waits_for_its_thaw` | at six substeps and 32 Hz it passes, before and after its gap moved off the tolerance: the hovering piece sleeps, the grown collider touches it, the frozen piece thaws the next step, and the two end as one island or both dynamic |

No test was deleted. The six failing tests are left exactly as on main. For three of them a
fixture or restated invariant was tried and then reverted, because it did not pass and would only
have hidden the item: `relative_rest_…`, `a_moving_face_…` and `a_volley_…` (see items 4–6 below).

## Real faults found

The full library suite at 32 Hz × 6: 2,886 passed, 6 failed, 53 ignored (MEASURED). The six are
reported here, not loosened; each stops on its item. Items 1 to 3 are diagnosed to root cause in
"The failing tests" below, which corrects the first readings given here.

1. **A body pushed out of a wall does work on it.**
   `construction::breakage::bounded::tests::a_body_pushed_out_held_or_resting_does_no_work`: a
   1 t box spawned 50 mm inside a wall face leaves at 0.076 m/s, and on ticks 3 and 4, while still
   9 to 5 mm deep, its speed rises on all three axes (kinetic energy 3.79 → 4.14 J) and the cells
   are charged 0.026 J where the law says zero (MEASURED). Root cause: the box's spin, not a law
   fault; fixed in the fixture.
2. **A downshift landing on a steep grade delivers far past its price.**
   `headless_test::drive_load::sensed_resistance_and_landing_gaps_on_the_course`: on the 25.1°
   course, after a gear-3 launch that rolled back at 1.15 m/s, the gear-2 landing's first coupled
   tick delivers 807 kN against a clutch-limited price of 487 kN (MEASURED). Root cause: the
   instrument summed the side stops into the delivery, and M was a sample statistic; both fixed. The
   roll-back behind it was a real fault. It is now fixed: the park latch holds a hull that a cut
   brings to rest, as the design states.
3. **A reduced body rests deeper than the bearing margin.**
   `tests::avian_contact_reduction::a_reduced_body_rests_on_its_loaded_supports_and_sleeps`: the
   body ends 2.02 mm toward legs that stop 1.5 mm short (0.75 × `BEARING_GAP`), where the test
   allows 0.75 mm (MEASURED). Root cause: the reduction removes the loaded legs after a landing's
   speculative impulse marks the short ones carried. The proposed fix cures that cell and breaks
   others. The fault does not depend on the step, so the test is left red.
4. **A moving face changes what a skidding round keeps.**
   `ballistics::recording_tests::a_moving_face_decides_a_skid_in_its_own_frame`: with the face
   moving 20 m/s along itself, the round grazes it again near its far edge (x 20.3 m, zero shock)
   and ends at 633.8 m/s in the face's frame against 746.7 m/s at rest (MEASURED). The strike's
   speed, way out and shock still match the resting face. Backlog sim-step-02's suggested fix
   (assert the moving-frame invariant, not the bounce count) was tried. It hides nothing: the
   end-velocity assertion still fails, so the count assertion stays as it was.
5. **Relative rest is exact only by luck, and a near-rest round lodges in its carrier.**
   `ballistics::recording_tests::relative_rest_still_discovers_a_separate_plate_in_the_same_tick`:
   the fixture's round and carrier cancel exactly in f32 at 64 Hz only. At 32 Hz the round moves
   1.2e-4 m/s against the carrier (2⁻¹³, one position ulp at 32 m per tick, DERIVED). The walk
   reads that as a crossing that stops it, so the round rests in the carrier and the separate plate
   5 m on is never met. Taking the carrier's velocity from `freeflight_step` itself did not restore
   exact rest (tried, reverted). The law is discontinuous at exactly zero relative speed: exact rest
   passes on, near-rest lodges. Backlog sim-step-33.
6. **The volley replay no longer reaches its witness.**
   `ballistics::contact_classes::a_volley_along_a_long_face_flies_out`: the volleys recorded at
   64 Hz reach no membership disagreement at 32 Hz. Firing each heading from four muzzles set
   back a quarter tick apart reached none either (tried, reverted). No march panics and the
   volley still touches the hull: this is lost fixture reach, not an observed fault. Backlog
   sim-step-01 (a cadence-independent witness) stays open.

Found and fixed: `SeenShots::CAP` (2,048) was sized for 100 catch-up ticks at 64 Hz. At 32 Hz the
catch-up gate accepts 2,400 shots under the 30-player envelope (DERIVED), so a duplicate could have
been presented as a second shell. The cap is now derived from the owner (4,096).

## What could not be verified

- The six items above.
- Two live peers at different steps refusing each other. Only the fingerprint coupling test
  witnesses this; no paired run was made.
- Hosted cost at 32 Hz. Fork F22's prices come from `.agents/scratch/hz32-passes-hosted-2026-12-01.md`,
  not from this lane.
- The 19 capture plans at a 1/64 s render step. None was re-run, so frames that now alternate
  ticks were not looked at.
- Sound and effect cadence (muzzle cues, tracers, the drawn belt). These come in seconds or
  through the owner, but none was watched.
- Everything in the feel-check list.

## Smoke

The house-and-hall drive lives in `scripts/aws/drive/house-and-hall.json`, not `scripts/perf/`.
It was rehearsed locally with `scripts/aws/drive_price.py local`, which starts the clients
headless, with the brief's environment (MEASURED, one run):

- The server logged `sim step: fixed timestep 31.250 ms, 6 solver substeps of 5.20833 ms`.
- Both clients connected, and two tanks were in play throughout.
- The run was VALID: 1,926 ticks over 60 s at 32.09 Hz, mean tick 4.89 ms against a 31.25 ms
  budget, no tick over budget.
- Both buildings came down: 416 chunks fell from `house_0046` and 83 from `village_hall_0001`.
- No panic in any log, and no "retiring piece below the play-area floor".
- The server's one ERROR line is Bevy's `ClearColor` extract finding no render sub-app.

## What the owner should feel-check

- **Driving**: the belt law per tick with the shear floor over four grounds' own lengths
  (concrete, dirt, gravel, sandy loam); a mounting or leaving loose slab rocks the hull's roll by
  about 0.3 mrad for about 2 s (MEASURED, belt report). Steering's first tick from straight lags
  `κ·m` by 2.7 %.
- **Aiming**: the mount begins braking up to one tick's travel earlier and closes its last tick at
  half the speed; the HUD's warn/alarm now read 31 / 62 ms of lateness.
- **The other tank's motion**: the view delay's stamp term grows by 15.6 ms and the pacing loop is
  half as fast (7.3 /s); interpolation windows are unchanged seconds.
- **The drawn belt**: the phase ease's residual ripple bound rises to about 5 % of belt speed at
  120 fps (DERIVED).
- **Recoil**: the main gun's barrel travels back 0.40 m on a shot where it travelled 0.53 m.
- **Ramming a wall**: a breach advances one generation of blocks per step, about 41 to 56 cells
  in the first second at 20 km/h (MEASURED); fork F22.
- **Shooting a building**: uncapped blows load bonds with half the force; 16 of 165 reference shots
  crack fewer bonds, none changes what falls (MEASURED); collapse stages are 31.25 ms apart.

## Backlog rows naming files this lane edits

Opened: destruction-47 (`blow / step`), destruction-48 (fast small pieces), sim-step-32 (reduced
rest past the bearing margin), sim-step-33 (near-rest lodging), sim-step-34 (a cut under drive
holds nothing). Rows sim-step-01 and 02 carry their 32 Hz evidence, because 32 Hz is the shipping
step. Closed by "The failing tests": sim-step-03, sim-step-06 and sim-step-34. No other row is closed: this lane
edits the files the rows below name only for labels, restated comments and fixtures, and none of
the rows' work is the step switch.

| Row | File edited here | Why it stays |
|---|---|---|
| sim-step-01 | none (the attempted change is reverted) | witness lost at 32 Hz, item 6 |
| sim-step-02 | `recording_tests.rs` | fault, item 4 |
| sim-step-32 | none (the built fix is not committed) | fault, item 3: step-independent; the row now carries the sweep and the proposed law |
| sim-step-11, 27, 28 | `track/transmission.rs` (the park machine and the `park` doc) | the cut's timing contract, the Driver's `dt`, and the crank stop's clamp, none of which the latch touches |
| destruction-24 | `breakage/bounded/tests.rs` (the pushed-out arm) | the held arm's allowance, which the rotation lock does not touch |
| sim-step-22 | `breakage/bounded/tests.rs` | the belt test's `due > 1` precondition, untouched |
| sim-step-14, 19, 24, 26 | `sim_tick.rs` (`SIM_STEP` only) | about `TickSpan::from_secs`'s error arms and precision and `from_duration`'s parameter, which this lane does not touch |
| sim-step-20, 30 | `transmission/tests.rs` | an activation-tick identity decision and an underived allowance in other tests |
| sim-step-26 | `net/client.rs` | the burst period's parse, untouched |
| sim-step-27, 31 | `track/sim.rs` (the grip log) | the Driver's `dt` and a brake-hold allowance, untouched |
| sim-step-29 | `net/physics.rs` (`log_step`) | the log reads the certified step back but is no witness of `certify_step`'s `PreStartup` refusal |
| dev-26 | `test_drive_price.py` | harness lever literals and another test |
| destruction-02 | `fracture/parts.rs` | a join reading, untouched |
| destruction-04, 10, 14 | `construction/breakage.rs` (one comment) | support preload, ground joints, `Live::work`'s holder |
| destruction-05, 07, 11, 16, 17, 28, 35 | `breakage/bounded.rs` (module doc) | contact-law work, untouched |
| destruction-33, 34, 36, 38, 39 | `debris/freeze.rs` (test fixtures) | reach and dispatch findings; 34 asks for a mover-margin witness, which is not this lane's |
| driving-23, 24, 25 | `track/sim.rs` | hull compliance and grip projection |

sim-step-07, 08 and 09 (view clock over UDP) and 04 and 05 pass at 32 Hz. Their files are not
edited here, so those rows are left for the owner of the rows to close.

## The failing tests

Items 1 to 3 of "Real faults found", taken to root cause with temporary probes. Each was run at
32 Hz × 6 and 64 Hz × 6, and items 1 and 3 also at 32 Hz × 12, by editing `SIM_STEP` for the run.
The probes are removed, and `SIM_STEP` is back at 32 Hz × 6. After the fixes, the targeted modules
pass at 32 × 6 (`drive_load`, `bounded`, `avian_contact_reduction`, `track::transmission`,
`track::driver`, `bitprobe`: 164 passed), except item 3, which is left red. The fixed tests also
pass at 64 × 6 (MEASURED).

A second pass built the two fixes this section proposed. The cut's hold (item 2) is committed.
Carried-requires-contact (item 3) was built and measured on a 16-cell sweep at both rates, and is
not committed. After it, the full library suite at 32 × 6 gives 2,889 passed, 4 failed and 53
ignored (MEASURED). The four failures are item 3 and items 4, 5 and 6, the ballistics tests another
lane owns.

Items 4, 5 and 6 are settled by that lane, `lane/hz32-round-tests`, which is merged here
(`.agents/scratch/hz32-round-tests-2026-12-01.md`). It closes backlog sim-step-01 and 02 and
rewrites 33. So the rows for sim-step-01 and 02 in the table above are superseded.
After the merge, the full library suite at 32 × 6 gives 2,893 passed, 1 failed and 53 ignored
(MEASURED). The one failure is item 3.

### 1. A pushed-out body does no work: class (a), fixed

- **Invariant and who relies on it.** A body pushed out of overlap, held against a face or resting
  on it does no work on the cells. The law (`reaction_bound::account`) counts work only where a
  contact point closes on the face. Bounded breakage relies on it: a cell leaves when its work is
  spent, so rubble born overlapping or resting on standing construction must not wear it.
- **The tick term.** Avian's contact frequency is `1.5 × min(1/(2 dt), 0.25/h)`, doubled against a
  static side. It is bound by `dt` at 32 × 6, 64 × 6 and 32 × 12, so the push-out's stiffness, and
  the speed at which it pushes the box out, halve at 32 Hz: DERIVED × 0.5, MEASURED × 0.48.
  Avian's overlap recovery also sets the free box spinning (about 0.06 rad/s, MEASURED), and that
  spin does not follow the frequency. A corner whose spin outruns the slower push-out closes on the
  face, and the law rightly counts that work. MEASURED: 0.026 J at 32 × 6, 0.024 J at 32 × 12, and
  none at 64 × 6. The step's `dt` is the term; the substep count is not, since 32 × 12 has the same
  `dt` and twice the substeps.
- **Class (a).** The fixture asserted that a free box spawned overlapping does no work. That is an
  emergent race between spin and push-out speed, not the law. The invariant is that a pushed-out
  body none of whose points advances does no work. The fixture now locks the box's rotation, and
  the doc names why. No allowance changed.
- **What a player meets.** Nothing: rubble born overlapping can charge a cell a few hundredths of a
  joule (MEASURED 0.026 J).

### 2. A landing delivers what it was priced: two class (a) fixes, and a class (c) behind them

- **Invariant and who relies on it.** On every coupled landing, the force the Driver priced for the
  gear (at the clutch, at the same instant) is the force the clutch delivers, within M. M is the
  f32 rounding of the solved crank speed. The Driver relies on it: a gear is bought only when its
  spare exceeds M (`driver.rs`, `pull > drive + M`). A residual past M would mean the Driver prices
  a force the drivetrain does not deliver.
- **First fix: the instrument summed rows no price claims (class a, no tick term).** It compared
  the price with `delivered_force_n`, the sum of every row: the clutch, steering, the side stops
  and the crank-speed ceiling. On the 25.1° course, the gear-3 launch rolled back through its cut,
  and the one-way side stops caught it at their sliding rating, 320,726.8 N. The landing's first
  coupled tick therefore delivered the clutch's 487 kN plus the stops' 321 kN, which is the 807 kN.
  The price and the clutch row agreed to 0.1 N (MEASURED). The instrument now reads
  `clutch_force_n`.
- **Second fix: M was a sample statistic (class a: the share now has a derived bound).** With the
  first fix in, one gear-2 sample left 2.625 N against M = 2.014 N.
  - M is `share × J·ω_over/h·max(G/r)`. The share, 0.00000002, was a sample span (520 samples at
    64 × 6) divided by the scale, labelled as if it were a bound.
  - The residual is the rounding of the solved crank speed. For each sample it is bounded by
    `J·k·ulp(ω)/(2h)`. MEASURED, every sample falls inside its own bound: 300 samples at 32 × 6, the
    largest at 0.96 of it, and 560 at 64 × 6, the largest at 0.998. Over every admitted ω and k, the
    worst case is 2⁻²⁴ of the scale.
  - The old share was a third of that worst case. A run passed or failed by where its samples
    happened to fall. The 32 Hz course put a gear-2 sample at ω = 257.09 rad/s, the top binade, at
    0.85 of its own bound.
  - The residual and M both scale as 1/h, so the step did not change their ratio. It changed which
    samples fell.
  - The share is now DERIVED: 2⁻²⁴ rounded upward to 0.00000006 (`driver.ron`; the design doc's
    "The share is the rounding's bound"). M is 6.04 N at 32 × 6 and 12.08 N at 64 × 6.
  - The pooled-span assertion that measured the old share is deleted. The span of a bounded residual
    is a sample statistic, and the per-sample bound is the invariant.
  - The Driver's upshift deadband grows from 2.01 N to 6.04 N at 32 × 6, against pulls of order
    10⁵ N. The targeted transmission, Driver and drive-load tests pass.
- **Behind it: a cut under drive held nothing (class c): fixed, backlog sim-step-34 closed.**
  - **The fault.** Under drive nothing set the park latch while the pedal was held on the same
    ladder, and the one-way stop is off while shifting (`one_way: … && !shifting`). Through a cut
    with the pedal held, nothing held the hull. At 32 × 6 on 25.1° the hull rolled back 0.50 m over
    1.06 s until the side stops caught it at their sliding rating (MEASURED).
  - **What the design decided: one statement, said three times, and no source says otherwise.**
    - `.agents/docs/design/track-model/architecture.md:580-581`: any other gear "is judged where
      the cut lands, `v − R t_cut / M_c` and no lower than rest (the park latch holds a hull the
      cut stops)".
    - `architecture.md:783-784`, among the rejected forms: "*Keeping the park latch off under
      drive*: the one-way lever already carries rollback there, and the latch is what holds a hull
      at rest the tick a cut opens its clutch."
    - `src/track/driver.rs:607`, the Driver's landing forecast: "A hull the cut brings to rest is
      held there by the park latch, so no cut lands below rest."
    - Consistent with them: `transmission-design.md:936-937` ("A stop latch survives speed changes;
      only intent can release it") and the `park` field's doc in `transmission.rs`. `GLOSSARY.md:270`
      (the one-way lever, at launch) and the ADRs say nothing about a cut. No source keeps the
      one-way stop on through a cut, so that alternative is not the decision.
  - **The law, at its one place.** The park machine in `transmission.rs::driver`, in its
    pedal-held branch, now latches park while a cut is in flight and the belts are at rest or
    moving against the gear: the same rest-or-back reading the released branch already uses. The
    latch holds both ways through the cut. The cut's end hands over to the one-way lever, as
    before. `one_way` keeps `!shifting`, since the reversal cut must hold both ways
    (`reversal_pause_and_cut_hold_a_grade_in_both_directions`). It adds no timer, threshold or
    number. The `park` field's doc names the new setter.
  - **Witness.** `track::transmission::tests::a_cut_on_a_grade_loses_no_ground_past_the_latch`
    runs on all four class drivetrains at the owner's step. Fixture: a grade loading three quarters
    of the side stops' sliding rating (which, on a shipped tank, holds its rated slope), entered at
    the speed the cut sheds in half its length.
    - Bound, DERIVED: the latch reads a tick's starting speeds, so a belt passes rest by at most
      `a·dt` and covers at most `a·dt²`. The latched stop then arrests it against the grade at
      `d = (C − L/2)/J`, over at most `(a·dt)²/(2d)`. Here `a = L/(2J)`, `L` is the grade's load,
      `C` is a side's sliding rating and `J` is a side's belt inertia, the fixture's only mass.
    - With the latch disabled, the test fails: the lab drivetrain loses 0.109 m against a bound of
      0.027 m (MEASURED, verified once).
  - **On the course, MEASURED.**
    - At 32 × 6 the latch sets one tick after the belts pass rest. The hull gives back 17.7 mm
      against 0.50 m before, holds until the cut ends, and gear 2 climbs.
    - At 64 × 6 the course gives back nothing: its cut lands in gear 3 while still moving.
- **Why the Driver lands gear 2 and not gear 3 at 32 Hz: independent tick terms, not the
  roll-back.**
  - **The roll-back came after the decision.** The 3 → 2 cut is decided at tick 32 at 0.48 m/s
    forward, before any roll-back. With the hold in, the same tick decides the same gear
    (MEASURED), so the hold changes the roll-back, not the gear.
  - **What decides it.** Gear 3's verdict at its clutch lock. There the hull crawls at 0.40 m/s
    (0.58 m/s at 64 Hz), where gear 3's sensed hold is 237 kN against a 259.7 kN load (MEASURED).
  - **Why the hull is slower there.** The 5 → 3 cut lands at 0.340 m/s against 0.538 m/s
    (MEASURED, Δ 0.198). Two tick terms account for it.
    - **(i) The Driver's first verdict waits `MIN_SAMPLES` = 2 driven ticks** (`driver.rs:47`):
      62.5 ms at 32 Hz against 31.25 ms. The 5 → 3 cut therefore starts at 1.875 m/s against
      1.979 m/s (MEASURED, Δ 0.104).
      - Classification (c): a count, as decided. The constant's own label (`driver.rs:45-46`) gives
        the reason: "the fewest driven ticks a reading spans, since one gives a mean but no sample
        standard error". The module doc (`driver.rs:18-20`) adds that "a single-tick impulse must
        not decide alone". Both are counts of observations, whatever their spacing. The label now
        also says that it is not a duration and that the first reading's wait follows the step. No
        authored number is owed to the step.
    - **(ii) The cut sheds more speed than steady deceleration accounts for:** 0.165 m/s more at
      32 Hz against 0.095 m/s at 64 Hz (MEASURED: the speed lost over the cut, less 0.137 m/s per
      31.25 ms of steady deceleration).
      - The cause is the belt-to-hull grip mode, which the clutch opening kicks. The grip law steps
        once per tick, with a shear floor that follows `dt²` (`forces.rs::step_shear_on`).
      - On the course's sandy loam the floor sets the mode at 32 Hz: 15.8 mm per unit grip, above
        the ground's own 10 mm. At 64 Hz the ground's 10 mm sets it, since the floor there is
        3.95 mm (both DERIVED from that doc).
      - The mode decays at a fixed rate per tick, so it settles over twice the time at 32 Hz.
      - Classification (c): a labelled `Resolution` term whose outcome reads the tick. It is not a
        fault. No 32 × 12 run separated it further.
  - **Disposition.** An emergent outcome at a decision boundary: the Driver judges gear 3
    correctly at the speed the hull reaches. Reported for the owner's feel check, not pinned.

### 3. A reduced body rests on its loaded supports: class (c), step-independent, left red

- **Invariant and who relies on it.** Contact reduction never changes which supports bear. A
  reduced body rests on the supports it loads, as the whole body does, and sleeps. The whole body
  rests 0.056 mm deep on its long legs at 64 × 6. At 32 × 6 it rests 0.22 mm deep, four times as
  far, because the contact frequency halves (DERIVED; MEASURED 0.19 to 0.23 mm in the sweep's
  passing cells). The server's broken construction relies on the invariant: its pieces rest on
  each other through reduced pairs.
- **The mechanism in the test's cell, corrected.** The first reading used step totals. Read from
  the warm starts instead (the last substep's impulse, which is what the reduction reads):
  - On the landing tick, the short legs (1.5 mm short) end 1.5 mm open, holding warm impulses of
    26 to 46 N·s. These are speculative stops, taken while the long legs stopped the body.
  - One corner per leg holds the impulse, not every bearing point. The carried hull is therefore
    the short legs' corners. It encloses the long legs, and the long legs are removed.
- **The proposed fix, built and measured.** Carried requires contact.
  - **Strict form** (penetration ≥ 0): still red at 32 × 6, 0.779 mm (MEASURED). Two of the four
    loaded long legs read 0.4 µm open after the landing's rocking, so they lose their carried mark.
  - **Reach form** (open by no more than one solver interval at the point's normal speed,
    `|v_n|·h`): the test passes, at 0.214 mm at 32 × 6 and 0.553 mm at 64 × 6.
- **A sweep shows that neither form is the fix.** Same fixture, dropped from 0 to 0.16 m at
  offsets 0 and 0.3 m: 16 cells. Resting depth in mm, MEASURED, offset 0 / offset 0.3:

  | drop (m) | 32 Hz, old rule | 32 Hz, reach | 64 Hz, old rule | 64 Hz, reach |
  |---|---|---|---|---|
  | 0 | 2.035 / 2.040 | 2.035 / 2.040 | 1.642 / 1.641 | 1.642 / 1.641 |
  | 0.002 | 0.223 / 0.225 | 0.440 / 0.440 | 0.057 / 0.057 | 0.114 / 0.057 |
  | 0.005 | 0.190 / 0.223 | 0.190 / 0.223 | 0.674 / 0.669 | 0.674 / 0.669 |
  | 0.01 | 0.229 / 0.224 | 0.353 / 0.417 | 0.048 / 0.058 | 0.053 / **1.641** |
  | 0.02 | 0.222 / 2.022 (the test) | 0.222 / 0.214 | 0.055 / 0.110 | 0.055 / **0.553** |
  | 0.04 | 0.314 / 0.806 | 0.336 / 0.780 | 0.661 / 0.578 | 0.661 / 0.574 |
  | 0.08 | 0.192 / 0.204 | 0.192 / 0.298 | 0.042 / 0.115 | **0.645** / 0.115 |
  | 0.16 | 2.460 / 2.463 | 2.460 / 2.463 | 0.042 / 0.628 | 0.048 / 0.673 |

  - The reach form fixes exactly the test's cell. It moves five other 32 Hz cells deeper (to
    0.30 to 0.44 mm) and three 64 Hz cells onto the short legs (bold). A loaded leg that has opened
    by more than its present speed covers in an interval loses its mark, so the reach rule still
    misreads load.
  - Under either rule the invariant fails at both rates. Cells that sit on the short legs, fully or
    tilted (0.55 mm or deeper): under the old rule, 6 of 16 at 32 Hz and 7 at 64 Hz; under the
    reach rule, 5 and 10.
- **Why each failing cell fails**, read per candidate at 32 × 6:
  - **From rest:** on the first step no point holds a warm impulse, so there is no carried hull.
    The bearing hull's outer near points, the short legs within the 2 mm margin, enclose the
    touching long legs.
  - **Dropped 0.04 m:** two long legs touch (0.003 mm deep) but took no impulse in the last
    substep, because the body rocked. They are not carried, so they are removed.
  - **Dropped 0.16 m:** every leg lands 11 to 17 mm deep and carries load. The outer legs enclose
    the inner ones, which are 2 mm deeper, within the 20 mm overlap slop, so they are removed.
- **Classification: (c), step-independent.** The reduction reads "loaded" from the last substep's
  warm impulse. That evidence neither marks every point that bears this step nor marks only those
  points. The defect is in the law of which points may enclose which, not in a tick term. 32 Hz
  moved the test's cell from passing to failing; it did not create the fault.
- **Proposed law (owner choice, not built).** A rigid body meets first the supports on the lower
  convex hull of its points' gaps, taking position across the normal and gap along it. An interior
  point nearer contact than the hull points around it is a support the body meets before them.
  - The rule would keep the lower hull's vertices: within the hull tolerance across the normal,
    and within a stated gap tolerance along it.
  - The warm preference stays, for hysteresis.
  - This is the base truth the warm-start proxy stands in for, and it would replace the carried
    hull.
- **Decision.** The fix is not committed. The reach form turns the test green while the invariant
  the test names still fails, and it regresses three 64 Hz cells. It would be a rule on a proxy, of
  the kind the lenses reject. The test stays red. Backlog sim-step-32 is rewritten.
