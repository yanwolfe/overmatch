//! What leaves a crush larger than a brick, half-size pieces and clumps of bricks, as small rigid bodies
//! on each player's machine (game state only, view only). The laws and the page they were built and
//! measured on: `.agents/scratch/heap-design-2026-12-27.md`, The middle layer.
//!
//! - **One way.** A body meets what is drawn: the ground, the rubble on it, the whole pieces and the
//!   tanks ([`Stander`]). Nothing there feels it.
//! - **Nothing leaves faster than what struck it**, but for its bounce. A contact puts a body out of what
//!   it is found inside no faster than it came in and [`OUT_M_S`] or [`EASE_M_S`] more, and what only the
//!   putting out added is taken from its speed again ([`Body::settle`]).
//! - **Loose brick** gives under one by the substance's `sinks_m`, and as far again as it is pressed: each
//!   point keeps how deep it stands ([`Body::beds`]). Rubble that rises under one lifts it; once half
//!   buried it stays, and covered it is gone.
//! - **Bodies find no hold on each other**: they part by equal pushes, and one on top slides off.
//! - **Under a track** one goes into the brick or is squeezed out sideways. Caught for the substance's
//!   `crushed_s` it is brick ([`End::Crushed`]).
//! - **A hard landing parts one**: each holds up to a landing speed of its own ([`New::holds_m_s`],
//!   [`End::Parted`]).
//! - **Too many at rest** and the oldest melt into what they lie on ([`Bodies::make_room`]).
//! - **At rest it is still**, and costs nothing, until what bears it moves, a body it touches wakes or
//!   ends, something is pushed into it or rubble rises under it. On one whole piece alone, or on a tank
//!   alone, it rides with that.

use bevy::math::{DVec3, Mat3, Vec3A};
use bevy::prelude::*;

use super::beds::FRESH_S;
use super::fine::Floor;
use super::flight::SPIN_RAD_S;
use super::held;
use super::matter::{self, Matter};
use super::motion::{self, BEARING_COS, Bounds, Site, Step};
use crate::construction::fracture::Block;
use crate::track::derive::G;
use crate::vfx::ViewRng;

/// Resolution: one step of a body, s: at 120 a second a fall from a wall's height goes under 4 cm a step,
/// a third of the thinnest clump.
const STEP_S: f32 = 1.0 / 120.0;
/// Resolution: the most steps a frame takes; a longer frame leaves the bodies behind, never the frame.
const STEPS: usize = 8;
/// Resolution: how often a step goes over its contacts. Each settles what the others moved.
const TURNS: usize = 3;
/// Resolution: how far two bodies, or a body and a whole piece, lie in each other before they push, m:
/// their drawn faces are broken, so planes that meet exactly would hang on a corner.
const LAP_M: f32 = 0.012;
const SKIN_M: f32 = 0.005;
/// Resolution: how fast one found inside something is put out, above the speed it came in at, m/s: by the
/// tank and the whole pieces, which will not wait for it, and by all else.
const OUT_M_S: f32 = 1.0;
const EASE_M_S: f32 = 0.35;
/// Resolution: the most of a depth one contact answers, m: a body born across a face leaves it over
/// several steps and not in one. By rubble, by ground and whole pieces, by a tank.
const RUBBLE_DEEP_M: f32 = 0.03;
const DEEP_M: f32 = 0.04;
const TANK_DEEP_M: f32 = 0.08;
/// Resolution: the farthest one step squeezes a body out from under a sole, m: 1.5 m/s.
const SQUEEZE_M: f32 = 0.013;
/// Resolution: a contact that closes slower than this is no blow: it neither bounces nor sounds, m/s.
const BLOW_M_S: f32 = 0.6;
/// Resolution: the least speed a body may always leave a step with, m/s: one that a sole squeezes out,
/// and any other, which settles by it.
const SQUEEZED_M_S: f32 = 0.8;
const SETTLES_M_S: f32 = 0.1;
/// Resolution: the share of what two bodies lie in each other that one turn parts them by: one between
/// two others finds its place over several.
const PARTS: f32 = 0.3;
/// Resolution: a body slower than this, m/s, its turning at its farthest point with it, is calm. It loses
/// this share of its speeds a second, and as much again for each second it has been calm: a contact of
/// a few points would rock it for ever.
const CALM_M_S: f32 = 0.6;
const CALMS_PER_S: f32 = 8.0;
/// Resolution: how deep a tank or a whole piece must stand in a body to have caught it, m.
const CAUGHT_M: f32 = 0.04;
/// Resolution: how much deeper than it came to rest a body is found in something before it wakes, m.
const STIRS_M: f32 = 0.015;
/// Resolution: how far what bears a body goes before that wakes: m, and the least cosine of half the
/// angle one alone carries it through: 3.6°.
const BEARER_M: f32 = 0.02;
const CARRIED_M: f32 = 0.05;
const CARRIED_COS: f32 = 0.9995;
/// Resolution: a body that went less than this far in [`TRY_S`] is at rest, m, and how much farther that
/// may be for each second it has been slow: one wedged for good shakes by a little.
const STAYED_M: f32 = 0.004;
const STAYED_M_S: f32 = 0.05;
const TRY_S: f32 = 0.25;
/// Resolution: no body comes to rest this far inside another, m, but for one that finds no way out in
/// [`STUCK_S`].
const NEST_M: f32 = 0.03;
const STUCK_S: f32 = 2.0;
/// Resolution: a body is drawn as if pulled along on a thread this long, m: what works to and fro by less
/// is not seen.
const THREAD_M: f32 = 0.007;
/// Resolution: and pulled until this share of it is left, a kilometre from the middle of the map too: were it all,
/// rounding would draw one at rest anew in every frame.
const PULLED: f32 = 0.9;
/// Resolution: how near something is looked for about a body, past what both reach, m: farther than either
/// goes in the steps of a frame.
const NEAR_M: f32 = 0.15;
/// Resolution: two points of a body nearer than this are met as one, m.
const SAME_POINT_M: f32 = 0.035;

/// Resolution: how long one takes to melt into what it lies on, s.
const MELTS_S: f32 = 2.0;

/// A body's pose: where its middle lies, and its turn from the frame it was cut in.
type Pose = Isometry3d;

/// A convex solid as contacts read it, about its middle.
#[derive(Clone, Debug)]
pub(super) struct Solid {
    /// Its middle in the frame it was cut in.
    pub(super) centre: Vec3,
    /// The matter it holds, m³.
    pub(super) volume: f32,
    /// What is tried against other things: its corners and the middles of its faces.
    points: Vec<Vec3>,
    planes: Vec<(Vec3, f32)>,
    /// The inverse of its angular inertia a kilogram, m⁻².
    unspin: Mat3,
    /// The farthest of its points.
    reach: f32,
}

impl Solid {
    /// A solid of `volume` about `centre`, its `points` and `planes` in the frame it was cut in.
    pub(super) fn new(
        (centre, volume): (Vec3, f32),
        points: impl IntoIterator<Item = Vec3>,
        planes: impl IntoIterator<Item = (Vec3, f32)>,
        unspin: Mat3,
    ) -> Self {
        let mut own: Vec<Vec3> = Vec::new();
        for point in points {
            let point = point - centre;
            if own.iter().all(|at| at.distance(point) >= SAME_POINT_M) {
                own.push(point);
            }
        }
        Self {
            centre,
            volume,
            reach: own.iter().map(|p| p.length()).fold(0.0, f32::max),
            points: own,
            planes: (planes.into_iter())
                .map(|(n, o)| (n, o - n.dot(centre)))
                .collect(),
            unspin,
        }
    }

    pub(super) fn of(block: &Block) -> Self {
        let matter = block.matter(DVec3::ZERO);
        let middles = (block.faces().into_iter())
            .map(|(_, corners)| corners.iter().sum::<Vec3>() / corners.len() as f32);
        Self::new(
            (matter.centroid().as_vec3(), matter.volume as f32),
            block.points.iter().copied().chain(middles),
            block.planes.iter().copied(),
            (matter.tensor() * matter.volume.recip())
                .inverse()
                .as_mat3(),
        )
    }

    /// Its highest and its lowest point, the frame it was cut in standing at `frame`.
    pub(super) fn span(&self, frame: Isometry3d) -> (f32, f32) {
        span(self.points.iter().map(|&p| frame * (p + self.centre)))
    }

    /// The turning, rad/s, that a push to `by` leaves in it, the frame it was cut in turned by `turn`: it
    /// takes the push at one of its points on the side that comes from.
    pub(super) fn spun(&self, turn: Quat, by: Vec3, rng: &mut ViewRng) -> Vec3 {
        let own = turn.inverse() * by;
        let side: Vec<Vec3> = (self.points.iter().copied())
            .filter(|point| point.dot(own) < 0.0)
            .collect();
        // A push to nowhere has no side.
        let from = side.get((rng.next_f32() * side.len() as f32) as usize);
        let spin = from.map_or(Vec3::ZERO, |from| self.unspin * from.cross(own));
        (turn * spin).clamp_length_max(SPIN_RAD_S)
    }

    /// How deep `at`, in its own frame, lies in it, and the outward normal of the face it is nearest.
    fn deep(&self, at: Vec3) -> Option<(f32, Vec3)> {
        if at.length_squared() > self.reach * self.reach {
            return None;
        }
        deepest(&self.planes, self.planes.len(), at)
    }
}

/// The greatest and the least height of `points`.
fn span(points: impl Iterator<Item = Vec3>) -> (f32, f32) {
    points.fold((f32::NEG_INFINITY, f32::INFINITY), |(top, low), p| {
        (top.max(p.y), low.min(p.y))
    })
}

/// Whether what reaches `reach` about `at` lies wholly before one of `planes`: it touches nothing they bound.
fn clear_of(planes: &[(Vec3, f32)], at: Vec3, reach: f32) -> bool {
    (planes.iter()).any(|&(normal, offset)| normal.dot(at) - offset > reach)
}

/// How deep `at` lies behind all of `planes`, and the normal of the nearest of the first `open`.
fn deepest(planes: &[(Vec3, f32)], open: usize, at: Vec3) -> Option<(f32, Vec3)> {
    let mut nearest = (f32::NEG_INFINITY, Vec3::ZERO);
    for (k, &(normal, offset)) in planes.iter().enumerate() {
        let gap = normal.dot(at) - offset;
        if gap >= 0.0 {
            return None;
        }
        if k < open && gap > nearest.0 {
            nearest = (gap, normal);
        }
    }
    Some((-nearest.0, nearest.1))
}

/// The shape of something drawn that a body meets, in its own frame.
#[derive(Clone, Debug, Default)]
pub(super) struct Shape {
    points: Vec<Vec3>,
    planes: Vec<(Vec3, f32)>,
    /// How many of its planes, the first ones, put a body out; the rest only bound it.
    open: usize,
    middle: Vec3,
    reach: f32,
}

impl Shape {
    pub(super) fn of(block: &Block) -> Self {
        Self {
            points: block.points.clone(),
            planes: block.planes.clone(),
            open: block.planes.len(),
            middle: (block.min + block.max) / 2.0,
            reach: (block.max - block.min).length() / 2.0,
        }
    }

    /// Its highest and its lowest point, it standing at `frame`.
    pub(super) fn span(&self, frame: Isometry3d) -> (f32, f32) {
        span(self.points.iter().map(|&p| frame * p))
    }

    /// One shoe of a belt, about its sole's middle: across, up to the wheels, and along the belt. It puts
    /// a body out through its sole and its side edges; past its ends are its neighbours.
    pub(super) fn shoe(half_width: f32, half_pitch: f32, thickness: f32) -> Self {
        let sole = [-1.0, -0.5, 0.0, 0.5, 1.0].map(|across| Vec3::X * across * half_width);
        let edges = [-1.0, 1.0].map(|side| Vec3::new(side * half_width, thickness, 0.0));
        Self {
            points: sole.into_iter().chain(edges).collect(),
            planes: vec![
                (Vec3::NEG_Y, 0.0),
                (Vec3::X, half_width),
                (Vec3::NEG_X, half_width),
                (Vec3::Y, thickness),
                (Vec3::Z, half_pitch),
                (Vec3::NEG_Z, half_pitch),
            ],
            open: 3,
            middle: Vec3::Y * thickness / 2.0,
            reach: Vec3::new(half_width, thickness / 2.0, half_pitch).length(),
        }
    }
}

/// What a [`Stander`] is to a body that meets it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum What {
    /// A whole piece: a site and its chunk.
    Chunk(usize, usize),
    /// Of a belt's run that bears down, so it bears no body.
    Shoe,
    /// A part of this tank's hull; all of them move as one.
    Hull(Entity),
}

/// Something drawn that a body meets and never moves: where it is now, and was a frame ago.
#[derive(Clone, Copy)]
pub(super) struct Stander<'a> {
    pub(super) shape: &'a Shape,
    pub(super) now: Isometry3d,
    pub(super) last: Isometry3d,
    pub(super) what: What,
}

impl Stander<'_> {
    fn middle(&self) -> Vec3 {
        self.now * self.shape.middle
    }

    /// Where it is `share` of the way through the frame.
    fn at(&self, share: f32) -> Isometry3d {
        Isometry3d {
            rotation: self.last.rotation.slerp(self.now.rotation, share),
            translation: self.last.translation.lerp(self.now.translation, share),
        }
    }

    /// How its point at world `at` moves, it standing at `pose`.
    fn velocity(&self, pose: Isometry3d, at: Vec3, step: Step) -> Vec3 {
        let own = Vec3::from(pose.inverse_transform_point(at));
        step.velocity(self.last * own, self.now * own)
    }
}

/// What the bodies meet in a frame.
pub(super) struct Around<'a> {
    pub(super) sites: &'a [Site],
    pub(super) ground: Floor<'a>,
    /// The soles and hulls of the tanks near.
    pub(super) steel: &'a [Stander<'a>],
    /// The nodes of the rubble's surface that rose in it, world plan.
    pub(super) rose: &'a [Vec2],
    pub(super) step: Step,
}

impl<'a> Around<'a> {
    /// The whole pieces that may touch `bounds`.
    fn near(&self, bounds: &Bounds) -> impl Iterator<Item = Stander<'a>> {
        let chunks = |(s, site): (usize, &'a Site)| site.near(bounds).map(move |c| (s, c));
        self.standing((self.sites.iter().enumerate()).flat_map(chunks))
    }

    /// The whole pieces and the parts of tanks that moved in this frame.
    fn moved(&self) -> impl Iterator<Item = Stander<'a>> {
        let now = self.step.now;
        let chunks = move |(s, site): (usize, &'a Site)| site.stirred(now).map(move |c| (s, c));
        let steel = self.steel.iter().filter(|steel| steel.last != steel.now);
        self.standing((self.sites.iter().enumerate()).flat_map(chunks))
            .chain(steel.copied())
    }

    /// Where what bears a body was a frame ago, and is; `None` once it is no more.
    fn bearer(&self, what: What) -> Option<(Isometry3d, Isometry3d)> {
        if let What::Chunk(s, c) = what {
            let site = &self.sites[s];
            return (!site.gone(c)).then(|| site.frames(c, self.step.now));
        }
        (self.steel.iter().find(|steel| steel.what == what)).map(|steel| (steel.last, steel.now))
    }

    /// Those of `chunks`, each a site and its chunk, that are still drawn.
    fn standing(
        &self,
        chunks: impl Iterator<Item = (usize, usize)>,
    ) -> impl Iterator<Item = Stander<'a>> {
        let (sites, now) = (self.sites, self.step.now);
        (chunks.filter(move |&(s, c)| !sites[s].gone(c))).map(move |(s, c)| {
            let (last, frame) = sites[s].frames(c, now);
            Stander {
                shape: &sites[s].shapes[c],
                now: frame,
                last,
                what: What::Chunk(s, c),
            }
        })
    }
}

/// What moved in a frame, by where its middle stands along x: a body at rest asks the few that may
/// touch it, however many tanks drive elsewhere.
struct Movers<'a> {
    along: Vec<(Vec3, Stander<'a>)>,
    /// The farthest any of them reaches from its middle, m.
    widest: f32,
}

impl<'a> Movers<'a> {
    fn of(moved: impl Iterator<Item = Stander<'a>>) -> Self {
        let mut along: Vec<_> = moved.map(|stander| (stander.middle(), stander)).collect();
        along.sort_unstable_by(|(a, _), (b, _)| a.x.total_cmp(&b.x));
        let widest =
            (along.iter()).fold(0.0, |far: f32, (_, stander)| far.max(stander.shape.reach));
        Self { along, widest }
    }

    /// Those whose middles lie as near `x` along it as one that reaches `reach` may touch.
    fn beside(&self, x: f32, reach: f32) -> &[(Vec3, Stander<'a>)] {
        let within = reach + self.widest;
        let first = (self.along).partition_point(|(middle, _)| middle.x < x - within);
        let past = (self.along).partition_point(|(middle, _)| middle.x <= x + within);
        &self.along[first..past]
    }

    /// Those whose spheres meet the one of radius `reach` about `at`.
    fn about(&self, at: Vec3, reach: f32) -> impl Iterator<Item = &Stander<'a>> {
        (self.beside(at.x, reach).iter())
            .filter(move |(middle, stander)| {
                let within = reach + stander.shape.reach;
                at.distance_squared(*middle) <= within * within
            })
            .map(|(_, stander)| stander)
    }
}

/// Why a body is no more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum End {
    /// Crushed in turn: it is its bricks.
    Crushed,
    /// It landed harder than it holds.
    Parted,
    /// Covered by rubble, molten into what it lay on, or off the map.
    Hidden,
}

/// One contact of a step.
struct Hit {
    /// From the body's middle.
    from: Vec3,
    normal: Vec3,
    /// How what it met moves there.
    under: Vec3,
    restitution: f32,
}

/// What bears a body at rest, and where that was.
struct Bearer {
    what: What,
    frame: Isometry3d,
}

enum State {
    Moving,
    /// At rest.
    Still {
        on: Vec<Bearer>,
        /// The bodies it touches, by their numbers.
        by: Vec<u32>,
        /// How deep it lies in what it touches, m.
        deep: f32,
        /// On its one bearer alone, whose every motion it takes.
        rides: bool,
    },
    /// Sinking into what it lay on, so fast, for so much longer.
    Melting {
        m_s: f32,
        left_s: f32,
    },
}

/// What one step found of a body.
#[derive(Default)]
struct Found {
    /// Its contacts that bear it.
    held: u32,
    /// The ground or the rubble on it bears it.
    grounded: bool,
    /// Something bears down on it.
    loaded: bool,
    /// A tank that moves touched it.
    shoved: bool,
    /// How deep a tank, a whole piece and another body stand in it, m.
    caught: f32,
    pinched: f32,
    meshed: f32,
    /// How deep a sole closed on it, and the way out from under that sole's middle line.
    closed: f32,
    aside: Vec3,
    /// The fastest thing that touched it, m/s.
    struck: f32,
    /// The whole pieces and the hulls it touched.
    on: Vec<What>,
    /// The bodies it touched, by their numbers.
    by: Vec<u32>,
}

impl Found {
    /// How deep it and what it touched lie in each other, m.
    fn deepest(&self) -> f32 {
        self.meshed.max(self.pinched).max(self.caught)
    }
}

/// A body to be.
pub(super) struct New {
    /// The chunk it is of, and that one's construction's root.
    pub(super) of: (Entity, usize),
    /// Which of its chunk's halves it is; `None` for a clump.
    pub(super) half: Option<usize>,
    pub(super) matter: &'static Matter,
    pub(super) kg: f32,
    pub(super) solid: Solid,
    /// Where the frame it was cut in stands.
    pub(super) frame: Isometry3d,
    /// How its middle moves, m/s, and its turning, rad/s.
    pub(super) velocity: Vec3,
    pub(super) spin: Vec3,
    /// The hardest landing it stays whole in, m/s.
    pub(super) holds_m_s: f32,
}

/// One half-size piece or clump.
pub(super) struct Body {
    /// Its number: never another's.
    pub(super) id: u32,
    /// As [`New`] has them.
    pub(super) of: (Entity, usize),
    pub(super) half: Option<usize>,
    pub(super) matter: &'static Matter,
    pub(super) kg: f32,
    pub(super) solid: Solid,
    /// The pose it is drawn at, and whether this frame changed it.
    pub(super) drawn: Pose,
    pub(super) redrawn: bool,
    /// Whether that has gone so far in this frame that what its bricks may hold is in doubt ([`held::strays`]), and
    /// where it was the last time; `None` before it was first drawn.
    pub(super) strayed: bool,
    asked: Option<Pose>,
    pose: Pose,
    /// At the step before.
    before: Pose,
    velocity: Vec3,
    /// Its turning, rad/s, world.
    spin: Vec3,
    /// At rest, how fast what it rides on takes it along, m/s.
    rides_m_s: Vec3,
    holds_m_s: f32,
    /// What the hardest landing of this frame brought down, J.
    blow: f32,
    /// On the running clock, s.
    born_s: f32,
    /// Its speeds as the step began.
    came: (Vec3, Vec3),
    /// Its inverse angular inertia in the world, kg⁻¹ m⁻².
    unspin: Mat3,
    /// Per point, how deep loose brick has given under it, m.
    beds: Vec<f32>,
    hits: Vec<Hit>,
    found: Found,
    state: State,
    /// It woke since [`Bodies::stir`] last looked.
    woke: bool,
    /// How long it has been caught, s.
    caught_s: f32,
    /// How long it has been slow, s.
    calm_s: f32,
    /// How long ago it was last looked at for rest, s, and where it was.
    tried: (f32, Pose),
}

/// The turn a small rotation `by`, rad, makes of `turn`.
fn turned(turn: Quat, by: Vec3) -> Quat {
    (Quat::from_scaled_axis(by) * turn).normalize()
}

/// The rotation from `before` to `after`, rad.
fn turning(before: Quat, after: Quat) -> Vec3 {
    let by = after * before.inverse();
    (if by.w < 0.0 { -by } else { by }).to_scaled_axis()
}

impl Body {
    fn new(id: u32, born_s: f32, new: New, ground: Floor) -> Self {
        let New {
            of,
            half,
            matter,
            kg,
            solid,
            frame,
            velocity,
            spin,
            holds_m_s,
        } = new;
        let pose = Isometry3d::new(frame * solid.centre, frame.rotation);
        let mut body = Self {
            id,
            of,
            half,
            matter,
            kg,
            drawn: pose,
            redrawn: true,
            strayed: false,
            asked: None,
            pose,
            before: pose,
            velocity,
            spin,
            rides_m_s: Vec3::ZERO,
            holds_m_s,
            blow: 0.0,
            born_s,
            came: (velocity, spin),
            unspin: Mat3::ZERO,
            beds: vec![0.0; solid.points.len()],
            hits: Vec::new(),
            found: Found::default(),
            state: State::Moving,
            woke: false,
            caught_s: 0.0,
            calm_s: 0.0,
            tried: (0.0, pose),
            solid,
        };
        body.reframe();
        body.bed(ground);
        body
    }

    pub(super) fn moving(&self) -> bool {
        matches!(self.state, State::Moving)
    }

    fn at(&self) -> Vec3 {
        self.pose.translation.into()
    }

    fn points(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.solid.points.iter().map(|&p| self.pose * p)
    }

    /// Its turn changed: its inertia turns with it.
    fn reframe(&mut self) {
        let turn = Mat3::from_quat(self.pose.rotation);
        self.unspin = turn * self.solid.unspin * turn.transpose() * self.kg.recip();
    }

    /// Loose brick lies as deep about it as it stands in it now.
    fn bed(&mut self, ground: Floor) {
        let sinks = self.matter.shed.sinks_m;
        for k in 0..self.beds.len() {
            let at = self.pose * self.solid.points[k];
            let deep = ground
                .rubble(at.xz())
                .map_or(0.0, |(height, _)| height - at.y);
            self.beds[k] = self.beds[k].max(deep).max(sinks);
        }
    }

    /// Its highest and its lowest point, m.
    fn span(&self) -> (f32, f32) {
        span(self.points())
    }

    /// Where the frame it was cut in stands.
    pub(super) fn frame(&self) -> Isometry3d {
        self.pose * Isometry3d::from_translation(-self.solid.centre)
    }

    /// Its turning, rad/s.
    pub(super) fn spin(&self) -> Vec3 {
        self.spin
    }

    /// As fast as all of it would have landed to bring down what its hardest landing of this frame did,
    /// m/s.
    pub(super) fn landed_m_s(&self) -> f32 {
        (2.0 * self.blow / self.kg).sqrt()
    }

    /// How its point at world `at` moves, m/s.
    pub(super) fn velocity_at(&self, at: Vec3) -> Vec3 {
        self.velocity + self.spin.cross(at - self.at())
    }

    /// How its point at world `at` moves, m/s; `None` where it lies still, and holds what lies on it.
    pub(super) fn goes_at(&self, at: Vec3) -> Option<Vec3> {
        match self.state {
            State::Moving => Some(self.velocity_at(at)),
            State::Melting { m_s, .. } => Some(Vec3::NEG_Y * m_s),
            State::Still { .. } => {
                (self.rides_m_s.length() > motion::STILL_M_S).then_some(self.rides_m_s)
            }
        }
    }

    /// How deep world point `at` lies in it, and the way out.
    fn deep(&self, at: Vec3) -> Option<(f32, Vec3)> {
        let own = Vec3::from(self.pose.inverse_transform_point(at));
        let (deep, normal) = self.solid.deep(own)?;
        Some((deep, self.pose.rotation * normal))
    }

    /// How far a unit push at `from` its middle along `way` moves that point, kg⁻¹.
    fn give(&self, from: Vec3, way: Vec3) -> f32 {
        let arm = from.cross(way);
        self.kg.recip() + arm.dot(self.unspin * arm)
    }

    /// Moves it as `push`, kg m, at `from` its middle does.
    fn shift(&mut self, from: Vec3, push: Vec3) {
        self.pose.translation += Vec3A::from(push / self.kg);
        self.pose.rotation = turned(self.pose.rotation, self.unspin * from.cross(push));
    }

    /// Strikes it with `blow`, kg m/s, at `from` its middle.
    fn strike(&mut self, from: Vec3, blow: Vec3) {
        self.velocity += blow / self.kg;
        self.spin += self.unspin * from.cross(blow);
    }

    /// How fast its point at `from` its middle goes along `way`, its speeds those given.
    fn speed((velocity, spin): (Vec3, Vec3), from: Vec3, way: Vec3) -> f32 {
        (velocity + spin.cross(from)).dot(way)
    }

    /// THE CONTACT. Its point at world `at` lies `deep` in something that looks along `normal` and moves
    /// at `under`: it is put out along that normal, and what it slid along that face in this step is taken
    /// back as far as friction reaches. `ease` is how fast it is put out above the speed it came in at.
    fn meet(
        &mut self,
        (at, normal, deep): (Vec3, Vec3, f32),
        under: Vec3,
        (friction, restitution): (f32, f32),
        ease: f32,
    ) {
        let from = at - self.at();
        let own = self.pose.rotation.inverse() * from;
        let was = self.before * own + under * STEP_S;
        let came = (was - at).dot(normal).max(0.0);
        let push = deep.min(came + ease * STEP_S) / self.give(from, normal);
        self.shift(from, normal * push);
        let now = self.pose * own;
        let slid = (now - was).reject_from_normalized(normal);
        let far = slid.length();
        if far > 1e-7 {
            let (way, from) = (slid / far, now - self.at());
            let back = (far / self.give(from, way)).min(friction * push);
            self.shift(from, way * -back);
        }
        self.hits.push(Hit {
            from,
            normal,
            under,
            restitution,
        });
    }

    /// Starts a step: gravity, and where its speeds take it.
    fn fall(&mut self) {
        self.before = self.pose;
        self.came = (self.velocity, self.spin);
        self.hits.clear();
        self.found = Found::default();
        self.velocity.y -= G * STEP_S;
        self.pose.translation += Vec3A::from(self.velocity * STEP_S);
        self.pose.rotation = turned(self.pose.rotation, self.spin * STEP_S);
        self.reframe();
    }

    /// One turn over what it meets but for other bodies.
    fn meet_all(&mut self, near: &[(&Stander, Isometry3d)], around: &Around) {
        for &(stander, pose) in near {
            self.meet_stander(stander, pose, around.step);
        }
        self.meet_ground(around.ground);
        self.reframe();
    }

    fn meet_stander(&mut self, stander: &Stander, pose: Isometry3d, step: Step) {
        let shape = stander.shape;
        let steel = !matches!(stander.what, What::Chunk(..));
        let (most, friction, restitution) = if steel {
            (TANK_DEEP_M, self.matter.shed.slips, 0.0)
        } else {
            (DEEP_M, self.matter.friction, self.matter.shed.restitution)
        };
        let middle = pose * shape.middle;
        if self.at().distance(middle) > self.solid.reach + shape.reach {
            return;
        }
        let back = pose.inverse();
        if clear_of(&shape.planes, back * self.at(), self.solid.reach) {
            return;
        }
        let mut met = false;
        for k in 0..self.solid.points.len() + shape.points.len() {
            // Its own points in the thing, then the thing's in it.
            let (at, found) = if let Some(&point) = self.solid.points.get(k) {
                let at = self.pose * point;
                let found = deepest(&shape.planes, shape.open, back * at);
                (at, found.map(|(deep, n)| (deep, pose.rotation * n)))
            } else {
                let at = pose * shape.points[k - self.solid.points.len()];
                (at, self.deep(at).map(|(deep, n)| (deep, -n)))
            };
            let Some((deep, normal)) = found.filter(|(deep, _)| *deep > SKIN_M) else {
                continue;
            };
            let under = stander.velocity(pose, at, step);
            self.meet(
                (at, normal, (deep - SKIN_M).min(most)),
                under,
                (friction, restitution),
                OUT_M_S,
            );
            met = true;
            let found = &mut self.found;
            found.struck = found.struck.max(under.length());
            found.held += u32::from(normal.y > BEARING_COS);
            found.loaded |= normal.y < -BEARING_COS;
            if steel {
                found.caught = found.caught.max(deep);
                // One that goes no farther than a body at rest may is still.
                found.shoved |= under.length() * TRY_S > STAYED_M;
            } else {
                found.pinched = found.pinched.max(deep);
            }
            if stander.what == What::Shoe && normal.y < -BEARING_COS && deep > found.closed {
                let across = pose.rotation * Vec3::X;
                let side = (Vec3::from(self.pose.translation) - middle).dot(across);
                (found.closed, found.aside) = (deep, across * side);
            }
        }
        if met && stander.what != What::Shoe && !self.found.on.contains(&stander.what) {
            self.found.on.push(stander.what);
        }
    }

    fn meet_ground(&mut self, ground: Floor) {
        for k in 0..self.solid.points.len() {
            let at = self.pose * self.solid.points[k];
            let floor = ground.terrain(at.xz());
            // Brick gives under it as deep as it lies, and no deeper.
            let brick = ground
                .rubble(at.xz())
                .map(|(height, normal)| (height - self.beds[k], normal))
                .filter(|(stands, _)| *stands > floor);
            let over = brick.map_or(floor, |(stands, _)| stands) - at.y;
            if over <= 0.0 {
                continue;
            }
            let (normal, most, restitution) = match brick {
                Some((_, normal)) => (normal, RUBBLE_DEEP_M, 0.0),
                None => {
                    let normal = motion::slope(|at| ground.height_at(at), at.xz());
                    (normal, DEEP_M, self.matter.shed.restitution)
                }
            };
            let deep = (over * normal.y).min(most);
            let holds = (self.matter.friction, restitution);
            self.meet((at, normal, deep), Vec3::ZERO, holds, EASE_M_S);
            self.found.held += 1;
            self.found.grounded = true;
        }
    }

    /// Its speeds from where the step took it, less what only the putting out added. What it brought
    /// down on what it struck, J.
    fn settle(&mut self) -> f32 {
        if self.found.closed > 0.0 {
            // A sole that closes on it squeezes it out, the faster the farther out it lies.
            let (top, low) = self.span();
            let share = self.found.closed / (top - low);
            let out = (self.found.aside * share).clamp_length_max(SQUEEZE_M);
            self.pose.translation += Vec3A::from(out);
        }
        self.velocity = Vec3::from(self.pose.translation - self.before.translation) / STEP_S;
        self.spin = turning(self.before.rotation, self.pose.rotation) / STEP_S;
        let mut blow: f32 = 0.0;
        let hits = std::mem::take(&mut self.hits);
        for hit in &hits {
            let under = hit.under.dot(hit.normal);
            let came = Self::speed(self.came, hit.from, hit.normal) - under;
            let goes = Self::speed((self.velocity, self.spin), hit.from, hit.normal) - under;
            let give = self.give(hit.from, hit.normal);
            let bounce = if came < -BLOW_M_S {
                blow = blow.max(came * came / give / 2.0);
                -hit.restitution * came
            } else {
                0.0
            };
            if goes > bounce || bounce > 0.0 {
                self.strike(hit.from, hit.normal * ((bounce - goes) / give));
            }
        }
        self.hits = hits;
        blow
    }

    /// No contact leaves it faster than it would have gone without one, or than what struck it, but for
    /// the bounce.
    fn hold_back(&mut self) {
        let bounce = 1.0 + self.matter.shed.restitution;
        let (velocity, spin) = self.came;
        let least = if self.found.closed > 0.0 {
            SQUEEZED_M_S
        } else {
            SETTLES_M_S
        };
        let most = (velocity - Vec3::Y * G * STEP_S)
            .length()
            .max(spin.length() * self.solid.reach)
            .max(self.found.struck * bounce)
            .max(least);
        self.velocity = self.velocity.clamp_length_max(most);
        self.spin = self.spin.clamp_length_max(most / self.solid.reach);
    }

    /// What it does to the loose brick it lies in, what that and its own edges take of its speeds, and
    /// whether it has come to rest.
    fn finish(&mut self, around: &Around) {
        let shed = &self.matter.shed;
        let pressed = self.found.closed > 0.0 || self.found.loaded;
        let (mut sunk, mut wedged) = (0, self.found.caught > CAUGHT_M);
        for k in 0..self.beds.len() {
            let at = self.pose * self.solid.points[k];
            let deep = around
                .ground
                .rubble(at.xz())
                .map_or(0.0, |(height, _)| height - at.y);
            let gives = if pressed {
                deep
            } else {
                self.beds[k].min(deep)
            };
            self.beds[k] = gives.max(shed.sinks_m);
            sunk += u32::from(deep > 2.0 * shed.sinks_m);
            if self.found.closed > 0.0 {
                let floor = around.ground.terrain(at.xz());
                wedged |= at.y < floor - CAUGHT_M;
            }
        }
        wedged |= self.found.closed > 0.0 && self.found.pinched > CAUGHT_M;
        self.caught_s = if wedged {
            self.caught_s + STEP_S
        } else if self.found.pinched > CAUGHT_M {
            // Under a whole piece it lasts: that bears on more than one.
            self.caught_s + STEP_S * shed.pinned_share
        } else {
            0.0
        };
        if !self.hits.is_empty() {
            self.spin *= 1.0 - shed.bites_per_s * STEP_S;
        }
        if sunk > 2 && !self.found.shoved {
            let kept = 1.0 - shed.drags_per_s * STEP_S;
            self.velocity *= kept;
            self.spin *= kept;
        }
        let speed = self.velocity.length() + self.spin.length() * self.solid.reach;
        let borne = self.found.held > 2 || !self.found.by.is_empty();
        if self.found.shoved || speed > CALM_M_S || !borne {
            self.calm_s = 0.0;
        } else {
            self.calm_s += STEP_S;
            let kept = (1.0 - CALMS_PER_S * (1.0 + self.calm_s) * STEP_S).max(0.0);
            self.velocity *= kept;
            self.spin *= kept;
        }
        self.tried.0 += STEP_S;
        if self.tried.0 >= TRY_S {
            let went = self.went(self.tried.1);
            let still = STAYED_M + STAYED_M_S * self.calm_s;
            let nested = self.found.deepest() > NEST_M;
            if self.calm_s > 0.0 && went < still && (!nested || self.calm_s > STUCK_S) {
                self.rest(around);
            }
            self.tried = (0.0, self.pose);
        }
    }

    /// How far its farthest point has gone since it stood at `pose`, at most, m.
    fn went(&self, pose: Pose) -> f32 {
        let turned = turning(pose.rotation, self.pose.rotation).length();
        pose.translation.distance(self.pose.translation) + turned * self.solid.reach
    }

    fn rest(&mut self, around: &Around) {
        (self.velocity, self.spin, self.rides_m_s) = (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO);
        self.before = self.pose;
        let on: Vec<Bearer> = (self.found.on.iter())
            .map(|&what| {
                let (_, frame) = around.bearer(what).expect("it touched it in this step");
                Bearer { what, frame }
            })
            .collect();
        let by = std::mem::take(&mut self.found.by);
        self.state = State::Still {
            rides: on.len() == 1 && !self.found.grounded && by.is_empty(),
            deep: self.found.deepest(),
            on,
            by,
        };
    }

    fn wake(&mut self) {
        if matches!(self.state, State::Still { .. }) {
            self.state = State::Moving;
            self.woke = true;
            self.calm_s = 0.0;
            self.tried = (0.0, self.pose);
        }
    }

    /// At rest, takes the motion of what it rides on, and says whether what bears it lets it go.
    fn carried(&mut self, around: &Around) -> bool {
        let was = self.pose.translation;
        self.rides_m_s = Vec3::ZERO;
        let State::Still { on, rides, .. } = &self.state else {
            return false;
        };
        for bearer in on {
            let Some((last, frame)) = around.bearer(bearer.what) else {
                return true;
            };
            if last == frame && frame == bearer.frame {
                continue;
            }
            let middle = bearer.frame.inverse() * self.pose.translation;
            let went = (frame * middle).distance(self.pose.translation);
            if !*rides {
                if went > BEARER_M {
                    return true;
                }
                continue;
            }
            if last != frame {
                self.pose = frame * last.inverse() * self.pose;
                self.before = self.pose;
                self.rides_m_s = (around.step).velocity(was.into(), self.pose.translation.into());
            }
            let turned = frame.rotation.dot(bearer.frame.rotation).abs();
            if turned < CARRIED_COS
                || bearer.frame.translation.distance(frame.translation) > CARRIED_M
            {
                return true;
            }
        }
        false
    }

    /// Whether something that stands `deep` in it pushes into it since it came to rest.
    fn stirs(&self, deep: f32) -> bool {
        matches!(&self.state, State::Still { deep: lies, .. } if deep > lies + STIRS_M)
    }

    /// How deep `stander` and it stand in each other at the most, m.
    fn touches(&self, stander: &Stander) -> f32 {
        let (shape, back) = (stander.shape, stander.now.inverse());
        let own = self
            .points()
            .filter_map(|at| deepest(&shape.planes, shape.open, back * at));
        let its = (shape.points.iter()).filter_map(|&at| self.deep(stander.now * at));
        own.chain(its).map(|(deep, _)| deep).fold(0.0, f32::max)
    }

    /// Rubble rose where it lies: brick that comes to lie round one half buried leaves it where it is,
    /// and lifts any other.
    fn raised(&mut self, ground: Floor) {
        let middle = self.at();
        let over = ground
            .rubble(middle.xz())
            .is_some_and(|(height, _)| height > middle.y);
        if over {
            self.bed(ground);
        } else {
            self.wake();
        }
    }

    /// Lets it sink into what it lies on.
    fn melt(&mut self) {
        let (top, low) = self.span();
        self.state = State::Melting {
            m_s: (top - low) / MELTS_S,
            left_s: MELTS_S,
        };
    }

    /// Sinks on through `dt`, if it melts.
    fn sink(&mut self, dt: f32) {
        if let State::Melting { m_s, left_s } = &mut self.state {
            *left_s -= dt;
            self.pose.translation.y -= *m_s * dt;
            self.before = self.pose;
        }
    }

    /// Why it is no more after this frame, if it is not.
    fn ends(&self, ground: Floor) -> Option<End> {
        let molten = matches!(self.state, State::Melting { left_s, .. } if left_s <= 0.0);
        if molten || self.hidden(ground) {
            Some(End::Hidden)
        } else if self.caught_s > self.matter.shed.crushed_s {
            Some(End::Crushed)
        } else {
            (self.landed_m_s() > self.holds_m_s).then_some(End::Parted)
        }
    }

    /// Whether rubble lies over it, or nothing under it.
    fn hidden(&self, ground: Floor) -> bool {
        let at = self.at().xz();
        !ground.contains(at)
            || ground
                .rubble(at)
                .is_some_and(|(height, _)| height > self.span().0)
    }

    /// Draws it `share` of the way through its last step, on a thread [`THREAD_M`] long.
    fn draw(&mut self, share: f32) {
        let to = Isometry3d {
            rotation: self.before.rotation.slerp(self.pose.rotation, share),
            translation: self.before.translation.lerp(self.pose.translation, share),
        };
        let pulled = |far: f32| 1.0 - PULLED * THREAD_M / far;
        let far = self.drawn.translation.distance(to.translation);
        let round = turning(self.drawn.rotation, to.rotation).length() * self.solid.reach;
        self.redrawn = far > THREAD_M || round > THREAD_M;
        if far > THREAD_M {
            self.drawn.translation = (self.drawn.translation).lerp(to.translation, pulled(far));
        }
        if round > THREAD_M {
            self.drawn.rotation = (self.drawn.rotation).slerp(to.rotation, pulled(round));
        }
        let strays = |asked| held::strays((asked, self.drawn), Vec3::ZERO, self.solid.reach);
        self.strayed = self.asked.is_none_or(strays);
        if self.strayed {
            self.asked = Some(self.drawn);
        }
    }
}

/// A push two bodies parted by, to take out of their speeds what it only added.
struct Knock {
    pair: (usize, usize),
    /// From each one's middle.
    from: (Vec3, Vec3),
    /// Toward the first.
    normal: Vec3,
}

/// Every body there is, in the order they were made.
#[derive(Default)]
pub(super) struct Bodies {
    pub(super) all: Vec<Body>,
    made: u32,
    /// Those that are no more since [`Self::stir`] last looked, by their numbers.
    ended: Vec<u32>,
    /// Time not yet stepped, s.
    left: f32,
    /// The running clock, s.
    clock_s: f32,
}

impl Bodies {
    /// A new body: its number.
    pub(super) fn add(&mut self, new: New, ground: Floor) -> u32 {
        let id = self.made;
        self.made += 1;
        self.all.push(Body::new(id, self.clock_s, new, ground));
        id
    }

    /// Once there are more than are kept, lets the oldest at rest melt. Not the farthest: a tank hides behind
    /// what lies by it, and whoever looks at it from afar would see past that.
    pub(super) fn make_room(&mut self) {
        self.keep(matter::limits().kept);
    }

    fn keep(&mut self, most: usize) {
        let melting = |body: &&Body| matches!(body.state, State::Melting { .. });
        let stay = self.all.len() - self.all.iter().filter(melting).count();
        // In the order they were made.
        let rested = (self.all.iter_mut())
            .filter(|body| matches!(body.state, State::Still { .. }))
            .filter(|body| self.clock_s - body.born_s > FRESH_S);
        for body in rested.take(stay.saturating_sub(most)) {
            body.melt();
        }
    }

    pub(super) fn moving(&self) -> usize {
        self.all.iter().filter(|body| body.moving()).count()
    }

    /// Moves every body through this frame: those that are no more. Calls `landed` with what each brings
    /// down on what it strikes, J.
    pub(super) fn step(
        &mut self,
        around: &Around,
        mut landed: impl FnMut(&Body, f32),
    ) -> Vec<(Body, End)> {
        self.clock_s += around.step.dt;
        self.stir(around);
        self.left += around.step.dt;
        let steps = ((self.left / STEP_S) as usize).min(STEPS);
        self.left = (self.left - steps as f32 * STEP_S).min(STEP_S);
        for body in &mut self.all {
            body.blow = 0.0;
            body.sink(around.step.dt);
        }
        if steps > 0 && self.moving() > 0 {
            let mut round = Round::of(&self.all, around);
            for k in 0..steps {
                let share = (k + 1) as f32 / steps as f32;
                if self.one(&round, around, share) {
                    round = Round::of(&self.all, around);
                }
            }
        }
        for body in &mut self.all {
            body.draw((self.left / STEP_S).min(1.0));
            if body.blow > 0.0 {
                landed(body, body.blow);
            }
        }
        let ends = |body: &Body| body.ends(around.ground);
        let ended: Vec<(Body, End)> = (self.all.extract_if(.., |body| ends(body).is_some()))
            .map(|body| {
                let end = ends(&body).expect("it has just ended");
                (body, end)
            })
            .collect();
        self.ended.extend(ended.iter().map(|(body, _)| body.id));
        ended
    }

    /// Wakes what something has moved under, into or away from since the last frame.
    fn stir(&mut self, around: &Around) {
        let moved = Movers::of(around.moved());
        for body in &mut self.all {
            let (at, reach) = (body.at().xz(), body.solid.reach + crate::fill::NODE);
            if (around.rose.iter()).any(|node| node.distance_squared(at) < reach * reach) {
                body.raised(around.ground);
            }
            if body.moving() {
                continue;
            }
            let bears = |what: What| match &body.state {
                State::Still { on, .. } => on.iter().any(|on| on.what == what),
                State::Moving | State::Melting { .. } => false,
            };
            let met = (moved.about(body.at(), body.solid.reach))
                .filter(|stander| !bears(stander.what))
                .any(|stander| body.stirs(body.touches(stander)));
            if body.carried(around) || met {
                body.wake();
            }
        }
        let mut left = std::mem::take(&mut self.ended);
        let woke = |body: &mut Body| std::mem::take(&mut body.woke).then_some(body.id);
        left.extend(self.all.iter_mut().filter_map(woke));
        while let Some(id) = left.pop() {
            for body in &mut self.all {
                if matches!(&body.state, State::Still { by, .. } if by.contains(&id)) {
                    body.wake();
                    left.extend(woke(body));
                }
            }
        }
    }

    /// One step; whether one at rest woke in it.
    fn one(&mut self, round: &Round, around: &Around, share: f32) -> bool {
        let all = &mut self.all;
        let poses: Vec<(&Stander, Isometry3d)> = (round.standers.iter())
            .map(|stander| (stander, stander.at(share)))
            .collect();
        let moving = &round.moving;
        for (i, _) in moving {
            all[*i].fall();
        }
        let (mut knocks, mut woke) = (Vec::new(), false);
        let mut near = Vec::new();
        for _ in 0..TURNS {
            for &(i, j) in &round.pairs {
                let [a, b] = (all.get_disjoint_mut([i, j])).expect("a pair is two bodies");
                woke |= part((i, &mut *a), (j, &mut *b), &mut knocks);
                woke |= part((j, b), (i, a), &mut knocks);
            }
            for (i, by) in moving {
                near.clear();
                near.extend(by.iter().map(|&k| poses[k]));
                all[*i].meet_all(&near, around);
            }
        }
        for (i, _) in moving {
            let body = &mut all[*i];
            body.blow = body.settle().max(body.blow);
        }
        for knock in knocks {
            let (i, j) = knock.pair;
            let [a, b] = (all.get_disjoint_mut([i, j])).expect("a pair is two bodies");
            part_speeds(a, b, &knock);
        }
        for &(i, j) in &round.pairs {
            let [a, b] = (all.get_disjoint_mut([i, j])).expect("a pair is two bodies");
            slide_off(a, b);
        }
        for (i, _) in moving {
            let body = &mut all[*i];
            body.hold_back();
            body.finish(around);
        }
        woke
    }
}

/// Puts the points of `a` that lie in `b` out of it, by one push on both; whether one at rest was pushed
/// in earnest, and wakes.
fn part((i, a): (usize, &mut Body), (j, b): (usize, &mut Body), knocks: &mut Vec<Knock>) -> bool {
    let reach = a.solid.reach + b.solid.reach;
    if a.at().distance_squared(b.at()) > reach * reach {
        return false;
    }
    let own = b.pose.inverse_transform_point(a.at());
    if clear_of(&b.solid.planes, own.into(), a.solid.reach) {
        return false;
    }
    let (mut woke, mut met) = (false, false);
    for k in 0..a.solid.points.len() {
        let at = a.pose * a.solid.points[k];
        let Some((deep, normal)) = b.deep(at).filter(|(deep, _)| *deep > LAP_M) else {
            continue;
        };
        met = true;
        let over = deep - LAP_M;
        for body in [&mut *a, &mut *b] {
            body.found.meshed = body.found.meshed.max(over);
            if body.stirs(over) {
                body.wake();
                woke = true;
            }
        }
        let from = (at - a.at(), at - b.at());
        // One at rest stands firm.
        let give = |body: &Body, from: Vec3| {
            if body.moving() {
                body.give(from, normal)
            } else {
                0.0
            }
        };
        let gives = give(a, from.0) + give(b, from.1);
        if gives == 0.0 {
            continue;
        }
        let push = normal * ((over * PARTS).min(EASE_M_S * STEP_S) / gives);
        if a.moving() {
            a.shift(from.0, push);
        }
        if b.moving() {
            b.shift(from.1, -push);
        }
        knocks.push(Knock {
            pair: (i, j),
            from,
            normal,
        });
    }
    if met {
        let (fast, other) = (a.came.0.length(), b.came.0.length());
        let ids = (a.id, b.id);
        for (body, its, struck) in [(a, ids.1, other), (b, ids.0, fast)] {
            // Two bodies part without a bounce.
            let struck = struck / (1.0 + body.matter.shed.restitution);
            body.found.struck = body.found.struck.max(struck);
            if !body.found.by.contains(&its) {
                body.found.by.push(its);
            }
        }
    }
    woke
}

/// Two bodies that closed on each other part no faster than they came, and none closes further.
fn part_speeds(a: &mut Body, b: &mut Body, knock: &Knock) {
    let (n, (from_a, from_b)) = (knock.normal, knock.from);
    let speed = |body: &Body, speeds: (Vec3, Vec3), from: Vec3| {
        if body.moving() {
            Body::speed(speeds, from, n)
        } else {
            0.0
        }
    };
    let goes = speed(a, (a.velocity, a.spin), from_a) - speed(b, (b.velocity, b.spin), from_b);
    let came = (speed(a, a.came, from_a) - speed(b, b.came, from_b)).max(0.0);
    let wanted = goes.clamp(0.0, came);
    if goes == wanted {
        return;
    }
    let give = |body: &Body, from: Vec3| {
        if body.moving() {
            body.give(from, n)
        } else {
            0.0
        }
    };
    let gives = give(a, from_a) + give(b, from_b);
    if gives == 0.0 {
        return;
    }
    let blow = n * ((wanted - goes) / gives);
    if a.moving() {
        a.strike(from_a, blow);
    }
    if b.moving() {
        b.strike(from_b, -blow);
    }
}

/// The upper of two that touch slides off the lower.
fn slide_off(a: &mut Body, b: &mut Body) {
    if !a.found.by.contains(&b.id) {
        return;
    }
    let (upper, lower) = if a.at().y > b.at().y { (a, b) } else { (b, a) };
    let off = upper.at() - lower.at();
    let reach = upper.solid.reach + lower.solid.reach;
    if off.length() > reach || off.y < off.xz().length() {
        return; // Beside it.
    }
    let way = off.with_y(0.0).normalize_or(Vec3::X);
    let gains = way * upper.matter.shed.slides_m_s2 * STEP_S;
    if upper.moving() {
        upper.velocity += gains;
    }
    if lower.moving() {
        lower.velocity -= gains * (upper.kg / lower.kg);
    }
}

/// What may meet what for the steps of a frame.
struct Round<'a> {
    standers: Vec<Stander<'a>>,
    /// Each moving body, and the standers near it.
    moving: Vec<(usize, Vec<usize>)>,
    /// Each pair near each other of which one moves, once.
    pairs: Vec<(usize, usize)>,
}

impl<'a> Round<'a> {
    fn of(all: &[Body], around: &Around<'a>) -> Self {
        let mut bounds = Bounds::default();
        let moving: Vec<usize> = (0..all.len()).filter(|&i| all[i].moving()).collect();
        for &i in &moving {
            bounds.grow(all[i].at(), all[i].solid.reach + NEAR_M);
        }
        let mut standers: Vec<Stander> = around.near(&bounds).collect();
        standers.extend(around.steel.iter().filter_map(|steel| {
            (bounds.distance(steel.middle()) < steel.shape.reach).then_some(*steel)
        }));
        let near = |i: usize, at: Vec3, reach: f32| {
            let within = all[i].solid.reach + reach + NEAR_M;
            all[i].at().distance_squared(at) < within * within
        };
        let pairs = (moving.iter())
            .flat_map(|&i| (0..all.len()).map(move |j| (i, j)))
            .filter(|&(i, j)| i < j || i != j && !all[j].moving())
            .filter(|&(i, j)| near(i, all[j].at(), all[j].solid.reach))
            .collect();
        let moving = (moving.into_iter())
            .map(|i| {
                let by = (standers.iter().enumerate())
                    .filter(|(_, stander)| near(i, stander.middle(), stander.shape.reach))
                    .map(|(k, _)| k);
                (i, by.collect())
            })
            .collect();
        Self {
            standers,
            moving,
            pairs,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::fine::Fine;
    use super::*;
    use crate::terrain_grid::{FIXTURE_EXTENT, HeightGrid};

    /// Fixture: a frame at 60 Hz, a masonry block 0.5 by 0.25 by 0.4 m, level ground at 0.
    const DT: f32 = 1.0 / 60.0;
    const SIDES: Vec3 = Vec3::new(0.5, 0.25, 0.4);

    fn block(sides: Vec3) -> Block {
        let corner = |k: usize| {
            let side = |bit: usize| if k & bit == 0 { -0.5 } else { 0.5 };
            Vec3::new(side(1), side(2), side(4)) * sides
        };
        Block::hull((0..8).map(corner).collect()).expect("a box is solid")
    }

    struct Bench {
        terrain: HeightGrid,
        fine: Fine,
        bodies: Bodies,
        now: u32,
    }

    impl Bench {
        /// One block let go at `frame`.
        fn with(frame: Isometry3d) -> Self {
            let mut bench = Self {
                terrain: HeightGrid::new(vec![0.0; 4].into(), 2, FIXTURE_EXTENT),
                fine: Fine::default(),
                bodies: Bodies::default(),
                now: 0,
            };
            bench.let_go(frame);
            bench
        }

        /// Another block, let go at `frame`.
        fn let_go(&mut self, frame: Isometry3d) {
            let matter = matter::matter("Brick").expect("the shipped brick");
            let solid = Solid::of(&block(SIDES));
            let new = New {
                of: (Entity::PLACEHOLDER, 0),
                half: None,
                matter,
                kg: 1800.0 * solid.volume,
                solid,
                frame,
                velocity: Vec3::ZERO,
                spin: Vec3::ZERO,
                holds_m_s: f32::INFINITY,
            };
            self.bodies.add(new, self.fine.floor(&self.terrain));
        }

        /// One frame in which a shoe of `shape` goes from `last` to `now`; how the body ended, if it
        /// did.
        fn frame(&mut self, shape: &Shape, way: (Isometry3d, Isometry3d)) -> Option<End> {
            self.frame_by(What::Shoe, shape, way)
        }

        fn frame_by(
            &mut self,
            what: What,
            shape: &Shape,
            (last, now): (Isometry3d, Isometry3d),
        ) -> Option<End> {
            self.now += 1;
            let steel = [Stander {
                shape,
                now,
                last,
                what,
            }];
            let around = Around {
                sites: &[],
                ground: self.fine.floor(&self.terrain),
                steel: &steel,
                rose: &[],
                step: Step {
                    now: self.now,
                    dt: DT,
                },
            };
            let ended = self.bodies.step(&around, |_, _| {});
            ended.first().map(|&(_, end)| end)
        }

        fn body(&self) -> &Body {
            &self.bodies.all[0]
        }
    }

    /// WHAT FALLS COMES TO REST ON THE GROUND, NO FASTER THAN ITS FALL ON THE WAY, AND AT REST NOTHING OF
    /// IT MOVES: a heap that trembles costs every frame and reads as jelly. Mutant: rest never looked for.
    #[test]
    fn a_fallen_body_comes_to_rest_and_stays() {
        let far = Isometry3d::from_translation(Vec3::X * 20.0);
        let sole = Shape::shoe(0.3, 0.07, 0.1);
        for tilt in [0.0, 0.3, 0.7, 1.2] {
            let turn = Quat::from_euler(EulerRot::XYZ, tilt, 0.4, tilt / 2.0);
            let high = 0.7;
            let mut bench = Bench::with(Isometry3d::new(Vec3::Y * high, turn));
            let falls = (2.0 * G * high).sqrt();
            for _ in 0..240 {
                assert_eq!(bench.frame(&sole, (far, far)), None);
                let fast = bench.body().velocity.length();
                assert!(
                    fast <= falls,
                    "{tilt}: {fast} m/s, and a fall gives {falls}"
                );
            }
            assert!(!bench.body().moving(), "{tilt}: it moves on");
            let (_, low) = bench.body().span();
            assert!(low.abs() < 0.02, "{tilt}: its foot lies at {low} m");
            let lay = bench.body().drawn;
            for _ in 0..60 {
                bench.frame(&sole, (far, far));
            }
            assert_eq!(bench.body().drawn, lay, "{tilt}");
        }
    }

    /// A HARD LANDING PARTS WHAT HOLDS LESS, AND AN EASY ONE DOES NOT: lumps that all stayed whole, or all
    /// burst at a touch, would show that nothing holds them. Mutants: what it brought down read as a speed
    /// without its mass; one pressed at rest parted.
    #[test]
    fn a_body_parts_in_a_landing_harder_than_it_holds() {
        let far = Isometry3d::from_translation(Vec3::X * 20.0);
        let sole = Shape::shoe(0.3, 0.07, 0.1);
        // Fixture: set down flat from 2 cm and from a metre; the fall ends at 0.6 and at 4.4 m/s.
        for (high, parts) in [(0.02, None), (1.0, Some(End::Parted))] {
            let foot = Vec3::Y * (SIDES.y / 2.0 + high);
            let mut bench = Bench::with(Isometry3d::from_translation(foot));
            bench.bodies.all[0].holds_m_s = 1.5;
            let ended = (0..240).find_map(|_| bench.frame(&sole, (far, far)));
            assert_eq!(ended, parts, "from {high} m");
        }
    }

    /// WHAT IS TOO MANY AT REST SINKS OUT OF SIGHT, THE OLDEST FIRST, and never at once: one that vanished
    /// would be seen to. Mutants: the newest taken; one gone in the frame it was chosen in.
    #[test]
    fn the_oldest_at_rest_melts() {
        let far = Isometry3d::from_translation(Vec3::Z * 20.0);
        let sole = Shape::shoe(0.3, 0.07, 0.1);
        let lies = |x: f32| Isometry3d::from_translation(Vec3::new(x, SIDES.y / 2.0, 0.0));
        let mut bench = Bench::with(lies(0.0));
        bench.let_go(lies(5.0));
        // Past the time in which one is fresh.
        for _ in 0..(2.0 * FRESH_S / DT) as usize {
            bench.frame(&sole, (far, far));
        }
        assert_eq!(bench.bodies.moving(), 0);
        bench.bodies.keep(1);
        assert_eq!(bench.frame(&sole, (far, far)), None, "gone at once");
        let ended = (0..(2.0 * MELTS_S / DT) as usize).find_map(|_| bench.frame(&sole, (far, far)));
        assert_eq!(ended, Some(End::Hidden));
        assert!(bench.bodies.all.len() == 1 && bench.body().at().x > 4.0);
    }

    /// ONE ON A TANK THAT STANDS COMES TO REST AS ON ANYTHING, AND FALLS ONCE THE TANK IS GONE FROM UNDER
    /// IT: one on a wreck's deck would else be worked out all match, and the few that may move at once be
    /// full of them. Mutants: any touch of a tank a shove; a hull left out of what bears one.
    #[test]
    fn a_body_on_a_deck_rests_and_falls_when_the_tank_drives_off() {
        let (deck, tank) = (Vec3::new(3.0, 1.0, 5.0), What::Hull(Entity::PLACEHOLDER));
        let shape = Shape::of(&block(deck));
        let stands = Isometry3d::from_translation(Vec3::Y * deck.y / 2.0);
        let over = Vec3::Y * (deck.y + SIDES.y / 2.0 + 0.2);
        let mut bench = Bench::with(Isometry3d::from_translation(over));
        for _ in 0..240 {
            bench.frame_by(tank, &shape, (stands, stands));
        }
        assert!(!bench.body().moving(), "on a deck that stands it moves on");
        let (_, low) = bench.body().span();
        assert!((low - deck.y).abs() < 0.02, "it lies at {low} m");
        // Fixture: off at once at 8 m/s, which no friction gives a body in time.
        let at = |k: u32| {
            let gone = Vec3::Z * k as f32 * DT * 8.0;
            Isometry3d::from_translation(Vec3::from(stands.translation) + gone)
        };
        for k in 0..240 {
            bench.frame_by(tank, &shape, (at(k), at(k + 1)));
        }
        let (_, low) = bench.body().span();
        assert!(low.abs() < 0.02, "its foot hangs at {low} m");
    }

    /// A BODY AT REST ASKS THE FEW MOVING PARTS THAT MAY TOUCH IT, AND MISSES NONE: each asks in every
    /// frame, and many tanks may drive round one heap. Fixture: 1,500 parts over 200 m, every tenth a
    /// hull's. Mutants: how far the widest reaches left out; every part asked.
    #[test]
    fn a_body_at_rest_asks_only_what_may_touch_it() {
        let shapes = [0.2, 5.0].map(|side| Shape::of(&block(Vec3::splat(side))));
        let parts: Vec<Stander> = (0..1500)
            .map(|k| {
                let share = |by: f32| (k as f32 * by).fract() * 200.0;
                let now = Isometry3d::from_xyz(share(0.618_034), 0.0, share(0.414_214));
                Stander {
                    shape: &shapes[usize::from(k % 10 == 0)],
                    now,
                    last: now,
                    what: What::Shoe,
                }
            })
            .collect();
        let moved = Movers::of(parts.iter().copied());
        let (reach, mut met) = (0.3, 0);
        for k in 0..100 {
            let at = Vec3::new(k as f32 * 2.0, 0.0, 100.0);
            let touch = |part: &&Stander| part.middle().distance(at) < reach + part.shape.reach;
            let touching = parts.iter().filter(touch).count();
            assert_eq!(moved.about(at, reach).count(), touching, "{at}");
            let asked = moved.beside(at.x, reach).len();
            assert!(asked < parts.len() / 10, "{at}: {asked} parts asked");
            met += touching;
        }
        assert!(met > 10, "fixture: {met} touch");
    }

    /// NONE IS LEFT HANGING: one that leans on another comes down once that is crushed. Mutant: what lay
    /// against one that ended not woken.
    #[test]
    fn a_body_comes_down_when_what_it_leans_on_ends() {
        let far = Isometry3d::from_translation(Vec3::X * 20.0);
        let sole = Shape::shoe(0.3, 0.07, 0.1);
        let mut bench = Bench::with(Isometry3d::from_translation(Vec3::Y * SIDES.y / 2.0));
        // Fixture: one end on the first's top, the other on the ground beside it.
        let turn = Quat::from_rotation_z(-std::f32::consts::FRAC_PI_6);
        bench.let_go(Isometry3d::new(Vec3::new(0.446, 0.243, 0.0), turn));
        for _ in 0..240 {
            bench.frame(&sole, (far, far));
        }
        assert_eq!(bench.bodies.moving(), 0);
        let leans = bench.bodies.all[1].at().y;
        assert!(leans > SIDES.y / 2.0 + 0.05, "fixture: it leans, {leans} m");
        bench.bodies.all[0].caught_s = f32::INFINITY;
        for _ in 0..240 {
            bench.frame(&sole, (far, far));
        }
        let lies = bench.body().at().y;
        assert!((lies - SIDES.y / 2.0).abs() < 0.02, "{lies} m");
    }

    /// NOTHING LEAVES FASTER THAN WHAT STRUCK IT, BUT FOR ITS BOUNCE, and what drives into it drives it
    /// on ahead: a push that answered depth alone would let a fast tank through a piece. Mutant: what
    /// strikes it read as standing still.
    #[test]
    fn a_body_leaves_no_faster_than_what_struck_it() {
        let ram = Shape::of(&block(Vec3::new(1.0, 1.0, 1.0)));
        let bounce = {
            let matter = matter::matter("Brick").expect("the shipped brick");
            1.0 + matter.shed.restitution
        };
        for mps in [0.5, 2.0, 8.0] {
            // Fixture: level on the ground, the ram's face 1 cm off its side.
            let mut bench = Bench::with(Isometry3d::from_translation(Vec3::Y * SIDES.y / 2.0));
            let at = |k: u32| {
                let x = -0.76 + k as f32 * DT * mps;
                Isometry3d::from_translation(Vec3::new(x, 0.5, 0.1))
            };
            for k in 0..60 {
                let ends = bench.frame(&ram, (at(k), at(k + 1)));
                assert_eq!(ends, None, "{mps} m/s goes into it");
                let fast = bench.body().velocity.length();
                // What it falls in a step is not the blow's.
                let most = (mps * bounce).max(BLOW_M_S) + G * STEP_S;
                assert!(fast <= most, "{fast} m/s from {mps}");
            }
            let middle = Vec3::from(at(60).translation);
            assert!(
                bench.body().at().x > middle.x + 0.5,
                "{mps} m/s went through it"
            );
        }
    }

    /// ONE FOUND INSIDE SOMETHING COMES OUT OF IT AND IS NOT THROWN: pieces are born across each other and
    /// across the ground, and a heap would burst. It slides here, for one that hardly moves is held by
    /// [`Body::hold_back`] alone. Mutant: what the putting out added kept in its speed.
    #[test]
    fn a_body_found_in_the_ground_is_not_thrown_out() {
        let far = Isometry3d::from_translation(Vec3::X * 20.0);
        let sole = Shape::shoe(0.3, 0.07, 0.1);
        // Fixture: 3 cm of it in the ground.
        let mut bench = Bench::with(Isometry3d::from_translation(
            Vec3::Y * (SIDES.y / 2.0 - 0.03),
        ));
        bench.bodies.all[0].velocity = Vec3::X * 3.0;
        for _ in 0..120 {
            bench.frame(&sole, (far, far));
            let up = bench.body().velocity.y;
            assert!(up < EASE_M_S / 2.0, "it goes up at {up} m/s");
        }
        let (_, low) = bench.body().span();
        assert!(low.abs() < 0.01, "its foot lies at {low} m");
    }

    /// A SOLE SQUEEZES ONE OUT BESIDE IT AND DOES NOT SHOOT IT: each step squeezes anew, so what one gave
    /// it may not add to the next. Mutant: no cap on what it leaves a step with.
    #[test]
    fn a_sole_squeezes_a_body_out_and_does_not_shoot_it() {
        let sole = Shape::shoe(0.36, 0.6, 0.1);
        // Fixture: under the sole's outer half, which comes down on it at half a metre a second.
        let from = Vec3::new(0.3, SIDES.y / 2.0, 0.0);
        let mut bench = Bench::with(Isometry3d::from_translation(from));
        let closes = 0.5;
        let at = |k: u32| {
            let y = (SIDES.y + 0.01 - k as f32 * DT * closes).max(0.15);
            Isometry3d::from_translation(Vec3::Y * y)
        };
        let most = 2.0 * SQUEEZED_M_S;
        let mut out = from.x;
        for k in 0..60 {
            if bench.frame(&sole, (at(k), at(k + 1))).is_some() {
                break; // Caught after all.
            }
            let fast = bench.body().velocity.length();
            assert!(fast <= most, "{fast} m/s under one that closes at {closes}");
            out = out.max(bench.body().at().x);
        }
        assert!(out > from.x + 0.05, "it came out to {out} m");
    }

    /// WHAT A TRACK CLOSES ON IS BRICK, and not in the instant it touches: a half-size piece that lasted
    /// would stand in the shoes, and one gone at a touch would never be seen knocked. Mutant: one caught
    /// lasts.
    #[test]
    fn a_body_caught_under_a_sole_is_crushed() {
        let mut bench = Bench::with(Isometry3d::from_translation(Vec3::Y * SIDES.y / 2.0));
        // Fixture: a belt's run of soles over it, down to a hand over the ground at 1 m/s.
        let sole = Shape::shoe(0.36, 0.6, 0.1);
        let at = |k: u32| {
            let y = (0.3 - k as f32 * DT).max(0.08);
            Isometry3d::from_translation(Vec3::Y * y)
        };
        let touches = ((0.3 - SIDES.y) / DT) as u32;
        let ends = (0..120).find(|&k| bench.frame(&sole, (at(k), at(k + 1))).is_some());
        let ends = ends.expect("it is caught");
        assert!(ends > touches + 3, "after {} frames", ends - touches);
        assert!(bench.bodies.all.is_empty());
    }
}
