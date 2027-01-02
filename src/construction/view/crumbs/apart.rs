//! How a crushed chunk laid of units comes apart, in the game's environment destruction (game state only),
//! view only: into the half-size pieces the bake cut of it ([`super::super::halves`]), as many as loose
//! rubble leaves room for over its surface, and the rest into clumps of the bricks its wall is laid of,
//! held by the mortar that did not give. The law: `.agents/scratch/heap-design-2026-12-27.md`, How a piece
//! comes apart.
//!
//! The bricks are those its break faces show ([`super::super::relief::Units`]): laid here as the chunk
//! breaks, a few dozen boxes, which a file of them for every chunk would only repeat.

use bevy::math::Mat3;
use bevy::prelude::*;

use super::bodies::Solid;
use super::matter::Matter;
use crate::construction::ConstructionKind;
use crate::construction::fracture::Block;
use crate::vfx::ViewRng;

/// Resolution: what is thinner than this of a brick, or of what two share, is none, m: about half a
/// brick's height.
const WAFER_M: f32 = 0.03;

/// A box of brick or mortar where it lay in its wall.
pub(super) struct Bit {
    /// Its middle, asset frame, and its turn from lying along x.
    pub(super) at: Vec3,
    pub(super) turn: Quat,
    /// Half sides: along x, up, along z.
    pub(super) half: Vec3,
    /// A brick, or a part of one; else the mortar between two.
    pub(super) brick: bool,
}

/// Bricks that still hold together.
pub(super) struct Clump {
    pub(super) bits: Vec<Bit>,
    pub(super) solid: Solid,
}

/// What comes out of a crushed chunk larger than a brick.
#[derive(Default)]
pub(super) struct Parts {
    /// Each half-size piece, by its place among the chunk's, the farthest from a press first.
    pub(super) halves: Vec<(usize, Solid)>,
    pub(super) clumps: Vec<Clump>,
}

/// A brick, or a part of one, in its wall's own frame: along its run, up, and through it from its face.
#[derive(Clone, Copy)]
struct Brick {
    low: Vec3,
    high: Vec3,
    /// The half-size piece it lies in.
    part: Option<usize>,
}

/// The frame a chunk's wall is laid in.
struct Wall {
    /// Along it, up, and through it.
    axes: Mat3,
    /// Where through it its face lies, and how thick it is, m.
    face: f32,
    thick: f32,
}

impl Wall {
    fn of(kind: &ConstructionKind, c: usize) -> Self {
        let element = &kind.asset.elements[usize::from(kind.layout.element_of[c])];
        let run = element.run();
        let through = run.cross(Vec3::Y);
        let (face, back) = (element.points().iter())
            .map(|p| p.dot(through))
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), x| {
                (lo.min(x), hi.max(x))
            });
        Self {
            axes: Mat3::from_cols(run, Vec3::Y, through),
            face,
            thick: back - face,
        }
    }

    /// Its point `at`, asset frame.
    fn out(&self, at: Vec3) -> Vec3 {
        self.axes * (at + Vec3::Z * self.face)
    }

    fn bit(&self, (low, high): (Vec3, Vec3), brick: bool) -> Bit {
        let half = (high - low) / 2.0;
        let turn = Quat::from_mat3(&self.axes);
        // A crumb's longest side is its first.
        let (half, turn) = if half.z > half.x {
            let aside = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
            (Vec3::new(half.z, half.y, half.x), turn * aside)
        } else {
            (half, turn)
        };
        Bit {
            at: self.out((low + high) / 2.0),
            turn,
            half,
            brick,
        }
    }
}

/// The bricks of chunk `c` of `kind`, each cut where its middle line leaves the chunk, a share of them
/// snapped across, anywhere.
fn bricks(kind: &ConstructionKind, c: usize, matter: &Matter, rng: &mut ViewRng) -> Vec<Brick> {
    let bond = matter.bond;
    let (head, course) = (bond.head_m.0, bond.course_m.0);
    let block = &kind.layout.blocks[c];
    let halves = kind.dressing().halves.of_chunk(c);
    let wall = Wall::of(kind, c);
    let along = (block.points.iter())
        .map(|p| p.dot(wall.axes.x_axis))
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), x| {
            (lo.min(x), hi.max(x))
        });
    let leaves = (wall.thick / bond.leaf_m.0).round().max(1.0) as i32;
    let leaf = wall.thick / leaves as f32;
    let nth = |y: f32| ((y - bond.course_phase_m.0) / course).floor() as i32;
    let mut bricks = Vec::new();
    for k in nth(block.min.y)..=nth(block.max.y) {
        let headers = k.rem_euclid(bond.headers_every.0 as i32) == 0;
        let mut near = 0;
        while near < leaves {
            // A header lies through two leaves and is one head wide; a stretcher the other way round.
            let (deep, heads) = if headers && near + 1 < leaves {
                (2, 1.0)
            } else {
                (1, 2.0)
            };
            let long = heads * head;
            let shift = bond.stagger.0 * k as f32 * head;
            let first = ((along.0 + shift) / long).floor() as i32;
            let last = ((along.1 + shift) / long).floor() as i32;
            for n in first..=last {
                let low = Vec3::new(
                    n as f32 * long - shift,
                    bond.course_phase_m.0 + k as f32 * course,
                    near as f32 * leaf,
                );
                let sides = Vec3::new(long, course, deep as f32 * leaf);
                let joint = Vec3::splat(bond.joint_m.0 / 2.0);
                let whole = (low + joint, low + sides - joint);
                let Some((low, high, axis)) = cut(&wall, block, whole) else {
                    continue;
                };
                let snap = low[axis] + (high[axis] - low[axis]) * rng.next_f32();
                let ends = if rng.next_f32() < matter.shed.broken_share {
                    vec![(low[axis], snap), (snap, high[axis])]
                } else {
                    vec![(low[axis], high[axis])]
                };
                for (from, to) in ends.into_iter().filter(|(from, to)| to - from > WAFER_M) {
                    let (mut low, mut high) = (low, high);
                    (low[axis], high[axis]) = (from, to);
                    let middle = wall.out((low + high) / 2.0);
                    bricks.push(Brick {
                        low,
                        high,
                        part: holds(halves, middle),
                    });
                }
            }
            near += deep;
        }
    }
    bricks
}

/// What of the brick `low` to `high` lies in `block`, read along its middle line, and the axis of that.
fn cut(
    wall: &Wall,
    block: &Block,
    (mut low, mut high): (Vec3, Vec3),
) -> Option<(Vec3, Vec3, usize)> {
    let sides = high - low;
    let axis = if sides.z > sides.x { 2 } else { 0 };
    let (from, way) = (wall.out((low + high) / 2.0), wall.axes.col(axis));
    let (mut near, mut far) = (-sides[axis] / 2.0, sides[axis] / 2.0);
    for &(normal, offset) in &block.planes {
        let (gap, rate) = (offset - normal.dot(from), normal.dot(way));
        if rate > 0.0 {
            far = far.min(gap / rate);
        } else if rate < 0.0 {
            near = near.max(gap / rate);
        } else if gap < 0.0 {
            return None;
        }
    }
    let middle = (low[axis] + high[axis]) / 2.0;
    (low[axis], high[axis]) = (middle + near, middle + far);
    (far - near > WAFER_M).then_some((low, high, axis))
}

/// The one of `halves` that `at` lies in: they are trimmed, and the brick about them is in none.
fn holds(halves: &[Block], at: Vec3) -> Option<usize> {
    let inside = |block: &Block| (block.planes.iter()).all(|(n, o)| n.dot(at) < *o);
    halves.iter().position(inside)
}

/// The mortar between two bricks, `joint` m of it, where they share a bed or a head.
fn mortar(a: &Brick, b: &Brick, joint: f32) -> Option<(Vec3, Vec3)> {
    let (mut low, mut high) = (a.low.max(b.low), a.high.min(b.high));
    let shared = high - low;
    let apart = (0..3).find(|&k| shared[k] < 0.0)?;
    let (next, last) = ((apart + 1) % 3, (apart + 2) % 3);
    let gap = -shared[apart];
    if gap > 1.5 * joint || shared[next] < WAFER_M || shared[last] < WAFER_M {
        return None;
    }
    (low[apart], high[apart]) = (high[apart], low[apart]);
    Some((low, high))
}

/// `bricks`, which are the brick of `m3`, in the clumps a share of their joints still holds.
fn clumps(
    wall: &Wall,
    bricks: &[Brick],
    mut m3: f32,
    (matter, rng): (&Matter, &mut ViewRng),
) -> Vec<Clump> {
    let most = matter.shed.clump_bricks as usize;
    // Per brick, its clump; per clump, its bricks and the mortar in it.
    let mut of: Vec<usize> = (0..bricks.len()).collect();
    let mut held: Vec<(Vec<usize>, Vec<(Vec3, Vec3)>)> =
        of.iter().map(|&k| (vec![k], Vec::new())).collect();
    for a in 0..bricks.len() {
        for b in a + 1..bricks.len() {
            let Some(joint) = mortar(&bricks[a], &bricks[b], matter.bond.joint_m.0) else {
                continue;
            };
            if rng.next_f32() >= matter.shed.joints_hold {
                continue;
            }
            let (to, from) = (of[a], of[b]);
            if to != from {
                if held[to].0.len() + held[from].0.len() > most {
                    continue;
                }
                let (mut moved, mut joints) = std::mem::take(&mut held[from]);
                for &k in &moved {
                    of[k] = to;
                }
                held[to].0.append(&mut moved);
                held[to].1.append(&mut joints);
            }
            held[to].1.push(joint);
        }
    }
    (held.iter().filter(|(own, _)| !own.is_empty()))
        .map(|(own, joints)| {
            let boxes: Vec<(Vec3, Vec3)> = own
                .iter()
                .map(|&k| (bricks[k].low, bricks[k].high))
                .collect();
            let brick = boxes.iter().map(|&sides| wall.bit(sides, true));
            let mortar = joints.iter().map(|&sides| wall.bit(sides, false));
            Clump {
                bits: brick.chain(mortar).collect(),
                solid: solid(wall, &boxes),
            }
        })
        // A brick is cut along its middle line, so those of a sliver may hold more than it did.
        .filter(|clump| {
            let holds = clump.solid.volume <= m3;
            if holds {
                m3 -= clump.solid.volume;
            }
            holds
        })
        .collect()
}

/// What a clump of these `boxes` is to a contact: the box about them, and their own outermost corners.
fn solid(wall: &Wall, boxes: &[(Vec3, Vec3)]) -> Solid {
    let (low, high) = (boxes.iter()).fold(
        (Vec3::INFINITY, Vec3::NEG_INFINITY),
        |(low, high), &(from, to)| (low.min(from), high.max(to)),
    );
    let corners: Vec<Vec3> = (boxes.iter())
        .flat_map(|&(from, to)| {
            (0..8).map(move |k| {
                let side = |bit: usize| if k & bit == 0 { from } else { to };
                Vec3::new(side(1).x, side(2).y, side(4).z)
            })
        })
        .collect();
    // The eight corner ways and the six along the axes.
    let corner_ways = (0..8).map(|k| {
        let side = |bit: usize| if k & bit == 0 { -1.0 } else { 1.0 };
        Vec3::new(side(1), side(2), side(4))
    });
    let points = (corner_ways
        .chain(Vec3::AXES)
        .chain(Vec3::AXES.map(|axis| -axis)))
    .map(|way| {
        let farthest = (corners.iter()).max_by(|a, b| a.dot(way).total_cmp(&b.dot(way)));
        wall.out(*farthest.expect("a clump has a brick"))
    });
    let middle = (low + high) / 2.0;
    let planes = [0, 1, 2].into_iter().flat_map(|k| {
        let axis = wall.axes.col(k);
        // Through the corner that lies farthest each way.
        [
            (axis, axis.dot(wall.out(high))),
            (-axis, -axis.dot(wall.out(low))),
        ]
    });
    let square = (high - low) * (high - low);
    // A box's inertia a kilogram, about each axis the squares of the two sides across it over twelve.
    let spins = Vec3::splat(square.element_sum()) - square;
    let volume = (boxes.iter())
        .map(|&(from, to)| (to - from).element_product())
        .sum();
    Solid::new(
        (wall.out(middle), volume),
        points,
        planes,
        wall.axes * Mat3::from_diagonal(12.0 / spins) * wall.axes.transpose(),
    )
}

/// What comes out of chunk `c`, which lay with its construction's frame at `frame`: `most` halves at the
/// most. `comes_to` is the height its rubble comes to at a plan point, and `spares` how far a point is from
/// what presses on the chunk, `None` under it.
///
/// Rubble takes its `bulking` over the chunk's room as its surface has it, and `loose_bulking` at most:
/// so the halves no press is on, the farthest from one first, may stand over that surface by the
/// difference alone, but for one. The rest of the chunk goes to clumps. What the surface covers is not
/// made.
pub(super) fn parts(
    kind: &ConstructionKind,
    (c, most): (usize, usize),
    (matter, rng): (&Matter, &mut ViewRng),
    frame: Isometry3d,
    comes_to: impl Fn(Vec2) -> f32,
    spares: impl Fn(Vec3) -> Option<f32>,
) -> Parts {
    // The share of a solid over the surface.
    let over = |solid: &Solid| {
        let (top, low) = solid.span(frame);
        let middle = frame * solid.centre;
        ((top - comes_to(middle.xz())) / (top - low)).clamp(0.0, 1.0)
    };
    let volume = (kind.layout.blocks[c].matter(bevy::math::DVec3::ZERO)).volume as f32;
    let mut room = (matter.shed.loose_bulking - matter.units.rubble.bulking) * volume;
    let mut spared: Vec<(f32, usize, Solid)> = (kind.dressing().halves.of_chunk(c).iter())
        .map(Solid::of)
        .enumerate()
        .filter_map(|(half, solid)| Some((spares(frame * solid.centre)?, half, solid)))
        .collect();
    spared.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut halves: Vec<(usize, Solid)> = Vec::new();
    for (_, half, solid) in spared {
        let stands = over(&solid) * solid.volume;
        if halves.len() < most && stands > 0.0 && (halves.is_empty() || stands <= room) {
            room -= stands;
            halves.push((half, solid));
        }
    }
    let stays = |part: Option<usize>| halves.iter().any(|&(half, _)| Some(half) == part);
    let bricks: Vec<Brick> = (bricks(kind, c, matter, rng).into_iter())
        .filter(|brick| !stays(brick.part))
        .collect();
    let left = volume - halves.iter().map(|(_, half)| half.volume).sum::<f32>();
    let mut clumps = clumps(&Wall::of(kind, c), &bricks, left, (matter, rng));
    clumps.retain(|clump| over(&clump.solid) > 0.0);
    Parts { halves, clumps }
}

/// The clumps half `part` of chunk `c`, the brick of `m3`, comes apart into.
pub(super) fn clumps_of(
    kind: &ConstructionKind,
    (c, part): (usize, usize),
    m3: f32,
    (matter, rng): (&Matter, &mut ViewRng),
) -> Vec<Clump> {
    let bricks: Vec<Brick> = (bricks(kind, c, matter, rng).into_iter())
        .filter(|brick| brick.part == Some(part))
        .collect();
    clumps(&Wall::of(kind, c), &bricks, m3, (matter, rng))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::construction::tests::shipped_kinds;
    use bevy::math::DVec3;

    /// WHAT COMES OFF A CHUNK IS OF THAT CHUNK, AND NEARLY ALL OF IT: no more of it than it held, every brick
    /// where one lay in it and none where a half does, and no clump larger than the data says or heavier
    /// than its own bricks. Mutants: the whole chunk's bricks kept beside its halves; the bricks about a
    /// trimmed half left out with its own; a sliver's bricks not summed; clumps joined past their most; a
    /// clump weighed by its box.
    #[test]
    fn what_comes_off_a_chunk_is_of_that_chunk() {
        let (mut met, mut all) = (0, (0.0_f32, 0.0_f32));
        for kind in shipped_kinds() {
            for c in (0..kind.layout.blocks.len()).filter(|&c| kind.layout.laid_of_units(c)) {
                let element = &kind.asset.elements[usize::from(kind.layout.element_of[c])];
                let material = &kind.asset.materials[usize::from(element.material)];
                let matter = super::super::matter::matter(material)
                    .expect("whatever states units has a row");
                let mut rng = ViewRng::seeded(c as u64);
                // Nothing of it is covered, and nothing presses on it.
                let parts = parts(
                    kind,
                    (c, usize::MAX),
                    (matter, &mut rng),
                    Isometry3d::IDENTITY,
                    |_| f32::NEG_INFINITY,
                    |_| Some(f32::INFINITY),
                );
                let whole = &kind.layout.blocks[c];
                let inside = |block: &Block, at: Vec3, by: f32| {
                    (block.planes.iter()).all(|(normal, offset)| normal.dot(at) - offset < -by)
                };
                let cut = kind.dressing().halves.of_chunk(c);
                let holds = whole.matter(DVec3::ZERO).volume as f32;
                let halves = parts.halves.iter().map(|(_, half)| half.volume);
                let clumps = parts.clumps.iter().map(|clump| clump.solid.volume);
                let comes: f32 = halves.chain(clumps).sum();
                assert!(comes <= holds, "chunk {c}: {comes} m³ of {holds}");
                (all.0, all.1) = (all.0 + comes, all.1 + holds);
                for clump in &parts.clumps {
                    let bricks = clump.bits.iter().filter(|bit| bit.brick);
                    let most = matter.shed.clump_bricks as usize;
                    assert!((1..=most).contains(&bricks.clone().count()));
                    let own = bricks
                        .clone()
                        .map(|brick| 8.0 * brick.half.element_product());
                    let of_it = clump.solid.volume / own.sum::<f32>();
                    assert!((of_it - 1.0).abs() < 1e-3, "{of_it} of its bricks");
                    for brick in bricks {
                        let at = brick.at;
                        assert!(inside(whole, at, -1e-3), "chunk {c}: {at} out of it");
                        let mut halves = parts.halves.iter();
                        let twice = halves.any(|&(half, _)| inside(&cut[half], at, 1e-3));
                        assert!(!twice, "chunk {c}: {at} in a half");
                        met += 1;
                    }
                }
            }
        }
        assert!(met > 1000, "fixture: {met} bricks met");
        // Believable: a tenth to a quarter of a wall is mortar, and what is no brick by itself.
        let share = all.0 / all.1;
        assert!((0.6..1.0).contains(&share), "{share} of the walls");
    }
}
