# What launches the blocks a ram frees from a wall (2026-12-10)

Subject: the game's environment destruction model, game state only. A measurement lane; nothing was
fixed or tuned. Base 8056a7132. The instrument (60dc321be: the wall-ram probe of 98aabaced, a foot
census, `SIM_STEP` from `WALL_RAM_SIM_HZ`) goes in the lane's last commit. The server drives the
seed tank (fixture) into house_0026 from the wall-ram spring lane's end-on and face-on poses, three
nudged starts each. Labels: MEASURED, DERIVED, READ. V is the hull's speed as the launch step
starts; e-speed is `√(2·KE/m)`; the delivery is the hull's impulse on the block times its step-mean
velocity (the pair ledger of `wall-ram-spring-2026-12-09.md`, on main). Tables and scripts are in
`wall-release-probe-2026-12-10/`.

## Answer

A pinch, not the overlap. The hull's contact gives the first block 4.2 to 11.6 times the momentum
it leaves with; the standing cells and the terrain take the rest. The block leaves at 1.30 to 1.69
times the elastic ceiling 2V, with 0.19 to 0.59 of the delivery (MEASURED; the eight first blocks
over 2V). At 128 Hz the overlap is a third to three fifths of the 32 Hz overlap, and the excess is
no smaller. That rate test is weaker than the premise assumed, because Avian's contact stiffness
follows the step (section 2). The sizes still point to a pinch: the overlap asks for 0.8 to 2.0 m/s
past the hull (DERIVED), but the blocks leave 7.5 to 12.0 m/s past it along its travel (MEASURED).
Below 4 m/s no first block passes 2V.

## 1. Speed: 0.5 m bake, 32 Hz, first block of each start (`table.txt`, `steps.txt`, `trace.txt`)

| drive (touch m/s) | V m/s | overlap at release m | e-speed / 2V | KE / delivery | J_hull / momentum | > 2V |
|---|---|---|---|---|---|---|
| hold 1.2 (1.08) | 0.14 to 1.07 | 0.012 to 0.058 | 0.05 to 0.49 | 0.00 to 0.04 | 16 to 600 | 0 of 6 |
| hold 2.2 (2.08) | 1.28 to 2.00 | 0.059 to 0.103 | 0.02 to 0.76 | 0.00 to 0.12 | 9 to 4207 | 0 of 6 |
| hold 4.2 (4.07) | 3.66 to 4.03 | 0.110 to 0.118 | 0.38 to 1.69 | 0.05 to 0.22 | 5 to 14 | 2 of 6 |
| full (6.48 to 6.51) | 6.25 to 6.51 | 0.110 to 0.112 | 0.39 to 1.46 | 0.06 to 0.55 | 2.6 to 8.3 | 2 of 6 |

All MEASURED; first block: the hull-pressed piece with the largest hull impulse at the first release.
- From 4 m/s up the overlap stops at 0.11 m; V times the step is 0.125 and 0.20 m (DERIVED).
- One 546 kg block (chunks 81, 82, 97) is first out of end-0 and end-1 at 1, 2 and 4 m/s. It is held
  at 0.02 to 0.07 × 2V at 1 and 2 m/s, and leaves at 1.65 and 1.69 × 2V at 4 m/s.
- The hull is set back in position, not speed: end-0 covers 0.118 and 0.016 m in its first steps on
  the wall, where its speed would cover 0.199 and 0.171 m (at 128 Hz 0.017 against 0.032 m). At
  1 m/s the two agree to 3 mm.
- Ledger: the hull's pair absorbs energy in 21 of 24 starts, up to 194 kJ, and makes +60 and +64 kJ
  in the two 4 m/s launches. Standing cells absorb up to 262 kJ. Step means are coarse (DERIVED).
- Every point on the first block starts cold (three traces). The hull presses it along its travel,
  0.07 to 0.11 m deep. Standing cells touch it at the 1 mm gap ahead, above and at the sides. The
  largest standing impulse, in all three, is a face ahead and below that pushes the block up and
  back and, by the ledger, makes 38 to 78 kJ.
- Second generation (`fastest.txt`): 118 kg blocks the hull never touched, pushed by first ones,
  reach 9.6 to 14.0 m/s at 4 and 6.5 m/s face-on; at 1 and 2 m/s nothing passes 3.05 m/s.

## 2. The step: end-on, full throttle, 0.5 m bake, six substeps (`table.txt`, `early.txt`, `breach.txt`)

| rate | touch m/s | overlap at release m | hull travel, spent step m | e-speed / 2V | KE / delivery | J_hull / momentum |
|---|---|---|---|---|---|---|
| 32 Hz | 6.48 to 6.49 | 0.111 to 0.112 | 0.118 | 0.57 to 1.46 | 0.22 to 0.55 | 2.6 to 5.9 |
| 64 Hz | 6.39 | 0.072 to 0.108 | 0.097 to 0.101 | 0.15 to 1.30 | 0.01 to 0.44 | 4.2 to 31 |
| 128 Hz | 6.27 to 6.28 | 0.036 to 0.068 | 0.049 | 1.47 to 1.67 | 0.42 to 0.59 | 4.7 to 5.3 |

All MEASURED, three starts a rate (each rate checked by the server's step line and the probe's dt).
A 2606 kg block leaves at 1.46 × 2V at 32 Hz (overlap 0.112 m) and 1.47 × 2V at 128 Hz (0.036 m),
the 546 kg one at 1.54 and 1.67 × 2V at 128 Hz. At 64 Hz two starts free other blocks first, both held.

The overlap's push follows the step (READ, DERIVED). `update_contact_softness` sets the contact
frequency to 1.5 / (2·dt) at six substeps. `SoftnessParameters::compute_coefficients` (damping ratio
10) turns that into a bias of 7.3, 14.5 and 29.0 per second at 32, 64 and 128 Hz between two moving
bodies. The release overlap so asks for 0.81 m/s past the hull at 32 Hz and 1.0 to 2.0 m/s at 128 Hz.
Overlap enters the normal solve only there (`ContactNormalPart::solve_impulse`, capped at
`max_overlap_solve_speed`, 4 m/s), and the relax pass solves without it.

| cells freed, from the touch | by 0.125 s | a step in it | a second in it (DERIVED) | by 1 s | F22 (READ): a second; by 1 s |
|---|---|---|---|---|---|
| 32 Hz | 28 to 80 | 7.0 to 20.0 | 224 to 640 | 52 to 109 | 176 to 256; 41 to 56 |
| 64 Hz | 44 to 49 | 5.5 to 6.1 | 352 to 392 | 65 to 92 | 224 to 400; 52 to 95 |
| 128 Hz | 88 to 107 | 5.5 to 6.7 | 704 to 856 | 111 to 122 | 660 to 910; 110 to 119 |

MEASURED. The hull touched in 32 of 32, 54 to 63 of 64 and 121 to 128 of 128 steps of the first
second. F22 (`hz32-impulse-2026-12-01.md`) is the hall wall at 5.43 m/s on the shipped bake, 3.5 to
8 cells a tick at every rate. Here 64 and 128 Hz free as many a step, and 32 Hz frees more. At
128 Hz 79 to 93 % of the first second's cells go by 0.125 s, so counts by 1 s say little of the rate.

## 3. The foot: every placed chunk with a corner under `HeightGrid::height_at` (`census.txt`, `foot.txt`)

| house_1 (74 placed) | chunks | reach under | straddle | held | not held: deepest corner, median / max m |
|---|---|---|---|---|---|
| 0.21 m (shipped) | 79698 | 15169 | 7649 | 11322 | 0.082 / 0.316 |
| 0.5 m | 14874 | 3646 | 3076 | 1944 | 0.197 / 0.715 |
| 0.8 m | 7400 | 2043 | 1957 | 629 | 0.387 / 1.006 |

- The rule, checked on every under-ground chunk of the three bakes: the soil holds a chunk exactly
  when its centroid is at or under the ground beneath it (`Site::covers`, once, in `Live::sited`),
  however deep it reaches. The two exceptions are pier chunks with the centroid on the ground to 10 µm.
- house_0026 has 51, 21 and 20 not-held foot chunks, reaching 0.229, 0.565 and 0.577 m down. Fir
  trees have 2920 straddling chunks, none held, every one on a ground joint.
- At release the terrain lifts foot pieces by up to 52, 84 and 110 m/s of Δv in the step (by bake),
  and their other contacts take most of it back. Unpressed pieces rise at a median of +0.01 to
  +0.18 m/s, at most +1.79 m/s, at ground overlaps up to 0.58 m: the vertical speed does not follow
  the overlap. Hull-pressed pieces at 0.8 m reach +4.03 m/s, lifted by the hull. All MEASURED.

## 4. Fact map (READ; under `src/` and `vendor/avian3d-0.8.0-overmatch/src/`)

Each tick runs Avian's step: the narrow phase once, then six `SubstepSchedule` runs in
`SolverSystems::Substep`. Then `FixedPostUpdate`, after `PhysicsSystems::Writeback`, runs `LawSet`
(`release`, `apply_deposits`, `LandingSet`, refit), `SplitSet` and Publish. Commands flush between.

| item | where | when |
|---|---|---|
| strength check | `bounded::bound_contacts` prices each dynamic body's pressed standing cells (`bounded::cell`) as blocks (`Standing::give_along`). `reaction_bound::deal` sets the points' `max_impulse` and `account` counts work. The fork's `NORMAL_LIMIT` (`limit`, `cap`) cuts a point to what its budget has left. A spent budget gives 0 for the rest of the step, taking back what its points held that substep. | after the narrow phase; `deal` before each warm start, `account` after each substep, `limit` in every normal solve |
| standing law | `apply_deposits` → `evaluate_owner` → `run_laws` → `Assessment::advance`: weights and shot or blast loads, never contacts | after the step, after `release` |
| release | `bounded::release`: `settle`; `cut` (boundary joints separate; `crumble::fragments`, `fracture::loose_groups`); `depart`; `launch` (no loads, so at rest); `spawn_prepared` | after the step; bodies exist from the next flush |
| freed body | `RigidBody::Dynamic` in place and awake, v = ω = 0, explicit mass (`NoAuto*`). Its pressed collider is rehomed as a `Sensor`, so `on_add_sensor` drops its pairs. A fresh hull (`freed_contact`) stands `LOOSE_GAP_M` (1 mm) back on joint faces. It starts cold: `contact_match::match_pair` finds no old manifold | its contacts start at the next narrow phase |
| soil | `Site::covers` in `Live::sited`. A buried chunk is no cell to the bound, is a fixed part in `fracture::parts`, and grounds `loose_groups`. A freed foot chunk the soil does not hold starts inside the terrain | once, at spawn |
| contact to structure | only the bound (`Bounds` work, `settle`, `Live::work`); moving groups read `ContactTransfers` in `debris::crumble` | in the step; settled after it |
| Avian 0.8 | Bodies join, leave or change type only between steps. Observers change the swap-indexed `SolverBodies` at flushes (`on_insert_rigid_body`, `Remove<RigidBody>`, `Disabled`, `RigidBodyDisabled`, `Sleeping`). `prepare_solver_bodies` and `update_narrow_phase` run once a step. Within a step Avian offers `SubstepSchedule` systems, the fork's `max_impulse` and `NORMAL_LIMIT`, compliant laws, `Dominance` and `CollisionHooks::modify_contacts`. A contact can stop answering mid-step; a body cannot appear, vanish or turn dynamic | body changes: between steps |

## Caveats

- 42 ram starts and 3 censuses; one cold-cache client timeout was re-run. The probe stops 5 s after
  the touch. The 32 Hz full-throttle starts match the wall-ram spring lane to the joule.
- `FREEZE_PIECE_BUDGET` stays 8 a tick at every rate (READ). The 5.6 mm gravity cast `LOOSE_GAP_M`
  relies on falls to about 1.4 and 0.35 mm at 64 and 128 Hz (DERIVED), unchecked before rest here.
- A per-step trace cannot show the pinch inside the step; that needs a trace per solve (each
  substep's warm start, biased pass, relax pass and limiter cut).
