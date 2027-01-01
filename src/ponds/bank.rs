//! What stands round a pond, which its water mirrors: from places over the water, how high the land rises
//! in each direction, how far off, and how bright it looks from there. Worked out once a sky.
//! `assets/shaders/pond.wesl` reads it ([`super::water`]).
//!
//! A place keeps a crest's height and its distance, never the angle to it. Along a straight bank those two
//! run straight from place to place and the angle does not, least of all in the last metres before the
//! shore, where the mirrored bank has to meet the real one. So a reader blends the two and forms the angle
//! at its own point.
//!
//! One crest, the highest to the eye, stands for all the land in its direction. Trees, houses and tanks are
//! not in it.

use std::f32::consts::TAU;

use bevy::math::{UVec2, Vec2, Vec3};
use bevy::tasks::{ParallelSliceMut, TaskPool};

use crate::terrain_grid::{HeightGrid, node_world_coord};

/// Resolution: the grid's cells from a place to the next. DERIVED for the shipped map's ponds, against the
/// horizon itself: at 4 cells (5.9 m) and [`DIRECTIONS`], a ray that leaves the water 1 to 5 degrees up
/// takes sky for land or land for sky from at most 1 point in 40, in the last 5 m before the shore too.
const PLACE_CELLS: u32 = 4;

/// Resolution: the directions round a place, 5.6 degrees from one to the next ([`PLACE_CELLS`]).
pub(super) const DIRECTIONS: u32 = 64;

/// Resolution: a walk over the land steps on by at least this share of the way behind it, so it takes every
/// edge of the ground near the water and fewer far off. It can miss a far crest by as much of its distance.
const STRIDE: f32 = 0.04;

/// The land in one direction from one place.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Land {
    /// Its crest's height over the water, m.
    pub(super) over_m: f32,
    /// How far off the crest is, level, m: below zero from a place that lies past it.
    pub(super) off_m: f32,
    /// The mean luminance of what shows of it from the water up to the crest, cd/m² a channel.
    pub(super) light: Vec3,
}

/// The land all round one pond.
pub(super) struct Bank {
    /// World XZ of the first place, m.
    pub(super) origin: Vec2,
    /// From a place to the next along X or Z, m.
    pub(super) step_m: f32,
    /// How many places there are along X and along Z.
    pub(super) places: UVec2,
    /// [`DIRECTIONS`] one after the other, from +X toward +Z; in each, the places row by row along Z.
    pub(super) land: Vec<Land>,
}

impl Bank {
    /// The land round the water that stands at `level_m` in `cells` of `grid`, each by its lowest node.
    /// `light` is the luminance of the land at a world XZ, as it looks from so many metres off. Worked out on
    /// `pool`'s threads.
    pub(super) fn round(
        grid: &HeightGrid,
        cells: &[[usize; 2]],
        level_m: f32,
        light: impl Fn(Vec2, f32) -> Vec3 + Send + Sync,
        pool: &TaskPool,
    ) -> Self {
        let cells = || cells.iter().map(|&[i, j]| UVec2::new(i as u32, j as u32));
        let low = cells().reduce(UVec2::min).expect("a pond wets a cell");
        let high = cells().reduce(UVec2::max).expect("a pond wets a cell");
        let places = (high - low) / PLACE_CELLS + 2;

        // Where each place looks from: the nearest node under water, which it is itself out on the pond. A
        // place no water comes near looks nowhere, and nothing reads it.
        let mut eyes: Vec<Option<UVec2>> = vec![None; places.element_product() as usize];
        for cell in cells() {
            for node in corners(cell) {
                if grid.sample(node.x as usize, node.y as usize) >= level_m {
                    continue;
                }
                for place in corners((cell - low) / PLACE_CELLS) {
                    let there = (low + place * PLACE_CELLS).as_ivec2();
                    let away = |node: UVec2| node.as_ivec2().distance_squared(there);
                    let eye = &mut eyes[(place.y * places.x + place.x) as usize];
                    if eye.is_none_or(|nearest| away(node) < away(nearest)) {
                        *eye = Some(node);
                    }
                }
            }
        }

        let at = |node: UVec2| {
            Vec2::new(
                node_world_coord(grid, node.x as usize),
                node_world_coord(grid, node.y as usize),
            )
        };
        let highest_m = grid.max_height_in_square(0.0, 0.0, grid.half_extent()) - level_m;
        let mut land = vec![Land::default(); eyes.len() * DIRECTIONS as usize];
        land.par_chunk_map_mut(pool, eyes.len(), |direction, seen: &mut [Land]| {
            let toward = Vec2::from_angle(TAU * direction as f32 / DIRECTIONS as f32);
            for (k, (seen, eye)) in seen.iter_mut().zip(&eyes).enumerate() {
                let Some(eye) = eye.map(at) else {
                    continue;
                };
                let place = UVec2::new(k as u32 % places.x, k as u32 / places.x);
                *seen = land_ahead(grid, level_m, highest_m, eye, toward, &light);
                seen.off_m -= (at(low + place * PLACE_CELLS) - eye).dot(toward);
            }
        });
        Self {
            origin: at(low),
            step_m: PLACE_CELLS as f32 * grid.cell_m(),
            places,
            land,
        }
    }
}

/// The nodes at the corners of the cell whose lowest is `low`.
fn corners(low: UVec2) -> [UVec2; 4] {
    [UVec2::ZERO, UVec2::X, UVec2::Y, UVec2::ONE].map(|corner| low + corner)
}

/// The land `toward` a level direction from the water at `from`, no point of it more than `highest_m` over
/// the water.
fn land_ahead(
    grid: &HeightGrid,
    level_m: f32,
    highest_m: f32,
    from: Vec2,
    toward: Vec2,
    light: impl Fn(Vec2, f32) -> Vec3,
) -> Land {
    // The ground runs straight between the sides and the diagonals of its cells, so a crest is on one of
    // them: from one side to the next along X, along Z, and from one diagonal to the next, m.
    let edges_m = [toward.x, toward.y, toward.x + toward.y].map(|rate| grid.cell_m() / rate.abs());
    let mut land = Land::default();
    let mut rise = 0.0_f32;
    let mut way_m = 0.0_f32;
    loop {
        // Resolution: a thousandth of a cell, or the edge just taken is found again.
        let past_m = way_m + (STRIDE * way_m).max(1e-3 * grid.cell_m());
        way_m = edges_m
            .map(|every| ((past_m / every).floor() + 1.0) * every)
            .into_iter()
            .fold(f32::INFINITY, f32::min);
        let at = from + way_m * toward;
        if !grid.contains_xz(at.x, at.y) || highest_m <= rise * way_m {
            break;
        }
        let over_m = grid.height_at(at.x, at.y) - level_m;
        let higher = over_m / way_m;
        if higher > rise {
            land.over_m = over_m;
            land.off_m = way_m;
            land.light += (higher.atan() - rise.atan()) * light(at, way_m);
            rise = higher;
        }
    }
    if rise > 0.0 {
        land.light /= rise.atan();
    } else {
        // The map ends before any land rises over the water: a crest of no height, at its edge.
        land.off_m = way_m;
    }
    land
}

#[cfg(test)]
mod tests {
    use bevy::color::ColorToComponents;
    use bevy::math::Vec4Swizzles;

    use super::super::Look;
    use super::super::water::Water;
    use super::*;
    use crate::terrain_grid::TerrainExtent;

    /// FIXTURE DATA, m: the crest of the bank along +X, how high it stands over the water, and where the
    /// land rises again behind it.
    const CREST_X: f32 = 50.0;
    const OVER: f32 = 1.5;
    const HILL_X: f32 = 56.0;

    /// FIXTURE: what the water of a square pool is drawn with, half a metre deep, on a 128 m square of 1 m
    /// cells: straight banks 50 m from its middle, level behind their crests, but for a hill `hill_m` over
    /// the water beyond the bank along +X.
    fn pool(hill_m: f32, light: impl Fn(Vec2, f32) -> Vec3 + Send + Sync) -> Water {
        let mut samples = Vec::new();
        for j in 0..129u8 {
            for i in 0..129u8 {
                let at = Vec2::new(f32::from(i), f32::from(j)) - 64.0;
                samples.push(if at.x >= HILL_X {
                    hill_m
                } else if at.abs().max_element() >= CREST_X {
                    OVER
                } else {
                    -0.5
                });
            }
        }
        let extent = TerrainExtent {
            world_size_m: 128.0,
            height_offset_m: -1.0,
            height_span_m: 16.0,
        };
        let grid = HeightGrid::new(samples.into(), 129, extent);
        let cells = crate::ponds::fill(&grid, Vec2::ZERO, 0.0, 1.0).expect("the pool holds water");
        let pool = bevy::tasks::ComputeTaskPool::get_or_init(TaskPool::default);
        let bank = Bank::round(&grid, &cells, 0.0, light, pool);
        Water::new(&Look::shipped(), &bank, Vec3::Y)
    }

    /// The land at world XZ `at` toward `turn` directions from +X, as `pond.wesl`'s `land_round` blends it
    /// out of `water`'s pictures.
    fn read(water: &Water, at: Vec2, turn: f32) -> Land {
        let (to_bank, size) = (water.params.to_bank, water.bank.size().as_vec2());
        // A picture's coordinate runs from edge to edge, so the middle of its first texel is half a one in.
        let place = (at * to_bank.xy() + to_bank.zw()) * size - 0.5;
        let (low, part) = (place.floor(), place.fract());
        let across = turn.fract();
        let mut read = Land::default();
        for (direction, share) in [
            (turn.floor(), 1.0 - across * across * (3.0 - 2.0 * across)),
            (turn.floor() + 1.0, across * across * (3.0 - 2.0 * across)),
        ] {
            for corner in corners(UVec2::ZERO) {
                let place = low.as_uvec2() + corner;
                let near = Vec2::ONE - (corner.as_vec2() - part).abs();
                let share = share * near.element_product();
                let [crest, light] = [&water.bank, &water.bank_light].map(|picture| {
                    picture
                        .get_color_at_3d(place.x, place.y, direction as u32 % DIRECTIONS)
                        .expect("a texel of the picture")
                        .to_linear()
                        .to_vec3()
                });
                read.over_m += share * crest.x;
                read.off_m += share * crest.y;
                read.light += share * light;
            }
        }
        read
    }

    /// The mirrored bank meets the real one: 1, 5 and 40 m from a straight waterline the land rises as
    /// steeply as it does, whichever way one looks at it, and not between two places' angles. The eye goes
    /// to that join first. Mutants: the angle kept in place of height and distance; a place on land that
    /// keeps its eye's distance; a picture read half a texel off.
    #[test]
    fn a_straight_bank_rises_as_steeply_as_it_does_up_to_its_waterline() {
        let water = pool(OVER, |_, _| Vec3::ONE);
        // The land comes through the water a quarter of the way from the bed's last node to the crest's.
        let waterline = CREST_X - 0.75;
        // Beside the shore and aslant, a place on land knows how far its eye is, and not which way the bank
        // runs: 1 m out the crest reads a seventh too low (DERIVED). An eye sees that only where it looks 28 to
        // 31 degrees down, and then as sky in place of land; flatter, the bank fills the mirror either way, and
        // steeper, the sky does.
        for (off_m, turn, within) in [
            (1.0, 0.0, STRIDE),
            (5.0, 0.0, STRIDE),
            (40.0, 0.0, STRIDE),
            (1.0, 8.0, 0.2),
            (5.0, 8.0, STRIDE),
            (40.0, 8.0, STRIDE),
            (5.0, 3.5, STRIDE),
        ] {
            let at = Vec2::new(waterline - off_m, 0.3);
            let land = read(&water, at, turn);
            let slant = (TAU * turn / DIRECTIONS as f32).cos();
            let exact = OVER * slant / (CREST_X - at.x);
            let rise = land.over_m / land.off_m;
            assert!(
                (rise / exact - 1.0).abs() < within,
                "{off_m} m from the shore, {turn} directions round, the bank rises {rise}, not {exact}"
            );
        }
    }

    /// One colour stands for all the land in its direction, so it is the mean over what shows of it and not
    /// the crest's: a far hill's haze would paint the dark bank below it. Mutants: the crest's alone; a mean
    /// over the steps of the walk.
    #[test]
    fn the_land_looks_as_bright_as_all_of_it_that_shows() {
        let hill_m = 6.0;
        let water = pool(hill_m, |at, _| {
            Vec3::splat(if at.x < HILL_X - 0.5 { 0.0 } else { 1.0 })
        });
        let land = read(&water, Vec2::ZERO, 0.0);
        let [near, far] =
            [(OVER, CREST_X), (hill_m, HILL_X)].map(|(over, off)| f32::atan(over / off));
        let hills = (far - near) / far;
        assert!(
            (land.light - hills).abs().max_element() < STRIDE,
            "{} of the land that shows is hill, not {hills}",
            land.light
        );
    }
}
