//! Crushed masonry as ground, in the game's environment destruction (game state only). AUTHORITY.
//!
//! A press turns a loose chunk into its own rubble (`crate::debris::press`). The rubble stays where
//! the chunk lay, as one height surface on the ground field, and packs firm: it carries what
//! drives over it and never gives. The narrative, its alternatives and its numbers are
//! `.agents/scratch/heap-design-2026-12-27.md`.
//!
//! THE LAW. Crushing changes the form of matter, never its amount.
//! * POUR. A chunk of solid volume `V` whose top stood at `T` leaves a flat top over its outline
//!   with sides at slope `s`: at plan distance `d` from the outline, `y = min(T, a - s d)`. The one
//!   level `a` is where the free room up to `y` holds `k V`. Free room is what no solid and no
//!   rubble takes, below the surface too: each node keeps the rubble it holds, so a hollow left by
//!   a piece that moved away fills before the surface rises there, the chunk's own first.
//! * KEEP. The surface is the highest any pour left. So no pour lifts anything above the chunk it
//!   came from, no side stands steeper than `s`, and the order of the pours does not matter to it.
//!
//! `k`, `s` and what the rubble bears are its material's ([`Rubble`]).
//!
//! WHO MEETS IT ([`world`] for the last three):
//! * the belts, as a second facet beside the terrain's (`track::contact::world_contact`);
//! * loose pieces, on one static height field a tile ([`crate::Layer::Fill`]). It is the surface
//!   but under and round a building's part that rubble rose about, loose or still standing, where it
//!   stays at the part's underside: rubble neither lifts a piece nor lets it sink, whether it lay
//!   there or breaks loose there later;
//! * vehicles' bodies, by a pressure no greater than the rubble bears;
//! * a sleeping body that stands where it rises, which wakes.
//!
//! **StandIns**: rounds and bursts neither meet rubble nor move it; nothing scrapes it, so a body
//! pushed through it meets the pressure on its underside and no friction; to a track it is the
//! ground type `ground_types.ron` names.

mod world;

pub(crate) use world::{Pours, plugin, reconstruct};

use avian3d::prelude::{Collider, Friction, SimpleCollider};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use crate::construction::fracture::convex_hull;
use crate::ground_field::ContactGround;
use crate::substances::Rubble;
use crate::terrain_grid::facet;
use crate::track::oracle::may_face;

/// `Resolution`: how far apart the surface's nodes stand, m: half a track's width, so a track rides
/// two or three of them, and a chunk covers several.
const NODE: f32 = 0.25;
/// `Resolution`: upright lines read in a node's cell along each axis, 5 cm apart: a fifth of the
/// thinnest wall.
const LINES: usize = 5;
/// `Resolution`: nodes along a tile's side (4 m): what one pour rebuilds of the pieces' surface.
const TILE: i32 = 16;
/// `Resolution`: how far from a chunk its rubble is looked for room, m. No pour of one chunk
/// reaches it unless something is wrong.
const WIDEST: f32 = 60.0;

/// Where the rubble stands at one node, m of world height.
#[derive(Clone, Copy, Debug)]
struct Node {
    ground: f32,
    /// The surface; the ground where none stands.
    top: f32,
    /// What pieces lie on: the surface, or lower, the underside of a building's part it rose about.
    bed: f32,
    /// The rubble it holds, m of height: less than from the ground to the surface by what solids
    /// took there.
    held: f32,
    /// The pressure it bears, Pa: its last rubble's.
    bears: f32,
}

type Tile = [Option<Node>; (TILE * TILE) as usize];

/// All crushed rubble of a match, on nodes `NODE` apart about the world's origin; present only near
/// where something was crushed.
#[derive(Resource)]
pub struct Fill {
    tiles: HashMap<IVec2, Box<Tile>>,
    /// The steepest its surface rises along x and along z.
    steepest: Vec2,
    /// What it is to a track, and to a loose piece.
    ground: ContactGround,
    friction: Friction,
}

impl FromWorld for Fill {
    fn from_world(_: &mut World) -> Self {
        let types = crate::ground_types::GroundTypes::load_shipped();
        Self {
            tiles: HashMap::default(),
            steepest: Vec2::ZERO,
            ground: types.get(&types.rubble.value).contact(),
            friction: types.terrain_friction(),
        }
    }
}

/// A chunk as it lay when a press crushed it, and the rubble it makes.
pub(crate) struct Crush {
    /// Its outline from above, counter-clockwise in x and z.
    outline: Vec<Vec2>,
    /// Its highest point.
    top: f32,
    /// The room its rubble takes, as m of height summed over nodes.
    takes: f32,
    rubble: Rubble,
}

impl Crush {
    /// Of a chunk whose hull has `corners`, world, and that holds `volume` m³ of matter.
    pub(crate) fn of(corners: &[Vec3], volume: f32, rubble: Rubble) -> Self {
        let mut plan: Vec<Vec2> = corners.iter().map(|corner| corner.xz()).collect();
        Self {
            outline: convex_hull(&mut plan, |at| (at.x, at.y)),
            top: (corners.iter()).fold(f32::NEG_INFINITY, |top, corner| top.max(corner.y)),
            takes: rubble.bulking * volume / (NODE * NODE),
            rubble,
        }
    }

    /// How far plan point `at` lies outside the outline, m; zero inside.
    fn away(&self, at: Vec2) -> f32 {
        let (mut inside, mut nearest) = (true, f32::INFINITY);
        let ends = self.outline.iter().cycle().skip(1);
        for (&a, &b) in self.outline.iter().zip(ends) {
            let (edge, to) = (b - a, at - a);
            inside &= edge.perp_dot(to) >= 0.0;
            let along = (to.dot(edge) / edge.length_squared()).clamp(0.0, 1.0);
            nearest = nearest.min(to.distance(edge * along));
        }
        if inside { 0.0 } else { nearest }
    }

    /// How far out its rubble goes on bare ground: a cone of it, which an outline only makes lower.
    fn reach(&self) -> f32 {
        let volume = self.takes * NODE * NODE;
        let cone = 3.0 * volume / (std::f32::consts::PI * self.rubble.slope);
        cone.cbrt() + 2.0 * NODE
    }

    /// The bounds from above of what lies within `reach` of it.
    fn bounds(&self, reach: f32) -> Rect {
        let corners = (self.outline.iter()).fold(Rect::EMPTY, |all, &at| all.union_point(at));
        corners.inflate(reach)
    }

    /// The surface of its rubble poured to `level`, at plan distance `away`.
    fn surface(&self, level: f32, away: f32) -> f32 {
        self.top.min(level - self.rubble.slope * away)
    }
}

/// A convex solid where it stands: its planes (`x` is inside where `n · x <= o` for each) and its
/// bounds, world.
pub(crate) struct Solid {
    planes: Vec<(Vec3, f32)>,
    min: Vec3,
    max: Vec3,
    /// Whether it is part of a building, loose or standing: a piece, now or later, that lies on
    /// rubble.
    part: bool,
}

impl Solid {
    /// Of a box or a convex hull `shape` at `at`, turned by `turn`.
    pub(crate) fn of(shape: &Collider, at: Vec3, turn: Quat, part: bool) -> Self {
        let bounds = shape.aabb(at, turn, 0.0);
        let shape = shape.shape_scaled();
        let planes: Vec<(Vec3, f32)> = if let Some(cuboid) = shape.as_cuboid() {
            (Vec3::AXES.into_iter().zip(cuboid.half_extents.to_array()))
                .flat_map(|(axis, half)| [(axis, half), (-axis, half)])
                .collect()
        } else if let Some(hull) = shape.as_convex_polyhedron() {
            (hull.faces().iter())
                .map(|face| {
                    let corner = hull.vertices_adj_to_face()[face.first_vertex_or_edge as usize];
                    (face.normal, face.normal.dot(hull.points()[corner as usize]))
                })
                .collect()
        } else {
            panic!(
                "a solid is a box or a convex polyhedron \
                 (`track::contact::world_contact::admission`): {:?}",
                shape.shape_type()
            )
        };
        Self {
            planes: (planes.into_iter())
                .map(|(normal, offset)| (turn * normal, offset + (turn * normal).dot(at)))
                .collect(),
            min: bounds.min,
            max: bounds.max,
            part,
        }
    }

    /// Where the upright line at plan point `at` runs inside it, lowest and highest, and the
    /// outward normal of the face it stands on there.
    fn upright(&self, at: Vec2) -> Option<(f32, f32, Vec3)> {
        /// Resolution: a unit normal this near level (far under f32's rounding of one) meets an
        /// upright line nowhere a solid reaches.
        const LEVEL: f32 = 1e-9;
        let (mut low, mut high, mut under) = (f32::NEG_INFINITY, f32::INFINITY, Vec3::NEG_Y);
        for &(normal, offset) in &self.planes {
            let room = offset - normal.xz().dot(at);
            if normal.y.abs() < LEVEL {
                if room < 0.0 {
                    return None;
                }
            } else if normal.y > 0.0 {
                high = high.min(room / normal.y);
            } else if room / normal.y > low {
                (low, under) = (room / normal.y, normal);
            }
        }
        (low < high).then_some((low, high, under))
    }
}

/// The nodes in reach of a crush, with the room solids leave there.
struct Room {
    reach: f32,
    spots: Vec<Spot>,
}

/// One node in reach of a crush.
struct Spot {
    at: IVec2,
    ground: f32,
    /// Its plan distance from the crushed chunk's outline.
    away: f32,
    /// Where each upright line of its cell runs inside solids, lowest first and each stretch once;
    /// `None` where no solid stands.
    taken: Option<Box<[Vec<[f32; 2]>; LINES * LINES]>>,
    /// The lowest underside of a building's part over the four cells it is a corner of.
    under: f32,
}

impl Room {
    /// The nodes within `reach` of `crush` that `ground` states a height for, among `solids`.
    fn read(
        crush: &Crush,
        reach: f32,
        ground: impl Fn(Vec2) -> Option<f32>,
        solids: &[Solid],
    ) -> Self {
        let bounds = crush.bounds(reach);
        let low = (bounds.min / NODE).ceil().as_ivec2();
        let size = (bounds.max / NODE).floor().as_ivec2() - low + IVec2::ONE;
        let mut spots: Vec<Option<Spot>> = (0..size.x * size.y)
            .map(|k| {
                let at = low + IVec2::new(k % size.x, k / size.x);
                let plan = at.as_vec2() * NODE;
                Some(Spot {
                    at,
                    ground: ground(plan)?,
                    away: crush.away(plan),
                    taken: None,
                    under: f32::INFINITY,
                })
            })
            .collect();
        let index = |at: IVec2| {
            let at = at - low;
            (at.cmpge(IVec2::ZERO).all() && at.cmplt(size).all())
                .then(|| (at.y * size.x + at.x) as usize)
        };
        let half = (LINES / 2) as i32;
        for solid in solids {
            let first = (solid.min.xz() / NODE).round().as_ivec2().max(low);
            let last = (solid.max.xz() / NODE).round().as_ivec2();
            let last = last.min(low + size - IVec2::ONE);
            for at in
                (first.y..=last.y).flat_map(|z| (first.x..=last.x).map(move |x| IVec2 { x, y: z }))
            {
                for line in 0..LINES * LINES {
                    let off = IVec2::new((line % LINES) as i32, (line / LINES) as i32) - half;
                    let plan = (at.as_vec2() + off.as_vec2() / LINES as f32) * NODE;
                    let Some((lowest, highest, _)) = solid.upright(plan) else {
                        continue;
                    };
                    if let Some(spot) = index(at).and_then(|k| spots[k].as_mut()) {
                        let taken = spot.taken.get_or_insert_with(Box::default);
                        taken[line].push([lowest, highest]);
                    }
                    if solid.part {
                        // The corners of the cell the line stands in; of both, on their edge.
                        let far = off.signum();
                        for corner in [IVec2::ZERO, far.with_y(0), far.with_x(0), far] {
                            if let Some(k) = index(at + corner)
                                && let Some(spot) = &mut spots[k]
                            {
                                spot.under = spot.under.min(lowest);
                            }
                        }
                    }
                }
            }
        }
        let mut spots: Vec<Spot> = spots.into_iter().flatten().collect();
        for line in
            (spots.iter_mut()).flat_map(|spot| spot.taken.iter_mut().flat_map(|t| t.iter_mut()))
        {
            line.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]));
            let mut end = f32::NEG_INFINITY;
            for [low, high] in line {
                *low = low.max(end);
                *high = high.max(*low);
                end = *high;
            }
        }
        Self { reach, spots }
    }
}

impl Spot {
    /// Its room from the ground up to `y` that no solid takes, m of height.
    fn room(&self, y: f32) -> f32 {
        let height = (y - self.ground).max(0.0);
        let Some(taken) = &self.taken else {
            return height;
        };
        let inside: f32 = (taken.iter().flatten())
            .map(|&[low, high]| (high.min(y) - low.max(self.ground)).max(0.0))
            .sum();
        (height - inside / (LINES * LINES) as f32).max(0.0)
    }

    /// The node with no rubble on it.
    fn bare(&self) -> Node {
        Node {
            ground: self.ground,
            top: self.ground,
            bed: self.ground,
            held: 0.0,
            bears: 0.0,
        }
    }
}

/// What a pour changed.
pub(crate) struct Raised {
    /// The bounds from above of the cells whose surface rose; empty where none did.
    pub(crate) over: Rect,
    /// The tiles whose pieces' surface changed, ascending.
    pub(crate) beds: Vec<IVec2>,
}

fn tile_of(at: IVec2) -> (IVec2, usize) {
    let within = at.rem_euclid(IVec2::splat(TILE));
    (
        at.div_euclid(IVec2::splat(TILE)),
        (within.y * TILE + within.x) as usize,
    )
}

impl Fill {
    pub(crate) fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    /// What rubble is to a track.
    pub(crate) fn ground(&self) -> ContactGround {
        self.ground
    }

    fn node(&self, at: IVec2) -> Option<&Node> {
        let (tile, within) = tile_of(at);
        self.tiles.get(&tile)?[within].as_ref()
    }

    /// Its surface over world plan point `at`, where rubble stands in that cell: its height, and its
    /// rise along x and z.
    pub(crate) fn facet(&self, at: Vec2) -> Option<(f32, Vec2)> {
        if self.is_empty() {
            return None;
        }
        let grid = at / NODE;
        let low = grid.floor();
        let corners = self.corners(low.as_ivec2())?;
        corners.iter().any(|node| node.top > node.ground).then(|| {
            let part = grid - low;
            let (height, rise) = facet(corners.map(|node| node.top), part.x, part.y);
            (height, rise / NODE)
        })
    }

    /// The corners of the cell whose lowest is node `at`, in [`facet`]'s order; `None` where a pour
    /// never read one, so none raised it.
    fn corners(&self, at: IVec2) -> Option<[&Node; 4]> {
        let [a, b, c, d] =
            [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE].map(|by| self.node(at + by));
        Some([a?, b?, c?, d?])
    }

    /// Conservative: false only when no part of its surface can face a ray along `out`.
    pub(crate) fn may_face(&self, out: Vec3) -> bool {
        !self.is_empty() && may_face(self.steepest, out)
    }

    /// Pours the rubble of `crush` into `room`, reading a wider one through `read` for as long as it
    /// does not end inside.
    fn pour(&mut self, crush: &Crush, mut room: Room, read: impl Fn(f32) -> Room) -> Raised {
        let (level, held) = loop {
            if let Some(found) = self.settle(crush, &room) {
                break found;
            }
            assert!(
                room.reach < WIDEST,
                "a crushed chunk's rubble finds room near it: none within {} m of {}",
                room.reach,
                crush.outline[0],
            );
            room = read(room.reach * 1.5);
        };
        let mut beds = std::collections::BTreeSet::new();
        let over = self.keep(crush, &room, level);
        for (spot, held) in room.spots.iter().zip(held) {
            let node = self.node_mut(spot);
            if held > 0.0 {
                node.held += held;
                node.bears = crush.rubble.bears;
            }
            let bed = node.bed.max(node.top.min(spot.under));
            if bed > node.bed {
                node.bed = bed;
                // Each tile a cell of this node belongs to.
                for by in [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE] {
                    beds.insert(tile_of(spot.at - by).0.to_array());
                }
            }
        }
        Raised {
            over,
            beds: beds.into_iter().map(IVec2::from).collect(),
        }
    }

    /// POUR (module doc): the level the rubble of `crush` stands to and what each spot of `room`
    /// takes of it, m of height; `None` where it does not end inside.
    fn settle(&self, crush: &Crush, room: &Room) -> Option<(f32, Vec<f32>)> {
        let spots = &room.spots;
        let old: Vec<Node> = (spots.iter())
            .map(|spot| self.node(spot.at).copied().unwrap_or(spot.bare()))
            .collect();
        let mut hollow: Vec<f32> = (spots.iter().zip(&old))
            .map(|(spot, node)| (spot.room(node.top) - node.held).max(0.0))
            .collect();
        let mut takes = vec![0.0; spots.len()];
        // Its own hollow first.
        let own = || (0..spots.len()).filter(|&k| spots[k].away <= 0.0);
        let first: f32 = own().map(|k| hollow[k]).sum();
        if first > 0.0 {
            let share = (crush.takes / first).min(1.0);
            for k in own() {
                takes[k] = hollow[k] * share;
                hollow[k] -= takes[k];
            }
            if share < 1.0 {
                return Some((f32::NEG_INFINITY, takes));
            }
        }
        let need = crush.takes - first;
        let full: Vec<f32> = (spots.iter().zip(&old))
            .map(|(spot, node)| spot.room(node.top))
            .collect();
        // What spot `k` takes where the rubble stands to `level`.
        let gain = |level: f32, k: usize| {
            let y = crush.surface(level, spots[k].away);
            if y > old[k].top {
                hollow[k] + spots[k].room(y) - full[k]
            } else {
                0.0
            }
        };
        let total = |level: f32| (0..spots.len()).map(|k| gain(level, k)).sum::<f32>();
        // At the lowest ground it covers nothing.
        let lowest = (spots.iter()).fold(f32::INFINITY, |low, spot| low.min(spot.ground));
        // To here it ends a node inside the window.
        let mut high = lowest + crush.rubble.slope * (room.reach - NODE);
        if total(high) < need {
            return None;
        }
        let mut low = lowest;
        // Resolution: halvings that take a few metres to an f32's rounding of a world height.
        for _ in 0..24 {
            let level = (low + high) / 2.0;
            if total(level) < need {
                low = level;
            } else {
                high = level;
            }
        }
        // What the lower level leaves goes where the upper one would put it: the nodes the surface
        // comes level with there, whose hollows open.
        let under: Vec<f32> = (0..spots.len()).map(|k| gain(low, k)).collect();
        let rest: Vec<f32> = (under.iter().enumerate())
            .map(|(k, under)| (gain(high, k) - under).max(0.0))
            .collect();
        let spare = rest.iter().sum::<f32>();
        let short = need - under.iter().sum::<f32>();
        let share = if spare > 0.0 { short / spare } else { 0.0 };
        for (k, takes) in takes.iter_mut().enumerate() {
            *takes += under[k] + rest[k] * share;
        }
        Some((low, takes))
    }

    /// KEEP (module doc): raises the surface over `room` to the rubble of `crush` poured to `level`,
    /// and returns the bounds from above of the cells that rose.
    fn keep(&mut self, crush: &Crush, room: &Room, level: f32) -> Rect {
        let mut over = Rect::EMPTY;
        for spot in &room.spots {
            let y = crush.surface(level, spot.away);
            let node = self.node_mut(spot);
            if y > node.top {
                node.top = y;
                let at = spot.at.as_vec2() * NODE;
                over = over.union(Rect::from_center_half_size(at, Vec2::splat(NODE)));
            }
        }
        for spot in &room.spots {
            let top = |at: IVec2| self.node(at).map(|node| node.top);
            let Some(here) = top(spot.at) else { continue };
            let rise = |by| top(spot.at + by).map_or(0.0, |there| (there - here).abs() / NODE);
            self.steepest = (self.steepest).max(Vec2::new(rise(IVec2::X), rise(IVec2::Y)));
        }
        over
    }

    fn node_mut(&mut self, spot: &Spot) -> &mut Node {
        let (tile, within) = tile_of(spot.at);
        let tile = (self.tiles.entry(tile)).or_insert_with(|| Box::new([None; _]));
        tile[within].get_or_insert(spot.bare())
    }
}

#[cfg(test)]
mod tests;
