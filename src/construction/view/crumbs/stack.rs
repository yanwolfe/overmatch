//! Where one loose bit stands in another, in the game's environment destruction (game state only, view
//! only): each is a box, and one that moves is put out of another as out of anything else it comes down on
//! ([`super::flight`]), so that bricks come to lie on each other. Of two that move the upper one yields, and where
//! they stand beside each other both do.

use bevy::math::Mat3;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use smallvec::{SmallVec, smallvec};

use super::beds::{Bed, Crumbs};
use super::bodies::{Bodies, Body};
use super::flight::Scene;
use super::forms::Cut;
use super::motion::BEARING_COS;
use super::{Crumb, Place};
use crate::track::derive::G;

/// Resolution: bits of less than this pass through each other: in a brick a shard shows as one beside it, and
/// of them there are many times as many.
const STACKS: Cut = Cut::Bat;

/// Resolution: what lies on another is nearer to it than this, m.
const NEARS_M: f32 = 0.01;

/// What a bit stands on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Footing {
    Floor,
    /// A site's chunk.
    Chunk(usize, usize),
    /// Nothing: it goes at this velocity itself, m/s.
    Moving(Vec3),
    /// Nor does this one, but as the body does that holds it, which no bit moves.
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
    /// Whether that is square to a side of the box, or to one of the other.
    own: bool,
}

/// Which way a box goes out of another.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Way {
    /// The shortest but for down.
    Shortest,
    /// Up.
    Up,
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
        Self::of(crumb).filter(|other| !matches!(other.on, Footing::Moving(_)))
    }

    /// `crumb`, where others may meet it.
    fn of(crumb: &Crumb) -> Option<Self> {
        Self::on(
            crumb,
            match crumb.place {
                Place::Ground(_) => Footing::Floor,
                Place::On(rest) => Footing::Chunk(rest.site, rest.chunk),
                Place::Air(flight) => Footing::Moving(flight.velocity),
                _ => return None,
            },
        )
    }

    /// `crumb`, a brick that `body` holds.
    pub(super) fn held(crumb: &Crumb, body: &Body) -> Option<Self> {
        let moves = body.moving().then(|| body.velocity_at(crumb.at));
        Self::on(crumb, moves.map_or(Footing::Floor, Footing::Held))
    }

    fn on(crumb: &Crumb, on: Footing) -> Option<Self> {
        crumb.stacks().then(|| Self {
            at: crumb.at,
            sides: Mat3::from_quat(crumb.turn),
            half: crumb.half,
            on,
        })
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

    /// How the box of half sides `half` at `at`, its sides along `sides`, stands in it, and the `way` out.
    fn overlap(&self, at: Vec3, sides: &Mat3, half: Vec3, way: Way) -> Option<Overlap> {
        let off = at - self.at;
        let reach = |sides: &Mat3, half: Vec3, way: Vec3| (sides.transpose() * way).abs().dot(half);
        let moves = matches!(self.on, Footing::Moving(_));
        let mut least: Option<Overlap> = None;
        for (own, of) in [(false, &self.sides), (true, sides)] {
            for side in 0..3 {
                let side = of.col(side);
                let (both, along) = (
                    reach(sides, half, side) + reach(&self.sides, self.half, side),
                    side.dot(off),
                );
                if along.abs() >= both {
                    return None;
                }
                let faces = if way == Way::Up { side.y } else { along };
                let out = if faces < 0.0 { -side } else { side };
                let deep = both - out.dot(off);
                // One under one at rest is not pushed into what it lies on, but aside.
                let goes = match way {
                    Way::Shortest => moves || out.y > -BEARING_COS,
                    Way::Up => out.y > BEARING_COS,
                };
                if goes && least.as_ref().is_none_or(|least| deep < least.deep) {
                    least = Some(Overlap { deep, out, own });
                }
            }
        }
        // And one under one that moves stays: that yields.
        least.filter(|least| least.out.y > -BEARING_COS)
    }

    /// Whether `crumb` touches it, or did `dt` s ago.
    pub(super) fn nears(&self, crumb: &Crumb, dt: f32) -> bool {
        let at_rest = Self {
            on: Footing::Floor,
            half: self.half + NEARS_M + self.went(dt).length(),
            ..*self
        };
        let sides = Mat3::from_quat(crumb.turn);
        (at_rest.overlap(crumb.at, &sides, crumb.half, Way::Shortest)).is_some()
    }

    /// How deep `crumb`, were it at `at` and turned by `turn`, would stand in it `dt` s on, m; 0 beside it.
    pub(super) fn deep(&self, crumb: &Crumb, (at, turn): (Vec3, Quat), dt: f32) -> f32 {
        let sides = Mat3::from_quat(turn);
        let overlap = self.overlap(at - self.went(dt), &sides, crumb.half, Way::Shortest);
        overlap.map_or(0.0, |overlap| overlap.deep)
    }

    /// The `way` out of it for `crumb`, and where that stands in it.
    pub(super) fn stands(&self, crumb: &Crumb, way: Way) -> Option<(Vec3, Patch)> {
        let sides = Mat3::from_quat(crumb.turn);
        let Overlap { out, own, .. } = self.overlap(crumb.at, &sides, crumb.half, way)?;
        let (moves, lies) = (
            (crumb.at, sides, crumb.half),
            (self.at, self.sides, self.half),
        );
        // The side they meet on is one of a box's own; of the other it is the side that faces that most.
        let ((at, sides, half), other, faces) = if own {
            (moves, lies, -out)
        } else {
            (lies, moves, out)
        };
        let side = (sides.transpose() * faces).abs().max_position();
        let mut patch = facing(other, faces);
        for across in [(side + 1) % 3, (side + 2) % 3] {
            for way in [sides.col(across), -sides.col(across)] {
                patch = within(&patch, way, way.dot(at) + half[across]);
            }
        }
        let top = faces.dot(at) + half[side];
        let patch = (patch.into_iter())
            .map(|corner| (corner, top - faces.dot(corner)))
            .filter(|&(_, deep)| deep > 0.0)
            .collect();
        Some((out, patch))
    }
}

/// The bits that move in a frame as they are at its start, and those that bodies hold, each with how far from its
/// middle it may meet something, by what of the terrain they are over.
pub(super) struct Moving {
    over: HashMap<Bed, Vec<(usize, Other, f32)>>,
    /// The farthest of those, m.
    within: f32,
}

impl Moving {
    /// Those of `awake`, and if there are any the bricks of `bodies`.
    pub(super) fn of(crumbs: &Crumbs, awake: &[usize], bodies: &Bodies, scene: &Scene) -> Self {
        let mut moving = Self {
            over: HashMap::default(),
            within: 0.0,
        };
        let all = &crumbs.all;
        for &i in awake {
            let Place::Air(flight) = &all[i].place else {
                continue;
            };
            let Some(mut other) = Other::of(&all[i]) else {
                continue;
            };
            if flight.touched_s == 0.0 {
                // The mean of the frame it falls through.
                let falls = Vec3::Y * G * scene.step.dt / 2.0;
                other.on = Footing::Moving(flight.velocity - falls);
            }
            moving.add(i, other, scene.meets_within(&all[i], flight));
        }
        if moving.over.is_empty() {
            return moving;
        }
        for body in &bodies.all {
            for &i in crumbs.held_by(body) {
                if let Some(mut other) = Other::held(&all[i], body) {
                    // It has gone through this frame already.
                    let went = other.went(scene.step.dt);
                    other.at -= went;
                    moving.add(i, other, other.half.length() + went.length());
                }
            }
        }
        moving
    }

    fn add(&mut self, i: usize, other: Other, within: f32) {
        self.within = self.within.max(within);
        let under = Bed::under(other.at);
        (self.over.entry(under).or_default()).push((i, other, within));
    }

    /// Those but `own` that one may meet `within` m of `at`; one that has come to rest since as it lies now.
    pub(super) fn about(
        &self,
        all: &[Crumb],
        own: usize,
        (at, within): (Vec3, f32),
    ) -> impl Iterator<Item = Other> {
        (Bed::squares(Bed::Ground, at, within + self.within))
            .flat_map(|square| self.over.get(&square).into_iter().flatten())
            .filter(move |(i, other, reach)| *i != own && other.at.distance(at) < within + reach)
            .filter_map(|&(i, other, _)| match all[i].place {
                Place::Air(_) | Place::Part(_) => Some(other),
                _ => Other::of(&all[i]),
            })
    }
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
            let (out, corners) = lies.stands(&crumb, Way::Shortest).expect("it stands in it");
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
        assert!(lies.stands(&beside, Way::Shortest).is_none());
    }

    /// OF TWO THAT MOVE ONE YIELDS, OR BOTH A PART: the upper one rises off the lower, which stays as it lies, and two
    /// side by side part by what the other weighs; and one that found no way out aside goes up. Were it otherwise
    /// a brick under another would be pushed into the ground or out of the heap, and two would part twice as far.
    /// Mutants: the lower one pushed too; each taking all of it; the shortest way where up is asked for.
    #[test]
    fn of_two_that_move_the_upper_yields() {
        let matter = matter::matter("Brick").expect("the shipped brick sheds rubble");
        let flies = |at: Vec3| Crumb::fixture(matter, at, Place::falling(Vec3::ZERO));
        let one = flies(Vec3::ZERO);
        let half = one.half;
        let other = Other::of(&one).expect("a brick that moves");
        let over = flies(Vec3::Y * 1.9 * half.y);
        let (out, _) = other.stands(&over, Way::Shortest).expect("it stands in it");
        assert!(out.abs_diff_eq(Vec3::Y, 1e-5), "{out}");
        assert_eq!(other.yields(&over, out), 0.0);
        let upper = Other::of(&over).expect("a brick that moves");
        assert!(upper.stands(&one, Way::Shortest).is_none());
        let beside = flies(Vec3::Z * 1.9 * half.z);
        let (out, _) = other
            .stands(&beside, Way::Shortest)
            .expect("it stands in it");
        assert!(out.abs_diff_eq(Vec3::Z, 1e-5), "{out}");
        assert!((other.yields(&beside, out) - 0.5).abs() < 1e-6);
        let (out, _) = other.stands(&beside, Way::Up).expect("it stands in it");
        assert!(out.abs_diff_eq(Vec3::Y, 1e-5), "{out}");
    }
}
