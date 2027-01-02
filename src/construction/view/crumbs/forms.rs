//! The forms loose masonry is drawn in, in the game's environment destruction (game state only, view
//! only): whole bricks with knocked corners, bats, shards and chips, each a convex solid in the box of
//! its half sides, and each once more in the twelve triangles it has left from afar.
//!
//! [`table`] holds every form's triangles, which `shaders/crumb_mesh.wesl` reads by a crumb's form and
//! the corner of its slot. So a batch draws any form, and the box a crumb is moved by is the one it is
//! drawn in.

use std::sync::LazyLock;

use bevy::prelude::*;

use super::matter;
use crate::construction::fracture::Block;
use crate::vfx::ViewRng;

/// What a loose bit of a brick is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Deserialize)]
pub(super) enum Cut {
    /// Smaller than a shard, its skin gone.
    Chip,
    /// Split off a brick, one side of it skin.
    Shard,
    /// Broken across: one end is torn.
    Bat,
    Whole,
}

/// Resolution: how many forms each cut has, by [`Cut`]: so many that no two alike lie side by side.
const FORMS: [usize; 4] = [8, 16, 12, 8];
/// Resolution: the triangles of a form near by, and far off: the most that sixteen and eight corners
/// have (DERIVED, by Euler: twice the corners less four).
pub(super) const NEAR: usize = 28;
pub(super) const FAR: usize = 12;
/// Triangle corners a form takes in the table: its near ones, then its far ones.
pub(super) const CORNERS: usize = 3 * (NEAR + FAR);
/// Resolution: a brick's half sides over its longest, so that a corner knocked off one is cut as deep
/// along each edge. Another unit's is cut a little askew.
const BRICK: Vec3 = Vec3::new(1.0, 0.26, 0.48);
/// Resolution: a face nearer an axis than this, as a cosine, is one of the brick's own: near by, and
/// from afar, where a corner knocked off leans the faces about it.
const SQUARE: f32 = 0.995;
const SQUARE_AFAR: f32 = 0.8;

/// One corner of a triangle, as the shader reads it: where it is in the box of half side 1, and 1 where
/// its face is broken, 0 where it is skin; then the face's outward normal there.
type Corner = [[f32; 4]; 2];

static ALL: LazyLock<Vec<Corner>> = LazyLock::new(|| {
    // Any fixed seed: the forms are the same on every machine, and nothing reads them.
    let mut rng = ViewRng::seeded(0);
    let mut table = Vec::new();
    for cut in Cut::ORDER {
        for _ in 0..FORMS[cut as usize] {
            let solid = cut.solid(&mut rng);
            lay(&solid, (cut, SQUARE), NEAR, &mut table);
            lay(&plainer(&solid), (cut, SQUARE_AFAR), FAR, &mut table);
        }
    }
    table
});

/// Every form's corners, [`CORNERS`] each.
pub(super) fn table() -> &'static [Corner] {
    &ALL
}

impl Cut {
    const ORDER: [Self; 4] = [Self::Chip, Self::Shard, Self::Bat, Self::Whole];

    /// One of its forms.
    pub(super) fn form(self, rng: &mut ViewRng) -> u32 {
        let first: usize = FORMS[..self as usize].iter().sum();
        let nth = (rng.next_f32() * FORMS[self as usize] as f32) as usize;
        (first + nth) as u32
    }

    /// One of its solids, in the box of half side 1.
    fn solid(self, rng: &mut ViewRng) -> Block {
        let look = matter::look();
        let any = |(low, high): (f32, f32), rng: &mut ViewRng| rng.range(low, high);
        let points = match self {
            Self::Whole => brick([0, 3, 5, 6, 1, 7], 4, rng),
            Self::Bat => {
                // Its torn end: a ragged edge, and what stands out of it.
                let mut points: Vec<Vec3> = (brick([0, 2, 4, 6], 2, rng).into_iter())
                    .filter(|corner| corner.x < 0.0)
                    .collect();
                for (y, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    points.push(Vec3::new(any(look.torn, rng), y, z));
                }
                let mut aside = || rng.range(-look.juts_aside, look.juts_aside);
                let out = [Vec2::new(aside(), aside()), Vec2::new(aside(), aside())];
                points.push(out[0].extend(1.0).zxy());
                points.push(out[1].extend(any(look.juts, rng)).zxy());
                points
            }
            Self::Shard => {
                // Five corners of skin, and a broken back.
                let ring = |k: usize, of: usize, rng: &mut ViewRng| {
                    let turn = (k as f32 + rng.range(-look.uneven, look.uneven)) / of as f32;
                    Vec2::from_angle(turn * std::f32::consts::TAU) * any(look.skins, rng)
                };
                let skin = (0..5).map(|k| ring(k, 5, rng).extend(-1.0).xzy());
                let mut points: Vec<Vec3> = skin.collect();
                for k in 0..4 {
                    let out = ring(k, 4, rng) * any(look.backs, rng);
                    points.push(out.extend(any(look.backs_deep, rng)).xzy());
                }
                points
            }
            Self::Chip => (0..8)
                .map(|k| {
                    let side = |bit: usize| if k & bit == 0 { -1.0 } else { 1.0 };
                    Vec3::new(side(1), side(2), side(4))
                        * Vec3::from_array(std::array::from_fn(|_| any(look.worn, rng)))
                })
                .collect(),
        };
        boxed(points)
    }
}

/// A brick's corners, `knocked` of those `by` names knocked off it: bit 1 is +x, 2 is +y, 4 is +z.
fn brick<const N: usize>(by: [usize; N], knocked: usize, rng: &mut ViewRng) -> Vec<Vec3> {
    let first = (rng.next_f32() * N as f32) as usize;
    let gone: Vec<usize> = (0..knocked).map(|k| by[(first + k) % N]).collect();
    (0..8)
        .flat_map(|corner| {
            let side = |bit: usize| if corner & bit == 0 { -1.0 } else { 1.0 };
            let at = Vec3::new(side(1), side(2), side(4));
            if !gone.contains(&corner) {
                return vec![at];
            }
            // As far along each edge as it is knocked in, on a brick.
            let look = matter::look();
            let deep = look.chipped * BRICK.min_element();
            let mut along = |axis: Vec3| {
                let in_by = deep * rng.range(look.knocked.0, look.knocked.1) / axis.dot(BRICK);
                at - axis * at * in_by
            };
            vec![along(Vec3::X), along(Vec3::Y), along(Vec3::Z)]
        })
        .collect()
}

/// The solid `points` span, stretched to fill the box of half side 1.
fn boxed(points: Vec<Vec3>) -> Block {
    let (low, high) = (points.iter()).fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), &p| {
        (a.min(p), b.max(p))
    });
    let (middle, half) = ((low + high) / 2.0, (high - low) / 2.0);
    let points = points.into_iter().map(|p| (p - middle) / half).collect();
    Block::hull(points).expect("the corners of a form bound a solid")
}

/// The solid of the corners of `solid` that lie farthest the eight ways out.
fn plainer(solid: &Block) -> Block {
    let mut points: Vec<Vec3> = Vec::new();
    for k in 0..8 {
        let side = |bit: usize| if k & bit == 0 { -1.0 } else { 1.0 };
        let way = Vec3::new(side(1), side(2), side(4));
        let farthest = (solid.points.iter()).max_by(|a, b| a.dot(way).total_cmp(&b.dot(way)));
        let farthest = *farthest.expect("a solid has corners");
        if !points.contains(&farthest) {
            points.push(farthest);
        }
    }
    boxed(points)
}

/// Adds the triangles of `solid` to `table`, and as many of no size as make them `most`. Of a `cut`,
/// its faces nearer an axis than `square` are the brick's own.
fn lay(solid: &Block, (cut, square): (Cut, f32), most: usize, table: &mut Vec<Corner>) {
    let first = table.len();
    for (normal, corners) in solid.faces() {
        let own = normal.abs().max_element() > square;
        let skin = match cut {
            Cut::Whole => own,
            // All but its torn end.
            Cut::Bat => own && normal.x < square,
            Cut::Shard => normal.y < -square,
            Cut::Chip => false,
        };
        let broken = if skin { 0.0 } else { 1.0 };
        for k in 1..corners.len() - 1 {
            for at in [corners[0], corners[k], corners[k + 1]] {
                table.push([at.extend(broken).into(), normal.extend(0.0).into()]);
            }
        }
    }
    let end = first + 3 * most;
    assert!(
        table.len() <= end,
        "{cut:?}: a form has more than {most} triangles"
    );
    table.resize(end, [[0.0; 4]; 2]);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// EVERY FORM IS DRAWN WHOLE AND FILLS THE BOX IT IS MOVED BY, near by and from afar: one with a
    /// corner out of it would stick into the ground it lies on, one that falls short of it would hang.
    /// Mutants: a form not stretched to its box; a face wound the other way, which is not drawn.
    #[test]
    fn a_form_fills_its_box_and_looks_outward() {
        let forms: usize = FORMS.iter().sum();
        assert_eq!(table().len(), forms * CORNERS);
        for (form, corners) in table().as_chunks::<CORNERS>().0.iter().enumerate() {
            for drawn in [&corners[..3 * NEAR], &corners[3 * NEAR..]] {
                let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
                for triangle in drawn.as_chunks::<3>().0 {
                    let [a, b, c] = [0, 1, 2].map(|k| Vec4::from(triangle[k][0]).truncate());
                    (low, high) = (low.min(a).min(b).min(c), high.max(a).max(b).max(c));
                    let out = (b - a).cross(c - a);
                    let normal = Vec4::from(triangle[0][1]).truncate();
                    assert!(
                        out == Vec3::ZERO || out.dot(normal) > 0.0,
                        "form {form} looks in at {a}"
                    );
                }
                assert!((low + 1.0).abs().max_element() < 1e-5, "form {form}: {low}");
                assert!(
                    (high - 1.0).abs().max_element() < 1e-5,
                    "form {form}: {high}"
                );
            }
        }
    }
}
