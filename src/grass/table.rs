//! Where each tuft stands: a pure function of the land, the ground painted on it and the map's picture of its
//! straw, to one record a tuft.
//!
//! A spot of the picture says how many tufts it grows. They stand round it, some over its edge, so the
//! picture's squares do not show; one that comes to stand on ground that grows no straw is left out.

use std::f32::consts::TAU;
use std::ops::Range;

use bevy::prelude::*;
use bevy::tasks::TaskPool;

use super::look::{Look, Says, TALLEST_M};
use crate::ground_field::GroundField;
use crate::terrain_blend::{TerrainBlendParams, grown};
use crate::terrain_grid::HeightGrid;
use crate::vfx::ViewRng;

/// Resolution: metres a side of the tile whose tufts are drawn, culled and thinned out together. Smaller ones
/// draw fewer that have shrunk to nothing, in more draws.
pub(super) const TILE_M: u8 = 8;
/// Resolution: the climb a record's whole scale stands for, rise over run: 63 degrees, over any slope that
/// keeps soil.
pub(super) const STEEPEST: u8 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Sort {
    Tall,
    Short,
}

/// The table: the tufts of each pile together, in the order of their ranks, so the first of a pile are those
/// that stand the farthest off.
pub(super) struct Table {
    pub(super) tufts: Vec<[u32; 4]>,
    pub(super) piles: Piles,
}

/// The table's part on one row of tiles, whose piles count its own tufts from 0.
struct Row {
    tufts: Vec<[u32; 4]>,
    piles: Vec<Pile>,
}

/// Every pile, row after row of tiles toward +Z, each row toward +X.
pub(super) struct Piles {
    pub(super) all: Vec<Pile>,
    /// The piles of each row of tiles that has any.
    rows: Vec<Range<usize>>,
    /// How far past its tile, m, the farthest tuft may reach.
    over_m: f32,
}

impl Piles {
    fn new(all: Vec<Pile>) -> Self {
        let mut rows: Vec<Range<usize>> = Vec::new();
        for row in all.chunk_by(|one, next| one.tile.y == next.tile.y) {
            let first = rows.last().map_or(0, |before| before.end);
            rows.push(first..first + row.len());
        }
        let over = |pile: &Pile| {
            let [low, high] = [pile.low, pile.high].map(|corner| corner.xz() - pile.tile);
            (-low).max(high - f32::from(TILE_M)).max_element()
        };
        Self {
            over_m: all.iter().map(over).fold(0.0, f32::max),
            rows,
            all,
        }
    }

    /// Which of [`Self::all`] may hold a tuft within `off_m` of `eye`.
    pub(super) fn near(&self, eye: Vec3, off_m: f32) -> impl Iterator<Item = usize> {
        let off_m = off_m + self.over_m;
        let low = eye.xz() - off_m - f32::from(TILE_M);
        let high = eye.xz() + off_m;
        let rows = self.rows.iter();
        rows.filter(move |row| (low.y..=high.y).contains(&self.all[row.start].tile.y))
            .flat_map(move |row| {
                let piles = &self.all[row.clone()];
                let first = piles.partition_point(|pile| pile.tile.x < low.x);
                let end = piles.partition_point(|pile| pile.tile.x <= high.x);
                row.start + first..row.start + end
            })
    }
}

/// The tufts of one sort on one tile.
#[derive(Debug)]
pub(super) struct Pile {
    pub(super) sort: Sort,
    /// Its tile's corner of the least X and Z, world XZ.
    pub(super) tile: Vec2,
    pub(super) first: u32,
    pub(super) count: u32,
    /// What holds its tufts in any wind of the strips, world.
    pub(super) low: Vec3,
    pub(super) high: Vec3,
}

impl Pile {
    /// The least distance from `eye` to what a tuft of it may fill.
    pub(super) fn distance_m(&self, eye: Vec3) -> f32 {
        eye.distance(eye.clamp(self.low, self.high))
    }

    /// As `tuft_mesh.wesl`'s `Pile` reads it.
    pub(super) fn record(&self) -> [u32; 2] {
        [
            self.first,
            2 * self.count + u32::from(self.sort == Sort::Short),
        ]
    }
}

/// One tuft, as `straw.wesl`'s `Tuft` reads it.
struct Tuft {
    place: u32,
    ground_m: f32,
    lie: u32,
    grows: u32,
}

impl Tuft {
    fn record(self) -> [u32; 4] {
        let Self {
            place,
            ground_m,
            lie,
            grows,
        } = self;
        [place, ground_m.to_bits(), lie, grows]
    }
}

/// A tuft that has its place, but no rank among its pile's yet.
struct Placed {
    at: Vec3,
    height_m: f32,
    lie: u32,
    /// How full the picture's channel of its sort is where it grows.
    share: u8,
}

/// What the table is made from.
pub(super) struct Land<'a> {
    pub(super) grid: &'a HeightGrid,
    pub(super) ground: &'a GroundField,
    /// The ground's lanes: which of its soils grow straw, and how the picture lies on the map.
    pub(super) lanes: &'a TerrainBlendParams,
    /// The picture's spots, four channels each ([`crate::terrain_blend::straw`]), and how many a side it has.
    pub(super) picture: &'a [u8],
    pub(super) spots: usize,
    pub(super) says: &'a Says,
    pub(super) look: &'a Look,
}

impl Land<'_> {
    /// The table of this land, worked out on `pool`'s threads.
    pub(super) fn table(&self, pool: &TaskPool) -> Table {
        let strays_m = 0.5 * f32::from(TILE_M) - self.look.bunches.reach_m.0.0;
        assert!(
            self.spot_m() <= strays_m,
            "straw: on a map of {} m a side a tuft strays farther than its record can say: draw the map no \
             wider than {} m, or lessen bunches.reach_m in assets/terrain/tufts.ron",
            self.grid.world_size(),
            strays_m * self.spots as f32,
        );
        let rows = pool.scope(|scope| {
            for row in 0..self.tiles() {
                scope.spawn(async move { self.row(row) });
            }
        });
        let mut tufts = vec![[0; 4]; rows.iter().map(|row| row.tufts.len()).sum()];
        let mut all = Vec::new();
        let (mut free, mut first) = (tufts.as_mut_slice(), 0);
        pool.scope(|scope| {
            for row in rows {
                let (own, rest) = std::mem::take(&mut free).split_at_mut(row.tufts.len());
                free = rest;
                all.extend(row.piles.into_iter().map(|pile| Pile {
                    first: first + pile.first,
                    ..pile
                }));
                first += own.len() as u32;
                scope.spawn(async move { own.copy_from_slice(&row.tufts) });
            }
        });
        Table {
            tufts,
            piles: Piles::new(all),
        }
    }

    /// Tiles a side.
    fn tiles(&self) -> usize {
        (self.grid.world_size() / f32::from(TILE_M)).ceil() as usize
    }

    /// Metres a side of a spot of the picture.
    fn spot_m(&self) -> f32 {
        self.grid.world_size() / self.spots as f32
    }

    /// The spots along one side of the map whose middles lie on tile `tile` of that side.
    fn spots_on(&self, tile: usize) -> Range<usize> {
        let first = |tile: usize| {
            let along = tile as f32 * f32::from(TILE_M) / self.spot_m();
            ((along - 0.5).ceil() as usize).min(self.spots)
        };
        first(tile)..first(tile + 1)
    }

    /// The tufts of a row of tiles.
    fn row(&self, row: usize) -> Row {
        let mut grown = Row {
            tufts: Vec::new(),
            piles: Vec::new(),
        };
        let (mut tall, mut short) = (Vec::new(), Vec::new());
        for column in 0..self.tiles() {
            for j in self.spots_on(row) {
                for i in self.spots_on(column) {
                    self.grow(i, j, &mut tall, &mut short);
                }
            }
            let tile =
                Vec2::new(column as f32, row as f32) * f32::from(TILE_M) - self.grid.half_extent();
            for (sort, placed) in [(Sort::Tall, &mut tall), (Sort::Short, &mut short)] {
                if !placed.is_empty() {
                    self.pile(&mut grown, sort, tile, placed);
                    placed.clear();
                }
            }
        }
        grown
    }

    /// Add what the spot `i` toward +X and `j` toward +Z grows to `tall` and `short`.
    fn grow(&self, i: usize, j: usize, tall: &mut Vec<Placed>, short: &mut Vec<Placed>) {
        let (spots, spot_m, says) = (self.spots, self.spot_m(), self.says);
        let middle = (Vec2::new(i as f32, j as f32) + 0.5) * spot_m - self.grid.half_extent();
        // The picture's rows may run the other way.
        let uv = middle * self.lanes.mask_map.xy() + self.lanes.mask_map.zw();
        let spot = (uv.y * spots as f32) as usize * spots + (uv.x * spots as f32) as usize;
        let [tall_share, height, tone, short_share] =
            std::array::from_fn(|channel| self.picture[4 * spot + channel]);
        if tall_share == 0 && short_share == 0 {
            return;
        }
        let share = |channel: u8| f32::from(channel) / 255.0;
        // The same map grows the same straw in every match, on every machine.
        let mut rng = ViewRng::seeded(spot as u64);
        let climb = self.climb(middle);
        let lie = u32::from_le_bytes([
            snorm8(climb.x / f32::from(STEEPEST)),
            snorm8(climb.y / f32::from(STEEPEST)),
            tone,
            unorm8(self.look.lay.turns(middle)),
        ]);
        let place = |rng: &mut ViewRng, at: Vec2, height_m: f32, share: u8| {
            let grows = grown(self.lanes, self.ground.weights_at(at));
            let stands = self.grid.contains_xz(at.x, at.y) && rng.next_f32() < grows;
            stands.then(|| Placed {
                at: Vec3::new(at.x, self.grid.height_at(at.x, at.y), at.y),
                height_m,
                lie,
                share,
            })
        };
        // Over a spot to each side, thickest in the middle: neighbours meet in a ramp, not at an edge.
        let astray = |rng: &mut ViewRng| {
            let mut tent = || rng.next_f32() - rng.next_f32();
            spot_m * Vec2::new(tent(), tent())
        };

        let bunches = &self.look.bunches;
        let bunch = middle + astray(&mut rng);
        for _ in 0..whole(
            says.tall_per_m2.0.0 * share(tall_share) * spot_m * spot_m,
            &mut rng,
        ) {
            let out = rng.next_f32();
            let at = bunch + bunches.reach_m.0.0 * out * Vec2::from_angle(TAU * rng.next_f32());
            let gain = bunches.gain(out, rng.next_f32());
            let height_m = says.tall_m.0.0 * share(height) * gain;
            tall.extend(place(&mut rng, at, height_m, tall_share));
        }
        for _ in 0..whole(
            says.short_per_m2.0.0 * share(short_share) * spot_m * spot_m,
            &mut rng,
        ) {
            let at = middle + astray(&mut rng);
            let height_m = rng.range(says.short_m.0.low, says.short_m.0.high);
            short.extend(place(&mut rng, at, height_m, short_share));
        }
    }

    /// How the land climbs to the east and to the south at world XZ `at`, rise over run, over a cell of the
    /// grid to each side.
    fn climb(&self, at: Vec2) -> Vec2 {
        let step = self.grid.cell_m();
        let rises = |by: Vec2| {
            let [before, after] = [at - by, at + by].map(|at| self.grid.height_at(at.x, at.y));
            (after - before) / (2.0 * step)
        };
        Vec2::new(rises(Vec2::X * step), rises(Vec2::Y * step))
    }

    /// Add `placed` to `row` as the pile of `sort` on the tile at `tile`, each with its rank.
    fn pile(&self, row: &mut Row, sort: Sort, tile: Vec2, placed: &mut [Placed]) {
        let first = row.tufts.len() as u32;
        // The ranks are dealt out by chance, so that a pile thins out evenly.
        let mut rng = ViewRng::seeded(first.into());
        for left in (1..placed.len()).rev() {
            placed.swap(left, (rng.next_f32() * (left + 1) as f32) as usize);
        }
        let count = placed.len() as f32;
        let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        let mut tallest_m = 0.0_f32;
        for (i, tuft) in placed.iter().enumerate() {
            low = low.min(tuft.at);
            high = high.max(tuft.at);
            tallest_m = tallest_m.max(tuft.height_m);
            // From half a tile before the tile to half a tile past it.
            let local = (tuft.at.xz() - tile) / f32::from(TILE_M);
            let [x0, x1] = unorm16(0.5 * local.x + 0.25);
            let [z0, z1] = unorm16(0.5 * local.y + 0.25);
            let height = unorm8(tuft.height_m / f32::from(TALLEST_M));
            let [rank0, rank1] = unorm16((i as f32 + 0.5) / count);
            let record = Tuft {
                place: u32::from_le_bytes([x0, x1, z0, z1]),
                ground_m: tuft.at.y,
                lie: tuft.lie,
                grows: u32::from_le_bytes([height, tuft.share, rank0, rank1]),
            };
            row.tufts.push(record.record());
        }
        let reach_m = self.look.reach_m(tallest_m);
        row.piles.push(Pile {
            sort,
            tile,
            first,
            count: placed.len() as u32,
            low: low - reach_m,
            high: high + reach_m,
        });
    }
}

/// `amount` as a whole number, one more by chance as often as its part says, so the mean is kept.
fn whole(amount: f32, rng: &mut ViewRng) -> u32 {
    (amount + rng.next_f32()) as u32
}

fn snorm8(share: f32) -> u8 {
    ((share.clamp(-1.0, 1.0) * 127.0).round() as i8).to_le_bytes()[0]
}

fn unorm8(share: f32) -> u8 {
    (share.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn unorm16(share: f32) -> [u8; 2] {
    ((share.clamp(0.0, 1.0) * 65535.0).round() as u16).to_le_bytes()
}
