# Coarse bake landing, the six lenses and the fix round (2026-12-10)

Subject: the game's environment destruction model, game state only: the resolution at which
buildings and walls are cut into the chunks the server simulates. This file reviews the lane
reported in `coarse-bake-landing-2026-12-10.md`, at its tip `4cfc78da2`. One reviewer applied each
lens to both commits. Line numbers are at that tip.

Base-truths, error-handling and parallel-work pass. Brevity, code-branching and testing do not.
Each item below states its decision. The lane fixes every item in an item it edits (the ratchet).
Items marked "routed" go elsewhere instead.

## D1: the buildings' timber bakes whole (the orchestrator's decision)

Three findings meet at the timber cut:
- **Code-branching blocks** on `BuildingCut::Whole` and `PartCut::Whole`, which only tests build.
- **Brevity blocks** on `BUILDING_CELL_M`, which is the pitch worked out by hand
  (0.15 × 0.8 / 0.21).
- **Base-truths calls that ratio a retrospective calibration.**
  - Its reasons were scale facts of the first authoring, and neither stated reason fixes the value.
  - At 0.571 m the cell is wider than every shipped member's section. A member keeps a cutting site
    only by the luck of where sites fall: about 3 % of grid cells for a roof board (DERIVED).
  - The result, MEASURED: house_1 bakes its 28 timber elements into 28 chunks, and hall_1 bakes 71
    into 72.
  - The two `stretch` Tastes name a look that the bake no longer draws.

Deriving the cell from the pitch would keep a number that never states its real job: keeping the
members whole. The decision states the job instead.

D1 is provisional. On 2026-12-11 the owner pointed out that whole members make a long board
impossibly resistant to snapping. A solver limit should not decide how strong wood is. The
reversal, a timber cut whose bonds carry wood's own strength, is #436. It waits on the track
contact design that carries light pieces (#354).

The decision as landed:

- **`BuildingCut` holds `Whole` and `Planar { keep_share }`.**
  - `BuildingCut::Cells`, `BUILDING_CELL_M` and the timber `stretch` Tastes go.
  - The timber parts of house_1 and hall_1 say `Whole`: their plates, their roof, and hall_1's
    `roof_frame`.
- **The reason is stated once, at `BuildingCut::Whole`, as a Resolution: the solver's carry law.**
  - A whole member is the lightest timber piece the shipped buildings hold: house_1's roof board,
    29.6 kg (MEASURED).
  - The track slice 2 plan derives that board to be on the edge of the range the solver carries
    (`track-slice-2-landing-plan-2026-12-10.md`, decision 2).
  - A cut member is lighter, so it lies further out.
  - Scope: the reason is derived for the shipped timber sections. A new section must pass the carry
    check.
- **`wall_boards`' sill, posts and boards take `Building(Whole)`.**
  - Their own 0.1 m cells were a look labelled as Resolution (base-truths 4).
  - Their pieces lie far outside the carried range: the lightest is 0.22 kg (MEASURED).
  - Whole members do not bring the whole wall inside that range. The fix round derives ρ from the
    baked masses (DERIVED, by the slice 2 plan's form):
    - a 25 mm board, 17.9 kg: ρ 1.4 to 2.0, past the edge;
    - a post, 11.0 kg: ρ 0.56 to 0.83, astride the measured pass (0.58) and fail (0.76);
    - the sill, 44.8 kg: ρ 0.14 to 0.20, inside.
  - So the wall is named as a limit, like the plan's instruments below the cell. The move is for
    consistency with the buildings' timber, and for far fewer, heavier pieces: 145 chunks become 25,
    and the lightest goes from 0.22 kg to 11.0 kg (MEASURED).
  - `WallCut`'s doc drops "a member's own section".
- **Any cut arm left with no shipped user goes**, with its check and its tests' arms. For example,
  `PartCut::Cells` goes if only `wall_boards` used it. `Pattern::Whole` keeps a shipped user, which
  settles code-branching's pre-existing item.
- **Re-bake**, then re-read the report's counts and state D1's visible change:
  - house_1: none;
  - hall_1: its one split board is whole;
  - the boards wall: its members are whole.

## Blocking

**B2. The unit-direction rule is written three times** (brevity; base-truths 6).
- Write one `pub fn` in `schema`, beside its own dimensionless Resolution. Its reason: the writer
  rounds to a micrometre, then to f32. Its doc says once that NaN fails the comparison.
- Three callers use it: `SurfaceFrame::is_valid`, `ConstructionAsset::check` (normals and runs) and
  `ConstructionSpec::resolve`.
- The `is_finite` clauses beside each call go.
- `PLANE_TOLERANCE_M` goes back to bounding lengths only.

**T-B1. Backlog row view-27 is left open** (testing).
- The lane edits `relief.rs`, so the row closes in this change.
- Either derive `assert_drawn`'s bound from `Relief::rounding`, or assert the fan triangles by
  construction.
- If verification shows there is no defect, delete the row and give the reason in the commit.

## The ratchet: take all of these

Error-handling:
1. Read `format` before the full parse, so a stale file is refused as "format 8 where this build
   reads 9; rebake it (`bake-constructions`)". Add one test that feeds in a FORMAT 8 text. (N1)
2. Name the fix once, at each caller. `ConstructionLibrary::load` adds "rebake it
   (`bake-constructions`)", and the per-message copies in `check` and `check_anchors` go. (N2)
3. Add a `const` assert beside `BUILDING_PITCH_M` that it is finite and positive. (N3)
4. The three `House::check` refusals name their field and their fix. (N4)
5. `resolve` refuses a Planar part whose run lies along its cut's depth, naming the run and the
   fix. (N5)

Brevity:
6. The five wall specs' repeated cut comment goes; `WallCut`'s doc owns it. (N1)
7. The fine and coarse arms' labels give one reason each. (N2)
8. Inline `house.rs::plan`. (N3)
9. `house.rs::framing`'s comment goes back to "A member's grain runs along its length." (N4)
10. `bare_house` and `shipped_house_of` share one table-rename edit, and `bare_house`'s doc is made
    true. (N5)
11. The sandbox wall test calls `fracture::bound::across`, made `pub(crate)` or a `Joint`
    method. (N6)
12. One `generated()` helper replaces the copied setup and the needless bake of every spec. (N7)
13. Fix the three repeated wordings: `BUILDING_PITCH_M`, `Piece::run` and `fixture_chunks`. (N8)
14. `BAKED_BYTES_MAX`'s doc says the byte limit bounds every cut, and that `BUILDING_PITCH_M` holds
    the buildings' reasons. (Also base-truths 7.)
15. The old sense of "run" in `assemble` and `certify.rs` becomes "range", as in `schema.rs`.

Base-truths:
16. `BUILDING_PITCH_M`'s doc keeps its two reasons, with the readings that follow the cell: the
    tick, and the pieces over kill line 1's speed. The hull's rise over a heap and the face-on stall
    move to the report as observations. (2)
17. The doc names the scope of the carry reason: it is derived for the shipped masonry, and a new
    material or thickness must pass the carry check. (3)
18. Label the bare numbers in the tests the lane writes or edits. (5)
19. `Element::run`'s doc states the standing case: fir_1's trunk, `+X`. (8)
20. Restate the docs that this re-bake made false:
    - `LOOSE_GAP_M` and `SEAM_IMPULSE_NS`, in class terms. Recheck the latter's margin against the
      lightest shipped chunk after D1.
    - The paragraphs of `construction-destruction.md` that still give the 0.21 m house_1 bake as
      current.
21. Where a reader takes a wall's outward axis from `Block::thinnest`, it reads run × Y instead.
    That covers `sandbox/wall/baked.rs::wall_cut`, `dev_capture/wall.rs::the_wall`, and the edited
    breakage tests if they do the same. `thinnest`'s doc stops claiming that a wall's thinnest axis
    is its thickness, and the function goes if it loses its last caller.

Testing:
22. The headless test also asserts that `separated` equals `born_parted()`. (N1)
23. The endless-cut case moves to a piece with an infinite `size_m`, refused naming `size_m`.
    `PlanarRule::check`'s `pitch_m` and `keep_share` refusals get their own cases beside it. (N2)
24. Restate `FIXTURE_HOUSE`'s doc. `fastening_follows_the_joins_never_the_pattern` asserts, in each
    arm, the seams its pattern cuts and the attachments its joins make, over D1's patterns. (N3)
25. The fold tests choose their corpus by class: the shipped kind with the smallest mean relieved
    cell, asserted finer than the buildings' pitch. (N4)
26. The collider test asserts its premise, that there are more chunks than elements, as a labelled
    premise. (N5)
27. The contract test's doc says "chunk range". (N6)

## Routed
- **Parallel-work's two pre-existing P3s** go to #416 as one comment, because both wait on its
  hosted measurement of the coarse bake:
  - the workload range of the bounded-contact thresholds;
  - the serial rebuild at each battle boundary.
- **Base-truths 3's guard scope** goes into the track slice 2 brief: the guard reads every shipped
  building's lightest piece, per material.
- **Code-branching's scratch records:** the coarse-chunks note now says its switch never landed
  (main `fa9d096a0`).

**Re-check:** one reviewer goes over the fix commits under all six lenses.

## Re-check of the fix round (`4cfc78da2..1c678b3d2`)

Two reviewers re-checked the round: one under base-truths, code-branching and error-handling, the other under brevity, testing and parallel-work. Both pass, and nothing blocks. The lane takes the items below in one last round. They are small, and each sits in an item the lane edits or is a consequence of its own change.

1. `Element::outward`'s doc covers the centred case: an element on `middle` has no outward side, and gets the run turned a quarter.
2. The relief refusal in `relief.rs::across` states what must change and drops its cut-off fix. The loader names the rebake.
3. The refusals that now read "rebake X; rebake it" at the loader state what must change and drop the verb. These are in `bondsolve.rs`, `attachments.rs` and `breakage.rs`.
4. `sandbox/wall.rs::layout`'s `expect` names the rebake, as item 2 asks of every caller.
5. "Pass the carry check" names the gate's owner: the track slice 2 guard (#354), not yet on main. This applies at `BuildingCut::Whole` and at `BUILDING_PITCH_M`.
6. `wall_boards`' header names it a limit of the carry law, like the plan's instruments. The deleted cell and the edit-history phrasing go.
7. Item 18, finished: the tolerances in `a_planar_cut_runs_through_the_depth_and_leaves_no_sliver` and the pose in `a_house_spawns_one_ballistic_collider_per_element` are labelled.
8. `Joint::across` matches both sides and panics otherwise, naming the chunk and the joint.
9. One `written_run` helper, which `assemble` writes and `resolve` checks.
10. `SQUARE`'s doc points to `fracture::UNIT`'s reason instead of restating it.
11. One `shipped_house_path()` replaces the six copies of the house path literal in `src/construction.rs`'s tests.
12. The anchor test calls `schema::is_unit`.
13. The report says why the fold tests' premise compares against the house's mean cell: the game crate cannot read the tools' pitch.

Logged, in items the lane does not edit:
- The redundant `is_finite` in `tools/.../fracture.rs::Pattern::check`. That file's row destruction-01 waits on a cutter fix.
- The bare `1.0e-9` in `geom.rs::Polyhedron::certify`.
- The face-normal check in `Block::is_solid`, which uses glam's own tolerance.
