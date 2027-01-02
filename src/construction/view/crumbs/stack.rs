//! Where one loose bit stands in another, in the game's environment destruction (game state only, view
//! only): each is a box, and one that moves is put out of one at rest as out of anything else it comes down
//! on ([`super::flight`]), so that bricks come to lie on each other.

use bevy::math::Mat3;
use bevy::prelude::*;
use smallvec::{SmallVec, smallvec};

use super::forms::Cut;
use super::motion::BEARING_COS;
use super::{Crumb, Place};

/// Resolution: bits of less than this pass through each other: in a brick a shard shows as one beside it, and
/// of them there are many times as many.
const STACKS: Cut = Cut::Bat;

/// A bit at rest, as one that comes down on it meets it.
#[derive(Clone, Copy)]
pub(super) struct Lying {
    at: Vec3,
    sides: Mat3,
    half: Vec3,
    /// The site and chunk that carry it; `None` is the ground.
    pub(super) on: Option<(usize, usize)>,
}

/// How a box stands in a [`Lying`] one.
struct Overlap {
    deep: f32,
    /// The shortest way out of it but for down, unit.
    out: Vec3,
    /// Whether that is square to a side of the box, or to one of the lying one's.
    own: bool,
}

/// The corners of the patch in which two boxes stand in each other, and how deep each does, m.
pub(super) type Patch = SmallVec<[(Vec3, f32); 8]>;

impl Crumb {
    /// Whether it lies on others like it, and others on it.
    pub(super) fn stacks(&self) -> bool {
        self.cut >= STACKS
    }
}

impl Lying {
    /// `crumb`, where others may come to lie on it.
    pub(super) fn of(crumb: &Crumb) -> Option<Self> {
        let on = match crumb.place {
            Place::Ground(_) => None,
            Place::On(rest) => Some((rest.site, rest.chunk)),
            _ => return None,
        };
        crumb.stacks().then(|| Self {
            at: crumb.at,
            sides: Mat3::from_quat(crumb.turn),
            half: crumb.half,
            on,
        })
    }

    /// How the box of half sides `half` at `at`, its sides along `sides`, stands in it.
    fn overlap(&self, at: Vec3, sides: &Mat3, half: Vec3) -> Option<Overlap> {
        let off = at - self.at;
        let reach = |sides: &Mat3, half: Vec3, way: Vec3| (sides.transpose() * way).abs().dot(half);
        let mut least: Option<Overlap> = None;
        for (own, of) in [(false, &self.sides), (true, sides)] {
            for side in 0..3 {
                let side = of.col(side);
                let out = if side.dot(off) < 0.0 { -side } else { side };
                let deep =
                    reach(sides, half, out) + reach(&self.sides, self.half, out) - out.dot(off);
                if deep <= 0.0 {
                    return None;
                }
                // One under it is not pushed into what it lies on, but aside.
                if out.y > -BEARING_COS && least.as_ref().is_none_or(|least| deep < least.deep) {
                    least = Some(Overlap { deep, out, own });
                }
            }
        }
        least
    }

    /// How deep `crumb`, were it at `at` and turned by `turn`, would stand in it, m; 0 beside it.
    pub(super) fn deep(&self, crumb: &Crumb, (at, turn): (Vec3, Quat)) -> f32 {
        let overlap = self.overlap(at, &Mat3::from_quat(turn), crumb.half);
        overlap.map_or(0.0, |overlap| overlap.deep)
    }

    /// The way out of it for `crumb`, and where that stands in it.
    pub(super) fn stands(&self, crumb: &Crumb) -> Option<(Vec3, Patch)> {
        let sides = Mat3::from_quat(crumb.turn);
        let Overlap { out, own, .. } = self.overlap(crumb.at, &sides, crumb.half)?;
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
        let lies = Lying::of(&lying).expect("a brick at rest");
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
}
