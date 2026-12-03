# Friction warm start in world space: lane report, 2026-12-02

Subject: the game's server physics, contacts between bodies (loose building rubble at rest and
under working tanks), game state only. Lane `lane/agent-a5a6d65f366a3bebc` on main `c3ddb7dba`.
Every number is MEASURED on this Mac unless labelled DERIVED. It builds arm F of
`.agents/scratch/contact-continuity-experiment-2026-12-02.md` as one path.

## The change

A contact point's friction warm start is a world-space impulse. In the vendored Avian,
`ContactPoint::warm_start_tangent_impulse` (3D) is a `Vector`, the impulse the second body
receives; `store_contact_impulses` writes `x·t₁ + y·t₂` from the constraint's
`tangent_directions()`; `ContactConstraint::generate` hands `ContactTangentPart::generate` the two
dot products of that vector with the new step's directions. The field's role changed, not its name:
no second field, no switch, no environment variable. 2D is untouched (its tangent follows the
normal alone). 47 fork lines (11 contact types, 13 contact constraint, 23 solver plugin), tagged
`OVERMATCH PATCH`; ledger section "Friction warm start in world space" in
`vendor/avian3d-0.8.0-overmatch/OVERMATCH_PATCH.md`, placed after "Warm-start matching". With
`main`'s chunking patch merged, the ledger's and `upstream/README.md`'s totals are 1270 avian3d
fork lines (1192 in upstream files, 78 fork-only) and 1476 across the forks (MEASURED, `diff
--minimal -ruN src/` against the published crate; `main` alone measures 1223, as its ledger says).
The README gains the draft's row; its census is 27 rows, 19 targeting Avian (counted).

Game side: two tests set the field and now set an in-plane world vector
(`tests::avian_warm_start`, `tests::avian_compliant_contact`); `contact_transfer`'s module doc said
Avian keeps the friction impulse "in a basis it does not store", now false, and the clause is gone.

## Every reader and writer

In the vendored crate:

| site | role | why right with a world vector |
|---|---|---|
| `ContactPoint::new` | writes zero | a new point starts cold, as before |
| `store_contact_impulses` | writes | the tangent part's components are along this step's directions, `tangent_directions()` is the same pair `generate` used (`tangent1` is set only there), so `x·t₁ + y·t₂` is the impulse the step applied |
| `ContactConstraint::generate` | reads | two dot products put the vector in the new step's basis; the directions are orthonormal, so where they hold this is the old warm start to rounding; a normal that moved drops only the out-of-plane part |
| `ContactTangentPart::generate`, `ContactConstraint::warm_start`, `solve` | read the part, not the point | the part stays in the step's basis for the whole step |
| `ContactManifold::match_contacts` | copies | within one `ContactPair` (below) |
| `ContactPoint::flip`, `flipped` | negate | the right remap for swapped bodies; nothing calls them |
| `ContactManifold::prune_points` (upstream's and the fork's bearing-first selection) | copy whole points | they run in the narrow phase before matching, on points still zero |
| `convert_contact_manifolds` | builds points | through `ContactPoint::new` |
| contact recycling | keeps last step's points | off in the game; with it on a point keeps its own vector, still meaningful |

In the game:

| site | role | why right |
|---|---|---|
| `avian_ext::contact_match::match_pair` | copies, unchanged code | between points of one pair, in either orientation; across manifolds of one pair the vector is now re-expressed in the new manifold's plane, where the `Vec2` meant nothing |
| `avian_ext::solid_ground` | builds its manifolds | converts them as Avian does, so its points start at zero |
| `avian_ext::contact_reduction::reduce_contacts` | drops points | reads only `warm_start_normal_impulse`; survivors keep their own vector |
| `avian_ext::compliance` | zeroes the tangent part of an inert point | solver side, step basis |
| `avian_ext::surface_motion` (`solve`'s warm start, `tangent_impulse`) | read the tangent part | solver side, step basis; the warm impulse they mirror is now the projected one |
| `contact_transfer` (`prepare_constraint`, `add_substep`) | read the tangent part | solver side, step basis; its record's warm `I_{−1}` is the projected impulse, which is what the solver applies |
| `debris::crumble` (the landing law) | reads `ContactTransfers` | no contact point field |
| `net::contact_census`, `net::server_stats` (the recorder) | read `ContactTransfers`, `ContactPoint::normal_impulse`, counts | no friction warm start |
| `headless_test::contact_account`, `track::sim`'s holding-brake test | read or clear the tangent part | solver side |
| `track::stop_contacts`, `track::soft_run` | build points | through `ContactPoint::new` |

## The flip case

Body order cannot flip within a pair. `ContactGraph::add_edge_and_key_with` fixes a pair's
`collider1` and `collider2` when it is created, the narrow phase always queries `collider1`
against `collider2`, and the old manifolds a new one is matched against are the same pair's. A pair
removed and created again has no old manifolds and starts cold. So a copied vector is always "the
impulse the same side receives".

- A match in swapped order (feature ids or anchors matched as `2↔1`, which upstream's matcher and
  the game's both admit) is a coincidence of ids or positions inside one pair, not a body swap: the
  vector is copied unchanged, which is right.
- A normal that reverses within a pair (a point resolved through the other side) keeps the tangent
  plane: the projection returns the same impulse, on the same bodies. The `Vec2` reversed its
  second component there, because the second direction is `(−n) × t₁`. This case is new here; the
  experiment did not name it.
- `flip` and `flipped` negate the vector, the correct remap for swapped bodies; the `Vec2` negation
  was wrong for the first direction, which a swap reverses (it keeps the second, `(−n) × t₁`, whose
  factors both reverse). Nothing in the
  crate or the game calls either (searched; `solid_ground`'s `TrackedContact::flipped` is parry's
  type).
- A collider moved to another body (the game's `collider_rehome::drop_stale_pairs`) has its pairs
  dropped and made again, so they start cold: no vector crosses a change of body.

## The test

`src/tests/avian_warm_start.rs`, `friction_warm_start_survives_a_turned_tangent_basis`, built from
the draft's witness and run through the shipped physics composition (`avian_child_pose_churn`'s
`physics_app`, which mounts `avian_ext::plugin`, so the game's matcher). Invariant: a point's warm
start re-applies the world-space impulse it ended the last step with, carried onto the new contact
plane, whatever the tangent directions do between steps. Who relies on it: resting rubble's sleep
(Avian's, with the game's rest test) and its freeze (`debris::freeze`). Fixture: a unit box held by
static friction on a slab under gravity (2, −9.81, 0) m/s², its velocity set to 1 mm/s along X+Z
for one step and along X−Z for the next: a quarter turn, with the held impulse (along X) on both
directions of each step, so padded components differ from world ones by its size. It asserts the
turn (fixture: first direction within 0.999 of each kick), that friction holds the box (fixture:
the summed impulse at least half of m·g_x·h, DERIVED, so the comparisons are not of zeros), that
each point's next warm start is the ended impulse projected onto the new contact plane, and that
each stored vector is the ended impulse (both to 10⁻⁵ of its size, a Resolution allowance for f32
rounding). The ended friction is read after the update: a step's constraints and stored points
stand until the next step's narrow phase and `prepare_contact_constraints` (checked in the source:
nothing in Avian or the game rewrites their values after `StoreContactImpulses`; `SleepIslands` runs
later and moves a sleeping island's pairs and handles, which `SleepingDisabled` excludes here), so the end-of-step
recorder went. Mutants, each red at the warm-start assertion, the invariant itself, and each
reverted (MEASURED, one point shown):

- components stored padded into the vector, components re-applied (upstream's semantics in a
  `Vector`): warm start `(0.00098, 0, −0.00710)` against `(0.00710, 0, 0.00098)`, a quarter turn;
- store right, components re-applied: `(0.00424, 0, −0.00424)` against `(0.00600, 0, 0.00009)`,
  the draft's witness;
- components stored padded, the projection kept: `(0.00406, 0, 0)` against
  `(0.00738, 0, −0.00164)`;
- the game's matcher no longer copying the friction: `(0, 0, 0)` against
  `(0.00735, 0, 0.00022)`; also red in `nearest_warm_start_is_selected_across_old_manifolds`.

## The moved tests

None. The targeted run (`avian_ext::`, `debris::`, `construction::`, `net::`, `headless_test::`,
`track::`, `contact_transfer`, `contact_law` and every `tests::` module, which matched most of the
library: 2883 passed, 0 failed, 42 ignored) is green on the patch, the tree guards
`tests::doc_citations` and `tests::flow_boundary` included. The ignored tests are on-demand beds
and probes, not run: among them `headless_test::frozen_rubble::*`,
`headless_test::track_scorecard::*` (the scorecard, `parked_solver_slab_creep`, the rubble climb,
park and wedge probes) and `headless_test::loose_pieces_priced_per_tick`. They read rubble and
tracks under the changed warm start and are the place a moved observation would show.

The scorecard (`scripts/track-scorecard`) was then run on `main`'s tip `101731de6` and on this
lane merged with it (`9cb85b234`). Its three law checks that read resting friction under the belts
come out the same on both (MEASURED):

| Law check | `main` | this lane |
|---|---|---|
| 1. Holding on a slope | FAIL | FAIL |
| 7. Kick passivity | pass | pass |
| 8. Rubble reaction symmetry | pass | pass |

The slope check fails on one row on both builds, and that row is identical: sand, 31.35° (above
its 28.50° grip limit). The law's bound there is −0.58 m/s², so motion resistance exceeds the
static excess, yet the check also requires downhill travel in the window, and the travel is
0.0000 m. Every other slope row matches to the printed digit, except gravel above, whose creep
speed differs in the fifth figure. The kick's half-second energy peaks are identical. The rubble
reaction ratios are 0.9882, 0.99997 and 0.99998 on this lane, against 0.9904, 0.99990 and 0.99998
on `main`, all symmetric. The slope failure is `main`'s and is left to its owner.

## Drive counts

Base is the experiment's tip `a8db71631` run with no arm (main's tip with the counting code,
which the experiment showed changes no world field); patch is this lane's commit with the same
counting code applied uncommitted (`src/net/rest_count.rs` and its registration, the census's
`experiment_pruned` and W gate, all off), built with `scripts/serial-cargo build --features
dev_ui,bitprobe --bin overmatch-server --bin overmatch`, run with
`.agents/scratch/contact-continuity/drive.sh`, read with `cc_analyse.py`. W1 is
`scripts/aws/drive/e3-junction-shuttle.json`, ticks 260–14300; W3 is
`.agents/scratch/rest-per-piece-recount/fell-0074.json`, felled at tick 320.

| reading | experiment base | this base | experiment F | this patch |
|---|---:|---:|---:|---:|
| W1 awake pieces in tank islands / tick | 336.6 | 336.6 | 194.3 (−42 %) | 194.3 (−42 %) |
| W1 awake pieces / tick | 459 | 459.5 | 236 | 236.4 |
| W1 resets / push changes per tick | 0.89 / 42.6 | 0.89 / 42.6 | 0.52 / 16.7 | 0.52 / 16.7 |
| W1 cold loaded points / rested piece-tick | 0.958 | 0.958 | 0.471 | 0.471 |
| W1 arm M held | 0.480 | 0.480 | 0.366 | 0.366 |
| W1 pieces awake / asleep / frozen at 100, 200, 300 s | 407/48/352, 360/76/375, 371/63/437 | the same | 377/15/384, 229/106/511, 26/1/822 | the same |
| W3 seconds from felling to zero awake | 38.25 | 38.25 | 13.25 | 13.25 |
| W3 rested creep 5–15 s / 15–30 s, mm/s | 7.81 / 5.91 | 7.81 / 5.91 | 0.35 / asleep | 0.35 / asleep |
| W3 awake pieces / tick | 730 | 729.6 | 641 | 641.1 |
| W3 resets / push changes per tick | 0.51 / 56.8 | 0.51 / 56.8 | 0.26 / 9.3 | 0.26 / 9.3 |
| W3 turned-axis share | 0.832 | 0.832 | 0.0004 | 0.0004 |
| W3 arm M held | 0.832 | 0.832 | 0.715 | 0.715 |

The final form matches arm F on every reading compared, to the digits printed, and this base
matches the experiment's base the same way. The experiment's repeats were equal on every count, so
its repeat spread is zero on counts; the match is inside it. W1's go line (−20 % or more) and W3's
(15 s or less) are met, as the experiment found. One drive each; the W3 time is one draw from the
spread the experiment measured across felling times (7.6–127 s under F).

The turned-axis share falls because the warm start no longer misses, not because the directions
stop turning: on W3 the share of warm points whose first direction turned by 135° or more between
ticks is 0.25 on base and 0.44 on the patch. The directions are still solver noise at rest; they
are now harmless.

## The upstream draft

`upstream/avian-friction-warm-start-turned-basis.md`, matched to this patch: the defect, the fix
as a diff generated from the pristine crate (`diff -ruN`), every other use of the field and why it
stays right (the normal reversal added), the witness as the game runs it, and the measured effect.
The diff applies to the published crate (`patch --dry-run`, MEASURED); the library compile check
was not run (the draft says so; the README row too). Upstream `main` was read again on 2026-12-02:
`store_contact_impulses` still stores the components and `generate` passes them on unchanged. No
local paths, no names; not sent.

## What looked wrong in the experiment's reading

- Nothing in its numbers: both builds reproduce its base and F rows on every reading compared, to
  the printed digit (table above). Its claim that the world is tick-deterministic held across this
  lane's builds, so arm F's second field and switch changed no world field either.
- The normal reversal within a pair is a second way the `Vec2` went wrong, beside `flip`; the
  experiment named only `flip`.
- The draft's witness was "DERIVED, not compiled here"; the guard now runs it, and the mutant that
  re-applies components shows the X impulse landing along Z, as the draft said.
- `contact_transfer`'s module doc described the stored friction as "in a basis it does not store";
  true for 0.8.0, stale under F.
- Arm F still stored and copied the old `Vec2` beside the new field; nothing read it with F on, so
  dropping it changed nothing (the reproduction above).

## Unknowns

- Tanks. Every 3D contact's friction warm start changes, a tank's hull on the ground and its belt's
  surface adapters included (they mirror the projected warm impulse). The track tests pass; the
  scorecard's three resting-friction law checks read the same on `main` and on the tip (the slope
  failure is `main`'s, backlog row `driving-19`); its other lines and the probes were not compared,
  and no one has driven the patch. A drive feel
  change, if any, is an observation for the owner.
- What it costs or saves on the hosted allocation; nothing here is timed.
- What it looks like; no capture.
- The library compile check of the draft against the published crate.
- The experiment's own unknowns stand: what keeps a still pile awake once the creep is gone, why
  the gain sits at one breach, and the spread of a pile's time to sleep.
- `.agents/lenses/backlog.md` has no row naming a file this lane edits.
