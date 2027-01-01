//! Crushed masonry as ground, in the game's environment destruction (game state only).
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
//! WHO KNOWS IT. The authority pours, and its record tells each pour's one [`Level`]
//! (`Event::Crushed`). From that and the crushed chunk, KEEP is the same function on every machine
//! ([`Surface::keep`]): [`Fill`] on the authority, [`ShownFill`] where the match is drawn.
//!
//! WHO MEETS IT ON THE AUTHORITY ([`world`] for the last three):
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

mod shown;
mod world;

pub(crate) use shown::{
    Heaped, Raising, Rise, Runs, ShownFill, ShownGround, falls_s, run_out, runs_s, seconds_since,
};
pub(crate) use world::{Pours, plugin, reconstruct};

use avian3d::prelude::{Collider, Friction, SimpleCollider};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::construction::fracture::convex_hull;
use crate::ground_field::ContactGround;
use crate::substances::Rubble;
use crate::terrain_grid::facet;
use crate::track::oracle::{DepthOracle, may_face};

/// `Resolution`: how far apart the surface's nodes stand, m: half a track's width, so a track rides
/// two or three of them, and a chunk covers several.
pub(crate) const NODE: f32 = 0.25;
/// `Resolution`: upright lines read in a node's cell along each axis, 5 cm apart: a fifth of the
/// thinnest wall.
const LINES: usize = 5;
/// `Resolution`: nodes along a tile's side (4 m): what one pour rebuilds of the pieces' surface.
pub(crate) const TILE: i32 = 16;
/// `Resolution`: how far from a chunk its rubble is looked for room, m. No pour of one chunk
/// reaches it unless something is wrong.
const WIDEST: f32 = 60.0;

/// What is known at the nodes, by tiles; present only near where something was crushed.
struct Nodes<T>(HashMap<IVec2, Box<[Option<T>; (TILE * TILE) as usize]>>);

impl<T> Default for Nodes<T> {
    fn default() -> Self {
        Self(HashMap::default())
    }
}

impl<T: Copy> Nodes<T> {
    fn get(&self, at: IVec2) -> Option<&T> {
        let (tile, within) = tile_of(at);
        self.0.get(&tile)?[within].as_ref()
    }

    fn get_or_insert(&mut self, at: IVec2, bare: T) -> &mut T {
        let (tile, within) = tile_of(at);
        let tile = (self.0.entry(tile)).or_insert_with(|| Box::new([None; _]));
        tile[within].get_or_insert(bare)
    }
}

/// Where the rubble stands at one node, m of world height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stand {
    ground: f32,
    /// What its sides come to there: under the ground where they end before it.
    pub(crate) rubble: f32,
}

impl Stand {
    /// The surface; the ground where none stands.
    pub(crate) fn top(&self) -> f32 {
        self.ground.max(self.rubble)
    }
}

/// The surface of all crushed rubble of a match, on nodes `NODE` apart about the world's origin.
#[derive(Default)]
pub(crate) struct Surface {
    nodes: Nodes<Stand>,
    /// The steepest it rises along x and along z.
    steepest: Vec2,
}

/// The level a pour stands to (module doc): all the authority tells of it, a world height in
/// [`Self::STEP`]s. Rounded down, so a reach that holds the pour holds what is told of it.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Level(i32);

impl Level {
    /// `Resolution`: m. A power of two, so an `f32` holds every level told exactly; three bytes on
    /// the wire within 128 m of height 0. What rounding down loses of a pour is under a tenth of a
    /// percent (DERIVED: half a step over the 8 m² a brick chunk's rubble covers).
    const STEP: f32 = 1.0 / 8192.0;

    pub(crate) fn of(height: f32) -> Self {
        Self((height / Self::STEP).floor() as i32)
    }

    fn height(self) -> f32 {
        self.0 as f32 * Self::STEP
    }
}

/// What the authority alone keeps at one node.
#[derive(Clone, Copy, Debug)]
struct Matter {
    /// What pieces lie on, m of world height: the surface, or lower, the underside of a building's
    /// part it rose about.
    bed: f32,
    /// The rubble it holds, m of height: less than from the ground to the surface by what solids
    /// took there.
    held: f32,
    /// The pressure it bears, Pa: its last rubble's.
    bears: f32,
}

/// All crushed rubble of a match. AUTHORITY.
#[derive(Resource)]
pub struct Fill {
    pub(crate) surface: Surface,
    matter: Nodes<Matter>,
    /// What it is to a track, and to a loose piece.
    ground: ContactGround,
    friction: Friction,
}

impl FromWorld for Fill {
    fn from_world(_: &mut World) -> Self {
        let types = crate::ground_types::GroundTypes::load_shipped();
        Self {
            surface: Surface::default(),
            matter: Nodes::default(),
            ground: types.get(&types.rubble.value).contact(),
            friction: types.terrain_friction(),
        }
    }
}

/// A chunk as it lay when a press crushed it, and the rubble it makes.
pub(crate) struct Crush {
    /// Its outline from above, counter-clockwise in x and z.
    outline: Vec<Vec2>,
    /// Its highest and its lowest point.
    top: f32,
    foot: f32,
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
            foot: (corners.iter()).fold(f32::INFINITY, |foot, corner| foot.min(corner.y)),
            takes: rubble.bulking * volume / (NODE * NODE),
            rubble,
        }
    }

    /// The point of the outline nearest to plan point `at`; `at` itself inside.
    fn nearest(&self, at: Vec2) -> Vec2 {
        let (mut inside, mut nearest) = (true, Vec2::INFINITY);
        let ends = self.outline.iter().cycle().skip(1);
        for (&a, &b) in self.outline.iter().zip(ends) {
            let (edge, to) = (b - a, at - a);
            inside &= edge.perp_dot(to) >= 0.0;
            let along = (to.dot(edge) / edge.length_squared()).clamp(0.0, 1.0);
            let on = a + edge * along;
            if at.distance(on) < at.distance(nearest) {
                nearest = on;
            }
        }
        if inside { at } else { nearest }
    }

    /// How far plan point `at` lies outside the outline, m; zero inside.
    fn away(&self, at: Vec2) -> f32 {
        at.distance(self.nearest(at))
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

    /// The nodes within `reach` of it: the lowest, and how many along x and z.
    fn window(&self, reach: f32) -> (IVec2, IVec2) {
        let bounds = self.bounds(reach);
        let low = (bounds.min / NODE).ceil().as_ivec2();
        (
            low,
            (bounds.max / NODE).floor().as_ivec2() - low + IVec2::ONE,
        )
    }

    /// The highest level whose rubble ends a node inside `reach` of it, over ground no lower than
    /// `lowest` there.
    fn held_within(&self, reach: f32, lowest: f32) -> f32 {
        lowest + self.rubble.slope * (reach - NODE)
    }

    /// What its rubble poured to `level` over `ground` comes to at every node it reaches.
    fn poured(&self, level: Level, ground: impl Fn(Vec2) -> Option<f32>) -> Vec<(IVec2, Stand)> {
        let level = level.height();
        let mut reach = self.reach();
        let nodes = loop {
            let (low, size) = self.window(reach);
            let nodes: Vec<(IVec2, f32)> = (0..size.x * size.y)
                .map(|k| low + IVec2::new(k % size.x, k / size.x))
                .filter_map(|at| Some((at, ground(at.as_vec2() * NODE)?)))
                .collect();
            let lowest = (nodes.iter()).fold(f32::INFINITY, |low, &(_, ground)| low.min(ground));
            if level <= self.held_within(reach, lowest) || reach >= WIDEST {
                break nodes;
            }
            reach *= 1.5;
        };
        (nodes.into_iter())
            .map(|(at, ground)| {
                let rubble = self.surface(level, self.away(at.as_vec2() * NODE));
                (at, Stand { ground, rubble })
            })
            .collect()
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
        let (low, size) = crush.window(reach);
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
}

/// What a pour changed.
pub(crate) struct Raised {
    pub(crate) level: Level,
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

impl Surface {
    /// One cell with one corner a node high, for what must draw the surface before there is any.
    pub(crate) fn specimen() -> Self {
        let mut surface = Self::default();
        for (at, rubble) in [
            (IVec2::ZERO, NODE),
            (IVec2::X, -NODE),
            (IVec2::Y, -NODE),
            (IVec2::ONE, -NODE),
        ] {
            let ground = 0.0;
            (surface.nodes).get_or_insert(at, Stand { ground, rubble });
        }
        surface
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.nodes.0.is_empty()
    }

    /// Its height over world plan point `at`, where rubble stands in that cell, and its rise along x
    /// and z.
    pub(crate) fn facet(&self, at: Vec2) -> Option<(f32, Vec2)> {
        if self.is_empty() {
            return None;
        }
        let grid = at / NODE;
        let low = grid.floor();
        let tops = self.raised(low.as_ivec2())?.map(|node| node.top());
        let part = grid - low;
        let (height, rise) = facet(tops, part.x, part.y);
        Some((height, rise / NODE))
    }

    /// The cell's corners whose lowest is node `at`, in [`facet`]'s order; `None` where a pour never
    /// read one, so none raised it.
    fn corners(&self, at: IVec2) -> Option<[Stand; 4]> {
        let [a, b, c, d] =
            [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE].map(|by| self.node(at + by));
        Some([a?, b?, c?, d?])
    }

    /// What stands at `node`, where a pour read it.
    pub(crate) fn node(&self, node: IVec2) -> Option<Stand> {
        self.nodes.get(node).copied()
    }

    fn top(&self, node: IVec2) -> Option<f32> {
        self.node(node).map(|node| node.top())
    }

    /// That cell's corners, where rubble stands in it.
    pub(crate) fn raised(&self, at: IVec2) -> Option<[Stand; 4]> {
        let corners = self.corners(at)?;
        let raised = corners.iter().any(|node| node.rubble > node.ground);
        raised.then_some(corners)
    }

    /// Conservative: false only when no part of it can face a ray along `out`.
    pub(crate) fn may_face(&self, out: Vec3) -> bool {
        !self.is_empty() && may_face(self.steepest, out)
    }

    /// How far a ray from `from` goes before it is under the rubble, in lengths of `way` and at most
    /// `most`; `None` where it never is.
    pub(crate) fn cast(&self, from: Vec3, way: Vec3, most: f32) -> Option<f32> {
        if self.is_empty() {
            return None;
        }
        let (at, by) = (from.xz() / NODE, way.xz() / NODE);
        let mut cell = at.floor().as_ivec2();
        let mut start = 0.0;
        loop {
            let within = at - cell.as_vec2();
            // Where it crosses the cell's edge along an axis, or the diagonal its facets meet on.
            let reaches = |edge: f32, from: f32, by: f32| {
                if by == 0.0 {
                    f32::INFINITY
                } else {
                    (edge - from) / by
                }
            };
            let leaves =
                [0, 1].map(|k| reaches(if by[k] > 0.0 { 1.0 } else { 0.0 }, within[k], by[k]));
            let end = leaves[0].min(leaves[1]).min(most).max(start);
            if let Some(tops) = self
                .raised(cell)
                .map(|corners| corners.map(|node| node.top()))
            {
                let gap = |t: f32| {
                    let part = within + by * t;
                    from.y + way.y * t - facet(tops, part.x, part.y).0
                };
                let middle = reaches(1.0, within.element_sum(), by.element_sum()).clamp(start, end);
                for (a, b) in [(start, middle), (middle, end)] {
                    let (over, then) = (gap(a), gap(b));
                    if over <= 0.0 {
                        return Some(a);
                    }
                    if then <= 0.0 {
                        return Some(a + (b - a) * over / (over - then));
                    }
                }
            }
            if end >= most {
                return None;
            }
            let k = usize::from(leaves[1] < leaves[0]);
            cell[k] += if by[k] > 0.0 { 1 } else { -1 };
            start = end;
        }
    }

    /// KEEP (module doc): raises it to the rubble of `crush` poured to `level` over `ground`, and
    /// returns the nodes that rose.
    fn keep(
        &mut self,
        crush: &Crush,
        level: Level,
        ground: impl Fn(Vec2) -> Option<f32>,
    ) -> Vec<Rise> {
        self.lift(&crush.poured(level, ground))
    }

    /// Raises each of these nodes to what stands there, and returns those that rose.
    fn lift(&mut self, nodes: &[(IVec2, Stand)]) -> Vec<Rise> {
        let mut rose = Vec::new();
        for &(at, stands) in nodes {
            let bare = Stand {
                rubble: f32::NEG_INFINITY,
                ..stands
            };
            let node = self.nodes.get_or_insert(at, bare);
            let stood = node.top();
            node.rubble = node.rubble.max(stands.rubble);
            if stands.rubble > stood {
                rose.push(Rise {
                    node: at,
                    by: stands.rubble - stood,
                });
            }
        }
        for &(at, _) in nodes {
            let here = self.top(at).expect("every node read is in");
            let rise = |by| (self.top(at + by)).map_or(0.0, |there| (there - here).abs() / NODE);
            self.steepest = (self.steepest).max(Vec2::new(rise(IVec2::X), rise(IVec2::Y)));
        }
        rose
    }
}

impl DepthOracle for Surface {
    fn depth_along(&self, station: Vec3, out: Vec3, reach: f32) -> f32 {
        (self.cast(station - out * reach, out, 2.0 * reach)).map_or(-reach, |t| reach - t)
    }
}

impl Fill {
    /// What rubble is to a track.
    pub(crate) fn ground(&self) -> ContactGround {
        self.ground
    }

    /// Pours the rubble of `crush` over `ground` into `room`, reading a wider one through `read` for
    /// as long as it does not end inside.
    fn pour(
        &mut self,
        crush: &Crush,
        ground: impl Fn(Vec2) -> Option<f32>,
        mut room: Room,
        read: impl Fn(f32) -> Room,
    ) -> Raised {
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
        let level = Level::of(level);
        let over =
            (self.surface.keep(crush, level, ground).iter()).fold(Rect::EMPTY, |all, rise| {
                let at = rise.node.as_vec2() * NODE;
                all.union(Rect::from_center_half_size(at, Vec2::splat(NODE)))
            });
        for (spot, held) in room.spots.iter().zip(held) {
            let top = self.surface.top(spot.at).unwrap_or(spot.ground);
            let node = (self.matter).get_or_insert(
                spot.at,
                Matter {
                    bed: spot.ground,
                    held: 0.0,
                    bears: 0.0,
                },
            );
            if held > 0.0 {
                node.held += held;
                node.bears = crush.rubble.bears;
            }
            let bed = node.bed.max(top.min(spot.under));
            if bed > node.bed {
                node.bed = bed;
                // Each tile a cell of this node belongs to.
                for by in [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE] {
                    beds.insert(tile_of(spot.at - by).0.to_array());
                }
            }
        }
        Raised {
            level,
            over,
            beds: beds.into_iter().map(IVec2::from).collect(),
        }
    }

    /// POUR (module doc): the level the rubble of `crush` stands to and what each spot of `room`
    /// takes of it, m of height; `None` where it does not end inside.
    fn settle(&self, crush: &Crush, room: &Room) -> Option<(f32, Vec<f32>)> {
        let spots = &room.spots;
        let old: Vec<f32> = (spots.iter())
            .map(|spot| self.surface.top(spot.at).unwrap_or(spot.ground))
            .collect();
        let mut hollow: Vec<f32> = (spots.iter().zip(&old))
            .map(|(spot, &old)| {
                let held = self.matter.get(spot.at).map_or(0.0, |node| node.held);
                (spot.room(old) - held).max(0.0)
            })
            .collect();
        // The lowest ground: a level at which the rubble covers nothing.
        let lowest = (spots.iter()).fold(f32::INFINITY, |low, spot| low.min(spot.ground));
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
                return Some((lowest, takes));
            }
        }
        let need = crush.takes - first;
        let full: Vec<f32> = (spots.iter().zip(&old))
            .map(|(spot, &old)| spot.room(old))
            .collect();
        // What spot `k` takes where the rubble stands to `level`.
        let gain = |level: f32, k: usize| {
            let y = crush.surface(level, spots[k].away);
            if y > old[k] {
                hollow[k] + spots[k].room(y) - full[k]
            } else {
                0.0
            }
        };
        let total = |level: f32| (0..spots.len()).map(|k| gain(level, k)).sum::<f32>();
        let mut high = crush.held_within(room.reach, lowest);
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
}

#[cfg(test)]
mod tests;
