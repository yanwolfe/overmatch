# Terrain supplement, hull posed once per pair: report (game state only)

Subject: the game's server physics. The terrain's solid ground supplement finds where a rigid body
(a tank hull, a building block, a loose piece) is buried under the heightfield. Game state only.

Lane D′ of `.agents/scratch/terrain-walk-design-2026-12-01.md`, as amended in "After the second
mind's review". Code: `440f5a63f`, on parent `1620f8ca0`. One file, `src/avian_ext/solid_ground.rs`.
No fork line.

## What changed

- `Posed` and its two inline sizes, `POSED_VERTICES` and `POSED_FACES`: their docs say what they
  hold and why. `Facet::corners` reads them where it posed each vertex and face normal itself.
- `supplement` fills the store at the first triangle that reaches the corner test, so a pair that
  reaches none pays nothing for it. Its doc line on allocation now covers a store that spills.
- An answered triangle returns before `triangle_at_id` runs (design, candidate (c), item 3).
- Unchanged: the bounds fold, the walk and its box, the cursor, the lowest-point test, every float
  expression, the order of faces, ring entries, edges and nodes, the feature ids, and
  `pose.inverse_transform_point`.

## The comparison as run

The harness was temporary and is not in any commit. It held:
- the old `supplement` and `Facet::corners`, copied verbatim from `1620f8ca0`;
- a dual call in `contacts`, with both paths given a clone of the same parry list;
- a comparison of the two raw lists before conversion, ordered and bit for bit (by `to_bits`).
  It covered length, both subshape ids, subshape poses, `local_n1`, `local_n2`, and every point's
  `local_p1`, `local_p2`, `dist`, `fid1` and `fid2`, panicking at the first difference;
- counters printed to the log.

| World | Calls | Manifolds | Points | Supplement manifolds | Supplement points | Differences |
|---|---:|---:|---:|---:|---:|---:|
| junction-and-house-rubble drive (VALID, 1766 ticks) | 981,300 | 2,837,073 | 5,630,563 | 253 | 989 | 0 |
| house-and-hall drive (VALID, 1925 ticks) | 179,400 | 178,734 | 276,863 | 28 | 112 | 0 |
| `tests::solid_ground` (9 tests) | 10,401 | 100,851 | 260,414 | 46,255 | 204,612 | 0 |
| readers: `track::stop_contacts`, `terrain_grid`, `tests::parry_manifold_witness` (29 tests) | 128 | 1,582 | 1,813 | 6 | 22 | 0 |
| seeded sweep (below) | 160,000 | 1,847,744 | 7,262,909 | 599,970 | 6,309,279 | 0 |

- **The drives.** Both ran with `scripts/aws/drive_price.py local`, the harness in the dev build
  (`--features dev_ui,bitprobe`) and the brief's levers. They printed every 100 calls and at every
  call with a supplement, so each drive's count is its last print and its total is at most 99 calls
  more. Every call was a server call: the clients' logs hold none.
- **The tests.** They printed at every call, so their counts are exact. The design's expected drive
  yield was about 277 buried triangles and about 1,000 supplement points. The drives gave 281 and
  1,101.

### The sweep

- **Pairs.** 80,000 seeded poses, each in both pair orders: 160,000 pairs.
- **Fields.** Four noise fields of 17 × 17 nodes at 1.5 m, with heights uniform in ±0.6 m. The
  field sits at the origin, or at a random offset and yaw.
- **Bodies.**
  - Cuboids, 25 %.
  - Prisms with vertical sides, 3 to 24 sides, 25 %.
  - Hulls of 4 to 80 random points on an ellipsoid, 50 %.
- **Turns.** Each kind about a quarter of the pairs:
  - uniform random;
  - yaw only;
  - yaw over a tilt of 0 to 8 × 2⁻²⁴ rad;
  - one face's normal turned horizontal in exact arithmetic, under an arbitrary spin about it.
- **Depth and reach.** The body runs from its bottom 5 cm over the highest ground under its vertices
  to its top 0.5 m under the lowest. The reach is uniform in 0 to 0.1 m.

During the proof the inline sizes were 8 and 6. Inline or spilled, the store holds the same values;
the final sizes change only where it lives.

| Yield | Pairs |
|---|---:|
| tested at its corners (the store filled) | 157,788 |
| the store spilled to the heap | 112,548 |
| a buried triangle | 121,218 |
| two or more buried triangles | 108,734 |
| a hull-vertex corner | 119,118 |
| an edge crossing | 120,232 |
| a node under a face | 69,552 |
| a manifold of two or more points | 120,836 |
| largest hull | 80 vertices, 153 faces |

**Mutant 4.** A face's lower test from a rotation matrix disagrees with the quaternion product in
8,950 pairs, 6,690 of them buried. Mutant 4's output differs in 4,806 pairs. Every one of them is in
the face-turned-horizontal kind. The other three kinds give 0 and 0: under yaw or a tilt of a few
ulps, every term of the posed y scales with the tilt, so the sign never rounds differently. The
fixtures do not distinguish it either. The design's claim that the differential catches a matrix
`lower` stands, but only in poses where a face is vertical to within rounding under a turn that is
not yaw alone.

## Mutants

Each mutant was a runtime arm of the temporary harness, so one build served all of them.

| # | Mutant (new path) | Differential, fixtures (`tests::solid_ground`) | Differential, sweep (pairs differing) | Standing tests, differential off (`tests::solid_ground`, `track::stop_contacts`) |
|---|---|---|---:|---|
| 0 | none | 9 of 9 green, 0 differences | 0 | 16 of 16 green |
| 1 | last supplement manifold dropped | red, 7 tests | 121,218 | red: `a_buried_box_is_held_…` |
| 2 | two supplement manifolds exchanged | red, 7 tests | 108,734 | green |
| 3 | two points of one manifold exchanged | red, 7 tests | 120,836 | green |
| 4 | `lower` from a rotation matrix | green | 4,806 | green |
| 5 | posed points from a matrix | red, 7 tests | 114,474 | red: `a_buried_box_is_held_…`, the corner on a node (the point given twice: an ulp off the node, the node is lifted too) |
| 6 | `lower` of the unposed hull | red, 7 tests | 71,870 | red: `a_buried_box_is_held_…` (a lower corner holds no point) |
| 7 | wrong index: point `v` read at `v + 1` | red, 7 tests | 121,218 | red: `a_buried_box_is_held_…`, `a_supplemented_point_keeps_its_own_warm_start` |
| 8 | wrong index: `lower` of `f` read at `f + 1` | red, 7 tests | 118,590 | red: `a_buried_box_is_held_…`, `the_answer_follows_…`, `a_supplemented_point_keeps_its_own_warm_start` |

- The amendments' three are red under the standing tests: mutant 5, mutant 6 and a wrong index
  (both 7 and 8).
- Mutants 2 and 3 are orders the standing tests do not pin; only the differential sees them.
- Mutant 4 is red only in the sweep.

## Inline sizes

The amendments ask for sizes chosen from corner-tested pairs. These are the hulls each drive tested
at its corners, by (vertices, faces), MEASURED. Each column is the last histogram the drive printed,
every 5,000 calls, so it trails the final count slightly.

| Hull | junction | hall |
|---|---:|---:|
| 6, 5 | 8,708 | 108 |
| 8, 6 | 140,529 | 4,263 |
| 10, 7 | 125,086 | 7,082 |
| 12, 8 | 108,074 | 7,093 |
| 14, 9 | 43,483 | 2,970 |
| 16, 10 | 9,856 | 699 |
| 18, 11 | 420 | 207 |
| 71, 35 | 653 | 2,238 |
| 72, 41 | 532 | 2,092 |

- The two largest hulls are 0.3 % of the junction's corner-tested pairs and 16 % of the hall's
  (DERIVED).
- The sizes are 72 and 41, so every hull the drives tested stays on the stack. That costs about
  0.9 kB of stack a pair (DERIVED). A larger hull spills once per pair, with no cap.

## Gates

- `cargo fmt --all --check`: clean.
- CI clippy (`--features dev_ui,bitprobe`, `-D warnings`): clean.
- Targeted tests of the module and its readers (`tests::solid_ground tests::parry_manifold_witness
  avian_ext terrain_grid track debris`): 561 passed, 0 failed, 15 ignored.
- `check --no-default-features --bin overmatch-server`: clean, apart from two dead-field warnings in
  `src/tank/model.rs` that were there before.

## Met and left

This lane promises no behaviour change, so it fixes nothing it meets.
- `destruction-43`: the shape panic in `contacts` is a late check.
- `destruction-44`: the supplement's cost on the host is unpriced. This lane is the design's answer
  to its dry-pass finding, and the orchestrator closes the row on the two hosted prices.
- `destruction-46`: only the poses are asserted finite.
- The design's two named items:
  - the lowest-point test is exact for a vertex corner only (the amendments' counterexample);
  - the walk's range is half-open at the body's plan extreme.

## Not done

- **The optional `Vec::new()` in `contacts`.** Its saving is under 0.01 ms, the amendments leave it
  out of D′, and a reserve is Lane E's allocation question.
- **The world-level row comparison** (the design's "second line"). The amendments make the raw list
  the binding comparison and say the row method needs rewriting. That is not this lane.
- **Timings.** None were taken: this machine is not the host.

## What remains: the hosted price

- **The revert rule** (amendments): profile the parent `1620f8ca0` and this lane in one hosted
  session, two runs each. Revert `440f5a63f` if the `solid-ground supplement` row falls by less
  than 0.17 CPU ms a junction tick.
- **The saving** is DERIVED: 0.3 to 0.8 CPU ms a junction tick, per the amendments. Nothing here
  measures it.
