//! The hollows of the land: how far each place lies under the ground round it, as a ditch, the foot of a
//! bank and the floor of a dell do, or over it, as a ridge does. The last snow stays in them. View only.
//!
//! A place is measured against the mean height of the ground in two squares round it, as one that takes in a
//! dell does not see a ditch. Both come from the height field alone, while the map loads, and are stored in
//! the fourth channel of the mask's picture, which the shader reads at every pixel anyway. What tracks press
//! into the ground is no part of them, as no snow lies on a track.

use std::time::Instant;

use bevy::math::{FloatExt, Vec2};

use super::look::GroundLook;
use crate::terrain_grid::HeightGrid;

/// What the channel holds on an even slope: its bytes 1 to 255 are -1 to 1, as a normal map's are.
/// `terrain_blend.wesl`'s `hollow_of` reads them.
pub(crate) const LEVEL: u8 = 128;

/// How far each node of the height grid lies in a hollow, -1..=1.
pub(crate) struct Hollows {
    nodes: Vec<f32>,
    /// Nodes a side.
    side: usize,
    world_size_m: f32,
}

impl Hollows {
    pub(crate) fn of(grid: &HeightGrid) -> Self {
        let started = Instant::now();
        let snow = GroundLook::shipped().snow;
        let reaches_m = snow.hollow_reach_m.0.map(|reach| reach.0);
        let hollows = Self::measured(grid, reaches_m, snow.hollow_whole.0.0);
        bevy::log::info!(
            "ground: the land's hollows measured in {:.1} ms",
            started.elapsed().as_secs_f64() * 1000.0
        );
        hollows
    }

    /// A node counts for how far it lies under the mean of a square that reaches each of `reaches_m` to
    /// every side, as a share of that reach, so a bank of one slope counts the same in either; at the share
    /// `whole` it lies wholly in a hollow.
    fn measured(grid: &HeightGrid, reaches_m: [f32; 2], whole: f32) -> Self {
        let side = grid.size() as usize;
        let node_m = grid.world_size() / (side - 1) as f32;

        // The heights summed over all nodes before `(i, j)` both ways, so that the sum over any square is
        // four reads whatever its size.
        let row = side + 1;
        let mut sums = vec![0.0_f64; row * row];
        for j in 0..side {
            let mut along = 0.0;
            for i in 0..side {
                along += f64::from(grid.sample(i, j));
                sums[(j + 1) * row + i + 1] = sums[j * row + i + 1] + along;
            }
        }

        let squares = reaches_m.map(|reach_m| {
            let reach = (reach_m / node_m).round().max(1.0);
            (reach as usize, whole * reach * node_m)
        });
        let hollow = |i: usize, j: usize| {
            let height = f64::from(grid.sample(i, j));
            let counted = squares.map(|(reach, whole_m)| {
                // Near the map's edge the square shrinks and stays centred, so an even slope counts 0
                // there too.
                let [(west, east), (north, south)] = [i, j].map(|at| {
                    let reach = reach.min(at).min(side - 1 - at);
                    (at - reach, at + reach + 1)
                });
                let sum =
                    sums[south * row + east] - sums[north * row + east] - sums[south * row + west]
                        + sums[north * row + west];
                let nodes = (east - west) * (south - north);
                (sum / nodes as f64 - height) as f32 / whole_m
            });
            (counted[0] + counted[1]).clamp(-1.0, 1.0)
        };
        Self {
            nodes: (0..side * side)
                .map(|node| hollow(node % side, node / side))
                .collect(),
            side,
            world_size_m: grid.world_size(),
        }
    }

    /// What the channel holds at world XZ `at`.
    pub(crate) fn stored(&self, at: Vec2) -> u8 {
        let last = (self.side - 1) as f32;
        let place = ((at / self.world_size_m + 0.5) * last).clamp(Vec2::ZERO, Vec2::splat(last));
        let low = place.floor().min(Vec2::splat(last - 1.0));
        let t = place - low;
        let first = low.y as usize * self.side + low.x as usize;
        let [north, south] =
            [first, first + self.side].map(|node| self.nodes[node].lerp(self.nodes[node + 1], t.x));
        (f32::from(LEVEL) + 127.0 * north.lerp(south, t.y)).round() as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain_grid::TerrainExtent;

    /// SNOW STAYS IN THE HOLLOWS OF THE LAND, narrow or wide, and leaves its ridges; on an even slope,
    /// however steep and up to the map's edge, the hollows say nothing, or half a map's border or every
    /// hillside would whiten for lying askew. Mutants: the sign turned; either of the two squares left
    /// out; a square cut off at the map's edge.
    /// FIXTURE DATA: a slope of 1 in 5 both ways, 96 m a side; in it a ditch 3 m wide, a dell with a floor
    /// 20 m wide between banks of 1 in 4, or neither, each also upside down; squares that reach 6 m and 25 m,
    /// and 0.1 of that a whole hollow.
    #[test]
    fn a_ditch_and_a_dell_are_hollows_and_a_slope_is_none() {
        const SIDE: u32 = 97;
        let extent = TerrainExtent {
            world_size_m: (SIDE - 1) as f32,
            height_offset_m: 0.0,
            height_span_m: 60.0,
        };
        let measured = |cut: &dyn Fn(f32) -> f32| {
            let half = extent.half_extent();
            let samples: Vec<f32> = (0..SIDE * SIDE)
                .map(|node| ((node % SIDE) as f32 - half, (node / SIDE) as f32 - half))
                .map(|(x, z)| 0.2 * (x + z) + cut(x))
                .collect();
            let grid = HeightGrid::new(samples.into(), SIDE, extent);
            Hollows::measured(&grid, [6.0, 25.0], 0.1)
        };

        let slope = measured(&|_| 0.0);
        for (x, z) in [(0.0, 0.0), (-48.0, 48.0), (48.0, 7.0), (-46.5, -47.0)] {
            assert_eq!(slope.stored(Vec2::new(x, z)), LEVEL, "({x}, {z})");
        }

        let ditch = |x: f32| if x.abs() < 2.0 { -0.6 } else { 0.0 };
        let dell = |x: f32| 0.25 * (x.abs() - 10.0).clamp(0.0, 20.0);
        let cuts: [(&str, &dyn Fn(f32) -> f32); 2] = [("ditch", &ditch), ("dell", &dell)];
        for (name, cut) in cuts {
            // From level: the hollow's middle, and the same land upside down.
            let [deep, high] = [1.0, -1.0].map(|way| {
                let land = measured(&|x| way * cut(x));
                i32::from(land.stored(Vec2::new(0.0, 5.0))) - i32::from(LEVEL)
            });
            // DERIVED: 126 in the ditch and 60 in the dell. Without the narrow square the ditch has 29,
            // without the wide one the dell 0.
            assert!(deep > 40, "{name}: {deep}");
            assert_eq!(high, -deep, "{name}, upside down");
        }
        let beside = measured(&ditch).stored(Vec2::new(40.0, 0.0));
        assert_eq!(beside, LEVEL, "out of the ditch's reach");
    }
}
