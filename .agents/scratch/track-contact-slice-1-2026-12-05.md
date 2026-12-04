# Track contact, slice 1: the pass moves

Subject: the game's track model, game state only. The spec is
`.agents/scratch/track-contact-build-design-2026-12-04.md` section 6.1 ("the design" below); the
narrative is `.agents/docs/design/track-model/track-contact.md` (TC). Artifacts cited here are under
`.agents/scratch/track-contact-slice-1-2026-12-05/`, named by file below; its scripts ran from the
bay root with their inputs in the bay's `tmp/`. No step time is reported: counts and orders
only. Every number is MEASURED (a run named beside it), DERIVED (from code or arithmetic named
beside it) or READ (from a file named beside it).

## Commits

| Commit | Brief item | Lines, production / tests (DERIVED, below) |
|---|---|---|
| `b7df69980` | 1: the two wake tripwires, cherry-picked from `a7e322ba8` | 0 / +243 |
| `5a9e560f8` | 1: the force tripwire at the `BeltStep` anchor; the wake tripwires' watcher moves to it | 0 / +59 −5 |
| `6f318a78c` | 2: the move under `src/track/contact/`, module paths only | +158 −130 / +123 −120 |
| `535ff168d` | 3: `forces::contact_side` becomes `forces::read` and `SideReading::settle` | +273 −171 / +94 −115 |
| `704cbf122` | 4: the sandbox's belt state onto its hull; it builds `TrackGear` as the game does | +138 −289 / +113 −249 |
| `35fe1001e` | 5: the pass moves inside the physics step, game and sandbox | +1572 −1306 / +604 −461 |
| `8e189ac07` | 6: TC, two module docs, the backlog | +8 −6 / +1 −1 (and 52/42 lines of prose) |

## Tripwires

`src/tests/avian_step_instants.rs`, on the shipped composition, green at commit 1 and at the lane
tip (MEASURED, commit 5's targeted run: 1036 passed, 0 failed, 25 ignored):
- `a_wake_queued_at_the_read_anchor_lands_in_that_steps_solver`
- `a_wake_the_collision_hook_queues_lands_in_that_steps_solver`
- `a_force_set_at_the_belt_step_anchor_acts_in_that_step` (velocity change `F·dt/m` in that step)

## Before and after

The fixtures are deterministic, and each runs one trajectory: `nudges_m` is not on the base, so
the design's three nudged trajectories were not run. Three test binaries ran the same fixtures
(`run.sh`; `linediff.py` compares their output): the base `561d6605e`; commit 4 `704cbf122`, the pass still
in `FixedUpdate`; the lane tip `8e189ac07`. The fixtures:
`headless_test::track_scorecard::track_scorecard` (slope hold, turning, acceleration, climbing,
walls, trenches, ledges, ride, rubble, heap, work counts), `track_sandbox::bed::friction_bed`
(flat runway, a rubble pile, a standing wall), and 29 tests of rest, wake, the drive's books and
`bounded`. A fourth binary, built during commit 3, read the base's output line for line
(MEASURED).

**The game.** The scorecard's 701 table cells read identically at the base, commit 4 and the lane
tip except one (MEASURED; `scorecard-base.txt`, `scorecard-lane-tip.txt`):

| Row | Column | Base and commit 4 | Lane tip |
|---|---|---|---|
| work: parked on a layer under its tracks | `belt_near_colliders`, mean per tick | 8.9297 | 9.0000 |

DERIVED from the instants: Read queries the collider tree after this step's broad phase has
refit it; the pass in `FixedUpdate` queried the tree the previous step left. A piece whose box
crosses the query's radius is counted a step earlier. Every other work count, the bearing and
solver points included, is unchanged.

The 29 tests read identically at every binary (MEASURED; `rest-base.txt`, `rest-lane-tip.txt`):
- a parked, unstaffed tank hands its hold to the park lever at tick 1 and sleeps at tick 37;
- a tank on loose pieces is asleep after 29 ticks, and its belt first moves 18 ticks (0.5625 s)
  after drive demand; a creeping tank's slowest hull speed is 0.00054932653 m/s and it never
  sleeps;
- the drive's books over standing matter: the most gained in a tick is 13785.28 J against the
  engine's 18162.334 J;
- `headless_test.rs::contact_law_roll_kick_decays` reads 0.00273907 rad/s against its 0.003 bound
  at every binary; the 0.00301664 on record (READ, the design's section 10.2) is not this base's
  reading;
- the replay of the flat and slope scripts is bit-exact.

The scorecard fails its own law check `["rubble"]` at every binary, the base included (MEASURED):
it predates the lane.

The holding brake on a solver slab (`track::sim::a_holding_brake_holds_on_a_solver_slab`'s
fixture, 32 cases on a 12 × 0.5 × 12 m box hull): commit 4's pass outside the step and commit 5's
inside it give bit-identical peak speed, travel, sliding and first unheld tick in all 32
(MEASURED; `brake-commit-4.txt`'s second block of 32, `brake-commit-5.txt`'s first and third).
`brake-commit-4.txt`'s first block is the sphere the witness stood on, which held every holding
case at 1.2e-9 m/s or less; `brake-commit-5.txt`'s second block is a second hull shape, which the
log does not name.

**The sandbox moved, in two commits.** Every bed scenario's digest changed at commit 4 and again
at commit 5 (MEASURED; `bed-base.txt`, `bed-commit-4.txt`, `bed-lane-tip.txt`):

| Scenario | Base | Commit 4 | Lane tip |
|---|---|---|---|
| flat runway: travel, final speed, pitch extreme | 48.221 m, 7.657 m/s, 0.31° | same | same |
| rubble pile at 0.3 throttle: travel; pitch extreme; end height | 2.159 m; 0.29°; −0.013 m | 2.159 m; 0.31°; −0.014 m | as commit 4 |
| at rest on the pile, last 3 s: travel; pitch extreme | 0.000 m; 0.28° | 0.000 m; 0.30° | as commit 4 |
| standing wall: travel; final speed; pitch extreme | 5.118 m; 0.001 m/s; 2.02° | 5.118 m; 0.000 m/s; 2.03° | 5.118 m; 0.000 m/s; 2.02° |
| standing wall: hull points with impulse, over ticks; bump-stop points | 664 over 222; 5 | 665 over 223; 4 | 671 over 225; 4 |

Causes, DERIVED from each commit's diff and not isolated to one term. Commit 4: the sandbox's gear
and support law come from the game's constructor (`TrackGear::from_construction`), where the
sandbox calibrated its own (`calibrate_envelope` on `RigSpec::weight_n` and `engage_depth`).
Commit 5: the sandbox runs the game's pass, so its hull forces take the non-waking call (it used
the waking call), Close's rest verdict now governs its sleep timer, Read sees the refit tree, the
Driver reads `ComputedMass::value()` where the sandbox read `1 / inverse_mass`, and its drivetrain
opens on the step's settled load. Nothing in the bed creeps: the resting run travels 0.000 m.

## Readers that now read the previous step

None. Every reader of what the pass writes (`TrackContacts`, `TrackGrip`, `TrackGripElements`,
`TrackGripEffect`, `TrackRise`, `Traction`, `BeltHold`, `DriveSignal`) was found by name across
`src`, and none runs in the window: `SimPhase::WeaponFire` and `SimPhase::Recoil`
(`src/shooting.rs`) read none of them, and the phases from `ColliderPoses` to `Publish` run after
`PhysicsSystems::Writeback` (READ, `src/ballistics.rs`). The readers outside it read what they
read before: `trace::record_tick` in `FixedLast` this step's; `tank::battle::drive` (before the
fixed loop), `drive_hud`, `debug` and `track::view` the last step's. The faces' hook reads
`TrackRise` in the same step as before. The bitprobe capture moved with the pass, to Settle.

What the pass now reads later than it did, DERIVED from the schedule:
- the hull's velocity after the firing reaction (`shooting::fire`, `SimPhase::WeaponFire`, through
  `track::sim::apply_explicit_impulse`), which it read before;
- pieces after `debris::freeze::thaw` (`PhysicsSchedule`, before the broad phase);
- the pose Avian's `transform_to_position` writes for a body not yet stepped. The replay test
  lifted only `Position`; the old pass read the lifted value, which Avian then overwrote from the
  transform. The lift now moves every pose the step reads (`headless_test.rs`, the airborne lift).

## Ordering edges, with their data dependency

| Edge | Data |
|---|---|
| `read` after `PhysicsStepSystems::BroadPhase` | the collider tree refit to this step's poses |
| `read` before `PhysicsStepSystems::NarrowPhase` | `TrackRise`, read by the faces' hook; the support wakes it queues must land before the solver bodies (tripwire 1) |
| `BeltStep` in `Solver`, after `SolverSystems::PrepareJoints` | every wake of the step has a solver body (tripwires 1 and 2) |
| `BeltStep` before `SolverSystems::PrepareContactConstraints` | a force set here acts in every substep (tripwire 3) |
| `bounded::bound_contacts` after `BeltStep` | both take `Owners` and write `Pressed`; `bound` opens on the belts' pressed points |
| `sim::open_drivetrains` after `BeltStep`, before `PreSubstep` | it reads `Traction::of(step)`; the substeps' surface speeds read its step |
| `track_sandbox::belt::open_drivetrain`, the same | the same, for the sandbox's rig |
| `stop_contacts::prepare_belt_surfaces` in `PreSubstep`, before `contact_transfer::PrepareReading` | unchanged; registered by the pass |
| `close` after `PhysicsStepSystems::Solver` | `BeltHold`, written by `commit_drivetrains` in `PostSubstep` |
| `close` before `PhysicsStepSystems::Sleeping` | the `SleepTimer` it zeroes is read by Avian's sleep pass |
| `contact_census::activate` before `PhysicsSystems::Prepare` (was before `BeltSet`) | the census is active before the step's first contact write |
| `cost::phases`: `PhysicsPrepare` opens at `FixedPostUpdate`'s start; `BoundEcs` goes | the belts' `FixedPostUpdate` set is gone; the phase test's fixture fills `PhysicsTransformSystems::TransformToPosition`, as the shipped app does |
| `track_sandbox::harness::harness_drive` loses `.before(apply_belt_support_field)` | `FixedUpdate` precedes the step |
| `wake_driven_tanks` stays in `SimPhase::DrivingForces` | it reads `Traction::at_rest`, the last step's load |

Stage brackets, for the orchestrator's pricing: `Stage::BeltRead`, `BeltSettle` and `BeltClose`
(`belt_read_us`, `belt_settle_us`, `belt_close_us`) replace `Stage::BeltContacts`; the belts'
share of `bound_us` is debited from `belt_settle_us` (`src/net/server_stats.rs`). The phase
`bound_ecs_us` is gone; `phases_us.driving_us` and `phases_us.physics_step_us` remain.
`scripts/perf/pile_park.py` reads the new names. The cost probe (`track::sim::cost_probe`)
brackets Read, Settle with the drivetrain's opening, the surfaces' preparation, the commit and
Close.

## Carried pieces

| Piece | Where | Deleted by |
|---|---|---|
| Read's wake of a sleeping dynamic support; Settle's held opposite force; the waking call for the support of a tank read late | `src/track/contact.rs` | slice 3 |
| `soft_run`'s own law (`read_runs`, `write_runs`, `RunContacts`) | `src/track/contact/soft_run.rs` | slice 2 |
| The sandbox's `TrackGear` publication | `src/track_sandbox/mod.rs` | slice 5 |
| The core taking `(&TrackGear, &SupportLaw)` | `src/track/contact/` | slice 5 |
| `TrackContacts` and `TrackGripEffect`, written at Settle; `Traction::at_rest`, the resting trial's load | `src/track/sim.rs`, `src/track/contact.rs` | slice 4 |
| Two drivetrain builders, the game's `drivetrain_tick` and the sandbox's `open_drivetrain` (TC, "One builder") | `src/track/sim.rs`, `src/track_sandbox/belt.rs` | slice 4 |

## Tests added and removed

Added:
- the three tripwires above;
- `standing_matter_is_asked_by_source_then_side_and_contact` (`src/track/sim.rs`): standing matter
  is asked once a step, in tank, side and contact order; `bounded` prices a block on the sum of
  every belt pressing it in that order;
- `a_belt_keeps_what_standing_matter_returns` (`src/track/sim.rs`): with a keep-half matter
  adapter, the hull takes each ask's force times its `Kept`; `bounded` relies on it for the work
  its cells take. Mutant: the hull takes the full force;
- `a_tank_woken_inside_a_step_has_its_pass_in_that_step`: a tank the step wakes is read late,
  settled and closed in that step; the drivetrain relies on it (`Traction::of` panics otherwise),
  and Close asserts it for every dynamic tank in the solver.

Rewritten, same invariant:
- `a_belt_keeps_what_standing_matter_returns` (`src/construction/breakage/bounded/tests.rs`), on
  `BeltYield` where it ran `bound_belts`: the belt keeps what the cells return;
- `a_belt_on_a_wall_asks_for_the_force_it_takes` (`rubble.rs`), was `…stages_the_force_it_takes`;
- `a_holding_brake_holds_on_a_solver_slab`: on the shipped pass every step, a tetrahedron's apex
  where it stood on a sphere (world-contact admission refuses a solid sphere). With cached
  friction it holds exactly; with friction cleared each substep the hull moves less than one
  station pitch, the absurd end. MEASURED (`brake-tetrahedron-lane-tip.txt`): cached, the eight
  holding cases peak at 1.9e-10 m/s and travel at most 3.0e-6 m, no brake slides; cleared, three of
  eight slide and the hull travels at most 9.5 mm against a 0.264 m station pitch; the sixteen
  overload cases travel at least 10.8 m. On the box the cleared arm travels up to 52 mm, at
  commit 4 and commit 5 alike.

Removed:
- `an_unsampled_contact_exchange_publishes_only_after_the_loop`: `DriveKind::ContactOnly` is gone;
- `shared_static_contacts_commit_by_source_then_side_and_contact`: rewritten as the asks' order;
- `overlapping_belt_readers_publish_only_after_the_last_reader` (`cost/stages.rs`): no staged
  readers remain;
- `the_calibrated_envelope_holds_the_tiger_at_its_authored_rest_pose` (commit 4): the sandbox's
  own calibration went; `envelope::tests::the_calibrated_stiffness_makes_the_rest_pose_carry_the_weight`
  holds the invariant on the constructor the sandbox now uses.

The diagnostic matrices behind the brake findings were run and removed; their logs are the
artifacts. The before and after comparison leaves no test.

## Lines

DERIVED: `difflib` over each changed file in `src` and `scripts`, renames followed, production
split from tests at the first `#[cfg(test)] mod` and test-only modules counted as tests
(`split.py`).

| Range | Production | Tests |
|---|---|---|
| Core cut, sandbox, the pass, prose (the estimate's scope) | +1,940 −1,721 | +801 −815 |
| The estimate (READ, the design) | +850 −1,150 | — |
| The whole slice, tripwires and move included | +2,055 −1,808 | +1,204 −918 |

Production nets +219 lines where the estimate expected −300. By file, in the estimate's scope:
`src/track/contact.rs` +973 (new: the plugin, the three systems, `Ask`, `Kept`, `FixedMatter`,
`Traction`, `BeltHold`, `Pass`, `Rest`, `Supports` and their docs); `src/track/sim.rs` −462;
`src/track_sandbox/belt.rs` −274; `src/track/contact/forces.rs` +121; every other file within
±33.

## Backlog

- Closed: `sim-step-31` (the 64-ulp allowances are gone; the hold's expectation is under a station
  pitch).
- Narrowed: `sim-step-22` loses its `bounded/tests.rs` site, whose `due > 1` precondition states
  its reason; its `server_runner.rs` and `battle_hud.rs` sites are not edited by this slice.
- Re-pathed and left: `driving-22` names `src/track/contact/soft_run.rs`; its finding is a
  base-truths observation slice 2 answers.
- Met and left, outside this slice's edits: `src/net/ram.rs` (near line 229) cites
  `contact_transfer`'s IMPLICIT CONTACTS, which no longer exists at the base either;
  `vendor/avian3d-0.8.0-overmatch/OVERMATCH_PATCH.md` names the faces' hook at
  `src/track/stop_contacts.rs`, now `src/track/contact/stop_contacts.rs`.

No other backlog row names a file this slice edits (DERIVED, `rows.py`).

## Where the code overruled the design, and decisions

- `LastPass` goes whole in this slice, where the design kept `LastPass::at_rest` until slice 4:
  the resting trial reads `Traction::at_rest`, and the contact's rest verdict lives in `Pass`.
- A support despawned between Read and Settle has no path: the only commands applied between
  the instants are wakes, so Settle `expect`s every support it read, naming that invariant. The
  design's named skip would be a fifth outcome.
- `Hook`, the alias for the one collision-hook set, and its startup refusal were not added. The
  faces' hook stays `stop_contacts::WorldContacts`, handed to `PhysicsPlugins` where it is today.
  Slice 2, which changes that hook, can add the alias with a reader.
- The support index is a resource, `Supports`, read through the `Rest` system parameter and
  mounted by the pass or by `debris`, whichever comes first, so `debris` wakes resting tanks
  (`Rest::support_changed`) in every app.
- The force a belt asks of standing matter that the matter does not return goes on the tank
  through the waking call: matter that gives holds nothing at rest.
- The brake witness stands on a tetrahedron, and its expectation is a station pitch
  (`TrackGear::station_pitch`), where the design said a shoe pitch: the station is the resolution
  the support is read at, and the gear the test builds holds it. Its 9.5 mm reading is 3.6 % of
  that pitch (DERIVED).
- TC's claim that a fresh contact holds with cached friction cleared holds only for one point
  (MEASURED above, alike before and after); TC now says so.
- The design's commit 4 kept the sandbox's pass where it ran, but its gear from the game's
  constructor moved the bed (above). A moved result, reported, not restored.
- Fixtures: a solver-only slab carries loose-piece layers so the belts meet it through their
  face alone; a support child is a cuboid (admission refuses spheres); a tank posed for a test
  settles clear of the field, then is placed; the replay's lift moves every pose.

## Not done

- The design's three nudged trajectories: `nudges_m` is not on the base.
- The cost on TC's 30-tank fixture: no timing in this lane; the brackets above are in place.
- `OVERMATCH_PATCH.md`'s path, which the design gives this slice: a change under `vendor/` is
  outside the brief.
- `src/net/ram.rs`'s stale citation: the file is not edited by this slice.
- The `Hook` alias and its startup check (above).
