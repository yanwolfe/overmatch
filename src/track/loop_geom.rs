//! Which side of a belt segment is OUT, stated once for everything that walks a loop.
//!
//! Every belt loop runs counter-clockwise in the side plane `(z, y)`: `super::route` builds it so,
//! and `RigGeom::validate` refuses the wheels no loop goes round.

use bevy::prelude::*;

/// Unit outward normal of the loop segment `a -> b`, zero for a degenerate one.
pub(crate) fn outward_normal(a: Vec2, b: Vec2) -> Vec2 {
    let t = (b - a).normalize_or_zero();
    Vec2::new(t.y, -t.x)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The property every consumer rests on: on a counter-clockwise loop the normals point away
    /// from it. Get this backwards and the shadow tube hugs the wheels instead of the ground, and
    /// the grip columns draw inside the belt.
    #[test]
    fn outward_normal_points_out_of_the_loop() {
        let square = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (0.0, 0.0)]
            .map(|(z, y)| Vec2::new(z, y));
        let centre = Vec2::splat(0.5);
        for side in square.windows(2) {
            let out = outward_normal(side[0], side[1]);
            let middle = (side[0] + side[1]) * 0.5;
            assert!(
                out.dot(middle - centre) > 0.0,
                "normal {out} on segment {}->{} points inward",
                side[0],
                side[1],
            );
        }
    }
}
