# Lens backlog

This is every open lens finding in the tree that no lane has closed; findings about the game's damage model concern game state only, with crew represented as HP pools at stations.
A lane that edits a listed file closes that file's rows in the same change, verifying each first; a row found not to be a defect is deleted with the reason in the commit.
P1 rows have their own lanes.
This file only shrinks, and a closed row is deleted, never struck through.

## load

| id | P | file::symbol | lens: class | finding, one line with the concrete case | fix, one line | owner |
|---|---|---|---|---|---|---|

## net

| id | P | file::symbol | lens: class | finding, one line with the concrete case | fix, one line | owner |
|---|---|---|---|---|---|---|
| net-12 | P2 | `src/net/ram/structure.rs::Panel::met` | base-truths: Compensation | The approach meets a panel only where a ray from one of the hull's collision points enters an element, so a target thinner than the gaps between those points on the centre line is refused as unmet. `scripts/perf/ram-tree.json` states `side_m` -1.035, one hull point's offset, a fact of the shipped tank in a pass file; its `at_most_m_s` 1.0 was widened from a run's 0.54 m/s. | Find the met face and the gap from the hull's frontal outline (its points' convex outline across the heading), return the file to `side_m` 0 and `at_most_m_s` 0.5. | ratchet |
| net-15 | P3 | `assets/maps/kalinovo/prototypes.ron` | brevity: Stale or repeated | It cites `scripts/perf/proving/`, which does not exist. | It goes with the map. | ratchet |

## dev

| id | P | file::symbol | lens: class | finding, one line with the concrete case | fix, one line | owner |
|---|---|---|---|---|---|---|
| dev-19 | P3 | `scripts/hooks/pushed_assets.sh::assets_push_targets` | code-branching: Kept alternative | The retired pre-push selection and hydration route stays implemented and tested with no production caller; CI uses the range route. | Delete the route, its exclusive helpers and test arms; keep the shared predicates and CI-range evidence. | ratchet |
| dev-24 | P3 | `.agents/lenses/parallel-work.md` (Sources, lines 14-15) | base-truths: Claim beyond the evidence | The lens cites `bevy_ecs-0.19.1/src/` and `vendor/avian3d-0.7.0-child-pose/src/`; the tree pins bevy_ecs 0.20.1 and `vendor/avian3d-0.8.0-overmatch`, so every `E/` and `A/` citation in the lens is unchecked against the pinned sources. | Recheck each citation against the pinned sources and name them. | ratchet |

## destruction

| id | P | file::symbol | lens: class | finding, one line with the concrete case | fix, one line | owner |
|---|---|---|---|---|---|---|
| destruction-25 | P3 | `vendor/parry3d-0.31.1-overmatch/src/query/contact_manifolds/contact_manifolds_pfm_pfm.rs` (the closest-point pair's gate) | error-handling: Late check | For shapes with a border radius the gate's overlap test (`dist < 0.0`) runs before the radii are subtracted, so a turned pair whose gap is under the summed radii overlaps and is dropped. No collider in `src/` has a border radius today. | Test the distance less the radii when a rounded collider first meets the terrain. | ratchet |
| destruction-26 | P3 | `src/contact_law.rs` (the ground's side of a landing) | base-truths: Missing truth | Masonry landing on an edge or a corner ends in single chunks at 1 to 3 m (MEASURED: the design's "Crumble on landing" table): the ground has no yield, which alone cuts a fine panel's field 6 to 12 times on the bench. Settled rubble size also follows the cut (`.agents/scratch/rubble-explore/chunk-size/measurement.md`). Parked by the owner 2026-11-28. | Give the ground one sourced hardness and let the contact yield (`.agents/scratch/landing-premise-2026-12-22.md` section 4). | parked |
| destruction-31 | P3 | `vendor/avian3d-0.8.0-overmatch/src/collider_tree/update.rs::update_moved_collider_aabbs` | base-truths: Missing truth | Staleness is judged by `LastPhysicsTick`, so a pose, shape or tree-key write inside the physics schedule after `UpdateAabbs`, other than an awake solver body's pose before the solver-body pass, leaves the bounds behind until the pose next changes (a collider enabled mid-step, a static body moved in `Finalize`). No game system writes there today. | Judge by the bounds' own tick: recompute unless `ColliderAabb`'s change tick is strictly newer than the `Position`, `Rotation`, shape and key ticks; the prune's exactness argument needs restating for it. | ratchet |
| destruction-32 | P3 | `vendor/avian3d-0.8.0-overmatch/src/collider_tree/update.rs` (the `Insert<RigidBody>` observer, Case 6) | error-handling: Silent exit | A body type switch stops moving the body's colliders at the first one already in the new tree (`break` where `continue` is meant, about `:270`), and the observer's body query has no `Allow<Disabled>`, so a body disabled whole that switches type (the thaw turns a possibly disabled frozen piece dynamic, `debris::freeze::thaw`) leaves child colliders in the old tree: a piece disabled whole and thawed would keep its child colliders in the static tree. No shipped code disables a piece today. Pre-existing engine; the freeze lane did not patch it. | A fork bug-fix patch (`continue`; `Allow<Disabled>` on the body query) with its `upstream/` draft and a witness that switches a disabled body with a child collider. | ratchet |
| destruction-43 | P3 | `src/avian_ext/solid_ground.rs::contacts` (the shape panic) | error-handling: Late check | A collider of any shape but a cuboid or a convex polyhedron on a layer that meets the terrain panics mid-round, at its first step within reach of the field, not where it is made; none such is spawned today (0 panics over two drives, the drive bed and the targeted tests, MEASURED). | Refuse such a collider at spawn, naming its entity and shape, for every layer the terrain's mask admits. | ratchet |
| destruction-44 | P3 | `src/avian_ext/solid_ground.rs::supplement` | parallel-work: Parallelism assumed or dispatch unpriced | The solid ground's cost on the host is unpriced: it walks every terrain pair's footprint each step, a triangle parry leaves unanswered over the body's lowest point (a body resting on a slope) still pays a dry `corners` pass every step, and a buried triangle adds constraints (189 and 19 supplemented pair-steps in the junction-rubble and house-and-hall rehearsals, MEASURED). | Price a drive with and without the law on the hosted two-core allocation. | ratchet |
| destruction-45 | P3 | `src/avian_ext/rest_test.rs::at_rest` | base-truths: Missing truth | The rest law reads kinetic energy alone, so a box rocking on a ridge sleeps mid-rock: in the solid ground's ridge test, with sleep on, a 1.2 m box came out, rocked and slept 1.7 cm over the facets at 0.32 rad/s (MEASURED; kinetic speed² about 0.016 against the threshold's 0.0225, DERIVED). It still had the potential energy of a body off its balance. | Find the missing term (a body not in static balance on its contacts is not at rest), then let the solid ground's tests 5, 6 and 8 sleep again. | ratchet |
| destruction-46 | P3 | `src/avian_ext/solid_ground.rs::contacts` | error-handling: Silent exit | Only the two poses are asserted finite; a non-finite hull extent, collider scale or query reach makes every depth comparison false, so the law reads the body as not buried and drops it unseen; a NaN or negative `reach` under a buried triangle pushes an empty manifold. | Assert them where they are read, or name the owner that refuses them before play. | ratchet |
| destruction-48 | P3 | dynamic loose pieces against each other; `vendor/avian3d-0.8.0-overmatch/src/collider_tree/update.rs` (unswept dynamic bounds) | base-truths: Missing truth | Without a dynamic sweep two small loose pieces closing faster than their summed size per step can pass through each other without a contact: two 25 mm pieces above 1.6 m/s at 32 Hz (DERIVED: 0.05 m / 31.25 ms; 3.2 m/s at 64 Hz). `CcdFilter::ALL` cannot test a pair the broad phase never discovers (`.agents/scratch/hz32-round2-review/verdict.md` items 1, 4). | Price candidate discovery for swept dynamic pairs (rotation, thawed bodies, interacting impacts) with crossing-path counterexamples and measured TOI cost on the hosted allocation, before any fork change. | lane |
| destruction-50 | P3 | `src/avian_ext/contact_reduction.rs::HULL_TOLERANCE` | base-truths: Unknown number | Body-pair reduction, game state only: 10 mm across the normal is how far a removed contact may lie from the kept outline, a value carried from the 0.7 fork's first reduction with no reason recorded; nothing states what outline error a resting or tipping body tolerates, against the points a wider tolerance saves. | Sweep the value over the drives' piles, kept points against how the piles rest and tip, judged by eye; label the chosen value with that reason. | ratchet |

## ballistics

| id | P | file::symbol | lens: class | finding, one line with the concrete case | fix, one line | owner |
|---|---|---|---|---|---|---|
| ballistics-24 | P3 | `.agents/scratch/research/walk-panics-2026-11-03.md` Reach | base-truths: Claim beyond the evidence | "No flight that did not panic changed": runs go unpaired after a panic, and agreement omits a changed `SampleSeed.t`, which `sitting_reach` reads. | Pair flights by seed, compare `t`, or narrow the claim. | ratchet |
| ballistics-30 | P3 | `assets/ballistics/spall_cone.ron::cone_emitted_hp_per_joule` | base-truths: Retrospective calibration | The unit is set against a retired reference cone of 395 HP, a target with no remaining owner. | State the crew-station outcome it aims at as a balance decision, or replace it with the fragment-hit law it names. | ratchet |

## driving

| id | P | file::symbol | lens: class | finding, one line with the concrete case | fix, one line | owner |
|---|---|---|---|---|---|---|
| driving-18 | P3 | `src/track/block.rs::solve_limited` | error-handling: Late check | The search's `expect` needs the optimal face's pivots to clear the rank threshold in the loaded metric, but admission (`check_row_conditioning`) certifies only the unloaded one and no authored bound caps reaction slopes; no reaching input is known. | Bound reaction slopes in data and certify the loaded metric at admission, or prove the optimal face always resolves. | ratchet |

## simulation-step follow-up

The game's damage-model rows below concern game state only. MEASURED alternate sweep: 50 Hz,
seven substeps; shipping passes at 64 Hz, six substeps. Evidence: `.agents/scratch/codex-sim-step-report.md`.

| id | P | file::symbol | lens: class | finding | fix | owner |
|---|---|---|---|---|---|---|
| sim-step-07 | P3 | `src/net/view_clock/udp.rs::bounded_eighty_ten_udp_has_no_settled_holds` | testing/error-handling/base-truths | The alternate cursor delay is 0.0625 s outside the fixture's phase band. | Derive the discrete phase band from the varied step and arrival schedule. | ratchet |
| sim-step-08 | P3 | `src/net/view_clock/udp.rs::loaded_server_compute_distribution_has_no_settled_holds` | testing/error-handling/base-truths | The alternate run has one settled hold, 0.0078125 s. | Determine whether its schedule meets the owned coverage contract, then witness that contract. | ratchet |
| sim-step-09 | P3 | `src/net/view_clock/udp.rs::sixty_ms_udp_bursts_are_covered_after_the_window_settles` | testing/error-handling/base-truths | The alternate run has two settled holds, 0.015625 s total. | Derive burst coverage from the actual sampled schedule before changing acceptance. | ratchet |
| sim-step-12 | P3 | `src/ballistics/authored.rs::fire_cue_age` | testing/error-handling/base-truths | Result<Duration, String> erases decode, duration and horizon refusals. | Keep typed variants through the load boundary, formatting only at the visible refusal. | ratchet |

| sim-step-22 | P3 | `src/net/server_runner.rs` (admission-debt test near 460) | testing | A test bound moved with the step lane: `deepest + tick <= admitted` became `deepest < admitted`. | Restore the tighter admission bound with its whole-tick premise stated. | lane |
| sim-step-25 | P3 | `src/net/view_clock/udp.rs` (period near 39) | base-truths/testing | Fixture residue of the step lane: a 33-tick period written as 0.515625 s. | State the real duration (`harness` documents 0.52 s) when the module is next touched. | lane |
| sim-step-33 | P3 | the walk's relative-rest branch, `src/ballistics.rs::march_shell_step` (`flight.direction * flight.speed != moving.velocity`) | base-truths | A round at exact f32 rest against the material holding it is held for the tick and still meets other bodies; one moving 6.1e-5 m/s against it lodges in it (MEASURED at 32 Hz: a round sharing a carrier's 320 to 640 m/s differs from the carrier's sampled motion by one position ulp per tick, 2^-14 or 2^-13 m/s, `.agents/scratch/hz32-round-tests-2026-12-01.md`). The law is discontinuous at zero relative speed; `relative_rest_still_discovers_a_separate_plate_in_the_same_tick` witnesses the exact case in the carrier's rest frame only. | Decide what a round at rest within rounding of its carrier does (the near-rest law's limit in resisting material is to lodge), make the law continuous there, and witness it with a fixture that is not exact by construction. | lane |
| sim-step-36 | P3 | `src/spec.rs::RecoilSpec::stepped` (semi-implicit Euler per tick); `assets/tiger_1/tiger_1.tank.ron` recoil stop | base-truths: Compensation | The tick does a damper's job: one kick of the shipped main gun's data (fixture data: kick 14 m/s, stiffness 90, damping 14, ζ 0.74) peaks at 0.40 m at 32 Hz and 0.53 m at 64 Hz against the continuous spring's 0.66 m at 0.116 s (DERIVED, closed form and the stepped recurrence), past the 0.58 m stop. | Integrate the spring exactly over the tick (its closed form) or substep it, then decide from the result whether the stop or the spring's data is wrong. | ratchet |
