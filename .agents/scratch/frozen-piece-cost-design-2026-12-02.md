# What a frozen piece costs the server tick, and what to do about it (2026-12-02)

Subject: the game's building-destruction model on the dedicated server, game state only: loose
pieces of a felled house, turned static ("frozen") once settled. A round is a game object and what
it deposits in a chunk is the game's damage model. Paper design from code and from one report; no
build and no run was made for it.

Labels. MEASURED names its document. DERIVED names its inputs. ASSUMED is a guess to be replaced.
"The report" is `.agents/scratch/capacity-runs-2026-12-01.md` on branch
`lane/agent-a5533a47de98b2e89` (hosted two-core server, 32 Hz, two real clients). "Old profile" is
`.agents/scratch/perf-2026-11-01/server-tick.md`: an Apple M4, a traced build, Bevy 0.19 with
Avian 0.7, 64 Hz. Its times do not transfer; its shares are the only per-system evidence there is.
Engine facts were read in `vendor/avian3d-0.8.0-overmatch/src/` (paths below starting with
`collision/`, `collider_tree/`, `dynamics/` are under it) and in the registry crates bevy_ecs,
bevy_transform and bevy_camera 0.20.1, lightyear_avian3d and lightyear_replication 0.31.0, and
bevy_replicon 0.45.5.

## Decision summary

1. **The 0.39 µs is the standing cost of entities, not of pieces.** A frozen piece is one static
   body, two child collider entities per chunk it holds, and one replicated carrier entity. Nothing
   visits it because it is frozen; fifteen passes visit it in the tick because it is a
   collider-bearing hierarchy, exactly as they visit every standing chunk of the map. Thirteen are
   change scans (a Bevy `Changed<…>` filter reads every matched entity's change ticks each run and
   finds nothing); one reads every piece's height; one, Avian's `propagate_collider_transforms`,
   walks every hierarchy with two random entity lookups per child and no change test before the
   walk. The same passes were three quarters of an empty map's tick in the old profile (DERIVED
   from its table: 32 % + 29 % + 7 % + 7 %), so the 1.57 ms fresh idle tick (MEASURED, the report)
   is mostly this cost already, paid for the map's own colliders. If the cost is per entity, ten
   houses' rubble about doubles the count, which is what a 95 % rise would be; the census checks
   it.
2. **The six quiet windows are not one line.** They fit `tick = 1.57 ms + 0.055 ms per felled house
   + 0.26 µs per frozen piece` within 15 % in both E2 and E1 (DERIVED below). A house that leaves 19
   pieces adds 0.06 ms; a house that leaves 571 adds 0.21 ms. So the predictor is what a house
   leaves in entities, and "16,000 frozen pieces is 6 ms" holds only for rubble with the same mix.
3. **The report prints no per-stage row for a quiet window, so the split by pass is not measured.**
   The server's stats line already carries it (`phases_us`, `phases_cpu_us`, `physics_us`,
   `entities`, the `debris` counts; `src/net/server_stats.rs`), and so do the recorder's per-tick
   rows the report took its felling-tick stages from. Read them from the drives already taken
   before building anything.
4. **First lane, class exact:** make `propagate_collider_transforms` walk only hierarchies that
   hold a change (a fork patch of the kind upstream would adopt, with a draft in `upstream/`).
   Saving, DERIVED and weak: about 29 % of the standing cost, so 0.11 µs of the 0.39 µs, 0.4 ms at
   3,493 pieces, 1.8 ms at 16,000, and 0.45 ms of the fresh idle tick. Inputs: the old profile's
   empty-map table, where this pass is 373–387 µs of a 1,138–1,189 µs tick total, 32 % (MEASURED
   there), and a scan in place of the walk costs a tenth of it (3 ns against 29 ns an entity,
   DERIVED from the same table). Go only if step 1 of "What to measure" shows `physics_prepare_us`
   carrying a quarter or more of the growth; otherwise the lane is the phase that does.
5. **Count first:** the entity census of a quiet window (bodies, child colliders by kind, standing
   chunk colliders, carriers live and retired, total), locally. It decides whether the per-piece
   term is bodies or colliders, which none of the reading below could.
6. **Outside the tick and unmeasured: the send.** bevy_replicon walks every carrier for every
   client on any frame in which one carrier changed (one awake piece anywhere is enough). That is
   the only term found that grows with client count, and at 30 links and 16,000 carriers it is
   480,000 lookups a frame (DERIVED: 16,000 × 30).

## The measurement, re-read

Quiet windows of E2 (MEASURED, the report: median tick over runs of at least 160 ticks with no
awake piece, frozen count from the nearest stats line):

| felled | frozen pieces | tick ms | rise from the row above, ms | pieces added | houses added |
|---|---|---|---|---|---|
| 0 | 0 | 1.56–1.58 | | | |
| 1 | 25 | 1.70–1.72 | 0.14 | 25 | 1 |
| 6 | 2,018 | 2.49–2.50 | 0.785 | 1,993 | 5 |
| 7 | 2,037 | 2.55–2.56 | 0.06 | 19 | 1 |
| 9 | 2,922 | 2.85–2.86 | 0.30 | 885 | 2 |
| 10 | 3,493 | 3.05–3.07 | 0.205 | 571 | 1 |

The rises are DERIVED from the midpoints. The report's 0.39 µs is (3.06 − 1.71) / (3,493 − 25)
(DERIVED there). Its "+95 %" is against the fresh tick (3.06 / 1.57), a rise of 1.49 ms; its
"1.35 ms" is the rise from the one-house window. Both are right; they are different intervals.

Two terms (DERIVED from rows 6→7 and 9→10: `h + 19 p = 60 µs`, `h + 571 p = 205 µs`):
`h = 0.055 ms` per felled house, `p = 0.263 µs` per frozen piece. Checks against rows not used:
7→9 predicts 0.343 ms against 0.30; 1→6 predicts 0.799 against 0.785; fresh→10 predicts 1.47
against 1.49. E1's idle ticks (MEASURED, the report: 1.70 ms after one house and 13 pieces, 1.82
after three houses and 46, 2.28 after six houses; their pieces are about 940, DERIVED: 839 plus
five houses of 13–32) give 0.119 predicted against 0.12, and 0.40 against 0.46. The first house costs 0.08 ms more than the form predicts (0.14 against
0.062); `debris::freeze::thaw` returns at once while nothing is frozen and from the first frozen
island on runs its mover reach every tick, with a compute-pool dispatch, so a step there is
expected (DERIVED from the code; its size is not measured).

What `h` is cannot be read from the report. Each felled house loses 890–941 of 1,077 chunks
(MEASURED, the report) whatever the piece count. If every fallen chunk rides in a piece, a house
adds about 1,830 piece colliders (DERIVED: 2 × 915) and `h` is about 30 ns a collider, which leaves
0.26 µs for one body and one carrier: more than the reading below can account for (it finds about
twenty tick reads and one root visit per body). If most chunks of a house that leaves few pieces
turned to dust, `h` is the standing remainder's switch to one static collider pair per chunk
(`src/construction/breakage.rs` module doc: "from then on each of its standing chunks is a
static…") plus a few large pieces, and the whole cost is 50–80 ns an entity (DERIVED: 0.28 ms for a
shattered house of about 870 bodies, 870 carriers and 1,740–1,830 colliders). The second reading
agrees with the code and with the old profile (87–91 ns an entity over the whole empty-map tick,
DERIVED: 1,138–1,189 µs / 13,070 entities, M4, traced). The census decides.

## A frozen piece, as the server holds it

Built by `construction::breakage::spawn_prepared` and `net::debris_stress::carry_construction_piece`:

| entity | count | components that matter here |
|---|---|---|
| body | 1 | `Piece` (construction, chunks, born, retired), `Breakage` (kind, `live` state, origin), `DebrisPiece`, `RigidBody`, `Position`, `Rotation`, `Transform`, `Visibility` (so `InheritedVisibility`, `ViewVisibility`), `RigidBodyColliders`, `AncestorMarker<ColliderMarker>`, explicit `Mass`/`AngularInertia`/`CenterOfMass` with the three `NoAuto…` marks, `LinearVelocity`, `AngularVelocity`, `TranslationInterpolation`, `RotationInterpolation`, `Carrier(entity)`, `Children` |
| occupied collider | 1 per chunk | `Collider`, `Sensor`, `BallisticVolume`, `ChunkCollider`, layers `[Armor]` against nothing, `ChildOf`, `ColliderOf`, `ColliderTransform`, `Transform`, `GlobalTransform`, `Position`, `Rotation`, and Avian's required set (`ColliderAabb`, `EnlargedAabb`, `ColliderTreeProxyKey`, `ColliderDensity`, `ColliderMassProperties`, …). The damage model's walk reads it. |
| contact collider | 1 per chunk | the same without `Sensor` and `BallisticVolume`, layers Debris against Terrain, Vehicle, Debris, TrackBelt (`piece_layers`) |
| carrier | 1 | `DebrisPose`, a clone of `Piece`, the world generation, `Replicate` and `InterpolationTarget` to all clients. The only part a client receives. A split parent's carrier stays, marked retired, unless it was born and retired in one tick, so carriers outnumber live pieces. |

The freeze (`debris::freeze::freeze`) is one command per piece:
`insert((RigidBody::Static, LinearVelocity::ZERO, AngularVelocity::ZERO, Frozen { island, pose }))`
and `remove::<Sleeping>()`. Avian's observers on `Insert<RigidBody>` then move the piece's
colliders from the dynamic to the static collider tree (`collider_tree/update.rs`, case 6) and
remove `SolverBodyIndex` and `BodyIslandNode` (`dynamics/solver/solver_body/plugin.rs`
`on_insert_rigid_body`; `dynamics/solver/islands/mod.rs`). `FrozenIslands` records the island's
pieces, its own colliders and the colliders it touched.

So the freeze removes: the solver body, the island node, the sleep state, every contact pair with
fixed matter (the broad phase pairs no two static colliders), and with them the narrow phase, the
solver, sleeping and the contact census. It removes no entity and no component a scan matches.
Pieces are not merged: an island of 870 pieces is 870 static bodies.

Thaw is by whole island and has four causes (`src/debris/freeze.rs` module doc): a mover's reach,
a load game code reported (`Loads::pushed`), a sleeping island found touching it, a support
changed. No mover ever makes a contact with a frozen piece: its reach thaws the island in the step
before.

## Passes that visit a frozen piece every tick

One `FixedMain` runs per `app.update()` (`net::server_runner::run_one_admitted_tick`), and the
reported tick is the wall bracket around `FixedMain` (`cost::TickClock`). "In tick" below is inside
that bracket; "frame" is outside it, once per tick, on the same two cores. "Ticks" is change-tick
columns read per entity. Phase names are `cost::phases` fields of the stats line. Every row was
read in the pinned source; no row's time is measured on this stack.

| # | `path::symbol` | where | visits | work per entity | why it still visits | remedy |
|---|---|---|---|---|---|---|
| 1 | `collision/collider/collider_transform/plugin.rs::propagate_collider_transforms` | in tick, `physics_prepare_us` | every root with `AncestorMarker<ColliderMarker>` and every descendant collider | per child: `parent_query.iter_many` fetch, `collider_query.get_unchecked` (two entity lookups), two `ColliderTransform::from(Transform)`; a write only if a tick on the path changed | the change test gates the write, not the walk | X1 |
| 2 | `net::diagnostics::fixed_nan_probe` | in tick, `bound_ecs_us` or `physics_prepare_us` (its order against the phase boundary is not declared) | every collider with `ColliderOf` | 3 ticks, serial | `Changed` is not archetypal | X5 |
| 3 | `collision/collider/backend.rs::update_collider_scale` | in tick, `physics_mass_us` | every child collider | 2 ticks, serial | same | X5 |
| 4 | `collision/collider/backend.rs::update_collider_mass_properties` | in tick, `physics_mass_us` | every collider without `Sensor` | 2 ticks, serial | same | X5 |
| 5 | `dynamics/rigid_body/mass_properties/mod.rs::queue_mass_recomputation_on_collider_mass_change`, `…_on_mass_change`, `warn_invalid_mass` | in tick, `physics_mass_us` | every attached collider; every body | 2 ticks a collider; 3 + 2 a body | same | X5 |
| 6 | `ballistics::motion::seed_births` | in tick, `physics_mass_us` or `physics_step_us` | every collider; every body | 1 tick each | same | X5 |
| 7 | `avian_ext::child_poses::place_child_colliders` (`ChildColliderPoses::update`) | in tick, `physics_step_us` (`PhysicsStepSystems::First`) | every child collider; every body | 4 ticks each, serial | same | X5 |
| 8 | `debris::wake_on_static_moved` | in tick, `physics_step_us` | every collider | 4 ticks, `par_iter` (dispatches every step) | same; it is also the scan the thaw's support cause depends on | X5 |
| 9 | `collider_tree/update.rs::update_moved_collider_aabbs` | in tick, `physics_step_us` (`collider_tree_update_us`) | every collider | 4 ticks, `par_iter_mut`; plus four bit vectors cleared to the trees' capacity | same | X5 |
| 10 | `dynamics/rigid_body/body_size_metrics.rs::update_body_size_metrics` | in tick, `physics_step_us` | every attached collider; every body with colliders | 2 ticks; 1 tick | same | X5 |
| 11 | `dynamics/rigid_body/forces/plugin.rs::clear_accumulated_local_acceleration` | in tick, `physics_step_us` | every body carrying `AccumulatedLocalAcceleration` | 1 tick | same | none |
| 12 | `ballistics::motion::place_children`, then `update_moved_collider_aabbs` again, then `ballistics::motion::snapshot` | in tick, `collider_poses_us` (leaf `child_collider_writeback_us`) | every child collider and body; every collider; every collider and body | 4 + 4 ticks; 4; 5 a collider and 3 a body | same; three second runs of rows 7 and 9 plus the history's own | X4, X5 |
| 13 | `construction::breakage::refit_systems` run condition `any_match_filter::<Changed<Breakage>>` | in tick, `construction_ecs_us` | every `Breakage` (every piece, every placed construction) | 1 tick, to the end when nothing changed | same | X2 |
| 14 | `debris::retire_below_floor` | in tick, `construction_ecs_us` | every `DebrisPiece` | reads `Position`, compares to the floor, `par_iter` | no filter on `Frozen` | X2 |
| 15 | `net::debris_stress::publish_poses`, `admit_new_carriers` | in tick, `publication_ecs_us` | every carried body; every carrier | 2 ticks; 1 tick | `Changed`, `Added` | none (X2 says why) |
| 16 | `avian_ext::child_poses::place_child_colliders` again (`net::physics::FramePlacementPlugin`) | frame, after the fixed loop | every child collider; every body | 4 ticks each | same | X4 |
| 17 | lightyear_avian3d 0.31.0 `plugin.rs::position_to_transform` | frame, `PostUpdate` | every body | 2 ticks | same | none |
| 18 | bevy_transform 0.20.1 `systems.rs::mark_dirty_trees`, `propagate_parent_transforms` | frame, `PostUpdate` | every entity with `Transform` (body and both colliders); every root | 3 ticks; 1 tick and a skip | `Changed`; the root test is cheap | none |
| 19 | bevy_camera 0.20.1 `visibility/mod.rs::reset_view_visibility`, `mark_newly_hidden_entities_invisible`, `visibility_propagate_system` | frame, `PostUpdate` | every entity with `ViewVisibility` (the body) | one write and one read per body with no change test; 2 ticks | unconditional by design | X3 |
| 20 | bevy_replicon 0.45.5 `server.rs::collect_changes` | frame, `PostUpdate`, the report's "send" | every carrier | quiet: one tick per replicated component (`any_changed`); if any carrier in the archetype changed, or a change awaits an ack: `needs_replication` per carrier per client, a visibility read and a hash lookup in that client's `ClientTicks` | the skip is per archetype, and every carrier, awake, frozen or retired, is in one archetype | X6 |

Counted from the table (DERIVED): in the tick, a child collider is read on 35–37 tick columns
across 12 scans and walked once by row 1; a body on about 22 tick columns, as one root, and once
for its height. Outside it, per frame, 7 more tick columns per collider and about 12 per body, and
the two visibility passes.

Passes checked and found not to visit a frozen piece:

- The static collider tree is not rebuilt or refitted while nothing in it moves:
  `collider_tree/optimization.rs::optimize_trees` skips a tree with no moved proxy, and the tree
  update refits moved proxies only.
- `collision/broad_phase/bvh_broad_phase.rs::collect_collision_pairs` queries for moved proxies
  only. The narrow phase, the solver, sleeping (`wake_on_changed` wants `Sleeping` or
  `BodyIslandNode`) and the integrator want pairs, `SolverBodyIndex` or `BodyIslandNode`.
- `debris::freeze::freeze` matches `Sleeping` without `Frozen`. `debris::freeze::thaw` has no loop
  over frozen pieces: per tick it costs one static-tree query per awake body that is not static
  (`Reach::frozen`), so it grows with tanks and with the tree's depth, not with pieces.
- `net::contact_census` wants `BodyIslandNode`, and is a subtractable leaf. `DebrisCensus` counts
  by archetype once per stats line. `debris::crumble` and the seam pricing in
  `construction::breakage::bounded` are driven by the step's contacts, and a frozen piece has none.
- `avian_ext::required_state::refuse_incomplete_state` is archetypal (`is_empty` on filters that
  healthy archetypes never match).
- `src/net/construction.rs` `receive_pieces` and its neighbours are client systems.
- Avian's own `Position`→`Transform` sync and its transform propagation are not mounted on the
  server (`net::physics::physics_plugins` disables `PhysicsTransformPlugin`).

## Apportioning the 0.39 µs

Not possible from the report: it carries per-stage rows for felling ticks and for open ground
only. What exists:

- By code: rows 1–15 are in the tick, rows 16–20 are not and add to the same cores.
- By the old profile (MEASURED there, M4, traced, old stack, empty map of 13,070 entities, after
  its placement fix): row 1 is 373–387 µs, 31–33 % of the tick total; the physics step, which holds
  rows 7–11 and little else on an empty map, 331–353 µs, 29 %; the collider history (rows 6 and 12's
  `snapshot`) 78–82 µs, 7 %; the two placement runs 39–43 µs each. Per entity (DERIVED, dividing by
  all 13,070): 29 ns for row 1, 3 ns for one placement scan, 6 ns for the history.
- By the fit above: 0.055 ms a felled house, 0.26 µs a piece, meaning undecided.

The rows a drive should print for each quiet window, all recorded today: from the stats line,
every field of `phases_us` and `phases_cpu_us`, `physics_us`, `entities` and the `debris` counts;
from the recorder, the `AvianStep` fields `collider_tree_update_us`, `collider_tree_optimize_us`,
`broad_phase_us`, `narrow_phase_us` (`src/cost.rs`) and the leaf `child_collider_writeback_us`. The expected carriers
of the growth are `physics_prepare_us` (row 1), `physics_step_us` (rows 7–11 and the thaw),
`collider_poses_us` (row 12) and `physics_mass_us` (rows 3–5); `construction_ecs_us` and
`publication_ecs_us` should barely move. A phase that grows and is not in that list is a pass this
reading missed.

Terms that grow with client count: none in the tick (`publish_poses` writes a carrier once, for
all clients). Row 20 does, by carriers × clients, on every frame in which the carrier archetype is
not quiet; the report's runs had two clients and a 0.16 ms send on open ground (MEASURED there),
and it names the send at many real links as not verified.

## Remedies, exact

Exact means: every component value, every collision result, every byte sent and every thaw is the
one today's code produces. Each lane proves it once, in its report, by stepping the same E2 drive
before and after and comparing the world on every common tick (the report's drives already "step
one world on every common tick"), then leaves no before/after test behind.

**X1. Walk only hierarchies that hold a change.** Fork patch to
`collision/collider/collider_transform/plugin.rs`, of the kind upstream adopts without argument
(a pass that costs the same when nothing changed), with a draft in `upstream/` beside
`avian-child-collider-pose-churn.md` and `avian-moved-aabb-prune.md`. No seam in `src/avian_ext/`
is needed: nothing game-side diverges. Form: one dense scan of the entities the walk can reach,
filtered `Or<(Changed<Transform>, Changed<ChildOf>, Added<ColliderTransform>)>`, each match
climbing `ChildOf` to its root; plus the roots with `Changed<Transform>`; then today's recursive
walk, unchanged, over that root set through `par_iter_many_unique_mut`. Today's walk writes a
`ColliderTransform` only when one of exactly those ticks is set on the path from the root, so a
root outside the set is a root in which today's walk writes nothing: the written set and its
change ticks are identical. The scan and the walk share the system's own last-run tick, as today.
- Saving (DERIVED, weak): the pass falls from two entity lookups per child to three tick reads.
  Inputs: row 1 at 29 ns an entity against 3 ns for a four-tick scan in the old profile, so nine
  tenths of its 32 % share of the standing cost, 29 %: 0.11 µs of 0.39, 0.4 ms at 3,493 pieces,
  1.8 ms at 16,000, 0.45 ms of the 1.57 ms fresh tick. The stats line's `physics_prepare_us`
  replaces this estimate the moment it is read.
- What could break: a collider added to an existing child without a `Transform` write (covered:
  `ColliderOf` requires `ColliderTransform`, so it is `Added`); a re-parented collider
  (`Changed<ChildOf>`); an intermediate node that is not a collider (in the scan's filter through
  its `AncestorMarker`). A tank on rubble, a round in rubble and a thaw read `ColliderTransform`
  values, which do not change.
- Proof: in the fork, one test whose mutant is "a dirty descendant under a clean root is skipped":
  random forests, random `Transform`, `ChildOf` and collider edits, the pruned walk and the full
  walk compared on values and on which entities were written. The file's own TODO asks for
  propagation tests. Then the same-world drive.

**X2. Game passes that cannot find anything on a frozen piece.** Game code, small, ride along with
any lane that edits the file. `retire_below_floor`: `Without<Frozen>` (a frozen piece's pose is
unwritten while it holds `Frozen`, it froze resting on something, and the retirement runs before
the freeze in the tick). `any_match_filter::<Changed<Breakage>>`: a flag set by the writers of
`Breakage`. Not `publish_poses`: if Avian puts an island to sleep and the freeze takes it in the
same tick, the step's last pose is still unpublished when the piece gains `Frozen`, and a
`Without<Frozen>` filter would lose it for good; whether that tick can happen was not checked.
Saving (DERIVED): one or two reads a body, a few ns; not a lane.

**X3. No visibility work on a server.** Either the server's piece bodies carry no `Visibility`, or
the server floor (`src/lib.rs::server_plugin_floor`) drops the visibility systems. A setting or a
spawn-shape change, game side. Outside the measured tick: it removes one unconditional write and
one read per body per frame. Proof: no server system reads `ViewVisibility` or
`InheritedVisibility` (a search, then the same-world drive). Not counted in the 0.39 µs.

**X4. Runs that repeat a scan.** With one tick per frame, the frame placement run (row 16) follows
the tick's own two placement runs with nothing between that moves a body; and
`update_moved_collider_aabbs` runs twice a tick (rows 9 and 12). Count the writes each second run
makes over a whole drive first. A run that never writes on the server is deleted there; one that
writes stays and says why. Saving (DERIVED): 4–8 tick reads a collider, about a fifth of the scan
load. Risk: a spawn or a pose write in `Update` that the frame run places before a frame-rate
reader sees it; the count shows whether one exists.

**X5. Fewer scans of the same tables.** Rows 2–12 read overlapping change sets of the same
collider tables twelve times a tick. An exact merge needs each reader's own "since my last run"
and the writers between them, so it is a design of its own, several of the readers are Avian's,
and it is worth nothing if step 1 shows the scans small beside row 1. Deferred until X1 is
measured.

**X6. Settled carriers in their own archetype.** Game code: a server-only marker on the carrier of
a frozen or retired piece, added at the freeze and removed at the thaw, puts settled carriers in an
archetype replicon skips whole while awake carriers churn. Nothing sent changes: per-client ticks
are keyed by entity, and the marker is not replicated. Cost: one archetype move per carrier per
freeze and thaw. Saving unknown until step 5; the term it removes is carriers × clients lookups on
every frame with an awake piece. Proof: bytes per link and the client's piece set equal before and
after on one drive.

## Remedies that are the owner's decision

Each changes what a player can see or what a collision does, or rebuilds the freeze. None is
proposed before X1 and the census.

**O1. One static body per frozen island.** At the freeze, re-home an island's colliders onto one
static owner (`src/collider_rehome.rs` exists for this) and keep each piece's `Piece` and
`Breakage` on an entity that is no body; at the thaw, re-home them back. Every collider and so
every query result stays; bodies fall from one per piece to one per frozen island (3,493 pieces in
E2; its island count is not in the report). Saving: the per-body share, between a small part and 0.26 µs a piece depending on the census
(DERIVED from the fit). Costs: re-homing is among the dearest work of a felling tick (collider
rehome 6.6 ms and its deferred commands 11.7 ms on the tick after one, MEASURED, the report), and
an island freezes whole, so an 870-piece island pays it in one tick, twice if it thaws; the thaw
order the module doc depends on (pose bits, then entity) must survive; a round's deposit must still
find the piece's `Breakage` from the struck collider's parent. Within the standing ruling that
settled rubble may rejoin the fixed structure, but it is a rewrite of `src/debris/freeze.rs`.

**O2. Small settled pieces turn to dust at the freeze.** A piece below a stated size retires
through the path the floor retirement already uses (a dust entry in the record, its carrier
retired). Saves a whole piece: body, both colliders, carrier. Seen by players: small rubble
disappears as a pile settles. A shattered house is about 870 pieces of about one chunk each, so
the threshold decides almost everything about it. By the rule to take the least noticeable saving
first, this is the candidate to show the owner in a clip.

**O3. Frozen pieces drop their occupied colliders.** Halves the colliders. A round then crosses
frozen rubble as if it were not there (or stops on its contact shape, a second choice): a change
to the game's damage model, and the thaw-by-load path from a round goes with it.

**O4. An island's contact shapes merged into one compound or into terrain.** The thaw's reach
would test one bound per island instead of one per collider, so islands thaw earlier and more
often, and the blast rays' stop on a piece loses the piece. Changes results; the restore at thaw
is O1's cost again.

**O5. Long-frozen islands leave the server while clients keep drawing them.** A tank would drive
through rubble a player sees. Named so it is on record as rejected here.

What each must keep working, read from today's code: a tank reaching rubble thaws the island the
step before it touches (`Reach`, layers Debris against Vehicle and TrackBelt); a round's walk hits
the occupied collider, finds `ChunkCollider` and the parent's `Breakage`, and reports its push
(`Loads::pushed`), which thaws by load; a blast's rays stop on a frozen body's contact collider and
push it (`construction::breakage` `moving_near` admits a frozen body); a support going thaws by
`wake_on_static_moved`'s notes. O3 and O4 each cut one of these.

## What to measure before building, in order

1. **Read, no run.** The quiet windows' stats lines and recorder rows from the E2 and E1 drives
   already taken: the fields listed under "Apportioning", `entities` among them. If the logs are
   gone, one E2 drive on the two-core host. Output: growth per phase and per entity from the fresh
   window to the ten-house window. Host data, because it is time.
2. **Count, local.** A census at each quiet window: piece bodies, piece child colliders by kind,
   chunks per piece, standing chunk colliders under placed constructions, carriers live and
   retired, static-tree proxies, against the stats line's `entities`. Which sites shatter repeats in every drive
   (MEASURED, the report), so a local run counts what the host ran. Output: entities per frozen
   piece and per felled house, and which reading of `h` and `p` is right.
3. **Count, local.** Per pass: entities examined and entities written. `moved_aabb_candidates`
   exists for row 9; rows 1, 7, 12 and 16 need a counter each. Rows 12 and 16 writing nothing over
   a drive is X4's evidence.
4. **Time, host.** After X1: the same E2 drive, the quiet medians and `physics_prepare_us`.
5. **Time, host, with as many real links as can be had.** Send per frame with frozen carriers
   present, once with every piece settled and once with a single awake piece. The ratio is row
   20's carriers × clients term, and X6's case.
6. **Shares, local, only if steps 1 and 4 disagree with the table.** A traced build
   (`bevy/trace_chrome`, the old profile's method) over a quiet window: per-system shares
   transfer, times do not.

## What could not be determined

- The split of the 0.39 µs by pass: no quiet-window stage row is printed anywhere.
- Whether a house that leaves few pieces keeps its fallen chunks in those pieces or lost most to
  dust, and so whether the per-piece term is bodies or colliders. If it is bodies at 0.26 µs, a
  per-body pass exists that this reading did not find.
- Entity counts today, fresh and after ten houses: the stats line records `entities`, the report
  does not print it, and the old profile's 13,066 is a different map state and stack.
- The cost of one change-tick read and of row 1's walk on the hosted cores; every per-entity
  figure here is from an M4 under tracing.
- The send at 30 links with carriers present; the per-lookup time in `needs_replication`.
- Whether any server system reads `GlobalTransform` or visibility, which bounds what X3 may drop.
- lightyear's own fixed-schedule systems were checked only in lightyear_avian3d and in the
  replication send path; its other crates were not read.
- The 0.08 ms step at the first frozen island is attributed to the thaw's per-tick path by
  reading, not by a row.

## Earlier claims checked and found wrong or stale

- **"A frozen piece costs 0.39 µs" (the report).** A fit through six windows that differ in
  houses as well as pieces; two terms fit both experiments, and a house adding 19 pieces costs
  0.06 ms. The 16,000-piece projection inherits the mix of E2.
- **`src/debris/freeze.rs` module doc, "COST, OPEN; unmeasured on the hosted allocation".** Stale:
  the report measures it. Its cost paragraph names the two reaches and the scan of
  `wake_on_static_moved` as what a frozen piece costs; that scan is one of twelve, and the walk of
  row 1 is not named. "walks every attached collider" understates it: the query takes colliders
  with no body too.
- **`src/debris.rs` module doc, "A sleeping piece's own per-tick cost is unpriced".** Still true of
  sleeping; a frozen piece now has a price, and the doc should point at it once a design owns it.
- **The brief's candidates.** Static-tree refit or rebuild each tick: no. Island and sleeping
  bookkeeping on frozen bodies: no, the freeze removes the island node. Avian's
  `Position`→`Transform` sync: not mounted on the server; lightyear_avian3d's runs per frame,
  outside the tick. The freeze's own scan: does not match frozen pieces. Census, landing law and
  seam pricing: do not visit them. Replication × clients: not in the tick; in the send, and only
  while the carrier archetype is not quiet.
- **`vendor/avian3d-0.8.0-overmatch/OVERMATCH_PATCH.md`, "Collider-transform propagation
  dispatch".** Not wrong, but its measurements (436.8 µs serial, 176.6 µs dispatched for
  `physics_prepare`) are of a debug server with a compute pool of 10; it says itself that nothing
  was timed at the hosted pool of 2. It treats the walk as given; X1 removes most of what the
  dispatch spreads.
- **The old profile's frame figures** (3.33 and 2.55 frames per tick, 64 Hz) are stale: the server
  now runs one tick per frame at 32 Hz, so its "outside the tick" totals are about a third of what
  it printed per tick, and its `lightyear_avian` placement row is now the game's change-filtered
  copy.
- **`collider_tree/update.rs` patch comment, "a standing collider costs its four tick reads …
  unmeasured".** Still unmeasured, and the system runs twice a tick, so eight.

---

# After the hosted stage rows and a code reader (decided; these override the text above)

**The stage rows** (MEASURED, `capacity-runs-2026-12-01.md`, "Quiet windows by stage"): per frozen
piece, `construction_ecs_us` 0.175 µs (41–45 % of the growth, on one core), `physics_prepare_us`
0.102 µs (22–26 %, on both cores), `physics_step_us` 0.051, collider poses with writeback 0.037,
`physics_mass_us` 0.018, `bound_ecs_us` 0.007. The table above gave `construction_ecs_us` two
cheap passes and predicted it would barely move, so it missed a pass.

**The missed pass** (read in source, unmeasured per system): the early-out at the top of
`construction::breakage::apply_deposits`. Before its `Intake` stage opens it scans every `Breakage`
owner; a frozen piece keeps `Piece` and `Breakage` and nothing filters `Frozen`. Per piece,
serially: the boxed `Live`, its shared `Assessment`, then `owner_motion`, which fetches
`(Forces, &RigidBody)` and the computed centre of mass by entity, for a spin that is zero. It is
the only serial per-owner loop of the phase outside a stage bracket, and the phase follows pieces,
not houses (MEASURED: one more house and 19 more pieces leave the phase flat). On a tick that is
not quiet the same function builds a frame map over every owner again.

**Other systems in the phase's bracket, in order:** `bounded::release` (pressed owners),
`apply_deposits`, `debris::crumble::crumble_landings` (the step's contacts),
`breakage::reconcile` (`Without<Piece>`), the run conditions `resource_exists::<ColliderTrees>`
and `any_match_filter::<Changed<Breakage>>` (one tick read per owner), `debris::retire_below_floor`
(`par_iter` over every piece's height), `breakage::split_groups` (needs `PendingSplit`);
`debris::freeze::freeze` and `damage::repair::advance_repairs` are unordered against the closing
boundary and visit no frozen piece. The recorder's rows run after the tick closes, so production
pays this cost.

**First lane, class exact: the scan keeps its verdict and stops paying per owner.** Not
`Without<Frozen>`: that drops two evaluations today's code makes (the tick after a freeze, which
writes zero over a sleeper's residual spin; and the follow-up ticks of a frozen piece that took a
deposit without moving). The second lane is the prepare phase's walk
(`propagate_collider_transforms`), which the rows put at a quarter of the growth and on both cores.
