# Seam pricing and the structure solve: cost (design, 2026-12-01)

Read-only design by a planner (Opus) from `hosted-profile-32hz-2026-12-01.md`. Subject: the game's
building-destruction model, game state only. Nothing built or run. Paths under `src/construction/`
unless rooted. Verify code claims before relying on them.

## Seam pricing: facts
- Once per tick inside the physics step (`breakage/bounded.rs:1006-1013`); the gather over active
  contact pairs is serial (`:479-522`). Cells grouped into connected blocks (`:311`); each block
  gets pushes along its travel, its persistent force and each distinct face normal (`:219-243`).
- Per push `give_along` prices one shear-out plus one shed per side (`fracture/bound.rs:562-578`);
  sides from the pressed cells' planes more than 45° from the push, merged within about 8°
  (`:514-527`). Each candidate is a walk (`:352-390`) then `boundary` (`:433-501`), which folds
  over every point of every plug cell for the depth (`:440-446`) and computes the dot product and
  |n×s| twice per face (`:472-480`, `bondsolve.rs:474-475`).
- Contacts pick the cheapest way by force alone (`:583-592`); only the winner's work is read
  (`bounded.rs:336-345, 726-739`). Belts pick by reaction, which needs work (`:597-613`).
- On an untouched structure only the push direction changes tick to tick; a passive piece's
  gravity push repeats bit for bit. No price is kept between ticks (`:558-579`).
- Each owner is a task (`:396-408`); bodies split into runs by contact-point count (`:428-462`);
  one body's pricing is never split.
- Correction to the profile: no plug is walked twice; what repeats per candidate is the starting
  set of cells and the full depth fold. The 4.7× per-contact cost in the hall's collapse (DERIVED):
  many sides per push across a wall, each walk fanning out in a 90° wedge (`BEHIND`, `bound.rs:18`).

## Structure solve: facts
- One owner per task (`breakage.rs:1630-1635`); the hall is one owner. `advance` rebuilds the graph
  and refactors whenever the topology changed, else skips within tolerance
  (`fracture/parts.rs:1295-1314`); one support stage per tick, so a collapsing structure rebuilds
  every tick; each settle round that opens or slips a face refactors (`:1365-1380`); `holes`
  refactors the chunk-level solve of each part next to removed chunks (`:1495-1520`).
- Each refactor rebuilds adjacency sets to compare them (`:522-533`), zeroes every column,
  assembles by probing every edge end with six unit loads (`:637-681`), eliminates every column
  (`:682-732`).
- A failed factorization is a pivot below 1e-9 of its elastic diagonal (`:709`): a mechanism, a
  structural fact. The mechanism's joints part and everything is re-assembled and re-eliminated in
  the same call (`:1114-1151`); the kernel solve rebuilds its ordering on every retry
  (`parts/kernel.rs:164`, `parts.rs:748`). After a mechanism-only tick `topology_changed` is set
  (`:1324`); if nothing was released the next tick recomputes the identical factor.
- Only failed factor operations are counted (`cost/stages.rs:71-91`).

## Plan (lanes 1–3 bit-identical; separate files; `stages.rs` append-only)
1. Force-first pricing (`fracture/bound.rs`, `bondsolve.rs`, `bound/tests.rs`): a candidate is
   dropped the moment its partial force sum is strictly above the best so far (partial sums never
   decrease under IEEE rounding); depth and work computed for the winner only. Saves 30–45 % of
   plug-pricing time (DERIVED). Test: Yields bit-identical to a test-only evaluator pricing every
   candidate fully.
2. Finer seam split (`breakage/bounded.rs`): workers claim (block, push) units from a shared
   counter; commit in owner, body, block, push order. Test: `Pressed`, `Bounds`, `BoundAccount`
   bit-identical on pools of 1, 2 and 4 threads. Host check: seam pricing CPU over wall ≥ 1.75 in
   the spike (1.15 today, MEASURED).
3. Exact reuse in the solve (`fracture/parts.rs`, `parts/kernel.rs`, `cost/stages.rs`): edge
   stiffness block cache keyed on exact inputs (assembly is 7.2–8.0 % of the spike, MEASURED);
   one factor pattern across kernel retries; same-graph skip; preload kernel reuse; counters for
   successful factor operations, components, cache hits. Test: cached factor equals empty-cache
   factor bit for bit for each invalidation path.
4. After 3, gated on its counters (`parts.rs`): partial re-elimination when the pattern is
   unchanged; per-component parallel factoring. Bit-identical.
Rejected: price carried across ticks (about 0 hits in the spike); factor carried across a real
topology change (parts renumbered); keeping the old order when the pattern changes (equal only
mathematically; could flip pass/fail at rounding level).

## Expected price (DERIVED)
Hall spike: 48 ms → about 33–37 ms after lanes 1–3 (seam 17 → 7.0–8.9; solve 16 → 11–13), maybe
31–35 with lane 4: still over the 31.25 ms budget. Junction rubble: −0.65 to −1.3 ms → 24.4–25.0 ms
(78–80 %). Removing all of the destruction laws' single-threaded time (3.7–3.9 ms, MEASURED) would
leave about 21.8 ms (70 %).

---

# Amendments after the second mind's review (decided; these override the text above)

Order: counters and readings; lanes 1 and 2 in parallel; kernel reuse; then decide the block cache
and lane 4 from the counters. Lane 4's per-component parallel half is dropped (a hall is one
component). Forecast corrected (DERIVED): hall spike 34–41 ms; junction 24.6–25.3 ms.

Lane 1 (force-first pricing):
- Name and assert the invariant the early drop rests on: every term of the force sum is
  non-negative (`bondsolve.rs:476-482`, given cohesion, friction and area ≥ 0); the order of terms
  is fixed; `/(1−μ)` only raises a sum (`bound.rs:546`); strict `>` keeps first-of-equals
  (`:552`, `:590`).
- Belts: sides still compete by force, so the drop applies inside `shed`; the shear-out may not
  seed the bound, and it and the least side both need depth and work (`:605-607`).
- Take the winner's work from a kept face list in the original order (no second boundary walk).
- No test-only full evaluator: pass the bound as a parameter and test with infinity against the
  early-drop result.
- Counters: seam pushes, candidates per push, cells walked, candidates dropped early, the winner's
  rank.

Lane 2 (finer seam split, and the gather):
- The gather walks `iter_active()` (`bounded.rs:480`); 5,364 of 6,850 pairs a tick do not touch
  (MEASURED) and each pays two ECS lookups per side. Use the touching iterator (the flag is
  `!manifolds.is_empty()`, `system_param.rs:956-970`): same touches. Closes backlog destruction-07.
- `standing(owner)` rebuilds the preload under `&mut` and spawns on the pool: run it as a
  per-owner prefix, then one global unit list. Scratch must not be held across a scope
  (`bound.rs:156-158`). Results commit by index.
- Delete `in_shares` with its two constants. Owners are batched per thread today
  (`bounded.rs:404`), not one task each.
- Counters for the solve (so lane 3 can be decided): successful factor operations; rebuilds whose
  graph equals the last. Readings from rows already recorded: `factor_attempts − factor_new_calls`
  (part-level refactors), `factor_ordering_builds − factor_new_calls` (pattern changed),
  `factor_new_calls − kernel_of_calls` (kernel retries), `kernel_of_chunks`.

Lane 3 (later): block cache key is the cached function's whole argument compared by bits (every
`Edge` field and both `Node`s), no `nodes` slice in reach; a miss computes through the cache (no
uncached twin); entries of separated joints dropped; cache kept out of `Assessment`'s `Clone` and
`PartialEq`. Kernel reuse keyed on a snapshot of what `Kernel::of` reads. Same-graph skip skips
only the factorization, the gravity solve and `revision`.
