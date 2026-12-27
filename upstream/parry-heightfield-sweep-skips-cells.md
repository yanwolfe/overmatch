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

Three more faults of the same walk:

- **It stops on a grid line.** The start cell comes from a division and its edge from a multiplication.
  Where they round apart, the crossing of the line the center stands on lies just before the start
  (about 1e-7 of the field's size, DERIVED). `toi_x >= 0.0` refuses it, neither axis steps, and
  `cell == prev_cell` ends the walk.
- **It leaves out the cells behind the center.** The block grows by one cell on the leading side
  alone and moves on as the center enters a cell, while the shape still lies over the line it is
  leaving. What rises there is met late or not at all.
- **It may never end.** It breaks when the line entered on each axis is outside the field; an axis
  the shape does not move along stays inside. With no `max_time_of_impact`, a sweep along the other
  axis runs for ever.

## Witness

`src/tests/parry_manifold_witness.rs`,
`a_ball_swept_over_the_ground_meets_its_first_triangle_whichever_way_it_goes`: a ball in a hollow,
swept sixteen ways, level and downward, from off the grid and from a node, and along each bank with
the center leaving it, against the least of the same sweeps over each triangle alone.

## Fix

- `end - 1` in both lines.
- `ray.dir.x == 0.0 && ray.dir.z == 0.0` for the early return.
- No `>= 0.0` on a crossing: the line ahead is never behind the start.
- The block grows at both ends on every axis the shape moves along.
- The walk ends when the block has left the field on the side it moves toward.

The 2D walk in the same file steps by element and is not affected.
