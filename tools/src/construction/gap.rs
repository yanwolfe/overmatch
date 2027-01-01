//! How far each far shape of a construction strays from its near one to the eye ([`gaps`]): one measure for a
//! tree and a prop, whoever drew it. The game draws the coarsest shape whose gap is under a pixel in the
//! player's view (`src/construction/view.rs`), so no kind states a distance.

use std::collections::BTreeMap;

use glam::DVec3;
use overmatch::construction::drawn::{Drawn, Parts, Patch, far_name};

use super::canon;

/// Resolution: the share of a piece's surface that must lie within the gap of the other shape. The rest is its
/// tips and the foot another piece buries, where the distance between two surfaces says little of the outline
/// the eye sees.
const SHARE: f64 = 0.9;

/// How far each far shape of `drawn` strays from the near one, m ([`apart`]). Refuses a far shape that strays no
/// farther than the one before it, which would then never be drawn, the first one that strays nowhere, which would
/// leave the near one so, and one of no fewer triangles, which saves nothing.
pub(super) fn gaps(drawn: &Drawn) -> Result<Vec<f32>, String> {
    let count =
        |parts: &Parts| -> usize { parts.values().map(|patch| patch.triangles.len()).sum() };
    let (mut gaps, mut triangles) = (Vec::<f32>::new(), count(&drawn.near));
    for (k, far) in drawn.far.iter().enumerate() {
        let (gap, own) = (canon(apart(&drawn.near, far)), count(far));
        let name = far_name(k);
        let before = gaps.last().copied().unwrap_or(0.0);
        if gap <= before {
            return Err(format!(
                "{name}: it strays {gap} m from the near shape, no farther than the shape before it \
                 ({before} m): order the shapes from the finest to the coarsest, and leave out one that \
                 looks like another"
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

/// How far the shapes `one` and `other` are apart to the eye, m: the most any piece of either strays from the
/// other shape ([`strayed`]), but no more than the piece is broad ([`breadth`]), which is all the eye misses of
/// one that the other shape leaves out. By piece and not by part: the parts say who holds and wears what, and a
/// spoke or a board that goes is seen to go, however much else its part draws. The worst piece alone counts: a shape
/// that leaves out six staves of eleven is no farther off than one that leaves out one, so whoever draws a far shape
/// keeps what stands in rows. A sum over the pieces would count a tree's many twigs as one great loss.
fn apart(one: &Parts, other: &Parts) -> f64 {
    most_strayed(one, &Ball::all(other)).max(most_strayed(other, &Ball::all(one)))
}

/// The most any piece of `parts` strays from the shape `other`, m, each by no more than its breadth.
fn most_strayed(parts: &Parts, other: &[Ball]) -> f64 {
    (parts.values().flat_map(pieces))
        .map(|piece| strayed(&piece, other).min(breadth(&piece)))
        .fold(0.0, f64::max)
}

/// The triangles of a piece, its corners' places, m.
type Piece = Vec<[DVec3; 3]>;

/// What `patch` draws, by the pieces it comes in: triangles that share a corner's place are of one, whether or
/// not they share the corner, which a hard edge splits.
fn pieces(patch: &Patch) -> Vec<Piece> {
    /// The place that stands for all those joined with `at` so far.
    fn joined(to: &mut [usize], mut at: usize) -> usize {
        while to[at] != at {
            to[at] = to[to[at]];
            at = to[at];
        }
        at
    }
    let mut places = BTreeMap::new();
    let place: Vec<usize> = (patch.corners.iter())
        .map(|&(at, ..)| {
            let next = places.len();
            // One zero, whatever its sign.
            *places
                .entry(at.map(|x| (x + 0.0).to_bits()))
                .or_insert(next)
        })
        .collect();
    let mut to: Vec<usize> = (0..places.len()).collect();
    for triangle in &patch.triangles {
        let [a, b, c] = triangle.map(|v| joined(&mut to, place[v as usize]));
        (to[b], to[c]) = (a, a);
    }
    let mut pieces = BTreeMap::<usize, Piece>::new();
    for (triangle, face) in patch.triangles.iter().zip(faces(patch)) {
        let piece = joined(&mut to, place[triangle[0] as usize]);
        pieces.entry(piece).or_default().push(face);
    }
    pieces.into_values().collect()
}

/// The distance within which [`SHARE`] of the area of `piece` lies from the shape `other`, m, read at the
/// middles of its triangles' sides.
fn strayed(piece: &Piece, other: &[Ball]) -> f64 {
    let mut read: Vec<(f64, f64)> = (piece.iter())
        .flat_map(|&[a, b, c]| {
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
    last.expect("a piece has a triangle, and SHARE leaves some of its area out")
        .0
}

/// How broad `piece` can look on average along its length, m. No image of a closed surface shows more than
/// half of it; one that is open, as a cloth with one side is, shows at least what its faces come to together,
/// looked at from where they face. That lies along its length: the way between two corners as far apart as two
/// looks along it find them, which falls short of the farthest two if of anything, so that the breadth does not.
fn breadth(piece: &Piece) -> f64 {
    let (mut area, mut facing) = (0.0, DVec3::ZERO);
    for &[a, b, c] in piece {
        let out = (b - a).cross(c - a) / 2.0;
        area += out.length();
        facing += out;
    }
    let farthest = |from: DVec3| {
        (piece.iter().flatten().copied())
            .max_by(|a, b| {
                from.distance_squared(*a)
                    .total_cmp(&from.distance_squared(*b))
            })
            .expect("a piece has a triangle")
    };
    let one = farthest(DVec3::ZERO);
    (area / 2.0).max(facing.length()) / farthest(one).distance(one)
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
            shades: Vec::new(),
            skies: Vec::new(),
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

    /// Fixture: a strip far from every other, seen from one side.
    fn one_sided(broad: f32) -> Patch {
        let mut cloth = strip(9.0, 0.0, broad);
        cloth.triangles.truncate(2);
        cloth
    }

    fn parts<const N: usize>(parts: [(&str, Patch); N]) -> Parts {
        parts.map(|(part, patch)| (part.to_owned(), patch)).into()
    }

    /// A FAR SHAPE STANDS IN FROM WHERE ITS WORST PIECE NO LONGER SHOWS: two shapes are as far apart as the piece
    /// that strays most, in the one or the other, and a piece that one leaves out counts what it is broad, all
    /// the eye then misses. The game turns that into a distance through the player's sight. Mutants: a mean over
    /// the whole, which a stout trunk drawn well would hide a lost limb in, or over a part, which hides a lost
    /// board of a chest; one shape alone read, past which a piece of the other may stand in the open; a twig left
    /// out that counts the metre to the next piece, and keeps the near shape past every fight; the greatest
    /// distance of all, which a tip buried in its bearer sets; a cloth of one side counted at half its breadth, as
    /// a closed thing is. Fixture: strips, the far trunk 0.05 m before the near one, a tip a strip that goes on
    /// from the trunk's edge.
    #[test]
    fn two_shapes_are_as_far_apart_as_the_piece_that_strays_most() {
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
                parts([("trunk", both(trunk.clone(), strip(0.5, 0.0, 0.02)))]),
                0.05,
            ),
            (
                "a trunk of which a fifth strays",
                parts([("trunk", both(trunk.clone(), strip(0.5, 0.0, 0.125)))]),
                0.0625_f64.hypot(0.05),
            ),
            (
                "a loose board left out, 9 % of its part",
                parts([("trunk", both(trunk.clone(), strip(9.0, 0.0, 0.0525)))]),
                0.0525 / 0.0525_f64.hypot(1.0),
            ),
            (
                "a cloth of one side left out",
                parts([("trunk", trunk), ("cloth", one_sided(0.3))]),
                0.3 / 0.3_f64.hypot(1.0),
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
    /// refuses it by name. Mutants: a shape kept that no distance asks for; the first one never held to the near
    /// one, which a gap of 0 would keep from being drawn; one that costs what it stands in for.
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
            (vec![far(0.0, 3)], "far 1: it strays 0 m"),
            (vec![far(0.05, 4)], "far 1: it has 4 triangles"),
            (vec![far(0.05, 3), far(0.1, 3)], "far 2: it has 3 triangles"),
            (vec![far(0.1, 3), far(0.05, 2)], "far 2: it strays 0.05 m"),
        ] {
            let error = gaps(shapes).unwrap_err();
            assert!(error.starts_with(words), "{error}");
        }
    }
}
