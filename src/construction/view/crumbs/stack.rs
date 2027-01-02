//! Where one loose bit stands in another, in the game's environment destruction (game state only, view
//! only): each is a box, and one that moves is put out of another as out of anything else it comes down on
//! ([`super::flight`]), so that bricks come to lie on each other. Of two that move the upper one yields, and where
//! they stand beside each other both do.
//!
//! What a brick still passes through: shards and chips ([`STACKS`]), the bricks laid in the top of a mound
//! ([`Place::Laid`]), and half-size pieces, which hold no bricks. One that lies on another stands up to
//! [`super::flight::RESTS_M`] in it.

use bevy::math::Mat3;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use smallvec::{SmallVec, smallvec};

use super::beds::{Bed, Crumbs, SINKS_M_S};
use super::bodies::{Bodies, Body};
use super::flight::Scene;
use super::forms::Cut;
use super::motion::BEARING_COS;
use super::{Crumb, Place};
use crate::track::derive::G;

/// Resolution: bits of less than this pass through each other: in a brick a shard shows as one beside it, and
/// of them there are many times as many.
const STACKS: Cut = Cut::Bat;

/// Resolution: two edges meet where they part the boxes by less than this share of what the nearest side does: two
/// bricks that lie flat on each other have edges that part them as well, and would rock on one point.
const EDGE: f32 = 0.9;
/// Resolution: the least sine between two edges that cross: nearer to parallel, a side parts them as well.
const CROSS_SIN: f32 = 0.05;

/// What a bit stands on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Footing {
    Floor,
    /// A site's chunk.
    Chunk(usize, usize),
    /// Nothing: it goes at this velocity itself, m/s.
    Moving(Vec3),
    /// Nor does this one, but as what takes it along, which no bit moves: its body, or what it sinks into.
    Held(Vec3),
}

impl Footing {
    /// The velocity of one that nothing carries, m/s.
    pub(super) fn goes(self) -> Option<Vec3> {
        match self {
            Self::Floor | Self::Chunk(..) => None,
            Self::Moving(velocity) | Self::Held(velocity) => Some(velocity),
        }
    }
}

/// A bit, as one that moves meets it.
#[derive(Clone, Copy)]
pub(super) struct Other {
    at: Vec3,
    sides: Mat3,
    half: Vec3,
    pub(super) on: Footing,
}

/// How a box stands in another.
struct Overlap {
    deep: f32,
    /// The way out of it, unit.
    out: Vec3,
    meets: Meets,
}

/// What two boxes meet on.
#[derive(Clone, Copy)]
enum Meets {
    /// A side of the one that stands in the other.
    Own,
    /// A side of the other.
    Its,
    /// An edge along this side of the other, and one along that of the one that stands in it.
    Edges(usize, usize),
}

/// The corners of the patch in which two boxes stand in each other, and how deep each does, m.
pub(super) type Patch = SmallVec<[(Vec3, f32); 8]>;

impl Crumb {
    /// Whether it lies on others like it, and others on it.
    pub(super) fn stacks(&self) -> bool {
        self.cut >= STACKS
    }
}

impl Other {
    /// `crumb` at rest, where others may come to lie on it.
    pub(super) fn at_rest(crumb: &Crumb) -> Option<Self> {
        Self::of(crumb).filter(|other| other.on.goes().is_none())
    }

    /// `crumb`, where others may meet it.
    fn of(crumb: &Crumb) -> Option<Self> {
        Self::on(
            crumb,
            match crumb.place {
                Place::Ground(_) => Footing::Floor,
                Place::On(rest) => Footing::Chunk(rest.site, rest.chunk),
                Place::Air(flight) => Footing::Moving(flight.velocity),
                Place::Melting { bears: true, .. } => Footing::Held(Vec3::NEG_Y * SINKS_M_S),
                _ => return None,
            },
        )
    }

    /// `crumb`, a brick that `body` holds.
    pub(super) fn held(crumb: &Crumb, body: &Body) -> Option<Self> {
        let goes = body.goes_at(crumb.at);
        Self::on(crumb, goes.map_or(Footing::Floor, Footing::Held))
    }

    /// The place of `crumb`, where others may lie on it or against it.
    pub(super) fn stood(crumb: &Crumb) -> Option<Self> {
        let holds = match crumb.place {
            Place::Ground(_) | Place::On(_) | Place::Part(_) => true,
            Place::Melting { bears, .. } => bears,
            Place::Laid(_) | Place::Air(_) | Place::Lost => false,
        };
        holds.then(|| Self::on(crumb, Footing::Floor)).flatten()
    }

    fn on(crumb: &Crumb, on: Footing) -> Option<Self> {
        crumb.stacks().then(|| Self {
            at: crumb.at,
            sides: Mat3::from_quat(crumb.turn),
            half: crumb.half,
            on,
        })
    }

    /// It, so much wider on every side, m.
    pub(super) fn grown(self, by: f32) -> Self {
        Self {
            half: self.half + by,
            ..self
        }
    }

    /// Its middle, and how far from there it reaches, m.
    pub(super) fn about(&self) -> (Vec3, f32) {
        (self.at, self.half.length())
    }

    /// Whether no corner of it and of a box of half sides `half` at `at` reaches the other: (a + b)² is at most
    /// 2(a² + b²).
    fn far_from(&self, at: Vec3, half: Vec3) -> bool {
        at.distance_squared(self.at) > 2.0 * (self.half.length_squared() + half.length_squared())
    }

    /// How deep it and `crumb` stand in each other, the shortest way apart, m; 0 where they are clear.
    pub(super) fn depth(&self, crumb: &Crumb) -> f32 {
        if self.far_from(crumb.at, crumb.half) {
            return 0.0;
        }
        (self.apart(crumb.at, crumb.turn, crumb.half))
            .map(|(.., deep)| deep)
            .fold(f32::INFINITY, f32::min)
            .max(0.0)
    }

    /// How far it goes by itself in `dt` s.
    fn went(&self, dt: f32) -> Vec3 {
        self.on.goes().map_or(Vec3::ZERO, |velocity| velocity * dt)
    }

    /// Goes on by itself for `dt` s.
    pub(super) fn go(&mut self, dt: f32) {
        self.at += self.went(dt);
    }

    /// The share of what parts it from `crumb` that this one takes, by their sizes: none of one at rest, and none of
    /// one under `crumb`, which is `out` of it: that bears it.
    pub(super) fn yields(&self, crumb: &Crumb, out: Vec3) -> f32 {
        if !matches!(self.on, Footing::Moving(_)) || out.y >= BEARING_COS {
            return 0.0;
        }
        let own = crumb.half.element_product();
        own / (own + self.half.element_product())
    }

    /// The ways in which a box of half sides `half` at `at`, turned by `turn`, may be clear of it, each unit, along its
    /// own sides and toward that box, with how deep it stands in it that way, m: 0 or less where it is clear.
    fn apart(&self, at: Vec3, turn: Quat, half: Vec3) -> impl Iterator<Item = (Meets, Vec3, f32)> {
        let back = self.sides.transpose();
        let (its, off, turned) = (
            self.half,
            back * (at - self.at),
            back * Mat3::from_quat(turn),
        );
        // How far a unit along a side of the one reaches along one of the other.
        let along = turned.abs();
        let across = along.transpose();
        (0..3)
            .map(move |side| {
                let reach = its[side] + across.col(side).dot(half);
                (Meets::Its, Vec3::AXES[side], reach)
            })
            .chain((0..3).map(move |side| {
                let reach = along.col(side).dot(its) + half[side];
                (Meets::Own, turned.col(side), reach)
            }))
            .chain((0..9).filter_map(move |edges| {
                let (of, side) = (edges / 3, edges % 3);
                let way = Vec3::AXES[of].cross(turned.col(side));
                let sin = way.length();
                let (one, other) = ((side + 1) % 3, (side + 2) % 3);
                let leans = across.col(of);
                let reach =
                    way.abs().dot(its) + half[one] * leans[other] + half[other] * leans[one];
                (sin > CROSS_SIN).then(|| (Meets::Edges(of, side), way / sin, reach / sin))
            }))
            .map(move |(meets, way, reach)| {
                let far = way.dot(off);
                let out = if far < 0.0 { -way } else { way };
                (meets, out, reach - far.abs())
            })
    }

    /// How the box of half sides `half` at `at`, turned by `turn`, stands in it, and the shortest way out but for down.
    fn overlap(&self, at: Vec3, turn: Quat, half: Vec3) -> Option<Overlap> {
        if self.far_from(at, half) {
            return None;
        }
        let moves = matches!(self.on, Footing::Moving(_));
        let up = self.sides.transpose() * Vec3::Y;
        let mut least: Option<(f32, Overlap)> = None;
        for (meets, out, deep) in self.apart(at, turn, half) {
            if deep <= 0.0 {
                return None;
            }
            let counts = match meets {
                Meets::Edges(..) => deep / EDGE,
                Meets::Own | Meets::Its => deep,
            };
            // One under one at rest is not pushed into what it lies on, but aside.
            let goes = moves || out.dot(up) > -BEARING_COS;
            if goes && least.as_ref().is_none_or(|&(least, _)| counts < least) {
                least = Some((counts, Overlap { deep, out, meets }));
            }
        }
        let (_, least) = least?;
        let out = self.sides * least.out;
        // And one under one that moves stays: that yields.
        (out.y > -BEARING_COS).then_some(Overlap { out, ..least })
    }

    /// How far `crumb`, which stands in it, has to rise to be clear of it, m.
    pub(super) fn rises(&self, crumb: &Crumb) -> f32 {
        let back = self.sides.transpose();
        let (up, off) = (back * Vec3::Y, back * (crumb.at - self.at));
        (self.apart(crumb.at, crumb.turn, crumb.half))
            // Up is the long way round where it lies lower that way.
            .map(|(_, out, deep)| {
                let rise = out.dot(up);
                let long = if rise < 0.0 { 2.0 * out.dot(off) } else { 0.0 };
                (deep + long) / rise.abs()
            })
            .fold(f32::INFINITY, f32::min)
    }

    /// How deep `crumb`, were it at `at` and turned by `turn`, would stand in it `dt` s on, m; 0 beside it.
    pub(super) fn deep(&self, crumb: &Crumb, (at, turn): (Vec3, Quat), dt: f32) -> f32 {
        let overlap = self.overlap(at - self.went(dt), turn, crumb.half);
        overlap.map_or(0.0, |overlap| overlap.deep)
    }

    /// The shortest way out of it for `crumb` but for down, and where that stands in it.
    pub(super) fn stands(&self, crumb: &Crumb) -> Option<(Vec3, Patch)> {
        let Overlap { deep, out, meets } = self.overlap(crumb.at, crumb.turn, crumb.half)?;
        let (moves, lies) = (
            (crumb.at, Mat3::from_quat(crumb.turn), crumb.half),
            (self.at, self.sides, self.half),
        );
        // The side they meet on is one of a box's own; of the other it is the side that faces that most.
        let ((at, sides, half), other, faces) = match meets {
            Meets::Own => (moves, lies, -out),
            Meets::Its => (lies, moves, out),
            Meets::Edges(its, own) => {
                let at = crossing(edge(lies, its, out), edge(moves, own, -out));
                return Some((out, smallvec![(at, deep)]));
            }
        };
        let side = (sides.transpose() * faces).abs().max_position();
        let mut patch = facing(other, faces);
        for across in [(side + 1) % 3, (side + 2) % 3] {
            for way in [sides.col(across), -sides.col(across)] {
                patch = within(&patch, way, way.dot(at) + half[across]);
            }
        }
        let top = faces.dot(at) + half[side];
        let mut patch: Patch = (patch.into_iter())
            .map(|corner| (corner, top - faces.dot(corner)))
            .filter(|&(_, deep)| deep > 0.0)
            .collect();
        if patch.is_empty() {
            // They stand in each other beside that side: it goes out as a whole.
            patch.push((crumb.at, deep));
        }
        Some((out, patch))
    }
}

/// Bits as a frame finds them, each with how far from its middle it may meet something in that, by what of the
/// terrain they are over.
#[derive(Default)]
pub(super) struct Boxes {
    over: HashMap<Bed, Vec<(usize, Other, f32)>>,
    /// The farthest of those, m.
    within: f32,
}

impl Boxes {
    /// Those that go by themselves, and if there are any those that sink.
    pub(super) fn loose(crumbs: &Crumbs, scene: &Scene) -> Self {
        let mut loose = Self::default();
        for &i in crumbs.carried(Bed::Air) {
            let crumb = &crumbs.all[i];
            let Place::Air(flight) = &crumb.place else {
                unreachable!("only what flies is filed under the air");
            };
            let Some(mut other) = Other::of(crumb) else {
                continue;
            };
            if flight.touched_s == 0.0 {
                // The mean of the frame it falls through.
                let falls = Vec3::Y * G * scene.step.dt / 2.0;
                other.on = Footing::Moving(flight.velocity - falls);
            }
            loose.add(i, other, scene.meets_within(crumb, flight));
        }
        if loose.is_empty() {
            return loose;
        }
        for &i in crumbs.carried(Bed::Melting) {
            if let Some(other) = Other::of(&crumbs.all[i]) {
                let within = other.half.length() + other.went(scene.step.dt).length();
                loose.add(i, other, within);
            }
        }
        loose
    }

    /// The bricks of `bodies`, which have gone through this frame of `dt` s already: as they were before.
    pub(super) fn held(crumbs: &Crumbs, bodies: &Bodies, dt: f32) -> Self {
        let mut held = Self::default();
        for body in &bodies.all {
            for &i in crumbs.carried(Bed::Body(body.id)) {
                if let Some(mut other) = Other::held(&crumbs.all[i], body) {
                    let went = other.went(dt);
                    other.at -= went;
                    held.add(i, other, other.half.length() + went.length());
                }
            }
        }
        held
    }

    pub(super) fn is_empty(&self) -> bool {
        self.over.is_empty()
    }

    fn add(&mut self, i: usize, other: Other, within: f32) {
        self.within = self.within.max(within);
        let under = Bed::under(other.at);
        (self.over.entry(under).or_default()).push((i, other, within));
    }

    /// Those but `own` that one may meet `within` m of `at`.
    pub(super) fn about(
        &self,
        own: usize,
        (at, within): (Vec3, f32),
    ) -> impl Iterator<Item = Other> {
        (Bed::squares(Bed::Ground, at, within + self.within))
            .flat_map(|square| self.over.get(&square).into_iter().flatten())
            .filter(move |(i, other, reach)| *i != own && other.at.distance(at) < within + reach)
            .map(|&(_, other, _)| other)
    }
}

/// The edge of a box along its `side` that lies farthest along `way`: its middle, its unit direction and half its
/// length.
fn edge((at, sides, half): (Vec3, Mat3, Vec3), side: usize, way: Vec3) -> (Vec3, Vec3, f32) {
    let out = [(side + 1) % 3, (side + 2) % 3].map(|across| {
        let across = sides.col(across) * half[across];
        across * across.dot(way).signum()
    });
    (at + out[0] + out[1], sides.col(side), half[side])
}

/// Halfway between two edges, not parallel, where they are nearest.
fn crossing(
    (one, along, half): (Vec3, Vec3, f32),
    (other, across, others): (Vec3, Vec3, f32),
) -> Vec3 {
    let (off, cos) = (other - one, along.dot(across));
    let square = 1.0 - cos * cos;
    let on_one = (off.dot(along) - cos * off.dot(across)) / square;
    let on_other = (cos * off.dot(along) - off.dot(across)) / square;
    let on_one = one + along * on_one.clamp(-half, half);
    on_one.midpoint(other + across * on_other.clamp(-others, others))
}

/// The side of a box that faces against `way` the most, corner by corner.
fn facing((at, sides, half): (Vec3, Mat3, Vec3), way: Vec3) -> SmallVec<[Vec3; 8]> {
    let along = sides.transpose() * way;
    let side = along.abs().max_position();
    let reach = |side: usize| sides.col(side) * half[side];
    let middle = at - reach(side) * along[side].signum();
    let (one, two) = (reach((side + 1) % 3), reach((side + 2) % 3));
    smallvec![
        middle + one + two,
        middle - one + two,
        middle - one - two,
        middle + one - two
    ]
}

/// What of the polygon `corners` reaches no farther than `most` along `way`.
fn within(corners: &[Vec3], way: Vec3, most: f32) -> SmallVec<[Vec3; 8]> {
    let mut kept = SmallVec::new();
    for (k, &to) in corners.iter().enumerate() {
        let from = corners[(k + corners.len() - 1) % corners.len()];
        let (before, after) = (way.dot(from) - most, way.dot(to) - most);
        if (before > 0.0) != (after > 0.0) {
            kept.push(from.lerp(to, before / (before - after)));
        }
        if after <= 0.0 {
            kept.push(to);
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::super::matter;
    use super::*;

    /// WHERE TWO BRICKS MEET IS WHERE THEY STAND IN EACH OTHER: across each other, no corner of either in the
    /// other, side by side and end over end, a brick is held over the patch they share and as deep as it stands
    /// there. What lies on a brick tips off it by where that patch lies. Mutants: corners alone; the patch of the
    /// whole side.
    #[test]
    fn two_bricks_meet_over_the_patch_they_share() {
        let matter = matter::matter("Brick").expect("the shipped brick sheds rubble");
        let lying = Crumb::fixture(matter, Vec3::ZERO, Place::Ground(0.0));
        let half = lying.half;
        let lies = Other::of(&lying).expect("a brick at rest");
        let quarter = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        // Fixture: 3 mm deep in it from above, a brick across it, one along it that overhangs by a half, and one
        // turned between the two.
        for (aside, turn, patch) in [
            (0.0, quarter, 4.0 * half.z * half.z),
            (half.x, Quat::IDENTITY, 2.0 * half.x * half.z),
            (half.x, quarter, 2.0 * half.z * half.z),
        ] {
            let up = 2.0 * half.y - 0.003;
            let mut crumb = Crumb::fixture(matter, Vec3::new(aside, up, 0.0), Place::Lost);
            crumb.turn = turn;
            let (out, corners) = lies.stands(&crumb).expect("it stands in it");
            assert!(out.abs_diff_eq(Vec3::Y, 1e-5), "{out}");
            assert!((corners.iter()).all(|&(_, deep)| (deep - 0.003).abs() < 1e-5));
            let area: f32 = (1..corners.len() - 1)
                .map(|k| {
                    let [a, b, c] = [0, k, k + 1].map(|k| corners[k].0);
                    (b - a).cross(c - a).length() / 2.0
                })
                .sum();
            assert!((area / patch - 1.0).abs() < 1e-3, "{area}, not {patch} m²");
        }
        let beside = Crumb::fixture(matter, Vec3::Z * 2.01 * half.z, Place::Lost);
        assert!(lies.stands(&beside).is_none());
    }

    /// TWO BRICKS THAT CROSS EDGE OVER EDGE MEET WHERE THE EDGES CROSS, and not before: by their sides alone they
    /// would stand centimetres in each other while there is air between them, and rock on each other for ever.
    /// Mutants: the sides alone; the edges on the far side; where the lines of the edges begin.
    #[test]
    fn two_edges_meet_where_they_cross() {
        use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};
        let matter = matter::matter("Brick").expect("the shipped brick sheds rubble");
        // Fixture: one brick on its long edge along x, another along z over it, a little aside. They are wider than
        // high, so that edge is not over the middle.
        let on_edge = Quat::from_rotation_x(FRAC_PI_4);
        let mut lying = Crumb::fixture(matter, Vec3::ZERO, Place::Ground(0.0));
        lying.turn = on_edge;
        let high = (lying.half.y + lying.half.z) / 2.0_f32.sqrt();
        let skew = (lying.half.z - lying.half.y) / 2.0_f32.sqrt();
        let aside = Vec3::new(0.3 * lying.half.x, 0.0, 0.3 * lying.half.x);
        let over = |up: f32| {
            let at = aside + Vec3::Y * (2.0 * high + up);
            let mut crumb = Crumb::fixture(matter, at, Place::Lost);
            crumb.turn = Quat::from_rotation_y(FRAC_PI_2) * on_edge;
            crumb
        };
        let lies = Other::of(&lying).expect("a brick at rest");
        assert!(lies.stands(&over(0.001)).is_none());
        let crumb = over(-0.003);
        let (out, corners) = lies.stands(&crumb).expect("it stands in it");
        assert!(out.abs_diff_eq(Vec3::Y, 1e-5), "{out}");
        let [(at, deep)] = corners[..] else {
            panic!("{corners:?}")
        };
        assert!((deep - 0.003).abs() < 1e-5, "{deep}");
        let crosses = Vec3::new(aside.x + skew, high - 0.0015, -skew);
        assert!(at.abs_diff_eq(crosses, 1e-5), "{at}, not {crosses}");
    }

    /// OF TWO THAT MOVE ONE YIELDS, OR BOTH A PART: the upper one rises off the lower, which stays as it lies, and two
    /// side by side part by what the other weighs; and one that found no way out aside goes up. Were it otherwise
    /// a brick under another would be pushed into the ground or out of the heap, and two would part twice as far.
    /// Mutants: the lower one pushed too; each taking all of it; one that rises by how deep it stands.
    #[test]
    fn of_two_that_move_the_upper_yields() {
        let matter = matter::matter("Brick").expect("the shipped brick sheds rubble");
        let flies = |at: Vec3| Crumb::fixture(matter, at, Place::falling(Vec3::ZERO));
        let one = flies(Vec3::ZERO);
        let half = one.half;
        let other = Other::of(&one).expect("a brick that moves");
        let over = flies(Vec3::Y * 1.9 * half.y);
        let (out, _) = other.stands(&over).expect("it stands in it");
        assert!(out.abs_diff_eq(Vec3::Y, 1e-5), "{out}");
        assert_eq!(other.yields(&over, out), 0.0);
        let upper = Other::of(&over).expect("a brick that moves");
        assert!(upper.stands(&one).is_none());
        let beside = flies(Vec3::Z * 1.9 * half.z);
        let (out, _) = other.stands(&beside).expect("it stands in it");
        assert!(out.abs_diff_eq(Vec3::Z, 1e-5), "{out}");
        assert!((other.yields(&beside, out) - 0.5).abs() < 1e-6);
        // Level with it, it rises by its height; leaning on it and lower, by more.
        assert!((other.rises(&beside) - 2.0 * half.y).abs() < 1e-5);
        let lower = flies(Vec3::new(0.0, -0.5 * half.y, 1.9 * half.z));
        assert!((other.rises(&lower) - 2.5 * half.y).abs() < 1e-5);
    }
}
