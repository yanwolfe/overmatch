# Game building-collapse model: lane/codex-waste-2

Game state only. This lane preserves every price, selected way, leaving-cell set and impulse,
and the pieces frozen or thawed, their tick and cause. No game binary or timed pass was run.

## Changes and exactness evidence

1. **Candidate reach:** a balanced bounds tree is built from the tick's retained island bounds.
   Median splits on the longest bounds axis have no spatial scale or population limit. Every
   branch encloses its descendants; inclusive bounds pruning therefore cannot omit a collider
   intersecting a mover's swept union. Leaves retain the exact collider and mutual-layer tests.
   Candidate topology is built serially from all bounds; movers still evaluate independently on
   the compute pool, reducing sets and tallies without execution-order dependence.
2. **Own-body type change:** retained `body_changed`. The new production-plugin witness settles
   one body whose sole collider has explicit `ColliderOf` outside its hierarchy, then makes the
   body kinematic. It thaws in that update and becomes dynamic. Avian's
   `collider_tree/update.rs`, Case 6, visits `RigidBodyColliders`; the hierarchy plugin's
   `on_collider_body_changed` visits the body and descendants only. Static-tree reach cannot find
   this collider after migration. The earlier static-root/support-stack case still holds, but
   does not cover this frozen-body case. Destruction-37 is closed and removed.
   The fixture supplies cube mass properties at spawn: Avian aggregates descendant mass, so an
   external attachment cannot supply its body's aggregate through that hierarchy calculation.
5. **Scratch:** both contact and belt systems retain `Local<Parallel<Scratch>>`. A worker borrows
   storage only while pricing a share or owner; no borrow spans task dispatch. Marks grow to the
   largest owner encountered and every walk clears all marks it set, grounded exits included.
   Prices, live state and work are never cached. The existing independence test now visits
   shrinking and growing owners and checks all marks after free and grounded walks.
6. **Leaving cells:** shear-out and shed expose their candidate slices. Scratch keeps the
   shear-out buffer while sideways candidates are walked; contact and belt selection materialize
   only the winning cells. Candidate order, force comparison, impulse comparison and ties are
   unchanged.
7. **Crumble shares:** each pass sums each fragment's mass once, in the same ascending chunk
   order, and maps its share to its chunks. Touch order and force multiplication are unchanged.
8. **Candidate gathering:** workers gather membership and writes first. Woken or mixed islands
   are rejected before any collider-bound reads. Retained islands gather bounds in the existing
   parallel support pass, so there is no extra dispatch or pass. Support is now evaluated for
   islands that reach subsequently rejects; that tradeoff has no measured runtime result here.
   Budget application remains in island order, after reach rejection; switches remain in pose
   order. Support work beyond the switch budget remains unchanged in scope.
11. **Ordering assertion:** `fragments` states its actual precondition, strictly ascending chunks,
    without attributing every caller to one producer. Destruction-35 now names sorted walk output;
    its checked-type debt remains open.

Temporary old-beside-new instruments were run and deleted before commit:

- MEASURED: **24,864 contact selections and 49,728 belt selections** over varying wall sizes,
  cells, directions, lean, cracks, separation and accumulated work. Old and new matched price
  bits, ways, ordered leaving cells, impulse bits and crossing flags. Scratch persisted across
  owners and state changes in this comparison.
- MEASURED: **15 crumble calls, 61 passes**, using the existing landing fixtures. Every touch's
  fragment-share bits matched the former search-and-sum route. Complete results matched,
  including fracture-work bits, cracks, partings, fragments, pass count and solve work.
- Every freeze invocation in the existing debris tests was shadowed by the original gather,
  linear candidate reach, support classification and budget walk, before applying effects.
  Planned switch tuples (pose bits, entity, island), new island membership, own/support collider
  lists and the met-frozen-island cause matched exactly. The new external-collider witness also
  passed with that shadow. Thaw scheduling, cascade closure and switching were not changed.
- The generic assertion-message change alters no computation; the same fragment inputs were
  exercised by both crumble routes.

## Count-only comparisons

MEASURED by deleted synthetic tests; no runtime speedup is inferred. Each synthetic tick asks
100 mover swept unions against 1,000 separated candidate islands.

| Case | Old island-bound tests | New island-bound tests | All new tree-bound tests |
|---|---:|---:|---:|
| Movers outside the candidates' overall union | 100,000 | 0 | 100 |
| Movers in empty gaps inside the overall union | 100,000 | 100 | 1,900 |
| Existing sleeping-reach fixture, entire test | 900 | 900 | 1,350 |

The existing fixture has only two candidate islands and exposes index overhead rather than a
pruning gain. The existing freeze/thaw trace also passed the shadow comparisons. Shipped timed
workloads were not run, as instructed; hosted runtime and the cost of building the index are unmeasured.

## Mutants of retained invariants

All mutations were temporary and restored. The first three were compiled together, with tests
run separately: scratch pricing, a pure index, and a lone-body scene do not invoke each other's
mutated paths. The winner mutation was run alone.

| Mutation | Witness | Result |
|---|---|---|
| Leave the first walked cell marked | `a_price_does_not_depend_on_the_pricings_before_it` | RED: grounded walk leaves a mark |
| Use only the first candidate's bounds for a branch | `the_island_index_contains_every_leaf_and_keeps_boundary_contacts` | RED: a leaf is pruned |
| Remove the production `body_changed` observer | `an_external_collider_does_not_hide_a_frozen_bodys_type_change` | RED: settled lone body remains frozen after its type change |
| Return shear-out cells for the selected shed | `a_push_into_the_ground_sheds_sideways_against_its_own_friction` | RED: the selected way returns the wrong leaving cells |

## Review and residue

Reviewed the changed paths against error-handling, code-branching, base-truths, brevity, testing
and parallel-work. No new authored solver number, body-type rule, threshold, timing rule, cache
of prices, retained alternative or fork patch. Share constants, pose-based sweep and the thaw's
position before broad phase are unchanged.

This explicitly behavior-preserving lane leaves pre-existing findings in the touched files:
destruction-05 (owner-only pricing), -07 (gather/dispatch measurement), -11 (pose/work observation),
-16 (departure preparation), -17 (tangent work), -23 (f32-cast witness), -24 (rounding allowance),
-26 (landing law), -28 (travel-direction pricing), -35 (ascending group type) and -36 (small-wave
dispatch measurement). Their named laws and test expectations were not changed. Destruction-32
through -34 remain open by the fixed scope; no vendored file was edited. The new witness settles
only -37. Timing observations in the old backlog do not measure this implementation.

## Validation

The first pre-commit run passed all requested commands on the final source:

```text
cargo fmt --all --check
scripts/serial-cargo clippy --locked --workspace --all-targets --features dev_ui,bitprobe -- -D warnings
scripts/serial-cargo test --lib --features dev_ui,bitprobe debris::
scripts/serial-cargo test --lib --features dev_ui,bitprobe construction::
scripts/serial-cargo test --lib --features dev_ui,bitprobe avian_ext::
scripts/serial-cargo test --lib --features dev_ui,bitprobe net::debris_stress
scripts/serial-cargo test --lib --features dev_ui,bitprobe net::server_stats
scripts/serial-cargo test --lib --features dev_ui,bitprobe net::ram
scripts/serial-cargo check --no-default-features --bin overmatch-server
```

MEASURED test counts: 32 debris, 216 construction, 9 avian_ext, 19 debris_stress,
15 server_stats and 9 ram passed. The construction filter left its existing performance-bed
case ignored, as required by the no-timed-pass instruction. Test linking emitted the macOS
large-unwind-table warning; the no-default-features check emitted unused audio-field warnings
in `src/tank/model.rs`. Clippy with the CI feature set had no warnings.

The second pre-commit run repeated every command successfully, with the same test counts,
ignored performance bed and warning categories. `git diff --check` also passed. The pricing and
crumble batch is commit `81cb4bb6`; the freeze batch carries this report. All comparison code,
counters, mutation scripts and source snapshots were deleted before commit.
