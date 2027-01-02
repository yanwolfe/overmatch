//! Crushed masonry as ground, in the game's environment destruction (game state only).
//!
//! A press turns a loose chunk into its own rubble (`crate::debris::press`). The rubble stays where
//! the chunk lay, as one height surface on the ground field, and packs firm: it carries what
//! drives over it and never gives. The narrative, its alternatives and its numbers are
//! `.agents/scratch/heap-design-2026-12-27.md`.
//!
//! THE LAW. Crushing changes the form of matter, never its amount.
//! * POUR. A chunk of solid volume `V` whose top stood at `T` leaves a flat top over its outline
//!   with sides at slope `s`: at plan distance `d` from the outline, `y = min(T, a - s d)`, on one
//!   patch of ground about it ([`Spread`]). The one level `a` is the highest at which the free room
//!   there up to `y` is no more than `k V`, and the flat top goes no farther out than the rubble would
//!   on bare level ground ([`Crush::highest`]). Free room is what no solid and no rubble takes, below
//!   the surface too: each node keeps the rubble it holds, so a hollow left by a piece that moved
//!   away fills before the surface rises there, the chunk's own first.
//! * BRINK. Ground that falls away as steeply as rubble stands, or steeper, holds none. A pour fills up
//!   to its brink and what goes over runs down, unless the rest of it fills all below to the brink, as
//!   in a ditch. On such a bank itself none stands.
//! * KEEP. The surface is the highest any pour left. So no pour lifts anything above the chunk it
//!   came from, no side stands steeper than `s`, and the order of the pours does not matter to it.
//!
//! `k`, `s` and what the rubble bears are its material's ([`Rubble`]).
//!
//! WHO KNOWS IT. The authority pours, and its record tells each pour's one [`Level`]
//! (`Event::Crushed`). From that, the crushed chunk and the ground, KEEP is the same function on
//! every machine ([`Crush::poured`], [`Surface::keep`]): [`Fill`] on the authority, [`ShownFill`]
//! where the match is drawn.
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
//! ground type `ground_types.ron` names; what runs down a bank is gone, lying too thin there to
//! carry anything, and so is what finds no room under its chunk's top that near.

mod shown;
mod world;

pub(crate) use shown::{Raising, Rise, Runs, ShownFill, ShownGround, run_out};
pub(crate) use world::{Pours, plugin, reconstruct};

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

use avian3d::prelude::{Collider, Friction, SimpleCollider};
use bevy::math::FloatOrd;
use bevy::platform::collections::{HashMap, HashSet};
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

    /// What lies `deep` m under it.
    fn under(self, deep: f32) -> Self {
        Self {
            rubble: self.rubble - deep,
            ..self
        }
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
/// [`Self::STEP`]s.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Level(i32);

impl Level {
    /// `Resolution`: m. A power of two, so an `f32` holds every level told exactly; three bytes on
    /// the wire within 128 m of height 0. What is told of a pour is some three tenths of a percent
    /// short of it (DERIVED: a step and a half over the 8 m² a brick chunk's rubble covers).
    const STEP: f32 = 1.0 / 8192.0;

    /// Of a pour that stands to `height`: rounded down, and one step less. At a brink a pour stands to
    /// the very level that passes it, and a machine that fuses its multiply-adds reads that level an
    /// `f32`'s rounding lower: it would draw the rubble down the whole bank.
    pub(crate) fn of(height: f32) -> Self {
        Self((height / Self::STEP).floor() as i32 - 1)
    }

    fn height(self) -> f32 {
        self.0 as f32 * Self::STEP
    }
}

/// What the authority alone keeps at one node.
#[derive(Clone, Copy, Debug, Default)]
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

    /// The work of making the room its rubble takes beyond the chunk's own, against the pressure that
    /// rubble bears, J: units that come apart ride up on each other under what presses them.
    pub(crate) fn loosens(&self) -> f32 {
        let grows = self.takes * NODE * NODE * (1.0 - self.rubble.bulking.recip());
        self.rubble.bears * grows.max(0.0)
    }

    /// The most its rubble carries over the chunk's own outline, N.
    pub(crate) fn bears(&self) -> f32 {
        // About one of its corners: the world's origin is far, and rounding would take the area.
        let from = self.outline[0];
        let twice: f32 = (self.outline.windows(2))
            .map(|edge| (edge[0] - from).perp_dot(edge[1] - from))
            .sum();
        self.rubble.bears * twice / 2.0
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

    /// How far out its rubble goes on bare level ground: a cone of it, which an outline only makes
    /// lower.
    fn reach(&self) -> f32 {
        let volume = self.takes * NODE * NODE;
        let cone = 3.0 * volume / (std::f32::consts::PI * self.rubble.slope);
        cone.cbrt() + 2.0 * NODE
    }

    /// The highest level a pour of it stands to: its flat top goes no farther out than [`Self::reach`].
    fn highest(&self) -> f32 {
        self.top + self.rubble.slope * self.reach()
    }

    /// Whether a pour of it may stand to `level`.
    pub(crate) fn stands_to(&self, level: Level) -> bool {
        level.height() <= self.highest()
    }

    /// The nodes no farther than `reach` from it along either axis.
    fn nodes(&self, reach: f32) -> IRect {
        let corners = (self.outline.iter()).fold(Rect::EMPTY, |all, &at| all.union_point(at));
        let bounds = corners.inflate(reach);
        IRect {
            min: (bounds.min / NODE).ceil().as_ivec2(),
            max: (bounds.max / NODE).floor().as_ivec2(),
        }
    }

    /// What its rubble poured to `level` over `ground` comes to, at every node it covers and those
    /// beside them.
    fn poured(&self, level: Level, ground: impl Fn(Vec2) -> Option<f32>) -> Vec<(IVec2, Stand)> {
        let level = level.height();
        let mut spread = Spread::of(self, ground);
        while spread.comes(level).is_some() {}
        (spread.spots.iter())
            .map(|spot| {
                let rubble = self.surface(level, spot.away);
                let ground = spot.ground;
                (spot.at, Stand { ground, rubble })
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
#[derive(Clone)]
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

/// The nodes from `low` to `high`.
fn each(low: IVec2, high: IVec2) -> impl Iterator<Item = IVec2> {
    (low.y..=high.y).flat_map(move |y| (low.x..=high.x).map(move |x| IVec2 { x, y }))
}

/// A node by the patch of a pour, or in it.
#[derive(Clone, Copy)]
struct Spot {
    at: IVec2,
    ground: f32,
    /// Its plan distance from the crushed chunk's outline.
    away: f32,
}

/// The patch the rubble of a crush covers as its level rises (module doc, BRINK): from its chunk
/// over the ground alone, always to the node beside the patch that it clears first. So ground that
/// lies lower past a brink is no part of it below the brink's level, and no node is read but the
/// patch's and those beside it, however far the ground falls away.
struct Spread<'a, G> {
    crush: &'a Crush,
    ground: G,
    /// Every node read, the chunk's own first.
    spots: Vec<Spot>,
    met: HashSet<IVec2>,
    /// Those it does not cover yet, by the level past which it does, and then the lowest first.
    beside: BinaryHeap<Reverse<(FloatOrd, FloatOrd, usize)>>,
}

impl<'a, G: Fn(Vec2) -> Option<f32>> Spread<'a, G> {
    fn of(crush: &'a Crush, ground: G) -> Self {
        /// Resolution: some node lies this near any point of an outline.
        const NEAREST: f32 = NODE * std::f32::consts::FRAC_1_SQRT_2;
        let mut spread = Self {
            crush,
            ground,
            spots: Vec::new(),
            met: HashSet::default(),
            beside: BinaryHeap::new(),
        };
        let own = crush.nodes(NEAREST);
        for at in each(own.min, own.max) {
            if crush.away(at.as_vec2() * NODE) <= NEAREST {
                spread.meet(at, f32::NEG_INFINITY);
            }
        }
        spread
    }

    /// Reads node `at`, beside one covered past level `from`. None is ever covered where the ground
    /// is as high as the chunk's top, or the world ends.
    fn meet(&mut self, at: IVec2, from: f32) {
        if !self.met.insert(at) {
            return;
        }
        let plan = at.as_vec2() * NODE;
        let Some(ground) = (self.ground)(plan) else {
            return;
        };
        let away = self.crush.away(plan);
        if ground < self.crush.top {
            let clears = ground + self.crush.rubble.slope * away;
            let next = (
                FloatOrd(from.max(clears)),
                FloatOrd(clears),
                self.spots.len(),
            );
            self.beside.push(Reverse(next));
        }
        self.spots.push(Spot { at, ground, away });
    }

    /// The next node it covers below `level`, with the level past which it does.
    fn comes(&mut self, level: f32) -> Option<(f32, Spot)> {
        let from = self.first().filter(|from| *from < level)?;
        let Reverse((.., k)) = self.beside.pop()?;
        let spot = self.spots[k];
        for by in each(IVec2::NEG_ONE, IVec2::ONE) {
            self.meet(spot.at + by, from);
        }
        Some((from, spot))
    }

    /// The level past which it covers another node; `None` where it never will.
    fn first(&self) -> Option<f32> {
        (self.beside.peek()).map(|Reverse((from, ..))| from.0)
    }
}

/// What solids take of the room about one node.
struct Taken {
    /// Where each upright line of its cell runs inside them, lowest first and each stretch once.
    lines: Box<[Vec<[f32; 2]>; LINES * LINES]>,
    /// The lowest underside of a building's part over the four cells it is a corner of.
    under: f32,
}

impl Default for Taken {
    fn default() -> Self {
        Self {
            lines: Box::default(),
            under: f32::INFINITY,
        }
    }
}

/// What solids take of the room about a crush, where that was read.
#[derive(Default)]
struct Room {
    read: Vec<IRect>,
    /// At the nodes read that a solid stands by, until it is asked for.
    taken: HashMap<IVec2, Taken>,
}

impl Room {
    /// Reads `solids` at `nodes`, but for those it has read.
    fn read(&mut self, nodes: IRect, solids: &[Solid]) {
        let read = &self.read;
        let fresh = |at: IVec2| nodes.contains(at) && !read.iter().any(|nodes| nodes.contains(at));
        let mut taken: HashMap<IVec2, Taken> = HashMap::default();
        let half = (LINES / 2) as i32;
        for solid in solids {
            let first = (solid.min.xz() / NODE).round().as_ivec2();
            let last = (solid.max.xz() / NODE).round().as_ivec2();
            // A line beside them stands in a cell of theirs.
            for at in each(first.max(nodes.min - 1), last.min(nodes.max + 1)) {
                for line in 0..LINES * LINES {
                    let off = IVec2::new((line % LINES) as i32, (line / LINES) as i32) - half;
                    let plan = (at.as_vec2() + off.as_vec2() / LINES as f32) * NODE;
                    let Some((lowest, highest, _)) = solid.upright(plan) else {
                        continue;
                    };
                    if fresh(at) {
                        taken.entry(at).or_default().lines[line].push([lowest, highest]);
                    }
                    if solid.part {
                        // The corners of the cell the line stands in; of both, on their edge.
                        let far = off.signum();
                        for corner in [IVec2::ZERO, far.with_y(0), far.with_x(0), far] {
                            if fresh(at + corner) {
                                let node = taken.entry(at + corner).or_default();
                                node.under = node.under.min(lowest);
                            }
                        }
                    }
                }
            }
        }
        for line in taken.values_mut().flat_map(|node| node.lines.iter_mut()) {
            line.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]));
            let mut end = f32::NEG_INFINITY;
            for [low, high] in line {
                *low = low.max(end);
                *high = high.max(*low);
                end = *high;
            }
        }
        self.read.push(nodes);
        self.taken.extend(taken);
    }

    /// What solids take at node `at`, asked once; its whole tile is read, among `solids`, where it
    /// was not.
    fn take(&mut self, at: IVec2, solids: impl Fn(IRect) -> Vec<Solid>) -> Option<Taken> {
        if !self.read.iter().any(|nodes| nodes.contains(at)) {
            let min = tile_of(at).0 * TILE;
            let tile = IRect {
                min,
                max: min + TILE - 1,
            };
            self.read(tile, &solids(tile));
        }
        self.taken.remove(&at)
    }
}

/// A node of a pour's patch, or of its chunk's own hollow.
struct Filled {
    spot: Spot,
    /// The level past which the pour covers it.
    from: f32,
    taken: Option<Taken>,
    /// Where the surface stood before, and the room under that: all of it, and what holds no rubble.
    old: f32,
    full: f32,
    hollow: f32,
    /// What the pour leaves there, m of height.
    takes: f32,
}

impl Filled {
    /// Its room from the ground up to `y` that no solid takes, m of height.
    fn room(&self, y: f32) -> f32 {
        let ground = self.spot.ground;
        let height = (y - ground).max(0.0);
        let Some(taken) = &self.taken else {
            return height;
        };
        let inside: f32 = (taken.lines.iter().flatten())
            .map(|&[low, high]| (high.min(y) - low.max(ground)).max(0.0))
            .sum();
        (height - inside / (LINES * LINES) as f32).max(0.0)
    }

    /// What it takes where the rubble comes to `y`.
    fn gain(&self, y: f32) -> f32 {
        if y > self.old {
            self.hollow + self.room(y) - self.full
        } else {
            0.0
        }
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
        self.cell_at(at, |node| node.top())
    }

    /// As [`Self::facet`], its sides going on into the ground.
    pub(crate) fn sides(&self, at: Vec2) -> Option<(f32, Vec2)> {
        self.cell_at(at, |node| node.rubble)
    }

    fn cell_at(&self, at: Vec2, height: fn(Stand) -> f32) -> Option<(f32, Vec2)> {
        if self.is_empty() {
            return None;
        }
        let grid = at / NODE;
        let low = grid.floor();
        let heights = self.raised(low.as_ivec2())?.map(height);
        let part = grid - low;
        let (height, rise) = facet(heights, part.x, part.y);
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

    /// The highest rubble stands over the square of half-side `reach` about plan point `at`; `None`
    /// where none does.
    pub(crate) fn highest(&self, at: Vec2, reach: f32) -> Option<f32> {
        if self.is_empty() {
            return None;
        }
        let low = ((at - reach) / NODE).floor().as_ivec2();
        let high = ((at + reach) / NODE).ceil().as_ivec2();
        (each(low, high).filter_map(|at| self.node(at)))
            .filter(|node| node.rubble > node.ground)
            .map(|node| node.rubble)
            .reduce(f32::max)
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

    /// KEEP (module doc): raises each of these nodes to what a pour comes to there, and returns those
    /// that rose.
    fn keep(&mut self, nodes: &[(IVec2, Stand)]) -> Vec<Rise> {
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

impl Surface {
    /// Raises it to what lies `deep` m under `over` at each node, in every tile where `over` rose about one
    /// of `rose`. What stands higher stays. It is for what lies on it: [`Self::may_face`] does not hold for it.
    pub(crate) fn follow(
        &mut self,
        over: &Self,
        rose: impl Iterator<Item = IVec2>,
        deep: impl Fn(IVec2) -> f32,
    ) {
        // The nodes beside one that rose may be new, and count where its sides end.
        let tiles: HashSet<IVec2> = rose
            .flat_map(|at| each(tile_of(at - 1).0, tile_of(at + 1).0))
            .collect();
        for tile in tiles {
            let Some(stands) = over.nodes.0.get(&tile) else {
                continue; // No pour read a node of it.
            };
            let own = (self.nodes.0.entry(tile)).or_insert_with(|| Box::new([None; _]));
            for (k, (own, stands)) in own.iter_mut().zip(stands.iter()).enumerate() {
                let Some(stands) = stands else {
                    continue;
                };
                let k = k as i32;
                let under = stands.under(deep(tile * TILE + IVec2::new(k % TILE, k / TILE)));
                let own = own.get_or_insert(under);
                own.rubble = own.rubble.max(under.rubble);
            }
        }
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

    /// Pours the rubble of `crush` over `ground` into what `room` says solids leave, reading those
    /// that `solids` finds about farther nodes where it comes to them.
    fn pour(
        &mut self,
        crush: &Crush,
        ground: impl Fn(Vec2) -> Option<f32>,
        mut room: Room,
        solids: impl Fn(IRect) -> Vec<Solid>,
    ) -> Raised {
        let spread = Spread::of(crush, &ground);
        let (level, filled) = self.settle(spread, |at| room.take(at, &solids));
        let level = Level::of(level);
        let poured = crush.poured(level, &ground);
        let over = (self.surface.keep(&poured).iter()).fold(Rect::EMPTY, |all, rise| {
            let at = rise.node.as_vec2() * NODE;
            all.union(Rect::from_center_half_size(at, Vec2::splat(NODE)))
        });
        let bare = |bed: f32| Matter {
            bed,
            ..Matter::default()
        };
        // Those beside it too: a cell is one to lie on once its four corners are known.
        for &(at, stands) in &poured {
            self.matter.get_or_insert(at, bare(stands.ground));
        }
        let mut beds = BTreeSet::new();
        for Filled {
            spot, taken, takes, ..
        } in filled
        {
            let top = self.surface.top(spot.at).unwrap_or(spot.ground);
            let node = self.matter.get_or_insert(spot.at, bare(spot.ground));
            if takes > 0.0 {
                node.held += takes;
                node.bears = crush.rubble.bears;
            }
            let under = taken.map_or(f32::INFINITY, |taken| taken.under);
            let bed = node.bed.max(top.min(under));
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

    /// Node `spot` as a pour finds it, covered past level `from`, `taken` there by solids.
    fn found(&self, (from, spot): (f32, Spot), taken: Option<Taken>) -> Filled {
        let old = self.surface.top(spot.at).unwrap_or(spot.ground);
        let mut node = Filled {
            spot,
            from,
            taken,
            old,
            full: 0.0,
            hollow: 0.0,
            takes: 0.0,
        };
        node.full = node.room(old);
        let held = self.matter.get(spot.at).map_or(0.0, |node| node.held);
        node.hollow = (node.full - held).max(0.0);
        node
    }

    /// POUR (module doc): the level the rubble of a crush stands to, and the nodes it looked at with
    /// what it leaves there. `taken` is asked once a node for what solids take.
    fn settle<G: Fn(Vec2) -> Option<f32>>(
        &self,
        mut spread: Spread<G>,
        mut taken: impl FnMut(IVec2) -> Option<Taken>,
    ) -> (f32, Vec<Filled>) {
        let crush = spread.crush;
        // A level at which it covers nothing.
        let lowest = (spread.first()).map_or(crush.foot, |first| first.min(crush.foot));
        // Its own hollow first.
        let mut own: BTreeMap<[i32; 2], Filled> = (spread.spots.iter())
            .filter(|spot| spot.away <= 0.0)
            .map(|&spot| {
                let node = self.found((lowest, spot), taken(spot.at));
                (spot.at.to_array(), node)
            })
            .collect();
        let hollow: f32 = own.values().map(|node| node.hollow).sum();
        let share = if hollow > crush.takes {
            crush.takes / hollow
        } else {
            1.0
        };
        for node in own.values_mut() {
            node.takes = node.hollow * share;
            node.hollow -= node.takes;
        }
        let need = crush.takes - hollow;
        if need <= 0.0 {
            return (lowest, own.into_values().collect());
        }
        // The patch so far, in the order it was covered.
        let mut nodes: Vec<Filled> = Vec::new();
        // What it takes where the rubble stands to `level`, added up no farther than past `need`.
        let mut takes = |level: f32, nodes: &mut Vec<Filled>, spread: &mut Spread<G>| {
            let gain = |node: &Filled| node.gain(crush.surface(level, node.spot.away));
            let covered = nodes.iter().take_while(|node| node.from < level);
            let mut sum: f32 = covered.map(gain).sum();
            while sum <= need
                && let Some((from, spot)) = spread.comes(level)
            {
                let node = match own.remove(&spot.at.to_array()) {
                    Some(own) => Filled { from, ..own },
                    None => self.found((from, spot), taken(spot.at)),
                };
                sum += gain(&node);
                nodes.push(node);
            }
            sum
        };
        let (mut low, mut high) = (lowest, crush.highest());
        // Resolution: halvings that take a few metres to an f32's rounding of a world height.
        for _ in 0..24 {
            let level = (low + high) / 2.0;
            if takes(level, &mut nodes, &mut spread) > need {
                high = level;
            } else {
                low = level;
            }
        }
        // What the lower level leaves goes where the upper one would put it in the same patch: the
        // nodes the surface comes level with there, whose hollows open. What they cannot take is past
        // a brink, or over the chunk's top.
        let gains: Vec<[f32; 2]> = (nodes.iter())
            .take_while(|node| node.from < low)
            .map(|node| {
                let [under, over] =
                    [low, high].map(|level| node.gain(crush.surface(level, node.spot.away)));
                [under, (over - under).max(0.0)]
            })
            .collect();
        let [under, spare] = [0, 1].map(|k| gains.iter().map(|gains| gains[k]).sum::<f32>());
        let share = if spare > 0.0 {
            ((need - under) / spare).min(1.0)
        } else {
            0.0
        };
        for (node, [under, rest]) in nodes.iter_mut().zip(gains) {
            node.takes += under + rest * share;
        }
        nodes.extend(own.into_values());
        (low, nodes)
    }
}

#[cfg(test)]
mod tests;
