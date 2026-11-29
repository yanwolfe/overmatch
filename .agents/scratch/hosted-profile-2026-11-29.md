# Hosted profile: where the server's tick goes while buildings collapse and rubble is driven over

2026-11-29. The subject is the video game's server and game state only: pieces of a collapsed
building as rigid bodies, the contacts between them, and the tick that steps them.

**Finding.** No single function owns the over-budget tick. Four waste candidates hold 31 to 39 % of
the server's CPU inside late ticks, and the largest is ours: every tick, the seam between a
standing construction and the bodies pressing on it prices every pressed block again from nothing
(13 to 22 % of CPU, 3.2 to 5.2 ms of the tick). The rest is honest physics, and it does not fit
either: inside a late tick one thread works alone for about 60 % of the time while the other core
idles, so the honest work alone runs 14 to 22 ms against a 15.6 ms budget.

Every number is labelled. MEASURED by sampling means a count of profile samples; MEASURED by the
recorder means the server's own tick rows; DERIVED names its inputs.

## What was run

- **Lane start.** The lane branch was fast-forwarded to the harness tip `f7ed2a17`, no cherry-pick.
- **Build.** `harness.py build --profiled`: the server under `--profile profiling` with
  `-C force-frame-pointers=yes` and line tables, `--no-default-features`, on the harness builder.
  The client is the ordinary release build.
- **Machines.** Server on a two-core `c7a.large`, two clients on a second `c7a.large`, region
  `ap-southeast-1`, one run at a time.
- **Recording.** `perf record -a -g -e cpu-clock -F 499` on the server machine for the whole
  observation, every CPU, idle included, so a sample count is a share of wall time. The machine
  type exposes no cycle counter, hence the clock event. Text comes from `perf script --no-inline`;
  inlined frames and source lines come from `llvm-symbolizer` over the sampled addresses.
- **Reading.** `scripts/aws/perf_read.py` places each sample inside or outside a tick by the
  recorder's clock, cuts its call chain at the innermost task or system boundary, and names the
  subsystem by source path. Its module doc states the rules.
- **Notes kept** (scrubbed, untracked): `target/profile/notes/{hall-2,hall-4}.collapse.txt` and
  `{rubble-2,rubble-3}.drive.txt`; raw text under `target/profile/runs/<run>/`.

### Runs

| run | workload | gate | ticks | mean tick ms | late % | awake mean | µs per awake body |
|---|---|---|---:|---:|---:|---:|---:|
| village-perf-1 | village-drive (baseline) | valid | 3840 | 1.26 | 0.0 | 0 | n/a |
| hall-1 | house-and-hall | valid | 3043 | 12.83 | 46.3 | 193 | 59.8 |
| hall-2 | house-and-hall | valid | 3368 | 9.18 | 29.8 | 134 | 59.1 |
| hall-3 | house-and-hall | invalid: the server machine booted twice without a network | | | | | |
| hall-4 | house-and-hall | valid | 3213 | 9.31 | 24.9 | 137 | 58.6 |
| rubble-1 | junction-and-house-rubble | valid | 2086 | 21.10 | 72.5 | 355 | 55.8 |
| rubble-2 | junction-and-house-rubble | valid | 1950 | 22.53 | 70.6 | 395 | 53.8 |
| rubble-3 | junction-and-house-rubble | valid | 2114 | 20.65 | 72.0 | 356 | 54.5 |

All MEASURED by the recorder; µs per awake body is DERIVED, (mean tick − 1.27 ms baseline) over
mean awake bodies. hall-1 and rubble-1 are gate-valid, but their symbol text was made with a wrong
address shift, so they carry function names without inlined frames or lines. The tables below read
the two later runs of each workload, A and B: hall-2 and hall-4, rubble-2 and rubble-3.

### What the profile costs

| | unprofiled release | profiled build, recording |
|---|---:|---:|
| baseline mean tick, village-drive | 1.26 to 1.28 ms (four runs) | 1.26 ms |
| rubble driving, mean tick | 21.08 and 23.14 ms | 21.10, 22.53, 20.65 ms |
| rubble driving, µs per awake body | 52 to 56 | 53.8 to 55.8 |
| collapse, µs per awake body | 52 to 56 | 58.6 to 59.8 |

MEASURED by the recorder. The baseline and rubble driving sit inside the unprofiled spread. The
collapse reads 3 to 4 µs per awake body higher (about 6 %); with three runs a side that is at the
edge of run-to-run spread, so 6 % is the bound on the profile's cost there.

### Windows

- **Collapse**: the late ticks between 16 and 44 s of house-and-hall. A: 1002 ticks, mean 21.57 ms,
  305 awake bodies. B: 801 ticks, mean 26.57 ms, 380 awake bodies.
- **Rubble driving**: every late tick of junction-and-house-rubble. A: 1514 ticks, mean 31.67 ms,
  567 awake bodies. B: 1694 ticks, mean 28.06 ms, 503 awake bodies.

Columns: **share %** is the subsystem's share of the server's on-CPU samples inside those ticks
(MEASURED by sampling). **CPU ms** is that count times the sampling period per tick (DERIVED); two
threads busy for a millisecond are two CPU ms. **Wall ms** splits each instant between the threads
working at it (DERIVED): what the tick would lose if the subsystem cost nothing and nothing else
moved. **Alone ms** is the part taken while no other server thread worked. A dash is a row below
that run's listed rows, not a zero.

The recorder's own timers agree with the wall column where both exist. Over 8 to 55 s of rubble-2
the seam's `bound_us` reads 4.30 ms (MEASURED by the recorder) against 4.04 (DERIVED), and Avian's
narrow phase timer 5.90 ms against 6.31 for the four narrow phase rows.

## Collapse (house plus hall wall)

The server's CPU inside the ticks read: 27.65 (A) and 35.44 (B) CPU ms per tick, 1.28 and 1.33
CPUs busy.

### By subsystem

| share % A | share % B | wall ms A | wall ms B | alone ms A | alone ms B | |
|---:|---:|---:|---:|---:|---:|---|
| 19.12 | 22.42 | 3.67 | 5.16 | 2.06 | 2.38 | seam: breakage bounded, with the fracture bound it prices by |
| 9.03 | 8.75 | 1.57 | 1.84 | 0.64 | 0.59 | narrow phase: GJK/EPA, with the support points they ask for |
| 8.76 | 8.94 | 1.74 | 2.18 | 1.06 | 1.19 | narrow phase: manifold dispatch, matching and contact update |
| 7.04 | 5.49 | 1.19 | 1.10 | 1.11 | 1.01 | wait: park and wake (executor futex calls, the scheduler switching threads) |
| 6.28 | 5.97 | 1.50 | 1.74 | 1.27 | 1.37 | solver: relax contacts (no bias) |
| 5.82 | 6.24 | 1.43 | 1.97 | 1.25 | 1.72 | construction, other: breakage, structure solve, refit, ledger |
| 4.95 | 5.54 | 0.99 | 1.39 | 0.61 | 0.82 | debris freeze |
| 3.70 | 3.59 | 0.64 | 0.78 | 0.26 | 0.28 | narrow phase: feature clipping and feature search |
| 3.52 | 3.47 | 0.85 | 1.04 | 0.72 | 0.85 | solver: solve contacts (with bias) |
| 3.66 | 2.49 | 0.83 | 0.71 | 0.65 | 0.53 | ECS: task pool (spawn, queue, steal, wake) |
| 3.20 | 2.88 | 0.71 | 0.79 | 0.53 | 0.57 | belts: contact transfer and track |
| 2.68 | 2.67 | 0.63 | 0.76 | 0.53 | 0.57 | debris judging: crumble |
| 2.52 | 2.14 | 0.68 | 0.70 | 0.66 | 0.64 | seam: reaction bound (src/avian_ext/reaction_bound.rs) |
| 1.92 | 2.11 | 0.49 | 0.68 | 0.44 | 0.62 | surface motion (src/avian_ext/surface_motion.rs) |
| 2.01 | 1.76 | 0.50 | 0.53 | 0.44 | 0.43 | instrument: tick recorder, stats line, censuses, stage brackets |
| 1.90 | 1.69 | 0.48 | 0.52 | 0.43 | 0.43 | solver: warm start |
| 1.79 | 1.79 | 0.31 | 0.42 | 0.13 | 0.20 | solver: prepare contact constraints |
| 1.78 | 1.77 | 0.43 | 0.54 | 0.37 | 0.46 | broad phase and collider tree |
| 1.87 | 1.46 | 0.41 | 0.39 | 0.31 | 0.27 | physics, other avian and parry |
| 1.23 | 1.93 | 0.30 | 0.64 | 0.26 | 0.60 | ECS: schedule, executor and system dispatch |
| 1.30 | 0.99 | 0.30 | 0.26 | 0.29 | 0.25 | wait: a lock (mutex spin, or a futex call under a lock) |
| 0.90 | 0.75 | 0.16 | 0.16 | 0.08 | 0.06 | narrow phase: heightfield and composite shapes |
| 0.81 | 0.82 | 0.19 | 0.27 | 0.15 | 0.25 | contact reduction (src/avian_ext/contact_reduction.rs) |
| 0.77 | 0.59 | 0.20 | 0.20 | 0.19 | 0.19 | game, other (src/) |
| 0.64 | 0.69 | 0.15 | 0.22 | 0.12 | 0.19 | ECS: queries, change detection, the rest of bevy |
| 0.57 | 0.36 | 0.15 | 0.13 | 0.15 | 0.12 | avian_ext, other |
| 0.42 | 0.47 | 0.07 | 0.09 | 0.03 | 0.01 | contact match (src/avian_ext/contact_match.rs) |
| 0.48 | 0.27 | 0.13 | 0.10 | 0.13 | 0.10 | islands and sleep |
| 0.38 | 0.37 | 0.10 | 0.13 | 0.09 | 0.12 | solver: integrate velocities and positions |
| 0.01 | 0.66 | 0.00 | 0.17 | 0.00 | 0.11 | standard library and C library, no owner in the chain |
| 0.29 | 0.27 | 0.07 | 0.09 | 0.06 | 0.08 | solver: bodies in and out, joints, the rest of the solver |
| 0.28 | 0.25 | 0.08 | 0.09 | 0.08 | 0.09 | solver: store impulses |
| 0.17 | 0.10 | 0.04 | 0.03 | 0.04 | 0.03 | ECS: command application, spawn and despawn, archetype moves, observers |
| – | 0.20 | – | 0.05 | – | 0.03 | kernel, no owner in the chain |
| 0.08 | 0.05 | 0.02 | 0.02 | 0.02 | 0.01 | solver: restitution |
| 0.04 | 0.07 | 0.01 | 0.02 | 0.00 | 0.02 | compliance (src/avian_ext/compliance.rs) |
| 0.06 | 0.01 | 0.01 | 0.00 | 0.01 | 0.00 | replication and serialization |

Grouped (share %, A / B): narrow phase 22.4 / 22.0; substep solve 14.5 / 13.9 (prepare 1.8 / 1.8,
warm start 1.9 / 1.7, solve 3.5 / 3.5, relax 6.3 / 6.0, integrate 0.4 / 0.4, restitution 0.1 /
0.1, store and the rest 0.6 / 0.5); the seam 21.6 / 24.6 (breakage bounded with the fracture bound
19.1 / 22.4, reaction bound 2.5 / 2.1; the fracture bound shows no caller outside breakage
bounded); contact reduction, match and compliance 1.3 / 1.4; debris judging 2.7 / 2.7; freeze 5.0 /
5.5; broad phase and tree 1.8 / 1.8; waiting and the task pool 12.0 / 9.0; schedule and ECS 2.0 /
2.7; replication 0.1 / 0.0 inside ticks (it runs between them: 2.0 / 2.0 outside).

### Self time by function, top 40

| share % A | share % B | CPU ms A | CPU ms B | |
|---:|---:|---:|---:|---|
| 7.91 | 9.64 | 2.19 | 3.42 | `Standing::boundary` (src/construction/fracture/bound.rs) |
| 7.55 | 8.15 | 2.09 | 2.89 | `Standing::plug` (src/construction/fracture/bound.rs) |
| 6.03 | 5.71 | 1.67 | 2.02 | `dynamics::solver::plugin::solve_contacts_internal::<false>` (avian3d fork: dynamics/solver/plugin.rs) |
| 3.81 | 2.80 | 1.05 | 0.99 | `finish_task_switch.isra.0` (kernel) |
| 3.24 | 3.14 | 0.90 | 1.11 | `dynamics::solver::plugin::solve_contacts_internal::<true>` (avian3d fork: dynamics/solver/plugin.rs) |
| 3.07 | 3.26 | 0.85 | 1.16 | `NarrowPhase::update_contacts` (avian fork, `collision/narrow_phase/system_param.rs`) |
| 2.71 | 2.54 | 0.75 | 0.90 | `PolygonalFeature::contacts::<(), ()>` (parry3d fork: shape/polygonal_feature3d.rs) |
| 2.23 | 2.69 | 0.62 | 0.95 | task body over `&[Entity]`: the freeze reach query (`src/debris/freeze.rs`), its tree walk inlined |
| 2.30 | 2.38 | 0.64 | 0.84 | `ColliderTree::aabb_traverse` for a `SpatialQuery` box query (avian fork) |
| 2.28 | 2.28 | 0.63 | 0.81 | `DefaultQueryDispatcher::contact_manifold_convex_convex`, the pair's manifold routine inlined (parry fork) |
| 2.32 | 1.76 | 0.64 | 0.62 | `_raw_spin_unlock_irqrestore` (kernel) |
| 1.71 | 2.01 | 0.47 | 0.71 | `FactorPattern::refactor` (src/construction/fracture/parts.rs) |
| 2.04 | 1.39 | 0.56 | 0.49 | system body: the reaction bound (`src/avian_ext/reaction_bound.rs`), inlined |
| 1.68 | 1.47 | 0.46 | 0.52 | `syscall` (libc.so.6) |
| 1.45 | 1.49 | 0.40 | 0.53 | `ConvexPolyhedron as SupportMap::local_support_point` (parry3d fork: shape/convex_polyhedron.rs) |
| 1.48 | 1.32 | 0.41 | 0.47 | `_int_malloc` (libc.so.6) |
| 1.34 | 1.45 | 0.37 | 0.51 | `ConvexPolyhedron as SupportMap::support_point` (parry3d fork: shape/support_map.rs) |
| 1.45 | 1.24 | 0.40 | 0.44 | `ContactConstraint::warm_start` (avian3d fork: dynamics/solver/contact/mod.rs) |
| 1.15 | 1.31 | 0.32 | 0.46 | `debris::crumble::fragments` (src/debris/crumble.rs) |
| 1.20 | 1.09 | 0.33 | 0.39 | `VoronoiSimplex::project_origin_and_reduce` (parry3d fork: query/gjk/voronoi_simplex3.rs) |
| 0.97 | 1.04 | 0.27 | 0.37 | `bounding_volume::aabb_utils::point_cloud_aabb_ref::<&[glam::f32::vec3::Vec3]>` (parry3d fork: bounding_volume/aabb_utils.rs) |
| 0.80 | 1.00 | 0.22 | 0.35 | `construction::breakage::bounded::bound_contacts` (src/construction/breakage/bounded.rs) |
| 0.82 | 0.95 | 0.23 | 0.34 | `dynamics::solver::plugin::prepare_contact_constraints::{closure#1}` (avian3d fork: dynamics/solver/plugin.rs) |
| 0.82 | 0.90 | 0.23 | 0.32 | `avian_ext::surface_motion::disk_minimum` (src/avian_ext/surface_motion.rs) |
| 0.73 | 0.73 | 0.20 | 0.26 | `Query<RigidBodyQuery>::get` from the narrow phase (bevy_ecs) |
| 0.67 | 0.78 | 0.18 | 0.28 | `ConvexPolyhedron as PolygonalFeatureMap::local_support_feature` (parry3d fork: shape/convex_polyhedron.rs) |
| 0.72 | 0.68 | 0.20 | 0.24 | `ContactCensus::tick` (src/net/contact_census.rs) |
| 0.76 | 0.58 | 0.21 | 0.20 | `do_syscall_64` (kernel) |
| 0.64 | 0.68 | 0.18 | 0.24 | `_int_free_merge_chunk` (libc.so.6) |
| 0.72 | 0.60 | 0.20 | 0.21 | `malloc` (libc.so.6) |
| 0.63 | 0.62 | 0.17 | 0.22 | task body over belt contact transfers (`src/contact_transfer.rs`), inlined |
| 0.58 | 0.67 | 0.16 | 0.24 | `Standing::ways` (src/construction/fracture/bound.rs) |
| 0.62 | 0.57 | 0.17 | 0.20 | `construction::breakage::apply_deposits` (src/construction/breakage.rs) |
| 0.59 | 0.58 | 0.16 | 0.20 | `Triangle as PointQueryWithLocation::project_local_point_and_get_location` (parry3d fork: query/point/point_triangle.rs) |
| 0.60 | 0.56 | 0.17 | 0.20 | `unlink_chunk.isra.0` (libc.so.6) |
| 0.56 | 0.58 | 0.15 | 0.20 | `__memmove_avx512_unaligned_erms` (libc.so.6) |
| 0.51 | 0.62 | 0.14 | 0.22 | `cfree@GLIBC_2.2.5` (libc.so.6) |
| – | 0.88 | – | 0.31 | `run_without_applying_deferred` (bevy_ecs executor shim, a system body inlined) |
| 0.72 | – | 0.20 | – | a `par_iter` task over `(Entity, Ref<Transform>, ..)`, its body inlined |
| 0.68 | – | 0.19 | – | `<std::sys::sync::mutex::futex::Mutex>::lock_contended` (library/std/src/sys/sync/mutex/futex.rs) |

### Allocator and byte copies

Allocator self time is 5.08 % (A) and 5.34 % (B) of the CPU; byte copy, fill and compare 1.21 %
and 1.16 %.

| share % A | share % B | CPU ms A | CPU ms B | |
|---:|---:|---:|---:|---|
| 1.16 | 1.53 | 0.32 | 0.54 | `seam: breakage bounded, with the fracture bound it prices by` |
| 0.75 | 0.70 | 0.21 | 0.25 | `construction, other: breakage, structure solve, refit, ledger` |
| 0.64 | 0.56 | 0.18 | 0.20 | `belts: contact transfer and track` |
| 0.46 | 0.59 | 0.13 | 0.21 | `narrow phase: manifold dispatch, matching and contact update` |
| 0.37 | 0.43 | 0.10 | 0.15 | `debris judging: crumble` |
| 0.41 | 0.30 | 0.11 | 0.11 | `solver: prepare contact constraints` |
| 0.24 | 0.17 | 0.07 | 0.06 | `narrow phase: GJK/EPA, with the support points they ask for` |
| 0.20 | 0.21 | 0.06 | 0.07 | `ECS: schedule, executor and system dispatch` |

| share % A | share % B | CPU ms A | CPU ms B | |
|---:|---:|---:|---:|---|
| 0.29 | 0.49 | 0.08 | 0.17 | `Standing::plug` (src/construction/fracture/bound.rs:227) |
| 0.23 | 0.23 | 0.06 | 0.08 | `debris::crumble::crumble_landings` (src/debris/crumble.rs:468) |
| 0.21 | 0.19 | 0.06 | 0.07 | `prepare_contact_constraints` (avian3d fork: dynamics/solver/plugin.rs:677) |
| 0.22 | 0.18 | 0.06 | 0.06 | `shed` (src/construction/fracture/bound.rs:322) |
| 0.17 | 0.13 | 0.05 | 0.05 | `{closure#1}<avian3d::collision::contact_types::ContactPair, avian3d::collision::narrow_pha…` (avian3d fork: utils.rs:161) |
| 0.17 | 0.12 | 0.05 | 0.04 | `prepare` (src/construction/fracture/parts.rs:590) |
| 0.17 | 0.10 | 0.05 | 0.04 | `generate` (avian3d fork: dynamics/solver/contact/mod.rs:192) |
| 0.14 | 0.13 | 0.04 | 0.05 | `run_without_applying_deferred` (bevy_ecs executor shim, a system body inlined) |
| 0.11 | 0.16 | 0.03 | 0.06 | `Standing::plug` (src/construction/fracture/bound.rs:220) |
| 0.14 | 0.13 | 0.04 | 0.05 | `prepare_constraint` (src/contact_transfer.rs:352) |

| share % A | share % B | CPU ms A | CPU ms B | |
|---:|---:|---:|---:|---|
| 0.24 | 0.30 | 0.07 | 0.10 | `narrow phase: manifold dispatch, matching and contact update` |
| 0.26 | 0.17 | 0.07 | 0.06 | `debris judging: crumble` |
| 0.16 | 0.15 | 0.04 | 0.05 | `construction, other: breakage, structure solve, refit, ledger` |
| 0.14 | 0.13 | 0.04 | 0.04 | `ECS: schedule, executor and system dispatch` |

## Rubble driving (junction plus house)

The server's CPU inside the ticks read: 43.60 (A) and 38.03 (B) CPU ms per tick, 1.38 and 1.36
CPUs busy.

### By subsystem

| share % A | share % B | wall ms A | wall ms B | alone ms A | alone ms B | |
|---:|---:|---:|---:|---:|---:|---|
| 15.11 | 12.76 | 4.19 | 3.17 | 1.79 | 1.49 | seam: breakage bounded, with the fracture bound it prices by |
| 10.61 | 10.75 | 2.66 | 2.39 | 0.69 | 0.69 | narrow phase: GJK/EPA, with the support points they ask for |
| 10.16 | 9.75 | 2.98 | 2.59 | 1.52 | 1.47 | narrow phase: manifold dispatch, matching and contact update |
| 6.75 | 7.38 | 2.35 | 2.10 | 1.76 | 1.39 | solver: relax contacts (no bias) |
| 5.03 | 6.80 | 1.42 | 1.74 | 0.65 | 0.89 | debris freeze |
| 5.48 | 5.63 | 1.18 | 1.05 | 1.06 | 0.95 | wait: park and wake (executor futex calls, the scheduler switching threads) |
| 4.36 | 4.10 | 1.82 | 1.41 | 1.74 | 1.27 | surface motion (src/avian_ext/surface_motion.rs) |
| 3.92 | 4.18 | 1.48 | 1.36 | 1.24 | 1.14 | construction, other: breakage, structure solve, refit, ledger |
| 3.65 | 4.21 | 0.92 | 0.94 | 0.25 | 0.28 | narrow phase: feature clipping and feature search |
| 3.55 | 4.01 | 1.31 | 1.24 | 1.08 | 0.96 | solver: solve contacts (with bias) |
| 4.47 | 3.03 | 1.42 | 0.90 | 0.89 | 0.65 | ECS: task pool (spawn, queue, steal, wake) |
| 3.23 | 3.94 | 1.09 | 1.17 | 0.77 | 0.84 | debris judging: crumble |
| 2.51 | 3.63 | 0.86 | 1.07 | 0.62 | 0.75 | belts: contact transfer and track |
| 2.71 | 1.54 | 0.94 | 0.53 | 0.70 | 0.48 | broad phase and collider tree |
| 1.99 | 2.20 | 0.70 | 0.69 | 0.54 | 0.55 | solver: warm start |
| 2.05 | 2.12 | 0.75 | 0.69 | 0.61 | 0.56 | instrument: tick recorder, stats line, censuses, stage brackets |
| 2.13 | 2.01 | 0.90 | 0.70 | 0.87 | 0.64 | seam: reaction bound (src/avian_ext/reaction_bound.rs) |
| 2.08 | 2.05 | 0.58 | 0.52 | 0.25 | 0.26 | solver: prepare contact constraints |
| 1.66 | 1.63 | 0.51 | 0.45 | 0.30 | 0.27 | physics, other avian and parry |
| 1.48 | 1.44 | 0.38 | 0.32 | 0.10 | 0.09 | narrow phase: heightfield and composite shapes |
| 1.20 | 0.91 | 0.47 | 0.30 | 0.41 | 0.26 | ECS: schedule, executor and system dispatch |
| 0.71 | 0.87 | 0.22 | 0.23 | 0.20 | 0.22 | wait: a lock (mutex spin, or a futex call under a lock) |
| 0.68 | 0.66 | 0.30 | 0.25 | 0.29 | 0.24 | islands and sleep |
| 0.65 | 0.67 | 0.16 | 0.15 | 0.04 | 0.04 | contact match (src/avian_ext/contact_match.rs) |
| 0.66 | 0.62 | 0.24 | 0.20 | 0.20 | 0.16 | ECS: queries, change detection, the rest of bevy |
| 0.56 | 0.69 | 0.24 | 0.24 | 0.23 | 0.22 | game, other (src/) |
| 0.65 | 0.46 | 0.28 | 0.17 | 0.27 | 0.16 | avian_ext, other |
| 0.51 | 0.53 | 0.20 | 0.17 | 0.18 | 0.14 | contact reduction (src/avian_ext/contact_reduction.rs) |
| 0.46 | 0.49 | 0.19 | 0.17 | 0.18 | 0.16 | solver: integrate velocities and positions |
| 0.29 | 0.26 | 0.11 | 0.08 | 0.09 | 0.07 | ECS: command application, spawn and despawn, archetype moves, observers |
| 0.25 | 0.26 | 0.11 | 0.10 | 0.11 | 0.10 | solver: store impulses |
| 0.22 | 0.27 | 0.09 | 0.09 | 0.09 | 0.08 | solver: bodies in and out, joints, the rest of the solver |
| 0.13 | 0.02 | 0.04 | 0.01 | 0.03 | 0.01 | replication and serialization |
| 0.05 | 0.05 | 0.02 | 0.02 | 0.01 | 0.02 | solver: restitution |
| 0.04 | 0.06 | 0.01 | 0.01 | 0.01 | 0.01 | compliance (src/avian_ext/compliance.rs) |
| 0.01 | – | 0.00 | – | 0.00 | – | standard library and C library, no owner in the chain |
| 0.00 | 0.00 | 0.00 | 0.00 | 0.00 | 0.00 | solver: solve or relax, the pass not named in the chain |

Grouped (share %, A / B): narrow phase 25.9 / 26.2; substep solve 15.4 / 16.7 (prepare 2.1 / 2.1,
warm start 2.0 / 2.2, solve 3.6 / 4.0, relax 6.8 / 7.4, integrate 0.5 / 0.5, restitution 0.1 /
0.1, store and the rest 0.5 / 0.5); the seam 17.2 / 14.8 (breakage bounded 15.1 / 12.8, reaction
bound 2.1 / 2.0); surface motion 4.4 / 4.1; contact reduction, match and compliance 1.2 / 1.3;
debris judging 3.2 / 3.9; freeze 5.0 / 6.8; broad phase and tree 2.7 / 1.5; waiting and the task
pool 10.7 / 9.5; schedule and ECS 2.2 / 1.8; replication 0.1 / 0.0 inside ticks (1.7 / 1.9
outside).

### Self time by function, top 40

| share % A | share % B | CPU ms A | CPU ms B | |
|---:|---:|---:|---:|---|
| 6.45 | 6.98 | 2.81 | 2.65 | `dynamics::solver::plugin::solve_contacts_internal::<false>` (avian3d fork: dynamics/solver/plugin.rs) |
| 5.92 | 4.72 | 2.58 | 1.79 | `Standing::plug` (src/construction/fracture/bound.rs) |
| 5.77 | 4.83 | 2.52 | 1.84 | `Standing::boundary` (src/construction/fracture/bound.rs) |
| 3.43 | 3.61 | 1.50 | 1.37 | `dynamics::solver::plugin::solve_contacts_internal::<true>` (avian3d fork: dynamics/solver/plugin.rs) |
| 3.57 | 3.46 | 1.56 | 1.32 | `NarrowPhase::update_contacts` (avian fork, `collision/narrow_phase/system_param.rs`) |
| 3.29 | 3.69 | 1.44 | 1.40 | task body over `&[Entity]`: the freeze reach query (`src/debris/freeze.rs`), its tree walk inlined |
| 3.30 | 2.54 | 1.44 | 0.96 | `DefaultQueryDispatcher::contact_manifold_convex_convex`, the pair's manifold routine inlined (parry fork) |
| 2.84 | 2.94 | 1.24 | 1.12 | `PolygonalFeature::contacts::<(), ()>` (parry3d fork: shape/polygonal_feature3d.rs) |
| 2.60 | 2.69 | 1.13 | 1.02 | `finish_task_switch.isra.0` (kernel) |
| 2.50 | 2.62 | 1.09 | 0.99 | `ColliderTree::aabb_traverse` for a `SpatialQuery` box query (avian fork) |
| 2.34 | 2.06 | 1.02 | 0.78 | `avian_ext::surface_motion::disk_minimum` (src/avian_ext/surface_motion.rs) |
| 2.01 | 2.07 | 0.88 | 0.79 | `_raw_spin_unlock_irqrestore` (kernel) |
| 1.69 | 2.07 | 0.74 | 0.79 | `debris::crumble::fragments` (src/debris/crumble.rs) |
| 1.92 | 1.80 | 0.83 | 0.68 | `ConvexPolyhedron as SupportMap::local_support_point` (parry3d fork: shape/convex_polyhedron.rs) |
| 1.69 | 1.63 | 0.74 | 0.62 | `ConvexPolyhedron as SupportMap::support_point` (parry3d fork: shape/support_map.rs) |
| 1.65 | 1.59 | 0.72 | 0.61 | system body: the reaction bound (`src/avian_ext/reaction_bound.rs`), inlined |
| 1.65 | 1.58 | 0.72 | 0.60 | `ContactConstraint::warm_start` (avian3d fork: dynamics/solver/contact/mod.rs) |
| 1.29 | 1.38 | 0.56 | 0.52 | `_int_malloc` (libc.so.6) |
| 1.22 | 1.28 | 0.53 | 0.49 | `bounding_volume::aabb_utils::point_cloud_aabb_ref::<&[glam::f32::vec3::Vec3]>` (parry3d fork: bounding_volume/aabb_utils.rs) |
| 1.21 | 1.24 | 0.53 | 0.47 | `VoronoiSimplex::project_origin_and_reduce` (parry3d fork: query/gjk/voronoi_simplex3.rs) |
| 1.15 | 1.28 | 0.50 | 0.49 | `syscall` (libc.so.6) |
| 0.93 | 0.83 | 0.41 | 0.32 | `Triangle as PointQueryWithLocation::project_local_point_and_get_location` (parry3d fork: query/point/point_triangle.rs) |
| 0.90 | 0.83 | 0.39 | 0.32 | `construction::breakage::bounded::bound_contacts` (src/construction/breakage/bounded.rs) |
| 0.65 | 1.03 | 0.28 | 0.39 | `dynamics::solver::plugin::prepare_contact_constraints::{closure#1}` (avian3d fork: dynamics/solver/plugin.rs) |
| 0.80 | 0.81 | 0.35 | 0.31 | `Query<RigidBodyQuery>::get` from the narrow phase (bevy_ecs) |
| 0.70 | 0.83 | 0.30 | 0.32 | task body over belt contact transfers (`src/contact_transfer.rs`), inlined |
| 0.78 | 0.70 | 0.34 | 0.27 | `ContactCensus::tick` (src/net/contact_census.rs) |
| 0.71 | 0.68 | 0.31 | 0.26 | `_int_free_merge_chunk` (libc.so.6) |
| 0.60 | 0.71 | 0.26 | 0.27 | `__memmove_avx512_unaligned_erms` (libc.so.6) |
| 0.57 | 0.64 | 0.25 | 0.24 | `construction::breakage::apply_deposits` (src/construction/breakage.rs) |
| 0.61 | 0.59 | 0.27 | 0.23 | `cfree@GLIBC_2.2.5` (libc.so.6) |
| 0.58 | 0.61 | 0.25 | 0.23 | `malloc` (libc.so.6) |
| 0.52 | 0.64 | 0.23 | 0.24 | `debris::crumble::crumble_landings` (src/debris/crumble.rs) |
| 0.58 | 0.57 | 0.25 | 0.21 | `Triangle as SupportMap::support_point` (parry3d fork: shape/support_map.rs) |
| 0.55 | 0.58 | 0.24 | 0.22 | `do_syscall_64` (kernel) |
| 0.54 | 0.57 | 0.24 | 0.21 | `ConvexPolyhedron as SupportMap::support_point` (parry3d fork: utils/point_cloud_support_point.rs) |
| 0.52 | 0.56 | 0.23 | 0.21 | `__memmove_avx512_unaligned` (libc.so.6) |
| 1.02 | – | 0.45 | – | task body over `&[Entity]`: the freeze reach query (`src/debris/freeze.rs`), its tree walk inlined |
| – | 0.84 | – | 0.32 | `ConvexPolyhedron as PolygonalFeatureMap::local_support_feature` (parry3d fork: shape/convex_polyhedron.rs) |
| – | 0.62 | – | 0.24 | `FactorPattern::refactor` (src/construction/fracture/parts.rs) |

### Allocator and byte copies

Allocator self time is 4.82 % (A) and 5.11 % (B) of the CPU; byte copy, fill and compare 1.28 %
and 1.53 %.

| share % A | share % B | CPU ms A | CPU ms B | |
|---:|---:|---:|---:|---|
| 1.08 | 1.08 | 0.47 | 0.41 | `seam: breakage bounded, with the fracture bound it prices by` |
| 0.55 | 0.64 | 0.24 | 0.24 | `narrow phase: manifold dispatch, matching and contact update` |
| 0.55 | 0.63 | 0.24 | 0.24 | `belts: contact transfer and track` |
| 0.45 | 0.49 | 0.20 | 0.19 | `debris judging: crumble` |
| 0.45 | 0.47 | 0.20 | 0.18 | `construction, other: breakage, structure solve, refit, ledger` |
| 0.41 | 0.40 | 0.18 | 0.15 | `solver: prepare contact constraints` |
| 0.25 | 0.25 | 0.11 | 0.09 | `narrow phase: GJK/EPA, with the support points they ask for` |
| 0.22 | 0.16 | 0.10 | 0.06 | `ECS: task pool (spawn, queue, steal, wake)` |

| share % A | share % B | CPU ms A | CPU ms B | |
|---:|---:|---:|---:|---|
| 0.26 | 0.27 | 0.11 | 0.10 | `debris::crumble::crumble_landings` (src/debris/crumble.rs:468) |
| 0.24 | 0.26 | 0.11 | 0.10 | `Standing::plug` (src/construction/fracture/bound.rs:227) |
| 0.23 | 0.20 | 0.10 | 0.08 | `prepare_contact_constraints` (avian3d fork: dynamics/solver/plugin.rs:677) |
| 0.19 | 0.18 | 0.08 | 0.07 | `shed` (src/construction/fracture/bound.rs:322) |
| 0.16 | 0.20 | 0.07 | 0.07 | `prepare_constraint` (src/contact_transfer.rs:352) |
| 0.16 | 0.18 | 0.07 | 0.07 | `generate` (avian3d fork: dynamics/solver/contact/mod.rs:192) |
| 0.15 | 0.18 | 0.07 | 0.07 | `{closure#1}<avian3d::collision::contact_types::ContactPair, avian3d::collision::narrow_pha…` (avian3d fork: utils.rs:161) |
| 0.15 | 0.17 | 0.06 | 0.06 | `contact_support_map_support_map_with_params<dyn parry3d::shape::polygonal_feature_map::Pol…` (parry3d fork: query/contact/contact_support_map_support_map.rs:67) |
| 0.15 | 0.13 | 0.06 | 0.05 | `keep` (src/contact_transfer.rs:453) |
| 0.13 | 0.14 | 0.06 | 0.05 | `run_without_applying_deferred` (bevy_ecs executor shim, a system body inlined) |

| share % A | share % B | CPU ms A | CPU ms B | |
|---:|---:|---:|---:|---|
| 0.36 | 0.39 | 0.16 | 0.15 | `narrow phase: manifold dispatch, matching and contact update` |
| 0.23 | 0.29 | 0.10 | 0.11 | `debris judging: crumble` |
| 0.20 | 0.20 | 0.09 | 0.07 | `ECS: schedule, executor and system dispatch` |
| 0.08 | 0.11 | 0.03 | 0.04 | `construction, other: breakage, structure solve, refit, ledger` |

## Threads: what the second core does

The server runs three threads that matter on two cores: the main thread and two compute workers.

| | collapse A | collapse B | rubble A | rubble B |
|---|---:|---:|---:|---:|
| CPUs busy inside late ticks (DERIVED: CPU ms over tick ms) | 1.28 | 1.33 | 1.38 | 1.36 |
| instants with no server thread working, % | 9.4 | 7.7 | 6.3 | 7.4 |
| instants with one working, % | 63.8 | 60.0 | 58.4 | 58.3 |
| instants with two working, % | 26.9 | 32.4 | 35.3 | 34.2 |
| main alone / a worker alone / main and a worker / two workers, % | 34.0 / 29.7 / 23.2 / 3.7 | 32.2 / 27.8 / 26.6 / 5.7 | 34.5 / 23.9 / 28.6 / 6.7 | 33.6 / 24.7 / 28.7 / 5.5 |

Instants are MEASURED by sampling, each sample paired with the other CPU's nearest; "working"
excludes parking, waking and waiting on a lock.

Over the whole recording (MEASURED by the kernel's per-thread counters, read before and after):

| run | thread | on a CPU, % | runnable, waiting for a CPU, % | leaves the CPU by its own wait, per s | by the scheduler, per s |
|---|---|---:|---:|---:|---:|
| baseline | main | 5.8 | 2.5 | 5294 | 426 |
| baseline | each worker | 6.2 | 1.5 | 4640 | 810 |
| hall-4 | main | 26.7 | 4.9 | 6203 | 1396 |
| hall-4 | each worker | 17.2 | 7.6 | 6900 | 1330 |
| rubble-3 | main | 54.0 | 8.0 | 7780 | 2513 |
| rubble-3 | each worker | 31.7 | 15.2 | 9890 | 2290 |

Reading:

- **The second core is idle most of a late tick.** One thread works alone for 58 to 64 % of the
  instants. Each CPU is idle 36 to 41 % of the window while the tick runs at up to twice its budget.
- **The serial stretches are spread, not one system.** The alone column names them. Rubble
  driving, A / B ms: solver relax, solve and warm start 3.4 / 2.9; seam pricing 1.8 / 1.5; surface
  motion 1.7 / 1.3; narrow phase dispatch 1.5 / 1.5; structure solve 1.2 / 1.1; reaction bound 0.9 /
  0.6; debris judging 0.8 / 0.8.
- **A worker is often runnable with no CPU to run on** (15 % of the rubble recording), on a
  machine whose CPUs are a third idle: three threads share two cores, and they wake together.
- **Threads switch 7000 to 10000 times a second each**, and 5000 a second at the baseline with no
  body awake. Waiting and the task pool hold 9 to 12 % of the CPU; for 6 to 9 % of a late tick no
  thread works at all.

Who the waiting belongs to in rubble driving (the whole chain rather than the cut one):

| share % A | share % B | CPU ms A | CPU ms B | |
|---:|---:|---:|---:|---|
| 5.54 | 5.11 | 2.42 | 1.94 | other thread: no system or task in the chain: a worker between tasks |
| 0.60 | 0.60 | 0.26 | 0.23 | main thread: solver: relax contacts (no bias) |
| 0.41 | 0.58 | 0.18 | 0.22 | main thread: solver: solve contacts (with bias) |
| 0.46 | 0.41 | 0.20 | 0.16 | other thread: ECS: schedule, executor and system dispatch |
| 0.36 | 0.51 | 0.15 | 0.19 | main thread: solver: warm start |
| 0.43 | 0.40 | 0.19 | 0.15 | main thread: game, other (src/) |
| 0.56 | 0.21 | 0.25 | 0.08 | main thread: solver: bodies in and out, joints, the rest of the solver |
| 0.32 | 0.39 | 0.14 | 0.15 | other thread: construction, other: breakage, structure solve, refit, ledger |
| 0.67 | 0.02 | 0.29 | 0.01 | other thread: debris freeze |
| 0.31 | 0.21 | 0.14 | 0.08 | main thread: belts: contact transfer and track |

## Waste candidates, ranked by gain per effort

Shares are of the server's CPU inside late ticks, MEASURED by sampling; wall ms is DERIVED. A share
is the ceiling of a gain, not a forecast: the last two fixes chosen from counts moved nothing.

| # | candidate | collapse share % (wall ms) | rubble share % (wall ms) | whose | kind of fix | effort |
|---|---|---|---|---|---|---|
| 1 | Seam pricing redone from nothing every tick | 19.1 to 22.4 (3.7 to 5.2) | 12.8 to 15.1 (3.2 to 4.2) | ours | reuse, and cheaper inner loops | small, then medium |
| 2 | Freeze reach: a tree query per awake body, twice a tick | 5.0 to 5.5 (1.0 to 1.4) | 5.0 to 6.8 (1.4 to 1.7) | ours | ask the question from the other side | medium |
| 3 | Task churn: waiting, waking and the task pool | 9.0 to 12.0 (2.1 to 2.3) | 9.5 to 10.7 (2.2 to 2.8) | bevy and async-executor, driven by our and the fork's task sizes | configuration | small, gain unproven |
| 4 | The tick recorder and contact census | 1.8 to 2.0 (0.5) | 2.1 (0.7) | ours | none if a players' server does not mount it | check only |
| 5 | Support point by scanning every hull point | about 2.5 | about 3.5 | parry fork | better search or fewer points | medium |
| 6 | Hull box recomputed from all its points | 1.0 | 1.0 | avian and parry forks, and ours | keep a local box | small |
| 7 | `crumble::fragments` walks every joint of the structure per landing | 1.2 to 1.3 | about 1.7 | ours | index by group | small |
| 8 | Allocation in per-tick paths | 5.1 to 5.3, spread | 4.8 to 5.1, spread | ours and forks | reuse buffers | small each, small gain each |

1. **Seam pricing** (`src/construction/breakage/bounded.rs:402` `bound_contacts`, `:265`
   `Pricing::price`, `:314`; `src/construction/fracture/bound.rs:199` `plug`, `:245` `boundary`,
   `:306` `shed`, `:350` `ways`). Every tick, every dynamic body touching a standing construction
   has each block it presses priced for each push: `ways` calls `plug` and `boundary` for shearing
   out, then again for every sideways direction in `shed`. Nothing is kept between ticks, though a
   price depends only on the pressed cells, the push direction and the owner's state, which changes
   only when something parts. `boundary` and `plug` are the first and second functions of the
   collapse by self time (7.9 to 9.6 % and 7.6 to 8.2 %). Inside them:
   - `plug` allocates a flag per chunk of the whole structure and scans them all to collect the
     result (`bound.rs:201`, `:227`), per call; line 227 alone is 2.0 % of rubble driving.
   - `boundary` projects every point of every plug cell to find a depth (`bound.rs:246`) and
     rebuilds each joint's normal and strength (`bondsolve.rs:428`, `:482`: 3.1 to 5.2 %).
   - The split across threads is by body count, so one heavy body leaves the other thread without
     work: 1.5 to 2.4 ms of it runs alone.

   Kinds of fix, cheapest first: make `plug` cost its plug rather than the structure; hold a
   joint's normal and strength with the joint; keep a block's ways while its owner's state and
   pressed cells stand; refuse early a body whose push cannot reach a block's least price.
2. **Freeze reach** (`src/debris/freeze.rs:438` `of`, `:476`, run from `:557`). The recorder counts
   750 to 1022 box queries a tick for 393 to 536 awake bodies, finding 48 to 67 bodies. Each walks
   the collider tree (`ColliderTree::aabb_traverse`, 2.3 to 2.4 % self) and first rebuilds the
   body's boxes from its hull points (`freeze.rs:461`). About 1.5 % more of it is filed under the
   task pool, where its inlined task body carries no source line. The broad phase already knows
   which boxes meet; the frozen bodies are the few, the movers the many.
3. **Task churn.** The solver hands each colour of each pass of each substep to the pool in chunks
   of 64 (`vendor/avian3d-0.8.0-overmatch/src/dynamics/solver/plugin.rs:791`, `:887`, `:992`), with
   23 or 24 colours for 1470 to 1910 constraints (MEASURED by the recorder): about 60 to 80
   constraints a colour, so a colour is either serial or two small tasks. Workers between tasks
   hold 4.3 to 6.3 % of the CPU. The pool's size is set in `src/net/server_host.rs`. An A/B of one
   worker beside the main thread, and of a higher floor, would price this; nothing here predicts
   its size.
4. **The recorder.** The contact census reads 0.50 to 0.59 ms a tick by its own timer. It is
   mounted from `src/net/server_stats.rs:186`; whether a players' server mounts it was not checked.
5. **Support points** (`vendor/parry3d-0.31.1-overmatch/src/utils/point_cloud_support_point.rs:7`).
   GJK and EPA ask a convex hull for its furthest point along a direction, and the hull answers by
   scanning all its points.
6. **Hull boxes** (`point_cloud_aabb_ref`, `vendor/parry3d-0.31.1-overmatch/src/bounding_volume/aabb_utils.rs:62`).
   Called per moved collider per tick from `vendor/avian3d-0.8.0-overmatch/src/collider_tree/update.rs:998`
   and `:830`, and from the freeze reach.
7. **`fragments`** (`src/debris/crumble.rs:119`, loop at `:122`): 27 to 39 landings a tick, each
   walking the structure's whole joint list with a map lookup per joint.
8. **Allocation.** No one site leads; the seam is the largest subsystem (1.1 to 1.5 %).

Also measured, and left as honest: the narrow phase visits 6365 to 7934 pairs a tick, of which 1431
to 1642 touch (MEASURED by the recorder). Whether the others can be skipped is a question for the
fork's pair bookkeeping, not answered here.

## Honest work

Taking candidates 1 to 4 as waste whole (the ceiling), the rest is honest: narrow phase, solver,
broad phase, belts, surface motion, debris judging, the structure solve, the reaction bound, the
schedule.

| | collapse A | collapse B | rubble A | rubble B |
|---|---:|---:|---:|---:|
| candidates 1 to 4, share of CPU % (MEASURED by sampling) | 38.1 | 38.7 | 32.9 | 31.2 |
| honest share of CPU % (DERIVED) | 62 | 61 | 67 | 69 |
| mean late tick ms (MEASURED by the recorder) | 21.57 | 26.57 | 31.67 | 28.06 |
| wall ms of candidates 1 to 4 (DERIVED) | 7.5 | 9.2 | 9.2 | 7.8 |
| tick left with them at zero, ms (DERIVED) | 13.6 | 16.7 | 21.8 | 19.5 |
| honest CPU ms per tick (DERIVED) | 17.1 | 21.7 | 29.3 | 26.2 |
| the same spread evenly over two cores, ms (DERIVED) | 8.6 | 10.9 | 14.6 | 13.1 |

Budget 15.62 ms; mean target 9.38 ms. So:

- Removing every waste candidate outright brings the collapse to about the budget and leaves
  rubble driving 4 to 6 ms over it.
- The honest work fits two cores only if it is spread evenly, which today it is not: 1.3 to 1.4
  CPUs are busy. Rubble driving meets the budget only with both the waste gone and the serial
  stretches split; it reaches the mean target by neither.
- The honest work is contact-bound: 503 to 567 awake bodies with about 1900 constraints and 6250
  solver points a tick. Fewer awake bodies, or fewer contacts per body, is the remaining lever, and
  it is a design question rather than a waste.

## Limits

- Sampling at 499 Hz over 28 to 60 s gives 14000 to 33000 server samples per window; a row under
  about 0.3 % is noise.
- The collapse differs run to run (mean late tick 21.6 against 26.6 ms); shares agree within three
  points, milliseconds do not.
- A function inlined into a task or system shim, with no source line of its own, is filed under
  the task pool or the schedule. The freeze reach is the known case, about 1.5 %.
- The sample clock is fitted to the tick rows on the ticks that ran on time, to 0.05 ms; the fit
  moved the recorder's zero by 2.0 to 3.8 ms.
- No fix was tried. Every gain above is a ceiling read from a share.

## Teardown

Each run tore down and proved, region-wide, zero harness resources, the invalid run included. The
final `harness.py teardown` after the last run reported, for resources tagged `Purpose=harness`:
instances 0, volumes 0, network interfaces 0, security groups 0, key pairs 0.
