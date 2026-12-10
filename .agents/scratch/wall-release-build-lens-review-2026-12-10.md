# Wall release build, the six lenses and the fix round (2026-12-10)

Subject: the game's environment destruction model, game state only: how a rammed masonry wall's
cells give way, how freed blocks first move, and how the soil holds a chunk. This file reviews the
build of `wall-release-build-design-2026-12-10.md`, reported in `wall-release-build-2026-12-10.md`,
at its tip `e612621b8`. One reviewer applied each lens to every commit. Line numbers are at that tip.

Base-truths, code-branching and parallel-work pass. Error-handling, brevity and testing do not.
Each item below states its decision. The lane fixes every item in an item it edits (the ratchet).
Items marked "filed" go to GitHub instead.

## Kill line 1: the orchestrator accepts the build

The restated line's energy clause fires on all 36 runs, build and stock alike. Its threshold is
0.01 J, but its own reading misses the work at a piece's contacts by a median 10 to 16 % on the
build and 2 to 10 % on stock. So it cannot tell the two arms apart, and its firing is a fault of the
instrument, not of the build. The speed clause does tell them apart: 7 pieces over the line on the
build against 14 on stock. The end-on plug no longer gains from the hull: it leaves at 12.4 to
13.1 m/s, against 14.1 to 26.9 m/s on stock. Kill lines 2, 3 and 4 are not seen. The owner's eye in
play is the remaining judge, with two things to watch:

- the face-on near-stall at 0.5 m (the hull at 0.07 m/s near +1 s in two of three starts);
- the plug's exit, which is close to 2V: that is restitution's question, backlog destruction-19.

## Blocking

**E1, a seam-foot index passes the receipt gate and then fails in the client** (error-handling).
- **Where:** `breakage.rs` `Layout::admits` and `Entry::admitted`.
- **What is wrong:** the gate admits any index below `joints + chunks`. `Built::joint` then fails
  in the client when `structure.foot(c)` is `None`. That is outside input reaching a broken
  invariant.
- **Decision:** `Entry::admitted` takes each ordinal's site. It admits a seam-foot index only
  where that site built a foot, and otherwise refuses with a typed `EntryError` naming the
  construction and the chunk; `receive_ledger` passes the site. Add the case to the receipt test
  (`a_peer_entry_the_map_cannot_hold_is_refused_at_receipt`). The messages in `Built::joint` and
  `Live::recorded` say the gate holds the invariant. Fix `net/construction.rs` l.11: whether a
  seam foot exists depends on the site.

**E2, `seam_foot` has one outcome and one integral** (error-handling B2; code-branching 2;
brevity 4a).
- **What is wrong:** `Patch::face(..).ok()?`, `try_normalize()?` and the outline's
  under-three-points exit all class a chunk `Buried` silently. `seam_foot` also integrates the
  outline's area and centroid with the same fan as `Patch::face`, then calls `Patch::face` on that
  outline anyway.
- **Decision:** one convex-outline integral lives in `bondsolve`. `Patch::face` checks against it,
  and `seam_foot` fills its joint from it. If a footed chunk's cut always has area (its part above
  the ground is solid), `expect` on that invariant and name the chunk. If a degenerate cut is
  reachable, it gets its own named outcome in the classing: the design table and `Footing`'s doc
  state it, and the report counts it. Either way, no `.ok()?`.

**R1, the record's joint space has one owner** (brevity 1; error-handling N4, and its
pre-existing `local_cracks`).
- **What is wrong:** `joints.len() + chunks.len()` is written four times, the decode twice and the
  encode once, and the fact is restated at 8 prose sites. Separately, `wire(j) as u16` narrows
  unchecked.
- **Decision:**
  - `Layout` owns the count and the decode, and `Built::wire` stays the one encoder, returning
    `u16` through one `try_from().expect()`.
  - The numbering is stated once, in the owner's doc; the other sites name it.
  - Make law and wire indices impossible to mix where the record is read; a newtype is the
    expected form.
  - `sandbox/wall.rs::local_cracks` compares `Event::Crack(j)`, now a wire index, with a law index.
    Fix it, since this lane changed what `Crack` carries.

**T1, the replica test drives the shipped path** (testing B1).
- **What is wrong:** `a_replica_derives_a_footed_departure` rebuilds the derivation in a closure.
  Two mutants survive the whole suite: `derive_from_record` copying the record's vectors (which
  drops births), and a law/wire swap in `Live::shape()`.
- **Decision:** build the replica with `composed_at(true, &kind, pose, Site::Terrain(&grid,
  pose))` and the authority at ordinal 3. Feed the authority's entries into `Record` in two
  updates, so the second derivation starts from `Live::shape()`. Compare `live.state` (fate,
  cracked and separated, births included). The level-site panic may stay a direct call. State in
  the report that both mutants now fail.

**B2.** `reaction_bound::limit`: its doc keeps the contract and names the module doc for the law.
The inline comment keeps only "the root lies under `found`, where the `min` holds it against
rounding".

**B3.** `fracture::incident` becomes `pub(crate)`. `breakage::footings` and `Hulls::new` call it,
instead of each building the incidence by hand.

**B4.** `Block::is_solid` reads its volume from `Block::moments()` after its ring checks.

**B5 (brevity 5; code-branching 1; error-handling N1).** Delete `Default` from `Footing` (with
its `#[default] Clear`), `Structure` and `Chunks`. `Geometry::default` and `Rows`' `Default` are
then used only by the hulls fixture, which names `Geometry::CircularFixture`, so they go too.

## The ratchet: non-blocking findings in items the lane edits

Error-handling:
- **N2.** `narrow_phase::touching_distance` reads `PhysicsLengthUnit::default()`. This lane made
  the module the owner, so it owns the unit as well: the game installs the same value the function
  multiplies by.
- **N3.** In `Over::part`, name the legitimate absence beside the `joint_face` skip (a face under
  the ground). A chunk-to-chunk joint not under the cut that finds no face gets an outcome.
- **N5.** `Layout::of`'s wire refusal names its fix, and its doc stops saying "chunks or joints".
- **N6.** In `prepare_reconcile`, name the skipped view-mesh child.

Code-branching:
- The assert message at `breakage/tests.rs:4049` becomes "no corner of the base cube lies over the
  ground line" (testing N5 too).
- `construction.rs:308`, `spawn`'s doc: "which foots each chunk by its corners
  ([`breakage::footings`])".
- `tests/avian_child_pose_churn.rs:48` and `tests/avian_narrow_phase.rs:584` install
  `narrow_phase::config()` rather than their own copies.
- `a_freed_footed_chunk_is_its_part_above_the_ground` asserts the one step the harness fixes.

Base-truths:
- **1.** Name design residual 5's stand-in at the `Joints` doc or `Structure::under_cut`, and in
  `a_footed_cell_gives_at_its_foot`'s doc. A joint of a footed chunk keeps its whole baked area,
  even where the ground covers part of its face, which errs toward holding.
- **2.** Name residual 6's stand-in at `Over::part`. The anchored seat lies below the cut, which
  lengthens the lever, so the chunk gives earlier in overturning.
- **3.** The damage-model intake reads the whole block: `blast_loads`, `first_chunk`, the blast
  stops, the line spans, `nearest_chunk` and `holes_of`. State that exception and its reason once,
  and correct the three docs that say "in every law": the module doc l.13, `Footing::Footed`, and
  `strength-limited-contact-design-2026-11-21.md` l.155.
- **4.** Label the four bare test tolerances `Resolution`, with reasons: `fracture.rs:2457` and
  `:2485`, `breakage/tests.rs:5238`, and `bound/tests.rs:392-393`.
- **5.** `net/ram/structure.rs:182` reads the site's chunk rows. Make its share of matter above
  grade the one definition review F5 asked for, or state in the report why it stays.

Testing:
- **N1, a footed part's contact hull.**
  - In the footed test (zero gravity), assert the piece rests over its first ticks.
  - Extend `contact_hulls_set_back_only_joint_faces_by_the_contact_gap` to a sited kind's
    `Live::parts`.
  - The energy test parts a footed chunk's joints first, or its skip states the true reason (the
    fixture writes fates without parting joints).
- **N2.** A sited fixture for `felling::supports`: a seam-footed chunk is a support, and is not one
  once its foot is separated.
- **N3.** Delete `past <= held * APPROACH` in `an_overdraw_is_spent_at_the_next_biased_solve`, and
  state the bound in the doc.
- **N4.** `debris/crumble/tests.rs:34` `released_part()` reads `structure.block(c, &layout.blocks)`.

Brevity:
- `Built::face` and `Built::bond` use `Rows<Face>` and `Rows<Bond>`, so the "kind's rows, then the
  site's" indexing has one owner.
- The born-parted rule is written once, for `under_cut`, `State::new`, `Live::shape` and
  `Live::recorded`.
- `Over` becomes a function. Drop the `on_cut.clone()`, and turn the `match` on a bool into an
  `if`.
- Each repeated doc phrase is said once: "shared by every site of the kind", "as baked: every
  chunk clear", and the seam-foot literal.
- The kind's law state (`Built::new`, then `on_level`, then `at_rest`) is derived by one function,
  for `ConstructionKind::new`, `landing_slab` and `geometry_fixture`.
- Tests:
  - one fixture function for the footed two-course wall and its seam-footed chunk;
  - one clear-chunk picker;
  - one shared xorshift64* test stream for the three copies;
  - the energy-identity block as one case table;
  - `planar_ground`'s grid side stated once.
- The scratch folder holds the probe once, plus a patch.
- `Hulls::push`'s doc, `&[bool]` for `burying`, and `a_relax_solve_takes_nothing_back`'s doc
  restating the module doc's reason.
- The two `Standing` asserts that share a message stay as they are: a shared predicate saves no
  lines.

## Filed or left

- **Filed:** every Battle re-sites all 717 placements serially inside an exclusive command. Commit
  4 grew this from 330 to 588 ms (MEASURED), and the work could be done once at load.
  Parallel-work, in files the lane does not edit.
- **Moved to issues by the orchestrator, beside the merge:** the backlog rows on the lane's files
  that need a law, a cause or a hosted price: destruction-02, -13, -19, -20, -21, -22, -47 and -49,
  and sim-step-04.
- **Left for the coarse-bake lane:** view-26. It needs a FORMAT bump and a re-bake of every
  construction, which that lane does.
- **Fixed in the lane after all:** the stale citations of destruction-07 and -24 in `bounded.rs` and
  `bounded/tests.rs`. Each points at the place its row moved to (commit `8f2111eec` lists the moves;
  destruction-07 went to #416), or the citation goes.

## Re-check of the fix commits (`959683f61`, `46a09969e`)

Error-handling, brevity, testing, code-branching and parallel-work pass. Base-truths does not
pass, because of one blocking item. The lane fixes every item below in one more round.

**Blocking. A1, a joint born parted under the cut keeps its contact** (base-truths).
- **What happens:** `State::contacts` drops separated joints, and the birth rule separates every
  joint under the cut. The scab law (`fracture::scab`, fed by `breakage::blast_loads`) then reads a
  footed chunk's whole bottom face as free, though that face rests on buried masonry in the soil.
  A burst on the chunk's top can throw a scab out of that face. Stock counted the joint as a
  contact. The design (l.57) and `under_cut`'s doc both say that no law reads the birth.
- **Decision:** a joint born parted under the cut loses its hold, not its contact. Soil holds both
  sides of it, just as a crack opens tension but not contact. `State::contacts` counts an
  `under_cut` joint as touching while both of its chunks stand.
- Check every reader of `State::contacts`, and keep "touching" meaning the same for each. A freed
  footed part must not stay in contact with the buried chunk below it.
- `under_cut`'s doc and design l.57 name the readers that see the birth.
- Add a test: a burst on such a chunk's top throws no scab off its bottom face. The mutant reads
  the birth as an open face.

**The ratchet: non-blocking items in edited items.**
- **Testing 1.** The receipt test admits a seam foot its site built. Use a construction on the
  footed wall's slope, assert that a `Separate` for one of its feet reaches the `Record`, and keep
  the existing refusal. Today a gate that reads the kind's level structure, or one that refuses
  every seam foot, passes the whole suite.
- **Testing 2.** The overdraw test's doc says "by at most that substep's work".
- **Brevity 1.** One `rests(world, piece)` serves both
  `a_freed_footed_chunk_is_its_part_above_the_ground` and
  `settled_freed_matter_rests_within_avians_rest_window`.
- **Brevity 2.** `Structure::seam_footed` yields `(chunk, foot)`.
- **Brevity 3.** `Footing::Buried`'s doc stops repeating `seam_foot`'s condition. The overdraw
  test's doc points to the module doc's **Work** instead of restating it.
- **Brevity 4.** `Built::wire` decodes through `Rows`' indexing, and takes the baked count from
  `structure.joints`.
- **Error-handling 1.** `breakage::footed`'s comment (l.244–246) names all three covered cases: an
  anchor's joint, which holds as baked; a joint to buried matter, born parted under the cut and
  still touching; and a joint to another neighbour, which bears whole as baked (residual 5).
- **Base-truths B.** The one intake statement in `breakage`'s module doc also names its two
  stand-ins: the burst cone share's silhouette (`owner_geometry`), and the scab's free rear area,
  which count faces the soil covers. The orchestrator files the missing truth: a face under the
  ground line is no free boundary and shows no silhouette.
- **Code-branching C.** Rewrite `wall-release-build-design-2026-12-10.md` l.96–108 to match the
  code: `Layout::recorded` decodes, `Built::wire` encodes, and `EntryError::NoSeamFoot` refuses at
  receipt.
- **N3's fact.** `set_back_at_joints` treats a chunk-to-chunk joint on no face as a bug, while N3
  treats it as legitimate: make them agree. Assert the fact the N3 skip relies on (a joint that
  finds no face has no face corner over the ground line), so a broken case panics instead of
  dropping a joint without anyone seeing.

## Final check (`1d3ccd3b2`)

All six lenses pass on A1's fix and the last ratchet items. Three P3 doc items remain for the lane's follow-up: `State::contacts`' doc (an opened seam is no contact), `State::separated`'s field doc (a joint under the cut is born separated yet touching), and one clause in `breakage::footed` naming a joint on no face of the whole block. Lane hashes are as merged; the lane's history was rewritten once to drop a local path from three probe scripts.
