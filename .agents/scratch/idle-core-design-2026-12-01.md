# The idle core, task-pool waiting and the terrain walk (design, 2026-12-01)

Read-only design by a planner (Opus) from `hosted-profile-32hz-2026-12-01.md`. Nothing built or
run. Roots: `A/` = `vendor/avian3d-0.8.0-overmatch/src/`, `G/` = `src/`, `R/` = the cargo registry.
Verify code claims before relying on them.

## Facts
- Pools: `G/net/server_host.rs:51-62` fixes compute at `available_parallelism` (2 on the host),
  async and IO at 1 each. The physics and substep schedules are single-threaded (upstream,
  `A/schedule/mod.rs:90`, `A/dynamics/solver/schedule.rs:55`), so every physics system runs on
  main; a scope opened there also runs pool tasks on main (`R/bevy_tasks-0.20.1/src/task_pool.rs:
  322-323, 519-538`): three runners on two cores. Pool size is not the lever.
- Waiting (9.3 %): Avian's helper cuts each slice into `len/threads` chunks, one scope per call
  (`A/utils.rs:146-166`); the solver opens one scope per colour of ≥ 64 constraints in every pass
  (`A/dynamics/solver/plugin.rs:785-794, 881-895, 986-1000`): about 150 scopes a tick (DERIVED).
  Each spawned task wakes a sleeping worker and each worker that finds a task wakes another
  (`R/async-executor-1.14.0/src/lib.rs:357, 703, 923`). About 256 voluntary sleeps per worker per
  tick, about 3.6 µs per switch (DERIVED). A colour holds 16–50 µs of work. Main is preempted 866
  times a second and waits for a CPU 3.7–3.9 % of the time: about 1.2 ms a tick (DERIVED).
- Serial stretches: solver colours under 64 constraints are serial by the dispatch floor only; the
  overflow colour is solved first on one thread (`plugin.rs:777-782, 868-878`). Belt faces are
  colliders on the hull (`G/track/stop_contacts.rs:239-260`), so the hull's extra constraints go to
  overflow (DERIVED). Reaction bound `deal`/`account` run serially 13 times a tick
  (`G/avian_ext/reaction_bound.rs:436-504, 558-609`) with no dependency (a point's bound is a `min`
  over its groups; each point is in one budget, `:215-217`); now 1.2–1.3 ms. CCD uses the
  4,096-body floor (`A/dynamics/ccd/mod.rs:642`), measured for cheap per-entity loops
  (`A/utils.rs:14-19`): always serial at about 460 awake bodies; results sorted by index before
  applied (`:903-907`).
- Terrain: parry walks the field with a fresh workspace on every call
  (`A/collision/collider/parry/contact_query.rs:260`); the supplement walks again the triangles
  under the body from its lowest point to the field top (`G/avian_ext/solid_ground.rs:150-164`),
  not every terrain triangle (correction to the profile).

## Plan (every item changes no contact and no solve)
- Lane 0 (measurement only): compute workers under SCHED_BATCH (`chrt -b -p 0 <tid>` on today's
  build during the junction drive; compare tick by tick; read main's preemptions and CPU wait;
  wake-up tracepoints per call site). If it pays, the setting lands in `server_host.rs` through
  `on_thread_spawn`. Saving ≤ 1.2 ms, expected 0.3–0.9 (DERIVED).
- Lane B: reaction bound in parallel by budget, flat index table built in `locate`, committed in
  budget order. Exact. 0.4–0.8 ms. Game side.
- Lane C: CCD: serial speed gate, then fast bodies in parallel, one region a step. Exact.
  0.2–0.4 ms. About 25 fork lines plus an `upstream/` draft.
- Lane A: solver dispatch: one scope per pass; main and one helper claim blocks of 8 by an atomic
  cursor from every colour with a barrier between colours; belt constraints claimed first; the
  overflow split into groups sharing no body, each in its original order. Bit-exact. 0.9–1.7 ms
  plus 0.2–0.6 ms from fewer wakes (MEASURED 11-29 `team:8`: −15 to −29 % per constraint). Fork
  hook about 40 lines in `plugin.rs`; law in `G/avian_ext/solver_dispatch.rs`; `upstream/` draft.
- Lane D: one terrain walk serving parry's surface contacts and the supplement. Same contacts bit
  for bit. 0.25–0.5 ms. Game side.
- Lane E: per-pair allocation churn in the narrow phase: 0.1–0.3 ms; measure first.
- Rejected: contact recycling and hill-climbing hull support (both change contacts).

## Expected price
25.67 ms today (MEASURED) → 21.0–23.4 ms (67–75 % of budget, DERIVED). With a destruction-law
plan cutting 1.5–3.0 ms: 18.0–21.9 ms (58–70 %); midpoint about 65 %. About 0.3–0.5 ms of the
measured tick is the harness's contact census, which a players' server does not run.

---

# After the second mind's review (decided): measure first, then a smaller plan

- Lane A is the `team:8` arm deleted after the 2026-11-29 experiment (`fb28c7ed:vendor/
  avian3d-0.8.0-overmatch/src/xp.rs`): −23 % per constraint on rubble, −10 % on the hall, no tick
  gain separated (MEASURED, 64 Hz). "Belt first" does nothing (one belt constraint per tank per
  colour) and is a claim order by kind: dropped. The "+0.2–0.6 ms from fewer wakes" double counts.
  Land A only if the arm, rebuilt and priced on the now-repeating drives, shows ≥ 0.8 ms at the
  tick. No helper spinning between passes (the `crew` arm raised the structure stage, MEASURED).
- Missed: the narrow phase's static two-chunk split: 2.08–2.10 ms alone of 6.7–6.8 ms wall
  (MEASURED); ceiling about 1.05 ms from one region a tick (DERIVED). The `np8` arm was one fork
  line.
- Lane 0: ceiling near 0.3 ms (27 preemptions a tick); judge on main's involuntary switches. If it
  lands: hard-coded, Linux-only, through `on_thread_spawn`, a failed syscall named in the
  `server: host` line; never a lever.
- Lane B: build the flat table only (the parallel half fails break-even); `deal` walks groups and
  two budgets can share a body's `limit_scratch`. 0.2–0.7 ms (DERIVED).
- Lane C: sound; split per body, never per collider (`min_toi` feeds the next sweep,
  `A/dynamics/ccd/mod.rs:871-881`); weight by collider count. 0.1–0.35 ms.
- Lane D as designed is not built (the supplement builds triangles with `triangle_at_id` on
  purpose). Count triangles walked, tested and buried first; then pose the hull once per pair.
- Lane E: add an allocator arm (no global allocator set; malloc/free 5.4–6.3 % of samples).
- Order: (1) today's binary: base, SCHED_BATCH, allocator preload; (2) a census build;
  (3) arms rebuilt from `db637051`: narrow-phase shares at 4 and 8, `team:8`; (4) land what pays.
- Expected junction after the plan: 21.5–24.0 ms (DERIVED).
