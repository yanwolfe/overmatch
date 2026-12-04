# Track–world interface map, 2026-12-04

Subject: the game's tank driving physics, game state only. This is a read-only map of `main` at
`83afa0d39`. It shows how a tank's belts touch the world today: ground, standing construction,
loose building pieces and other hulls. It contains no design. Each number is marked READ (with the
file it comes from) or DERIVED (with its inputs). The words module, interface, implementation,
depth, seam, adapter, leverage and locality are used in the codebase-design sense.

## 1. The picture

1. Each side of a tank has one belt. The game decides how that belt meets the world in three ways at once, and draws it a fourth way.
2. Most of the weight goes through the **sampled support**. Once per tick, before physics runs, it checks 48 spots along each belt, each 3 wide, against the ground and against standing things: walls, blocks, other tanks.
3. Each spot is a spring that starts to push once something comes closer than the **droop line**. The droop line is where the belt would hang if every road wheel dropped to full travel.
4. The springs' push, and the grip it allows, are added to the hull as plain forces. A wall's share of the reaction goes to the breakage rules; another tank gets an equal and opposite shove.
5. The sampled support skips loose fallen pieces. A soft, invisible shape along each belt, the **soft run**, meets them inside the physics engine instead. It uses the same spring per metre, but measures from the resting belt line, not from the droop line.
6. A hard shape, the **stop**, sits where the belt would be with the wheels fully compressed. It meets everything rigidly and is the last limit.
7. Thin **side plates** meet walls, hulls and other plates from the side, only where the belt has not climbed up out of the way.
8. Belt speed sets the grip in every channel. The sampled spots read it once, at the start of the tick; the physics shapes read it six times per tick.
9. What a player sees is computed on their own machine. The drawn wheels and belt probe the ground and the drawn rubble themselves; they never read what the simulation decided.
10. So a handful of facts are each worked out in several places: where the belt is, how far it droops, how stiff it is, and how long a "link" is.

```text
 SUSPENSION FACTS                                   MECHANISM (channel)                      TOUCHES
 <tank>.tank.ron  suspension{ride_frequency,
   damping_ratio, bump_stop, engage}, link_count
        |  spec::SuspensionSpec::params
        v
 rig_geom::RigGeom (rest circles, pitch,          [A] SAMPLED SUPPORT  forces::contact_side
   droop_travel/side, hard_stop_polyline)             outside the solver, FixedUpdate, 1x/tick
        |  sim::TrackGear::from_construction          datum: DROOP ENVELOPE (rest face + travel)
        v                                               |-- TrackField (heightmap + map blocks)
 sim::TrackGear  loop_pts (pin line, belt_len)          |-- standing construction (static) --> staged
                 travel_knots (envelope::wheel_...)     |       force --> breakage::bounded
                 params: k', c', engage, reach          |-- other hulls, launched turret (dynamic)
        |  envelope::calibrate (k' = W / A0)            |       --> impulse (rubble::reactions)
        |                                               '-- kinematic solids (read velocity only)
        +--> forces::SupportLaw (global resource) --> [B] SOFT RUN  soft_run::RunShape
        |                                               in the solver, compliant, 6 substeps
        |                                               datum: REST OUTER FACE (own convex hull)
        |                                               '-- loose pieces (Layer::Debris) only
        +--> bump_stop::TrackColliders (spawn) -----> [C] STOP  BumpStop, Layer::Vehicle, rigid
        |                                               datum: COMPRESSION outline (+bump_stop)
        |                                               '-- everything: terrain, construction,
        |                                                   hulls, loose pieces
        |                                         --> [D] SIDE PLATES  SidePlate, Layer::TrackSide
        |                                               datum: rest outer route .. stop outline,
        |                                               band cut by sim::TrackRise in the hook
        |                                               '-- construction, hulls, other plates
        +--> TrackGear::max_droop, spec bump_stop --> [V] VIEW  view::drive_track_views (clients)
                                                        wheels + wrap probe on their own
                                                        '-- TrackField sunk by prints + drawn
                                                            pieces' hulls (no hulls, no walls)
 Belt speed: sim::TrackDrive (tick start) -> [A];  surface_motion::Coordinates (per substep) -> [B][C][D]
```

## 2. Every path from track to world

This section has eight rows: seven force paths and one drawn path. "Adapter" means the game adapter
(`sim`). The sandbox adapter (`track_sandbox::belt`) repeats P1 to P3 with its own inputs; see section 4.

| # | Where (module::item) | What it reads, through which query | Datum | Suspension state read / written | How force reaches the hull | What the world gets back | Friction / grip source; traction to drivetrain | When in the tick |
|---|---|---|---|---|---|---|---|---|
| P1 | Sampled × terrain field: `forces::contact_side` → `collect_column_contacts` → `world_contact::patches` / `sample` / `surface_under`; adapter `sim::apply_track_forces` → `belt_tick` | `Res<terrain::TrackField>` (`oracle::BlockField`: heightmap plus `TerrainMap` blocks) through `world_contact::ColumnOracle` (one facet plane per column) and `oracle::ContactOracle::ground_at` | Droop envelope. The rest outer face (pin + outward × `face_offset`) plus `forces::TravelField::at(z)`. Probes start at face + travel and reach `PROBE_REACH` + travel. Only segments facing the ground (outward y < 0) carry travel. | Reads `TrackGear.travel_knots`, `ForceParams` (k', c', `engage_depth`, `face_offset`, `probe_reach`), `TrackDrive` (speed, phase), `TrackGripElements`. Writes `TrackGripElements`, `TrackContacts`, `TrackRise` (`forces::LinkRise` per station), `LastPass`, `TrackGrip`, `TrackGripEffect` | `forces::emit_contact_forces` gives a normal `ForceApp` and a traction+rolling `ForceApp` per patch. `apply_track_forces` applies them with `Forces::non_waking().apply_force_at_point`, held constant over all substeps. | Nothing: the field is static | `ground_at` gives grip μ, `rolling_at(nominal kPa)` and `shear_length`. Element strain is capped at μ·N_elastic (`forces::update_grip_elements`). `SideReport.belt_reaction` (Σ f_long) and `reaction_slope` feed the drivetrain tick (`sim::drivetrain_tick`, `DriveTick`); `sim::feel_tick` passes them to the Driver as soft contacts. | `FixedUpdate`, `SimPhase::DrivingForces`, `NotResting`, `RigidBody::Dynamic` only |
| P2 | Sampled × fixed solids (standing construction, solids off the field): same path; `world_contact::convex::patches` | `rubble::RubbleQuery::near` (AABB spatial query filtered by `supports`) in `sim::gather_drive_supports`. Then the `rubble::RubbleBodies::gather` snapshot, `for_source` (own body excluded) and `in_slabs` (support-map extents, then `convex::clip_faces`). | Droop envelope (`convex::patches` adds the travel half-plane to `ClippedFace.depth`). On ties the field wins. | As P1. `sim::SampledSupports` records which colliders carried the tank | As P1 | `rubble::record_static_contacts` stages a `StagedForce` in `contact_transfer::ContactTransfers` (`commit_track_contacts`). `construction::breakage::bounded::bound_belts` bounds it at `Standing::give_to_belt` and takes `force·(1−kept)` back off the belt body. The stage is cleared at the next `PreSubstep` (`contact_transfer::keep`). | `forces::GripParams::pair(track Friction, RubbleBodies::friction(collider))`, the dynamic coefficient. Rolling is `GripLaw::rigid_rolling_resistance` (Unknown); shear length is 0. Traction reaches the drivetrain as in P1. | Force in `FixedUpdate`; bound in `FixedPostUpdate` before `PhysicsSystems::Prepare` |
| P3 | Sampled × dynamic or kinematic solids (other hulls with their stops and plates, a launched turret) | As P2. `RubbleBodies::velocity_at` / `mobility_at` give the recipient's surface motion | Droop envelope | As P1. A dynamic support makes `at_rest` false (`apply_track_forces`) | As P1 | Dynamic: `rubble::reactions` → `Push{impulse = −source_force·dt}` → `rubble::apply_pushes` (`apply_linear_impulse_at_point`, waking) in `sim::commit_track_contacts`. Kinematic: nothing. | As P2. Recipient mobility enters `GripParams::step_shear_on` | As P1; impulses applied at commit, after every tank's pass |
| P4 | Stop: `bump_stop::spawn_track_colliders` (`BumpStop` prisms), `stop_contacts::WorldContacts::modify_contacts`, Avian solver | Avian narrow phase (`ContactGraph`); `CollisionLayers::new([Layer::Vehicle], LayerMask::ALL)` | Compression outline: `rig_geom::RigGeom::hard_stop_polyline` (road wheels at +`bump_stop`, + `pin_to_outer`, `convex_hull_ccw`) | Nothing per tick: shape fixed at spawn. The hook accepts every normal (`Bearing::Whole`) | Solver contact impulse (rigid). Tangential motion comes from the finite-moving-surface fork patch via the stop's `BeltFace` `SurfaceCoordinate` | Equal and opposite through the solver; standing cells through `bounded::bound_contacts`; terrain is static | On a `FieldSurface`, the hook writes `manifold.friction` = ground grip from `TrackField`. Otherwise Avian combines the track `Friction` (`TrackColliders.friction`) with the other collider's. Traction: per-substep surface pushes (`surface_motion::Coordinates`) → `sim::collect_surface_speeds` / `commit_drivetrains`. Next tick, `stop_contacts::by_owner` + `reactions` → `HardReaction` reach the Driver (`sim::feel_tick`). | `FixedPostUpdate` physics step: narrow phase once per step, solved in 6 substeps. Replicas on clients also carry it, with `Prescribed` streamed speeds |
| P5 | Side plates: `bump_stop::plates` (`SidePlate`), the same hook | Avian narrow phase; `bump_stop::side_plate_layers` (`TrackSide` meets `Default`, `Vehicle`, `Armor`, `TrackSide`) | Profile spans `hard_stop_polyline` to the rest outer route; `BeltFace` outline = `route::build_route(rest outer, 0)` with `Bearing::Exposed(±sign)` | The hook reads `sim::TrackRise`, written by P1 to P3 this tick. `BeltFace::accepts_normal` (lateral only, `LATERAL_NORMAL_MIN_X`) and `stands_at` (drops points in the band below the nearest link's rise) | As P4 | As P4 | As P4 | As P4 |
| P6 | Soft run rim: `soft_run::RunShape::build`, `RunContacts::read` / `solve`, `read_runs` → `write_runs` → `avian_ext::compliance::Laws` → `apply_laws` | `ContactGraph` manifolds of `SoftRun` colliders (touching, not sleeping); `Res<forces::SupportLaw>`; `soft_run::run_layers()` = `TrackBelt` meets `Debris` | Rest outer face: `soft_run::outline`, its own monotone-chain hull of `build_route(rest + pin_to_outer, 0)` | Reads `SupportLaw` (k', c' per metre) × `SoftRun.link` and per-link depth. Writes `ContactCompliance{stiffness, damping, rest}`. No free travel, no engage ramp | Compliant solver contact in each substep | Equal and opposite to the loose piece through the solver | Avian Coulomb at the combined `Friction`; no rolling resistance. Traction goes through the run's `BeltFace` (`Bearing::Whole`) surface coordinate, as in P4 | `PhysicsSchedule`, `PhysicsStepSystems::Solver`, after `PrepareSolverBodies` and before `PrepareContactConstraints`. Authority only: `spawn_replica_track_colliders` spawns no run |
| P7 | Soft run lateral cap: `soft_run::Face::Cap` in `RunContacts::solve` | As P6 | The cap face of the same hull | One link's law along the cap normal, split over the bearing points, outside the links' budget (StandIn) | As P6 | As P6 | As P6 | As P6 |
| V | Drawn belt: `view::drive_track_views` → `wheels::wheel_lift_target` / `wheel_lift_step`, `wrap::step_cached` (`raw_belly`, `probe_belly`, `ConformEase`, `SlackSpring`), `link_view`, `belt_draw` | `Res<TrackField>` as `Sunk` (ground lowered by print depth, capped at `TrackGear::max_droop`) plus `construction::view::DrawnPieces::near` → `oracle::HullField`. Gather radius = `TrackColliders::contact_radius` + max(droop, spec `bump_stop`) + `PROBE_REACH` | Wheels: rest pivot, arc at radius + `face_offset`, probed along hull down, clamped to [−max_droop, `bump_stop`]. Wrap: taut lower run of the lifted circles + `face_offset`, probed along the outward normal | Reads `TrackGear::max_droop` / `face_offset`, `blueprint.spec.track.suspension.bump_stop`, `TrackDrive` phase/speed (interpolated in multiplayer). Writes client-local rig state | None | None | None | `PostUpdate`, `TrackViewSet`, windowed clients |

Sampled support never reads standing construction and other hulls except through P2 and P3; the
stop (P4) meets them as well. Another hull therefore meets a belt through P3, P4 and P5 at once.
That is by construction (`rubble` module doc: "every solid has one channel" counts soft channels only).

## 3. The tick

The step is 31.25 ms with 6 substeps, READ (`sim_tick::SIM_STEP`). That is 32 Hz and a 5.21 ms
substep, DERIVED.

| Order | Schedule | Set / constraint | System (module::fn) | Note |
|---|---|---|---|---|
| 0 | `PreUpdate` | one-shot | `sim::init_track_gear` | Inserts `TrackGear`, `RigGeom`, `SupportLaw` |
| 0 | `PreUpdate` | on revision | `terrain` builds `TrackField` | From `TerrainMap` blocks, `HeightGrid`, `GroundField` |
| 1 | `FixedUpdate` | `SimPhase::DrivingForces` + `GameplaySet`, chained; `DrivingForces` → `WeaponFire` → `Recoil` (`state::sim_plugin`) | `sim::wake_driven_tanks` | Resting trial over `SIM_STEP.substeps`; demand wakes |
| 2 | ″ | ″ | `sim::gather_drive_supports` | `RubbleQuery::near`, `RubbleBodies::gather` snapshot. `by_owner` reads **last step's** solver impulses (`ContactTransfers`) |
| 3 | ″ | ″ | `sim::apply_track_forces` | P1 to P3 per tank (parallel); non-waking forces; writes `TrackContacts`, `TrackRise`, `LastPass` |
| 4 | ″ | ″ | `sim::commit_track_contacts` | In ascending source order: `record_static_contacts` (stage), `apply_pushes`, `SampledSupports::record` |
| 5 | `FixedPostUpdate` | `BeltSet`, before `PhysicsSystems::Prepare`, authority only | `construction::breakage::bounded::bound_belts` | Bounds the staged belt forces |
| 6 | `PhysicsSchedule` | `PhysicsStepSystems::First` | `avian_ext::compliance::clear_laws`; `world_contact::admission` checks | |
| 7 | ″ | narrow phase (Avian) | `stop_contacts::WorldContacts::modify_contacts` (collision hook) | Reads `TrackRise` and `TrackField`; may remove `Sleeping` |
| 8 | ″ | `Solver`: after `PrepareSolverBodies`, before `PrepareContactConstraints` | `soft_run::read_runs` → `write_runs`; `bounded::bound_contacts` | Laws for P6 and P7 |
| 9 | ″ | after `PrepareContactConstraints`, before `PreSubstep` | `compliance::apply_laws` | |
| 10 | ″ | `SolverSystems::PreSubstep` | `stop_contacts::prepare_belt_surfaces` (before `contact_transfer::PrepareReading`); `contact_transfer::keep` | `keep` clears the staged forces and last step's points |
| 11 | `SubstepSchedule` ×6 | after `IntegrationSystems::Velocity`, before `SubstepSolverSystems::WarmStart` | `sim::prepare_surface_speeds` | Dynamic tank: `DriveTick` (or `contact_only`). Replica: `Prescribed` |
| 12 | ″ ×6 | after `Relax`, before `XpbdSolverSystems::SolveConstraints` | `sim::collect_surface_speeds` | Drivetrain readback per substep |
| 13 | ″ ×6 | after `Relax`, before `Damping` | `contact_transfer::add_substep` | Sums solver impulses |
| 14 | `PhysicsSchedule` | `SolverSystems::PostSubstep`, chained | `sim::commit_drivetrains` → `publish_engine_rpm` | Writes `TrackDrive`, `TankTransmission`; zeroes `SleepTimer` if not at rest |
| 15 | `FixedPostUpdate` | `LawSet`, before `apply_deposits` | `bounded::release` | |
| 16 | `PostUpdate` | `TrackViewSet` (clients) | `view::drive_track_views` | Path V |

The sampled support runs once per tick before the narrow phase. Its forces are integrated as
constants by every substep. The narrow phase runs once per step from the step-start poses, READ
(prose in the `bounded` module doc, not checked against vendor source). The solver channels P4 to
P7 are solved in each substep.

| Frozen for the tick (set before or at the step's start) | Recomputed per substep |
|---|---|
| Sampled forces and torques (P1–P3), `TrackContacts`, `TrackRise` (the hook's band), the `RubbleBodies` snapshot, element strain, `Push` impulses, `StagedForce`s | Belt surface speed seen by P4–P7 (`surface_motion::Coordinates`, `DriveTick::prepare_contact`) |
| `TrackDrive.speed`/`phase` as seen by P1–P3 (tick-start values) | Solver contact impulses and compliant forces on manifold points found at step start |
| Soft-run laws (`Laws`, written once per step) | Drivetrain state inside `DriveTick` (committed once at `PostSubstep`) |
| `HardReaction` for the Driver: last step's impulses, one tick old | |

## 4. One fact, how many owners

| Fact | Owners (module::item: what it does with it) | Count | One source by construction? |
|---|---|---|---|
| Link position / displacement | `forces::collect_column_contacts` (depth per station×column past the droop envelope, via `world_contact::patches`, `convex::patches`); `soft_run::RunContacts::read` (depth per run link past the rest face); Avian narrow phase for `BumpStop`/`SidePlate`; `wheels::wheel_lift_target`/`wheel_lift_step` (per-wheel lift); `wrap::ConformEase` (per drawn station, `BELT_DRAW_SPACING` 0.1 m READ (`wrap.rs`)) | 5 | No: three datums in the sim, two in the view |
| Free-travel profile | `envelope::wheel_travel_knots` (shape: 0 at sprocket/idler, travel at road wheels); `rig_geom::RigGeom::side_droop_travel` / `droop_travel` (value; `droop_travel` is the max over sides); `sim::TrackGear::from_construction` (per-side knots, unfloored); `envelope::calibrate` (max over sides, floored at `MIN_ENVELOPE_TRAVEL` 0.01 m READ (`envelope.rs`)); `forces::ForceParams.free_travel` (telemetry copy); `TrackGear::max_droop` (view clamp, `Sunk.max_sink_m`); `track_sandbox` (its own `calibrate_envelope`) | 5 | Shape yes; value forked between per side and max over sides. The soft run (P6) ignores it |
| Bump travel | `spec::SuspensionSpec::params` → `rig_geom::hard_stop_polyline` (stop, plates); `view::drive_track_views` reads `blueprint.spec.track.suspension.bump_stop` directly (`max_lift`, gather radius); `derive::SuspensionParams::default` 0.12 m READ (`derive.rs`, used only by tests) against Tiger 0.200 m READ (`assets/tiger_1/tiger_1.tank.ron`) | 3 | No: the view bypasses the seam |
| Stiffness and damping per metre | `envelope::calibrate` computes them; `TrackGear.params` (`ForceParams`) holds them for P1–P3; `forces::SupportLaw` (global resource) holds them for P6–P7, written by `sim::init_track_gear` and by `track_sandbox::refresh_envelope`; the sandbox's `EnvelopeLaw` | 3 | Copied at startup; the copy has two writers and no tank key |
| Link length / pitch | `rig_geom::RigGeom.pitch`, `link_count` (material); `forces::station_pitch` = loop length / 48 (in the game ≈ 97/48 ≈ 2.02 shoe pitches, DERIVED from `link_count` 97 READ (Tiger RON) and 48 stations READ (`forces::CONTACT_RESOLUTION`), assuming loop length = `belt_len`); `soft_run::SoftRun::new` = outline length / round(outline length / pitch); `view` `WrapInput.pitch` = `belt_len / count`. The word "link" also names stations: `forces::LinkRise`, `sim::TrackGripElements::for_links` | 4 | No |
| Load on a link | `forces::BeltContact.load` / `load_elastic` (per station×column patch); `soft_run::RunContacts::solve` (per run link, in the solver); stop/plate solver impulses → `stop_contacts::reactions` (`HardReaction`, per side); `sim::Loads` in `LastPass` (drivetrain trial); `sim::TrackGripEffect.traction_capacity_n` (sum of sampled and hard) | 4 | No shared budget across channels |
| Belt surface speed at a contact | `sim::TrackDrive.speed` at tick start (P1–P3 `contact_frame`, slip); `surface_motion::Coordinates` per substep (P4–P7); `surface_motion::Prescribed` (replicas, streamed); `view::presented_phase` (drawn) | 3 (+view) | No: two clocks inside the authority |
| Contact-pair friction | `forces::GripParams::pair` (sampled on colliders); `world_contact::surface_under` (ground grip, `rolling_at`, `rigid_rolling_resistance`); `stop_contacts::WorldContacts` (ground grip on `FieldSurface` manifolds); Avian's `Friction` combine (P4–P7 elsewhere); `stop_contacts::reactions` (`HardReaction.grip` = μ·\|normal impulse\|); `rubble::RubbleBodies::friction` (fallback chain collider → body → `DefaultFriction`) | 5 | Same μ data, three combining rules; rolling resistance only in the sampled channel |
| Belt's hull-local outline | `sim::TrackGear.loop_pts` = `route::build_route(rest, belt_len)` (pin line with return-run sag); `forces::collect_column_contacts` resamples it and offsets by `face_offset` (`LinkRise.face`); `soft_run::outline` (own convex hull of the rest outer route); `rig_geom::hard_stop_polyline` (`convex_hull_ccw`, compression); `bump_stop::plates` / plate `BeltFace` (`build_route(rest outer, 0)`); `track_sandbox::belt_loop` (taut); `wrap::belly_geometry` (view, from current circles); bounds in `TrackColliders::contact_radius`, `rubble::footprint_radius` | 7+ | No: two convex-hull implementations, three route calls with different lengths |
| Which bodies count as support | `rubble::RubbleQuery::supports` (solid, not on run layers, not `FieldSurface`, not disabled); `terrain::TrackField` + `FieldSurface`; `world_contact::admission::solid`; `soft_run::run_layers`; the stop's layers (`Vehicle`, all); `bump_stop::side_plate_layers`; `stop_contacts::BeltFace::accepts_normal` / `stands_at`; view `OnPieces` (`Sunk` + `HullField`) | 7 | Partly: layer facts are shared; the view's set differs |
| The rest judgement | `sim::apply_track_forces` (`at_rest`); `sim::commit_drivetrains` (zeroes `SleepTimer`); `sim::wake_driven_tanks` (trial, demand); `stop_contacts::WorldContacts` (removes `Sleeping` when the other body moves); `debris::Carried::wake_sampled` (`SampledSupports::carried_by`); Avian island sleep | 6 | No single owner |
| The drawn belt's shape | `view` chain: `wheels`, `wrap`, `link_view`, `belt_draw`, `shadow_proxy` (shared by game and sandbox) | 1 | One owner, but it reads none of the sim's displacement |

Of these 12 facts, 11 have more than one owner (DERIVED from the table).

## 5. State inventory

| Item | Kind | Writer | Readers | Net / hash | Built |
|---|---|---|---|---|---|
| `sim::TrackDrive` (speed, phase f64 per side) | Component | `sim::commit_drivetrains` | P1–P3 (`belt_tick`), `prepare_surface_speeds`, `view`, `net::protocol`, `trace::state_hash` | Replicated, interpolated (`track_drive_lerp`), quantised (`net::wire_quant`), hashed | At spawn (`#[require]` from `tank::model`) |
| `sim::TrackGripElements` | Component | `apply_track_forces` (`forces::update_grip_elements`) | Same | Hashed; not replicated | At spawn (`tank::template` `for_links(48, 3)`) |
| `sim::TrackGrip` | Component | `apply_track_forces` (`DriveTank.grip`) | `trace` | Hashed; not replicated | At spawn |
| `sim::TrackGripEffect` | Component | `apply_track_forces` (`feel_tick`) | `tank::battle`, `bitprobe`, Driver | Local | At spawn (`#[require]`) |
| `sim::TrackContacts` | Component | `apply_track_forces` | `commit_track_contacts`, `debug::draw_wheel_forces`, `trace` | Never hashed or replicated | At spawn (`tank::model`) |
| `sim::TrackRise` | Component | `apply_track_forces`; `track_sandbox::belt` | `stop_contacts::WorldContacts`; scorecard tests | Never hashed or replicated | At spawn (`#[require]` on `TrackDrive`) |
| `sim::LastPass` (`Loads`, `at_rest`, pushes, colliders) | Component | `apply_track_forces` | `commit_track_contacts`, `wake_driven_tanks` | Local | At spawn (`#[require]`) |
| `sim::DrivetrainStep` (`PendingDrive`) | Component | `wake_driven_tanks`, `apply_track_forces`, `prepare_surface_speeds` | `collect_surface_speeds`, `commit_drivetrains` | Local | At spawn (`#[require]`) |
| `sim::TankTransmission`, `DriveSignal`, `EngineRpm` | Component | `commit_drivetrains`, `publish_engine_rpm`, driver | drivetrain, HUD, audio | Owner-only / owner / all; hashed (first two) | At spawn (`tank::template` `AuthorityState`) |
| `soft_run::SoftRun`, `RunContacts` | Component (child collider) | `RunShape::build` / `read_runs` | `write_runs`; `net::contact_census`; scorecards | Authority only | At spawn (`bump_stop::spawn_track_colliders`) |
| `bump_stop::BumpStop`, `SidePlate`, `stop_contacts::BeltFace` | Component (child collider) | spawn | hook, `by_owner`, `prepare_belt_surfaces` | Replica gets stop and plates | At spawn, from `TankTemplate` `TrackColliders` (`bake`, `TrackColliders::of_blueprint`) |
| `sim::TrackGear` | Resource | `init_track_gear` (once) | P1–P3, view, `tank::battle`, `bitprobe` (34 lines name it, READ via git grep) | — | At startup from the blueprint ("single blueprint today", `sim::TrackGear` doc) |
| `rig_geom::RigGeom` | Resource | `init_track_gear`; sandbox | view, battle, wheel views | — | At startup |
| `forces::SupportLaw` | Resource | `init_track_gear`; `track_sandbox::refresh_envelope` | `soft_run::read_runs` (`expect`s it) | — | At startup |
| `terrain::TrackField` | Resource | `terrain` (`PreUpdate`, by revision) | P1, hook, view | — | When terrain changes |
| `sim::DriveSupports` | Resource | `gather_drive_supports` | `apply_track_forces` | — | Every tick |
| `sim::SampledSupports` | Resource | `commit_track_contacts` (`record`); observer on `Remove<TrackContacts>` | `debris::Carried::wake_sampled` | — | Initialised by `sim_plugin` and `debris` |
| `contact_transfer::ContactTransfers` (`staged`, points) | Resource | `commit_track_contacts` (stage), `keep`/`add_substep` | `bound_belts`, `by_owner` | Authority only | Every step |
| `avian_ext::compliance::Laws` | Resource | `soft_run::write_runs` | `apply_laws` | — | Every step, cleared at `First` |
| View rig state (`WrapState`, `ContactCache`, wheel lift, `presented_phase`) | Component (client) | `view::drive_track_views` | same | Client-local | Bound by `view::bind_track_rigs` |

## 6. The interface in fact

The public surface lives in `src/track.rs`. Its public modules are `drive`, `forces`, `oracle`,
`route`, `side`, `sim`, `terrain`, `transmission`, `view`, `wheels` and `wrap`; the other 17 are
crate-visible. Counts below are lines naming `track::` per consumer file, READ (git grep); prose
mentions are included.

| Consumer | Items used | Lines |
|---|---|---|
| Composition (`lib.rs`) | `sim_plugin`, `terrain_plugin`, `view_plugin`, `stop_contacts::WorldContacts` (the hook type) | 8 |
| Spawn and template (`tank::spawn`, `tank::template`, `bake`) | `bump_stop::{spawn_track_colliders, spawn_replica_track_colliders, TrackColliders::of_blueprint}`, `forces::CONTACT_RESOLUTION`, `sim::{DriveSignal, EngineRpm, TankTransmission, TrackGripElements}`, `driver::DriverSense`, `transmission::TransmissionParams` | 5 + 10 + 1 |
| Tank model (`tank::model`) | `sim::{TrackContacts, TrackDrive, TrackGrip}` as `#[require]` | 1 |
| Network (`net::protocol`, `wire_quant`, `disclosure`, `ram`, `contact_census`, `server`, `harness`) | `sim::{TrackDrive, TrackDriveSide, BELT_PHASE_WRAP_M, wrapped_phase_delta, DriveSignal, TankTransmission, EngineRpm}`, `soft_run::SoftRun`, `oracle::TerrainBlock`, `transmission::park_engage_speed` | 3 + … |
| Destruction (`debris`, `construction::view`, `breakage` tests) | `sim::SampledSupports`, `oracle::HullField`, `soft_run::run_layers` | 4 + 3 + 1 |
| Trace and probes (`trace`, `trace::state_hash`, `bitprobe`) | `sim::{TrackContacts, TrackDrive, TrackGrip, TrackGripElements, TrackGripEffect, TrackGear}` | 9 + 7 + … |
| Battle, HUD, servo (`tank::battle`, `drive_hud`, `tank::servo`) | `RigGeom`, `TrackGear`, `TrackGripEffect`, `drive::drive_feel`, `EngineRpm`, `transmission::{RPM_TO_RAD, TransmissionParams}` | 7 + 9 + … |
| Debug (`debug`) | `sim::TrackContacts` | 1 |
| Sandbox (`track_sandbox::mod`, `belt`): a second adapter | `forces::{contact_side, SupportLaw, ForceParams, …}`, `rubble::{RubbleQuery, RubbleBodies}`, `stop_contacts::{by_owner, reactions, BeltFace}`, `sim::{feel_tick, belt_reactions, TrackRise, DriveTick, PendingDrive}`, `envelope::{calibrate, FlatRest, MIN_ENVELOPE_TRAVEL}`, `bump_stop::*`, `rig_geom`, `derive`, `route`, `side`, `oracle` | 46 + 52 |
| Headless tests and scorecards (`headless_test`, `drive_load`, `track_scorecard`, `rubble_climb`, `belt_friction`, `turn_probe`) | `sim::{TrackRise, DrivetrainStep, cost_probe}`, `stop_contacts::{BeltFace, HardReaction}`, `soft_run::SoftRun`, system name strings | 98 + 57 + 48 + 14 + 9 + 23 |

**Depth.** `forces::contact_side` is the deep module. One function interface (`SideInput`,
`SideState`, `ForceParams`, an oracle, `RubbleBodies`, elements) hides about 1,466 lines of
implementation (DERIVED: `forces.rs` lines before `mod tests`). Two adapters sit at its seam:
`sim::belt_tick` and `track_sandbox::belt::apply_belt_support_field`. The solver channels (P4 to P7)
have no single module. Their implementation is split across `bump_stop` (shapes), `stop_contacts`
(hook, surface binding, reactions), `soft_run` (law), `sim` (drivetrain systems) and `avian_ext`
(fork seams).

**What track must know of its neighbours' internals.**

| Neighbour | Internals track reads or writes |
|---|---|
| Avian (vendored fork) | `SolverBodies` and indices; `SolverBody` surface scratch (`avian_ext::surface_motion`); the order of `SubstepSolverSystems` / `XpbdSolverSystems`; `ContactGraph` manifolds and `ContactId`; `CollisionHooks::modify_contacts`; `Forces::non_waking`; `Sleeping` / `SleepTimer`; `ComputedMass` / `ComputedCenterOfMass` / `ComputedAngularInertia` (`rubble::PieceData`); the integrator's increment formula (restated in `sim::apply_track_forces`) |
| `contact_transfer` | `ContactTransfers::stage`, `staged`, `solver_groups`, `dt` |
| `avian_ext::compliance` | `ContactCompliance`, `Laws` keyed by (contact id, manifold) |
| Construction | `StructureBody` (`rubble::Surface.structure`), `RigidBodyDisabled`, the meaning of `Layer::Debris` (= loose piece), `construction::view::DrawnPieces` (view), `breakage::bounded` consuming staged forces |
| Terrain and prints | `TerrainMap`, `HeightGrid`, `GroundField` (grip, rolling, shear length), `PrintDepths::full_press_m`, `track_prints::tank_ground_pressure_kpa` |
| Tank | `TankBlueprint.spec.track.suspension` (read directly by `view` and `sim`), `TankTemplate`, `Tank`, `TankCommand`, `VolumeFacets` and capabilities (`sim::drive_target`) |

## 7. Sizes

39 files, 41,284 lines, READ (wc). 396 `#[test]` functions, DERIVED (per-file counts READ by
counting `#[test]` attributes; 1 `#[ignore]` in `link_view`). Production/test split is DERIVED from
the first line of `mod tests`.

| File | Lines | Prod / test | Tests |
|---|---|---|---|
| `forces.rs` | 3519 | 1466 / 2053 | 35 |
| `sim.rs` (+ `sim/cost_probe.rs` 66) | 4733 | 1800 / 2933 | 38 |
| `rubble.rs` | 1980 | 663 / 1317 | 20 |
| `soft_run.rs` | 1118 | 549 / 569 | 8 |
| `stop_contacts.rs` | 992 | 355 / 637 | 7 |
| `bump_stop.rs` + `bump_stop/tests.rs` | 248 + 357 | 248 / 357 | 3 |
| `world_contact.rs` | 391 | 391 / 0 | 0 |
| `world_contact/admission.rs` | 205 | 131 / 74 | 5 |
| `world_contact/convex.rs` | 1435 | 480 / 955 | 15 |
| `world_contact/convex/envelope.rs` | 937 | 722 / 215 | 4 |
| `world_contact/terrain.rs` | 146 | 66 / 80 | 3 |
| `envelope.rs` | 286 | 189 / 97 | 3 |
| `rig_geom.rs` | 1889 | 1066 / 823 | 21 |
| `oracle.rs` | 878 | 704 / 174 | 5 |
| `terrain.rs` | 88 | 68 / 20 | 1 |
| `surface_motion.rs` | 448 | 277 / 171 | 3 |
| `derive.rs` | 178 | 122 / 56 | 2 |
| `view.rs` | 2222 | 1013 / 1209 | 17 |
| `wheels.rs` | 265 | 151 / 114 | 4 |
| `wrap.rs` | 1415 | 782 / 633 | 3 |
| `route.rs` | 1107 | 661 / 446 | 10 |
| `link_view.rs` | 2657 | 1242 / 1415 | 19 |
| `belt_draw.rs` | 1263 | 811 / 452 | 7 |
| Others (`driver` 1870 / 28, `transmission` 2429 + `advance` 252 + `tests` 3671 / 95, `block` 929 + `tests` 938 / 16, `gear_phase` 316 / 4, `shadow_proxy` 675 / 8, `marker_model` 444 / 4, `drive` 305 / 7, `drive_fixture` 439, `loop_geom` 89 / 1, `side` 81, `schedule_path` 23) | — | — | — |

**Tests that reach past an interface** (from outside `src/track`):

| Test site | What it reaches |
|---|---|
| `headless_test::assert_simulation_mutators_are_ordered` | Names `"track::sim::apply_track_forces"` by string |
| `headless_test` (query) | `Has<sim::DrivetrainStep>` |
| `headless_test::track_scorecard` (`risen_past`, `bears_in_band`, `role`, `hard_reactions`) | `sim::TrackRise`, `stop_contacts::BeltFace`, `soft_run::SoftRun`, `stop_contacts::HardReaction`, `sim::cost_probe::Meter` |
| `track_scorecard::belt_friction` | `stop_contacts::BeltFace` |
| `construction::breakage::tests` | `soft_run::run_layers()` |
| `net::contact_census` tests | `SoftRun::fixture()` |
| `tank::template` test `the_spawn_stance_covers_the_running_gears_ground_contact` | `rig_geom::RigGeom::build` directly |
| `track_sandbox::belt` tests, `rig_geom`, `wrap`, `link_view` tests | `derive::SuspensionParams::default` (fixture 0.12 m bump) |

## 8. Named limits and stand-ins touching world contact

| Label | Value | Place | What it stands for |
|---|---|---|---|
| StandIn | `breakaway_share` 0.5, READ (`assets/driving/grip.ron`) | `forces::GripLaw` (load gate demands StandIn) | The missing contact presliding curve; elastic share of the grip budget |
| Unknown | `rigid_rolling_resistance` 0.04, READ (`grip.ron`) | `forces::GripLaw`; used by `world_contact::surface_under` for every collider surface (P2, P3) | Running-gear motion resistance on an undeforming support; "CLAIMED 0.03–0.05" |
| StandIn | (law) | `soft_run::Face::Cap` | Cap contact: one link's law along the cap normal, outside the links' budget |
| Named limit (#354) | — | `soft_run` module doc | Run datum is the rest face; a piece's force adds to the ground's under the same belt |
| Named limits | — | `track-contact.md` (design doc) | No engage ramp in the compliant contact; piece friction is Avian Coulomb with no rolling resistance; one face per piece (#378); side-slice limits; law fixed within a step; restitution |
| Admitted limit | — | `track-contact.md` "Rest" | A tank never rests on a support that can move by itself (another hull): the sampled support is not an island link |
| StandIn | `mean_hold` | `transmission` (`mean_hold_capacity_n`), `drive_fixture` | Brake hold capacity (drivetrain side of a contact hold) |
| Unlabelled per-tank numbers | `ride_frequency` 1.2, `damping_ratio` 0.35, `bump_stop` 0.200, `engage` 0.02, READ (`tiger_1.tank.ron`) | `spec::SuspensionSpec` | Plain numbers with comments; no job label |

Resolution numbers that decide contact reach, all READ: `PROBE_REACH` 0.5 m, `CONTACT_RESOLUTION`
48×3 (`forces.rs`); `MIN_ENVELOPE_TRAVEL` 0.01 m (`envelope.rs`); `FIELD_ROUNDING` 0.03, `FIELD_BURY`
2.0 (`oracle.rs`); `OUTLINE_TURN_MIN` 0.035 (`soft_run.rs`); `EDGE_COLUMN_SHARE` 1/6 (`rig_geom.rs`).

## 9. Prose that disagrees with code

| Prose (owner) | Code | Disagreement |
|---|---|---|
| `sim::NotResting` doc, `net::ram` doc, `track-contact.md` "Rest": a resting tank's fixed construction "keeps that pass's reaction (`contact_transfer`, IMPLICIT CONTACTS)" | `contact_transfer` has no IMPLICIT CONTACTS section. Its module doc says "A body asleep leaves the solver and the reading with it: no law reads a resting contact". `contact_transfer::keep` clears `staged` every step, and `apply_track_forces` runs only on `NotResting` | A resting tank stages nothing. Construction under it keeps no reaction past one step |
| `spec::SuspensionSpec::params` doc: "the ONE conversion seam … nothing downstream re-reads the spec" | `view::drive_track_views` reads `blueprint.spec.track.suspension.bump_stop`; `sim::TrackGear::from_construction` and `track_sandbox` read `suspension.engage` | Two readers bypass the seam (`engage` is not in `SuspensionParams` at all) |
| `forces` module doc: `contact_side` takes a "tick-start piece snapshot" | `rubble::RubbleBodies` holds solids with loose pieces excluded (`RubbleQuery::supports`) | "Piece" means a loose piece everywhere else (`Layer::Debris` doc) |
| `stop_contacts::BeltFace::stands_at`: "A stop or a run is rigid at its own outline" | The run's contacts are compliant (`soft_run::RunContacts::solve`, `ContactCompliance`) | The run is not rigid; the comment's claim holds only for the band filter |
| `derive::SuspensionParams` doc: "the sandbox tweaks these live; the game reads them once" and "Defaults are … the test fixture" | `impl Default` is not `cfg(test)`; every use is in tests (READ git grep) | A fixture default in shipped code, 0.12 m against the data's 0.200 m |
| `forces::LinkRise`, `sim::TrackRise` docs and `TrackGripElements::for_links` say "link" | They hold one entry per station (≈ 2.02 shoe pitches, DERIVED, section 4) | Name versus fact |

## 10. Noticed

- The belt has three datums in the sim: droop envelope (P1–P3), rest face (P6–P7) and compression outline (P4). #354 is one face of this.
- `soft_run::outline` and `rig_geom::convex_hull_ccw` are two convex-hull implementations of near-identical inputs.
- `envelope::calibrate` takes free travel as the max over sides (floored). `TrackGear.travel_knots` uses each side's own value (unfloored). k' is therefore calibrated against a profile the law never runs.
- `forces::SupportLaw` is one global resource. It has two writers (`sim::init_track_gear`, `track_sandbox::refresh_envelope`) and no tank key; `soft_run` `expect`s it.
- The view's ground-facing test is outward y < −0.2 (`wrap::GROUND_FACING_EPS`, READ). The sim's travel test is y < 0 (`forces::collect_column_contacts`, READ).
- `view::Sunk` caps the drawn print sink at `TrackGear::max_droop`: the free travel does a second job in the view.
- The Driver's hard contacts (`gather_drive_supports` → `stop_contacts::by_owner`) are last step's impulses, while its soft contacts are this tick's.
- Another tank's stop and plates are on layers that pass `RubbleQuery::supports`, so the sampled support reads them as surfaces of that hull (P3).
- `track_sandbox::belt` applies sampled forces with plain `apply_force_at_point` (waking) and no `rubble::reactions`. The game uses `non_waking` and pushes.
- Locality is low for the solver channels: shapes in `bump_stop`, law in `soft_run`, filtering in `stop_contacts`, speed in `sim` and `surface_motion`, fork seams in `avian_ext`.

## 11. What I could not establish

- The Tiger's effective (chain-clamped) free travel. The 0.1727 m figure is DERIVED from `derive::static_deflection` at 1.2 Hz and is an upper bound.
- The shoe pitch in metres (not read), hence absolute station and run-link lengths.
- The order of Avian's narrow phase against `PhysicsStepSystems::Solver`. I took it from prose in `bounded` and `soft_run`, not from vendor source.
- What a replica's stop and plates meet on a client, and whether any client-side body reacts to them.
- Whether solids off `TerrainMap` (grayboxes) or map blocks carry `FieldSurface` in every map.
- How `bounded::Standing::give_to_belt` prices a belt beyond `kept`.
- Rollback status: I found hashing (`trace::state_hash`) and replication (`net::protocol`) but no rollback registry for track components.
- The test counts count `#[test]` attributes only; macro-generated tests would be missed.
