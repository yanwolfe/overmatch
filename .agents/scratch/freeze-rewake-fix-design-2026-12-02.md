# Freeze re-wake: fix design, 2026-12-02

Subject: the game's building-destruction model, game state only. Loose pieces of a felled building
go to sleep, and `src/debris/freeze.rs` turns a sleeping island of them static ("frozen"). This is
a paper design for one defect: the freeze re-woke a sleeping pile. Nothing was built or run.
Engine facts were read in `vendor/avian3d-0.8.0-overmatch/src/` (`V/` below) and in the cargo
registry's `avian3d-0.8.0`, `bevy_transform-0.20.1` and `glam-0.33.12`.

The defect, MEASURED by `.agents/scratch/shattering-sites-diagnosis-2026-12-02.md` section 4 (two
identical runs): a 790-piece pile slept; the freeze reported a sleeping island touching a frozen
one and thawed the frozen piece; the pile was awake again 9 ticks after it slept and slept for
good 13 s later. An awake piece costs about 31 µs a tick on the two-core server (MEASURED,
`.agents/scratch/capacity-runs-2026-12-01.md`), so the re-woken pile costs about 24 ms a tick
(DERIVED: 790 × 31 µs).

## Decision

- **Root cause of the float step.** At every `Insert<RigidBody>`, a type switch included, Avian
  re-inserts `ColliderOf` on the body's child colliders, and that component's insert hook
  overwrites each `ColliderTransform` with a float round trip of two `GlobalTransform`s where the
  propagation that owns it had written the exact product of the local transforms. A body at rest
  never gets the exact value back, so the next step rescales the shape (an axis from 1 to
  1 + 2⁻²³) and re-places the child: Avian's defect, present in the pristine crate.
- **Why that woke a pile.** The game's own met rule answers "two things at rest touch" by turning
  one of them dynamic, and a body that turns dynamic rightly wakes what touches it.
- **The one fix: a frozen piece is fixed matter to the freeze.** A sleeping island that touches a
  frozen piece freezes like any other, with that piece's collider among the colliders it depends
  on. The freeze then turns sleeping pieces static and does nothing else: it queues no thaw.
- **Class.** Game logic in `src/debris/freeze.rs`. No fork patch and no `upstream/` draft.
- **Deleted in the same change.** The met thaw cause: `FrozenIslands::met`, `Support::Meets`, the
  `frozen` query of `Freeze` (its only reader), the met arm of `freeze`, the met line of `thaw`,
  `Work::FreezeMet` (`src/cost/stages.rs`), the bed's `met` count
  (`src/headless_test/frozen_rubble.rs`), the module doc's met bullet and the "A SLEEPING ISLAND
  MEETS A FROZEN ONE" comment. The met test is rewritten in place to state the new rule.
- **Left alone.** The float step. It no longer wakes anything. It is a separate upstream-adoptable
  bug whose own cost is unmeasured; see "Rejected".

## Trace

### What changes a collider when its body's type switches

1. `RigidBody` is immutable (`V/dynamics/rigid_body/mod.rs`, `#[component(immutable, …)]`), so
   `freeze`'s `insert(RigidBody::Static)` is the only way to switch, and it fires
   `Insert<RigidBody>`.
2. `V/collision/collider/collider_hierarchy/plugin.rs::on_collider_body_changed::<RigidBody, true>`
   re-inserts `ColliderOf { body }` on every collider under the body, the same value included.
   Pristine 0.8.0 does the same from its single `Insert<(ChildOf, RigidBody, AncestorMarker)>`
   observer; the fork's patch skips the re-insert for hierarchy changes only.
3. `V/collision/collider/collider_hierarchy/mod.rs::ColliderOf::on_insert` then writes
   `ColliderTransform::from(collider_global.reparented_to(body_global))`.
4. `bevy_transform-0.20.1` `GlobalTransform::reparented_to` is
   `(parent.affine().inverse() * self.affine()).to_scale_rotation_translation()`.
5. The other writer, `V/collision/collider/collider_transform/plugin.rs::
   propagate_collider_transforms_recursive`, composes local `Transform`s and writes only when a
   `Transform` or `ChildOf` changed or the `ColliderTransform` was just added. A sleeping or
   static body changes none of them, so the hook's value stands.
6. `V/collision/collider/backend.rs::update_collider_scale` (child branch) sees
   `collider_transform.scale != collider.scale()` and calls `Collider::set_scale`, which rebuilds
   the scaled shape (`V/collision/collider/parry/mod.rs`).
7. `src/avian_ext/child_poses.rs::write` re-places the child from the hook's translation and
   rotation (it visits on `Changed<ColliderTransform>` and `Changed<ColliderOf>`).

The thaw's switch back does the same; once the body moves, the propagation rewrites the exact
value and a rescaled shape is rebuilt a second time.

### The arithmetic

A piece is a root body; each chunk collider is its child with a pure translation
(`src/construction/breakage.rs::prepare_group`, `spawn_prepared`). So the propagation wrote
`ColliderTransform { translation: l, rotation: identity, scale: 1 × 1 = 1 }`, exactly.

The hook computes instead, with `M` the body's rotation matrix and `t_b`, `t_c` the world
translations (the child's global matrix is `M × I = M` bit for bit,
`GlobalTransform::mul_transform`):

- `inv(M)` by cofactors over the determinant (`glam-0.33.12` `Mat3A::inverse_checked`), then
  `inv(M) × M`: each diagonal entry is three rounded products and two rounded sums of numbers that
  sum to 1, so it lands on 1 or a neighbour, 1 − 2⁻²⁴ or 1 + 2⁻²³; off-diagonals are 1e-7 or less
  (DERIVED: f32 rounding of terms no larger than 1).
- Scale is each column's length (`Affine3A::to_scale_rotation_translation`). For a diagonal
  `d = 1 + 2⁻²³`: `d² = 1 + 2⁻²² + 2⁻⁴⁶` rounds to `1 + 2⁻²²`, the off-diagonal squares (1e-14 or
  less) vanish, and `sqrt(1 + 2⁻²²) = 1 + 2⁻²³ − 2⁻⁴⁷…` rounds to `1 + 2⁻²³`. DERIVED.
- MEASURED by the comment in `freeze` (frozen-rubble bed, not re-measured): about half of frozen
  pieces' rescales grew an axis this way.
- The same hook rewrites rotation (a near-identity quaternion) and translation,
  `inv(M)·t_c − inv(M)·t_b`: two vectors the size of the world position, subtracted. DERIVED from
  f32 spacing: its error is a few ulp of the world coordinate, 2⁻¹⁶ m (1.5e-5 m) per ulp at
  128–256 m from the origin (the order test's tanks spawn at x −154, z 290; the houses'
  coordinates were not read), against 2⁻²³ (1.2e-7 m) per metre of chunk extent for the scale
  step. The re-placed child is the larger step by two orders of magnitude. Not measured; the
  module's measurement counted rescales only.

### Whose defect

Avian's. MEASURED here by `diff` against the registry copy: `collider_hierarchy/mod.rs` and
`collider/backend.rs` are identical to pristine; `collider_hierarchy/plugin.rs` differs by the
fork's skip for hierarchy changes, which keeps upstream's unconditional re-insert on a body
insert (`vendor/avian3d-0.8.0-overmatch/OVERMATCH_PATCH.md`, "Complete collider batches"). The
game switches the type the only way Avian allows, parents its colliders as plain children and
writes no transform at the freeze.
The unit fixtures never show it: `debris::tests::piece` carries its collider on the body, whose
scale `update_collider_scale` reads from `Transform`.

### Why the thaw wakes the pile: no second defect

Two rules wake it, each working as written and as it should:

- `src/debris.rs::wake_on_body_gone` (`Discard<RigidBody>`): a support whose body changes type
  wakes every sleeping body touching it. DERIVED from source: it fires first, in the thaw's own
  command flush.
- Avian links a new contact and wakes the island it joins
  (`V/dynamics/solver/plugin.rs::apply_contact_status_change`); the thawed piece is awake, its
  timer zeroed (`V/dynamics/solver/islands/sleeping.rs::wake_on_enable_rigid_body`).

Both are right for a support that really changed. The game has already ruled on the case in
`src/avian_ext/island_wake.rs::link_resting_contacts`: only an awake body wakes a resting island,
and a contact between sides at rest wakes nothing (stock Avian would have woken the pile the
moment the frozen piece touched it). The met rule undoes that ruling one tick later. The `freeze`
comment credits the missing wake to `V/collision/narrow_phase/system_param.rs:482-500`; those
lines are the collider lookup. The comment is wrong and goes with the rule.

## The fix, and why it is safe

In `freeze`'s `support` closure every outside collider with a touching, constraint-generating pair
goes to `touched`, a frozen piece's included. `Support` keeps `Nothing` and `Held`.

- **Both are at rest.** The island is asleep by Avian's own rest test; the frozen piece is static.
  This is not the banned "force-freezing an island whose members fail the rest test".
- **A frozen support that thaws takes its dependant with it, in the same thaw.** `thaw` evaluates
  each freed piece as a mover (`Reach::frozen(&freed, …)`). Two shapes that touched are within the
  contact tolerance, and a frozen collider's bounds are grown by that tolerance, so the freed
  piece's bounds meet the dependant's. The dependency adds no thaw the wave did not already make.
  At the tolerance's very edge, where rounded bounds could miss, the support path frees it one
  step later.
- **Every support cause still reaches it.** The dependant is indexed under the frozen piece's
  collider (`FrozenIslands::by_collider`), so that collider going, leaving, being disabled,
  turning sensor, or its body switching type (`collider_left`, judged at the next thaw) thaws it.
  Avian's own rewrite of that collider holds while its piece keeps its pose bits
  (`Change::InPlace`).
- **An island that cannot freeze yet** (a tank in it, a mover in reach, the budget) stays asleep
  against a static body, the ordinary state of rubble on the ground; a later thaw of the frozen
  piece wakes it through `wake_on_body_gone`.
- **What the met rule existed for.** To keep `touched` free of frozen colliders, to keep a
  sleeping island from staying asleep against a frozen one for good, and to merge the two. The
  first is replaced by the two points above; the second holds (it freezes); nothing reads island
  identity but the thaw, which frees both together.

## Rejected: remove the float step at its root

It loses as the fix for this defect, for three reasons.

1. **It does not close the case, so nothing in `freeze.rs` becomes dead.** A body switch also
   drops the body's contact pairs (`V/collision/narrow_phase/mod.rs::remove_body_on`), and the
   broad phase re-makes each as (moved, found)
   (`V/collision/broad_phase/bvh_broad_phase.rs::query_tree`). The re-made pair has no kept miss
   (`V/collision/narrow_phase/stationary_miss.rs`), and its query runs in the first collider's
   frame (`V/collision/collider/parry/contact_query.rs::contact_manifolds`, `isometry1.inv_mul`),
   so with operands swapped it need not repeat the miss to the bit. DERIVED, not measured. A
   sleeping island could still meet a frozen one, the met rule would still be needed, and its
   thaw would still wake a pile.
2. **Its small patch cuts the signal the support thaw reads.** Skipping the re-insert when a
   body is replaced removes what tells `collider_left` that a support's body changed type;
   `freeze`'s `ChildOf` assert and the tests `a_frozen_piece_always_has_support` ("its root turns
   dynamic") and `a_frozen_piece_made_non_static_thaws_its_island` rest on it. The form that
   keeps the re-insert must teach the hook the propagation's arithmetic: one law, two copies.
3. **It is the larger change** (fork, draft, `freeze.rs`) for a defect whose cause is the game's
   response, not the trigger.

On its own merits it is a bug fix upstream would adopt (the first kind of fork patch): a type
switch should leave a collider bit-identical. Its cost today is unmeasured: at every freeze and
thaw, shapes rebuilt, collider mass recomputed, children re-placed, `wake_on_static_moved` notes.
If the owner queues it, it is its own lane: extend `upstream/avian-collider-of-reinsert.md` so
the body observer re-attaches only when `RigidBody` is added, give `freeze.rs` its own
`Insert<RigidBody>` note in place of `collider_left`'s, and prove "a type switch changes no
collider's scale, shape or pose bits" on a body with a child collider. Candidate form, unverified.

## Thaw causes, and what the fix touches

| Cause | Where | Example | Fix |
|---|---|---|---|
| reach | `thaw` via `Reach::movers`, `Reach::frozen`; each freed piece in the same wave | a tank driving onto rubble, a falling piece | kept |
| load | `Loads::pushed`, called by `src/construction/breakage.rs::apply_deposits` and `cast_blast` | a round's field push or a blast on a frozen piece | kept |
| support | `body_disabled`, `entity_disabled`, `collider_gone`, `collider_left`, `collider_disabled`, `collider_sensed`; `src/debris.rs::wake_on_static_moved` → `FrozenIslands::changed_in_place`; judged by `thaw`'s `holds` | a support goes, moves, or its body turns dynamic | kept; a frozen piece's collider can now be a support |
| met | `freeze` → `FrozenIslands::met` → `thaw` | a sleeping island touches a frozen one | deleted |

## Builder's conditions

- **Files.** `src/debris/freeze.rs` (code, module doc: "NO MOVER MEETS A FROZEN PIECE", "FREEZE",
  THAW's cause list, the test); `src/cost/stages.rs` (`Work::FreezeMet`);
  `src/headless_test/frozen_rubble.rs` (drop `met`; narrow `touched_frozen` to a body that is
  awake, since a sleeping island may now rest against a frozen piece, and its printed label
  already says "a moving body"). No file under `vendor/` or `upstream/`.
- **Invariant.** The freeze ends no rest. When a sleeping island comes to touch a frozen one with
  no body awake, nothing thaws and nothing wakes; the island freezes depending on the frozen
  piece's collider. Relied on by the server's tick and by `avian_ext::island_wake`'s ruling.
- **Test.** Rewrite `a_sleeping_island_that_meets_a_frozen_one_waits_for_its_thaw` on its own
  fixture, as `a_sleeping_island_that_meets_a_frozen_one_freezes_on_it` (the hovering piece; the
  widened collider stands in for any cause, which the rule does not read). No second test; the
  drive is the proof at scale. Assert: before the touch the hovering piece is asleep and
  unfrozen; from the touch on, in every update, the first piece is frozen and the hovering one
  is asleep or frozen; both end frozen and `assert_supported` holds; when the first piece is
  despawned the hovering one is dynamic in the next update.
- **Mutants that must go red.** The old rule (queue the met island's thaw): the first piece
  thaws. Passing over a meeting island: the hovering piece never freezes. Counting the frozen
  collider for `Held` but leaving it out of `touched`: the hovering piece stays static after its
  support is gone.
- **Drive.** The order test, `.agents/scratch/shattering-sites/fell-0072-then-0074.json` from
  branch `lane/agent-ab0550d2283ed4c27` (the recipe only; the TEMPORARY instrumentation stays
  there), through `scripts/aws/drive_price.py local`: once on the lane's base, twice on the fix.
  Read the per-tick rows.
  - Before (MEASURED, diagnosis section 4, on the instrumented build): `froze_pieces` 8, 8, 8, 3
    at rows 3171–3174, 0 at 3175–3177, 1, 1, 2 at 3178–3180; `freeze_met` 1 at 3180;
    `thawed_pieces` 1 at 3181 with the pile awake, 30 more at 3182 (`thaw_reach` 22); asleep for
    good 102.3 s after the felling, against 89.1 s for its first sleep.
  - After (expected, DERIVED from the rule): the same rows up to the first meeting; the pile's
    pieces in `froze_pieces` at that row or the next; `thawed_pieces` 0 from there to the end
    (the recipe keeps both tanks 117 m or more from any map object); `awake` back to its
    pre-felling level and flat; the two runs identical. The pile's final poses move, since it
    no longer spends those 13 s awake: an observation for the report.
- **Bed.** Run `frozen_rubble_meets_a_tank_and_a_charge` once, detached, and report its counts:
  ticks an awake body touched a frozen piece and ticks an island lacked support should both be 0.
- **Gates.** `cargo fmt --all --check`; CI clippy through `scripts/serial-cargo`; targeted tests
  `debris`, `cost::stages`, and the readers `construction::breakage`, `net::loadtest`,
  `net::contact_census`, `net::debris_stress`, with `tests::doc_citations` and
  `tests::flow_boundary`. No replicated type changes.
- **Ratchet.** `.agents/lenses/backlog.md` rows naming `src/debris/freeze.rs` fall due with the
  edit: destruction-33, -34, -39 close in the lane; -36 and -38 ask for hosted measurements a lane
  cannot take, so the orchestrator rules on them before the go.

## Not determined

1. Which step tipped the pair at row 3180: the rescale, the re-placed child or the re-made pair's
   operand order. Settle by recording the frozen collider's `ColliderTransform`, pose bits and
   pair order across a freeze on the instrumented branch. The fix does not depend on the answer.
2. The size of the child's re-placement at a freeze: DERIVED above, never measured.
3. What the float step costs per freeze and thaw on the hosted allocation.
4. How often a sleeping island meets a frozen one in hosted play, and so how much of the hosted
   26–208 s span the re-wakes made (the diagnosis's unknown 5). After the fix the reading is
   `thawed_pieces` with no mover near.
5. Which wake fired first at row 3181. The diagnosis names Avian's contact wake; the source says
   `wake_on_body_gone` runs earlier. Its `Carried::wake` counter for that row is not in the report.
6. Why the pile had not frozen in the ticks between its sleep and the meeting. INFERRED from the
   counts: the reach of the 4 bodies still awake beside it, not the budget.
7. The diagnosis does not record its local command; `drive_price.py local` is the documented
   rehearsal for this recipe format and was not run here.
