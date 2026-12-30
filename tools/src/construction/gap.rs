//! How far each far shape of a construction strays from its near one to the eye ([`gaps`]): one measure for a
//! tree and a prop, whoever drew it. The game draws the coarsest shape whose gap is under a pixel in the
//! player's view (`src/construction/view.rs`), so no kind states a distance.

use glam::DVec3;
use overmatch::construction::drawn::{Drawn, Parts, Patch, far_name};

use super::canon;

/// Resolution: the share of a part's surface that must lie within the gap of the other shape. The rest is its
/// tips and the foot another part buries, where the distance between two surfaces says little of the outline
/// the eye sees.
const SHARE: f64 = 0.9;

/// How far each far shape of `drawn` strays from the near one, m ([`apart`]). Refuses a far shape that strays no
/// farther than the one before it, which would then never be drawn, and one of no fewer triangles, which saves
/// nothing.
pub(super) fn gaps(drawn: &Drawn) -> Result<Vec<f32>, String> {
    let count =
        |parts: &Parts| -> usize { parts.values().map(|patch| patch.triangles.len()).sum() };
    let (mut gaps, mut triangles) = (Vec::<f32>::new(), count(&drawn.near));
    for (k, far) in drawn.far.iter().enumerate() {
        let (gap, own) = (canon(apart(&drawn.near, far)), count(far));
        let name = far_name(k);
        if let Some(before) = gaps.last().filter(|&&before| gap <= before) {
            return Err(format!(
                "{name}: it strays {gap} m from the near shape, no farther than the one before it \
                 ({before} m): order the far shapes from the finest to the coarsest"
            ));
        }
        if own >= triangles {
            return Err(format!(
                "{name}: it has {own} triangles, no fewer than the {triangles} of the shape before it: \
                 leave it out"
            ));
        }
        gaps.push(gap);
        triangles = own;
    }
    Ok(gaps)
}

/// How far the shapes `one` and `other` are apart to the eye, m: the most any part of either strays from the
/// other shape ([`strayed`]), but no more than the part is broad ([`breadth`]), which is all the eye misses of
/// one that the other shape leaves out.
fn apart(one: &Parts, other: &Parts) -> f64 {
    most_strayed(one, &Ball::all(other)).max(most_strayed(other, &Ball::all(one)))
}

/// The most any of `parts` strays from the shape `other`, m, each by no more than its breadth.
fn most_strayed(parts: &Parts, other: &[Ball]) -> f64 {
    (parts.values())
        .map(|patch| strayed(patch, other).min(breadth(patch)))
        .fold(0.0, f64::max)
}

/// The distance within which [`SHARE`] of the area of `patch` lies from the shape `other`, m, read at the
/// middles of its triangles' sides.
fn strayed(patch: &Patch, other: &[Ball]) -> f64 {
    let mut read: Vec<(f64, f64)> = faces(patch)
        .flat_map(|[a, b, c]| {
            let area = (b - a).cross(c - a).length();
            [(a, b), (b, c), (c, a)]
                .map(|(from, to)| (Ball::nearest(other, from.midpoint(to)), area))
        })
        .collect();
    read.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut left = SHARE * read.iter().map(|(_, area)| area).sum::<f64>();
    let last = read.iter().find(|(_, area)| {
        left -= area;
        left <= 0.0
    });
    last.expect("a patch has a triangle, and SHARE leaves some of its area out")
        .0
}

/// How broad `patch` can look on average along its length, m. No image of a closed surface shows more than
/// half of it, and that half lies along its length: the way between two corners as far apart as two looks
/// along it find them, which falls short of the farthest two if of anything, so that the breadth does not.
fn breadth(patch: &Patch) -> f64 {
    let area: f64 = faces(patch)
        .map(|[a, b, c]| (b - a).cross(c - a).length() / 2.0)
        .sum();
    let farthest = |from: DVec3| {
        (patch.corners.iter())
            .map(|&(at, ..)| DVec3::from_array(at.map(f64::from)))
            .max_by(|a, b| {
                from.distance_squared(*a)
                    .total_cmp(&from.distance_squared(*b))
            })
            .expect("a patch has corners")
    };
    let one = farthest(DVec3::ZERO);
    area / 2.0 / farthest(one).distance(one)
}

/// The corners of `patch`'s triangles, m.
fn faces(patch: &Patch) -> impl Iterator<Item = [DVec3; 3]> {
    let at = |v: u32| DVec3::from_array(patch.corners[v as usize].0.map(f64::from));
    (patch.triangles.iter()).map(move |triangle| triangle.map(at))
}

/// A triangle in a ball that holds it.
struct Ball {
    middle: DVec3,
    reach: f64,
    face: [DVec3; 3],
}

impl Ball {
    fn all(parts: &Parts) -> Vec<Self> {
        (parts.values().flat_map(faces))
            .map(|face| {
                let middle = (face[0] + face[1] + face[2]) / 3.0;
                let reach = face.map(|at| at.distance(middle)).into_iter();
                Self {
                    middle,
                    reach: reach.fold(0.0, f64::max),
                    face,
                }
            })
            .collect()
    }

    /// The distance from `p` to the nearest of the triangles `of`, m.
    fn nearest(of: &[Self], p: DVec3) -> f64 {
        of.iter().fold(f64::INFINITY, |least, ball| {
            if p.distance(ball.middle) - ball.reach < least {
                least.min(off(ball.face, p))
            } else {
                least
            }
        })
    }
}

/// The distance from `p` to the triangle `[a, b, c]`, m; NaN for one with no area.
fn off([a, b, c]: [DVec3; 3], p: DVec3) -> f64 {
    let sides = [(a, b), (b, c), (c, a)];
    let normal = (b - a).cross(c - a);
    if (sides.iter()).all(|&(from, to)| (to - from).cross(p - from).dot(normal) >= 0.0) {
        return (p - a).dot(normal).abs() / normal.length();
    }
    sides
        .map(|(from, to)| {
            let along = to - from;
            let share = (p - from).dot(along) / along.length_squared();
            p.distance(from + along * share.clamp(0.0, 1.0))
        })
        .into_iter()
        .fold(f64::INFINITY, f64::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fixture: a strip a metre tall and `broad`, seen from both sides, its foot at `x` and `z`.
    fn strip(x: f32, z: f32, broad: f32) -> Patch {
        let corners = [(0.0, 0.0), (broad, 0.0), (broad, 1.0), (0.0, 1.0)];
        Patch {
            corners: corners
                .map(|(right, up)| ([x + right, up, z], [0.0, 0.0, 1.0], [right, -up]))
                .into(),
            triangles: vec![[0, 1, 2], [0, 2, 3], [2, 1, 0], [3, 2, 0]],
        }
    }

    /// Fixture: two patches as one part.
    fn both(mut one: Patch, other: Patch) -> Patch {
        let first = one.corners.len() as u32;
        one.corners.extend(other.corners);
        (one.triangles).extend(other.triangles.iter().map(|face| face.map(|v| first + v)));
        one
    }

    fn parts<const N: usize>(parts: [(&str, Patch); N]) -> Parts {
        parts.map(|(part, patch)| (part.to_owned(), patch)).into()
    }

    /// A FAR SHAPE STANDS IN FROM WHERE ITS WORST PART NO LONGER SHOWS: two shapes are as far apart as the part
    /// that strays most, in the one or the other, and a part that one leaves out counts what it is broad, all
    /// the eye then misses. The game turns that into a distance through the player's sight. Mutants: a mean over
    /// the whole, which a stout trunk drawn well would hide a lost limb in; one shape alone read, past which a
    /// part of the other may stand in the open; a twig left out that counts the metre to the next part, and
    /// keeps the near shape past every fight; the greatest distance of all, which a tip buried in its bearer
    /// sets. Fixture: strips, the far trunk 0.05 m before the near one.
    #[test]
    fn two_shapes_are_as_far_apart_as_the_part_that_strays_most() {
        let (trunk, far) = (
            strip(0.0, 0.0, 0.5),
            parts([("trunk", strip(0.0, 0.05, 0.5))]),
        );
        for (case, near, expected) in [
            ("a trunk", parts([("trunk", trunk.clone())]), 0.05),
            (
                "a twig left out",
                parts([("trunk", trunk.clone()), ("twig", strip(9.0, 0.0, 0.06))]),
                0.06 / 0.06_f64.hypot(1.0),
            ),
            (
                "an arm left out",
                parts([("trunk", trunk.clone()), ("arm", strip(9.0, 0.0, 0.3))]),
                0.3 / 0.3_f64.hypot(1.0),
            ),
            (
                "a trunk whose tip, 4 % of it, strays",
                parts([("trunk", both(trunk.clone(), strip(2.0, 0.0, 0.02)))]),
                0.05,
            ),
            (
                "a trunk of which a fifth strays",
                parts([("trunk", both(trunk, strip(2.0, 0.0, 0.125)))]),
                0.625 / 2.125_f64.hypot(1.0),
            ),
        ] {
            for gap in [apart(&near, &far), apart(&far, &near)] {
                // The shapes are held in f32.
                assert!(
                    (gap - expected).abs() < 1e-6,
                    "{case}: {gap} m, not {expected}"
                );
            }
        }
    }

    /// EVERY FAR SHAPE IS WORTH ITS PLACE: each is coarser than the one before and draws less, or the bake
    /// refuses it by name. Mutants: a shape kept that no distance asks for; one that costs what it stands in for.
    /// Fixture: a strip of four triangles, and one side of it so far before.
    #[test]
    fn a_far_shape_that_saves_nothing_is_refused_by_name() {
        let far = |z: f32, triangles: usize| {
            let mut patch = strip(0.0, z, 0.5);
            patch.triangles.truncate(triangles);
            parts([("trunk", patch)])
        };
        let gaps = |far: Vec<Parts>| {
            gaps(&Drawn {
                near: parts([("trunk", strip(0.0, 0.0, 0.5))]),
                far,
                kites: Vec::new(),
            })
        };
        assert_eq!(gaps(Vec::new()), Ok(Vec::new()));
        assert_eq!(gaps(vec![far(0.05, 3), far(0.1, 2)]), Ok(vec![0.05, 0.1]));
        for (shapes, words) in [
            (vec![far(0.05, 4)], "far 1: it has 4 triangles"),
            (vec![far(0.05, 3), far(0.1, 3)], "far 2: it has 3 triangles"),
            (vec![far(0.1, 3), far(0.05, 2)], "far 2: it strays 0.05 m"),
        ] {
            let error = gaps(shapes).unwrap_err();
            assert!(error.starts_with(words), "{error}");
        }
    }
}
