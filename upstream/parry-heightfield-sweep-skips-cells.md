# A shape swept over a height field goes through cells it should meet

Subject: a video game's camera, kept above its terrain; game state only.

**Target:** published parry3d 0.31.1, `cast_shapes_heightfield_shape` in
`src/query/shape_cast/shape_cast_heightfield_shape.rs`.
**Status:** LOCAL DRAFT, not filed. Applied in `vendor/parry3d-0.31.1-overmatch` (its
`OVERMATCH_PATCH.md`).

## Mechanism

The sweep tests the block of cells under the shape, then walks cell by cell along the motion and
tests the line of cells it enters. The block is two half-open ranges. Going down an axis the line
entered is `start`; going up it is `end - 1`, and the code reads `end`:

```rust
let new_line_i = if cell_diff.0 > 0 {
    curr_range_i.end
} else {
    curr_range_i.start
};
```

So a sweep toward +x or +z tests one line too far ahead and never the one it enters. Along one axis
that leaves out a single line. Along a diagonal it leaves out every cell under the shape's path beyond
the first block, since the cells tested ahead lie beside the path (DERIVED from the source).

Before the walk, `if ray.dir.y == 0.0 { return Ok(best_hit); }` ends a level sweep on the block it
starts over, so it meets no hill. The motion that never leaves its block is the vertical one.

## Witness

`src/tests/parry_manifold_witness.rs`,
`a_ball_swept_over_the_ground_meets_its_first_triangle_whichever_way_it_goes`: a ball in a hollow,
swept sixteen ways, level and downward, against the least of the same sweeps over each triangle
alone.

## Fix

`end - 1` in both lines, and `ray.dir.x == 0.0 && ray.dir.z == 0.0` for the early return.

The 2D walk in the same file steps by element and is not affected.
