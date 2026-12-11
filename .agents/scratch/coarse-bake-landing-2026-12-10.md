# Coarse bake landing, 2026-12-10 (fix round 2026-12-11)

Subject: the game's environment destruction model, game state only: how a building's walls and
timbers are cut into the chunks the server simulates. MEASURED: a bake, test or run named here;
DERIVED: inputs named; READ: a file or another report.

## Kinds, values, owner, decisions
`tools/src/construction/spec.rs`: a building's masonry is cut at `BUILDING_PITCH_M` 0.8 m
(`Resolution`; its doc gives its two reasons and their scope), and its timber members bake whole
(`BuildingCut::Whole`, the carry law's reason stated there once). D1: `BuildingCut` is `Whole` or
`Planar { keep_share }`; `Cells`, `BUILDING_CELL_M` and the timber's stretch Tastes are gone. The
pitch cuts house_1, hall_1, wall_brick, _long, _corner, _double and wall_boards' plinth; the arms
bracket it: _fine 0.15 m, _coarse 1.6 m. fir_1 keeps its cut. Open: destruction-26, on the pitch.

wall_boards' sill, posts and boards take `Building(Whole)` for consistency with the buildings'
timber, in fewer, far heavier pieces, not because they are carried. By the track plan's
ρ = L / (m_e ω² t) (L 12.4 kN, ω² 91 kN/m per kg, m_e 0.15 to 0.22 of the mass, t the least
extent), from the baked masses (DERIVED): a flat board (17.9 kg, 25 mm) 1.4 to 2.0, past the edge;
a post (11.0 kg, 100 mm) 0.56 to 0.83, astride the measured pass 0.58 and fail 0.76, where the
review took about 7 kg (ρ ≈ 1.1); the sill (44.8 kg, 100 mm) 0.14 to 0.20. The wall is a limit.

## Bakes, MEASURED (`bake-constructions`; before: the files at the base)
Chunks, joints, anchors, bytes: house_1 1,077 → 100, 3,240 → 245, 76 → 24, 920,284 → 84,292;
hall_1 1,007 → 458, 3,436 → 1,740, 108 → 77, 939,167 → 465,453. Chunks, bytes: wall_brick 456 →
32, 390,908 → 25,524; _long 669 → 50, 575,315 → 40,021; _corner 569 → 34, 480,845 → 26,492;
_double 812 → 65, 915,703 → 65,590; _coarse 72 → 6, 58,519 → 4,401; wall_boards 222 → 25,
192,045 → 25,683; _fine and fir_1 +17 bytes, the run. D1 against the lane's first bake: house_1
none (each timber element was one chunk already); hall_1 459 → 458 chunks, 1,742 → 1,740 joints,
466,162 → 465,453 bytes (west/board_15 now whole); wall_boards 145 → 25 chunks, 494 → 91 joints,
126,393 → 25,683 bytes, lightest piece 0.22 → 11.0 kg. Lightest chunk shipped: 3.9 kg (_fine).

## Observations moved out of `BUILDING_PITCH_M`'s doc (READ)
A hull over house_1's settled heap rose 0.139 m at 0.8 m, 0.200 m at 0.5 m and 0.132 m on the
base's bake, twelve starts each (`coarse-chunks-look-2026-12-07/heap-table.txt`). Face-on on the
wall-release build, it ran 1.08 m/s at +1 s at 0.8 m, 0.07 m/s at 0.5 m
(`wall-release-build-2026-12-10.md`, "Kill line 1 restated, and the coarse bakes").

## FORMAT 9 and the format revision
`Element.run`, an element's level way (fir_1's +X), is held to `schema::is_unit` by the spec and
the load gate; the view reads it (view-26 closed). `format` is a `Revision`, read second: "format
8 where this build reads 9; rebake it (`bake-constructions`)". The map digest folds every
construction's bytes and no replicated type carries an element (READ): `PROTOCOL_REV` stays 110.

## Tests (fixture data; no count pinned)
Breakage probes enter along `Element::outward`. The fold tests take the shipped construction cut
finest (wall_brick_fine today), asserted finer than the house's mean cell, as the game crate
cannot read the tools' pitch. The mesh check's turn bound is derived (view-27 closed); the map
spawn test expects the joints under a site's cut cracked and separated. Ran once a round, green:
fmt, CI clippy, the targeted tests and readers with the three tree guards (596, then 312), the
tools package's (52, the shipped-bytes check among them), the server check.

## Smoke (MEASURED unless READ; one release run each on the owner's Mac, local and indicative)
`run_ram.sh` (coarse-chunks look) into house_0026; one server ERROR each, the known `ClearColor`.

| bake | fallen of 100 | server tick over the house's 203 ticks: mean, p95 µs | over the run |
|---|---|---|---|
| prototype 0.8 m, before the wall release build (READ, `ram-table.txt`) | 74 | 3,265, 4,156 | |
| the lane's first | 98 by 11.7 s, 99 by 16.8 s | 3,434, 3,936 | 1,782, 3,535 |
| after D1 (house_1 unchanged) | 98 by 11.9 s, 99 by 16.9 s | 3,495, 4,016 | 1,811, 3,607 |
