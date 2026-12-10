# Coarse bake landing, 2026-12-10

Subject: the game's environment destruction model, game state only: how a building's walls and
timbers are cut into the chunks the server simulates. MEASURED: a bake, test or run named here;
DERIVED: inputs named; READ: a file or another report.

## Kinds, values, owner, decisions
One cell for every building, in `tools/src/construction/spec.rs`: `BUILDING_PITCH_M` 0.8 m
(masonry, `Planar`) and `BUILDING_CELL_M` 0.571 m (timber, `Cells`; 0.15 × 0.8 / 0.21, DERIVED),
both `Resolution`: the lightest piece the solver carries a push through and the server's cost per
collapse (`coarse-chunks-look-2026-12-07.md`, `wall-release-build-2026-12-10.md`, READ). One owner,
as every kind takes it for the same reason: a house spec states only its break look (`BuildingCut`),
a wall the buildings' cut or its own (`WallCut`); code, as the two generators are its only readers.
It cuts house_1, hall_1 and the proving walls that read against a house (wall_brick, _long,
_corner, _double, wall_boards' plinth), which the map places. The cut-independence arms bracket
it: wall_brick_fine 0.15 m, wall_brick_coarse 1.6 m (twice the cell, about five cells along its
8 m leaf and two up, DERIVED). Kept: wall_boards' timber (0.1 m), fir_1 (trees are out of scope).
Against the brief: the proving walls moved with the houses, as the map places them; destruction-26
names the parked landing law, so it stays open, re-sited to `BUILDING_PITCH_M`.

## Bakes, MEASURED (`bake-constructions`; before: the files at the base)
Chunks, joints, anchors, bytes: house_1 1,077 → 100, 3,240 → 245, 76 → 24, 920,284 → 84,292;
hall_1 1,007 → 459, 3,436 → 1,742, 108 → 77, 939,167 → 466,162. Chunks, bytes: wall_brick 456 →
32, 390,908 → 25,524; _long 669 → 50, 575,315 → 40,021; _corner 569 → 34, 480,845 → 26,492;
_double 812 → 65, 915,703 → 65,590; _coarse 72 → 6, 58,519 → 4,401; wall_boards 222 → 145,
192,045 → 126,393; _fine and fir_1 +17 bytes, the run. house_1 is the prototype's 0.8 m bake
(`b5c49693e`) but for the run and format; each of its timber elements is one chunk.

## FORMAT 8 → 9, and the wall release build
`Element.run`: the level way an element is laid, `(x, z)` unit, stated by its generator (fir_1's
+X, its certificate re-stamped), refused unless unit at the spec and the load gate; the view reads
it, not its hull's longest level edge (backlog view-26 closed). No replicated type carries an
element and the map digest folds every construction's bytes (`map.rs`, READ): `PROTOCOL_REV`
stays 110. Rebased on `58cbd88d3`, one conflict (the backlog's destruction-26 row); `footings`
and the view's derive call needed no change. A site is now born with the joints under its cut
parted, and the map spawn test still expected none: main fails it at `58cbd88d3` (CI run
48555007573, READ), and this lane's bake fails it too (MEASURED); it now expects exactly those.

## Tests (fixture data; no count pinned)
- Map spawn: parted exactly where its site's cut parts (`Structure::born_parted`), not nowhere.
- Breakage: fixture chunks are three a level site leaves clear; the gone-chunk probe stops a disc
  radius short of the far face (the pier abuts a wall); the hole line takes a thousandth of the
  pool, its cylinder narrower than the ball; the soil test lifts the house till one chunk's lowest
  corner lies half the ground line under. Sandbox wall: it frees the connected run of top chunks.
- Relief: at this cell the hull planes leave no house face free to fold (MEASURED: not refused at a
  tenth or at the relief's amplitude; the steep relief drew no held face near folding), so the
  fold tests read wall_brick_fine: the gate now guards only finer cuts.
- View: the bare house swaps its brick for spruce grown upright; a level face's tangent follows the
  run; a non-unit or skew run is refused. Rubble yard: 12 of house_1's pieces, three a row, 1.55 m³
  and 2,853 kg, where 108 held 1.52 m³ and 2,813 kg at the old cut (DERIVED, the bakes).
- Ran once, green: the game crate's targeted tests and readers with the three tree guards (511),
  CI clippy, the server check, `cargo fmt --all --check`, the tools package's tests.

## Smoke (MEASURED; local and indicative, one release run on the owner's Mac)
`run_ram.sh` of the coarse-chunks look, shipped bake: the client joined, its tank spawned and drove
into house_0026 (one server ERROR, the known `ClearColor` extract at start). It lost 98 of 100
chunks by 11.7 s, 99 by 16.8 s; server tick over its 6.3 s window (203 ticks) mean 3,434 µs, p95
3,936 µs, whole run 1,782 and 3,535. The prototype's 0.8 m run before the wall release build
(READ, `ram-table.txt`): 74 of 100, mean 3,265, p95 4,156 µs.
