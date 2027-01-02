//! What is drawn that small rubble meets, chunk by chunk and shoe by shoe, and what moves a crumb at rest
//! on it. The same terms for every material, every tank and every construction:
//!
//! - **riding**: a crumb at rest is fixed to a point of its chunk, moves with that chunk's drawn
//!   pose, and leaves once the face it lies on tilts past what friction holds ([`holds`]);
//! - **a blow** ([`strike`]): a moving shoe's edge is far heavier than a crumb, which leaves along
//!   the contact's normal at the shoe's speed and restitution's share more;
//! - **a press** ([`press`]): between a bearing sole and what it lies on, a crumb rolls, so it
//!   travels at the mean of the two, and a sole that closes on it squeezes it out sideways;
//! - **a shove**: a chunk that moves onto a crumb at rest drives it out of the face it lies nearest,
//!   as an edge does; one that comes down on it buries it.
//!
//! In the air a crumb moves by itself ([`super::flight`]). No shoe splits one: a half brick takes 57 kN
//! (DERIVED: a tenth of its compressive strength over its length squared), several times what a station
//! bears.

use std::sync::Arc;

use bevy::prelude::*;

use super::bodies::Shape;
use super::held;
use super::loose::Bar;
use super::matter::Matter;
use crate::construction::ConstructionKind;
use crate::construction::fracture::Block;

/// Resolution: a speed under this is rest, m/s: frame-to-frame differences of drawn poses hold less.
pub(super) const STILL_M_S: f32 = 0.3;
/// Resolution: a point drawn faster than this has jumped, m/s: a correction, not motion. DERIVED twice
/// a belt at 70 km/h, or a fall of 80 m.
const JUMP_M_S: f32 = 40.0;
/// Resolution: how far a crumb is set off the face that shoved it, m, so that it is outside the hull at
/// `f32` map coordinates.
pub(super) const CLEAR_M: f32 = 0.002;
/// Resolution: how far apart the terrain is read for its slope, m: about a crumb's length.
const SLOPE_M: f32 = 0.1;
/// Resolution: least cosine between straight down and the way a sole or a chunk's face looks for it
/// to bear on what lies under it: 60°, the prints' own reading of a sole that faces the ground.
pub(super) const BEARING_COS: f32 = 0.5;

/// A world box about spheres.
#[derive(Clone, Copy)]
pub(super) struct Bounds(Vec3, Vec3);

impl Default for Bounds {
    fn default() -> Self {
        Self(Vec3::INFINITY, Vec3::NEG_INFINITY)
    }
}

impl Bounds {
    pub(super) fn grow(&mut self, centre: Vec3, radius: f32) {
        self.0 = self.0.min(centre - radius);
        self.1 = self.1.max(centre + radius);
    }

    fn meets(&self, other: &Self) -> bool {
        self.0.cmple(other.1).all() && other.0.cmple(self.1).all()
    }

    /// How far `at` is from it, m; infinitely far from an empty one.
    pub(super) fn distance(&self, at: Vec3) -> f32 {
        at.max(self.0).min(self.1.max(self.0)).distance(at)
    }
}

/// One law chunk as drawn: its construction frame's pose now, and before the step that `moved` it.
#[derive(Clone, Copy)]
struct Drawn {
    frame: Isometry3d,
    last: Isometry3d,
    /// The fallen piece that draws it; `None` while the construction does.
    by: Option<Entity>,
    /// Frames are not alike, so its speed is read over this one and not over whichever asks.
    moved: Step,
    /// Where it was when what it may hold was last in doubt, and the frame that put that in doubt.
    asked: Isometry3d,
    strayed: Option<u32>,
    /// Spent: drawn nowhere. It keeps the pose it was last drawn at, and `last` the one before.
    gone: bool,
}

/// A construction that shows a break, chunk by chunk, wherever each is drawn.
pub(super) struct Site {
    pub(super) kind: Arc<ConstructionKind>,
    chunks: Vec<Drawn>,
    /// Per chunk, what a loose body meets of it.
    pub(super) shapes: Vec<Shape>,
    /// Per chunk, a world sphere about its hull.
    pub(super) spheres: Vec<(Vec3, f32)>,
    pub(super) bounds: Bounds,
    moved: u32,
}

impl Site {
    /// `kind` standing whole at `frame`.
    pub(super) fn new(kind: Arc<ConstructionKind>, frame: Isometry3d, step: Step) -> Self {
        let still = Drawn {
            frame,
            last: frame,
            by: None,
            moved: step,
            asked: frame,
            strayed: None,
            gone: false,
        };
        let spheres = (kind.layout.blocks.iter())
            .map(|block| sphere(block, frame))
            .collect();
        Self {
            chunks: vec![still; kind.layout.blocks.len()],
            shapes: kind.layout.blocks.iter().map(Shape::of).collect(),
            spheres,
            bounds: Bounds::default(),
            moved: step.now,
            kind,
        }
    }

    /// Chunk `c` is drawn `by` that piece with its construction frame at `frame`. A change of
    /// drawer is no motion: a late joiner first sees a fallen chunk standing.
    pub(super) fn lay(&mut self, c: usize, by: Option<Entity>, frame: Isometry3d, step: Step) {
        let chunk = &mut self.chunks[c];
        if chunk.frame == frame && chunk.by == by && !chunk.gone {
            return;
        }
        let (middle, reach) = own_sphere(&self.kind.layout.blocks[c]);
        let strays = held::strays((chunk.asked, frame), middle, reach);
        *chunk = Drawn {
            frame,
            last: if chunk.by == by { chunk.frame } else { frame },
            by,
            moved: step,
            asked: if strays { frame } else { chunk.asked },
            strayed: if strays {
                Some(step.now)
            } else {
                chunk.strayed
            },
            gone: false,
        };
        self.spheres[c] = (frame * middle, reach);
        self.moved = step.now;
    }

    /// Chunk `c` is spent.
    pub(super) fn spend(&mut self, c: usize, now: u32) {
        let chunk = &mut self.chunks[c];
        if !chunk.gone {
            if !(now.wrapping_sub(1)..=now).contains(&chunk.moved.now) {
                chunk.last = chunk.frame; // It had come to rest.
            }
            (chunk.gone, chunk.moved.now, self.moved) = (true, now, now);
            chunk.strayed = Some(now);
        }
    }

    /// How chunk `c`, spent in this frame, was moving when it was last drawn: its velocity at world
    /// point `at`, m/s, and its turning, rad/s.
    pub(super) fn left(&self, c: usize, at: Vec3) -> (Vec3, Vec3) {
        let chunk = &self.chunks[c];
        let before = chunk.last * Vec3::from(chunk.frame.inverse_transform_point(at));
        let velocity = chunk.moved.velocity(before, at);
        if velocity == Vec3::ZERO {
            return default();
        }
        let by = chunk.frame.rotation * chunk.last.rotation.inverse();
        let by = if by.w < 0.0 { -by } else { by };
        (velocity, by.to_scaled_axis() / chunk.moved.dt)
    }

    pub(super) fn gone(&self, c: usize) -> bool {
        self.chunks[c].gone
    }

    pub(super) fn moved(&self, now: u32) -> bool {
        self.moved == now
    }

    /// The chunks drawn elsewhere, or spent, this frame.
    pub(super) fn stirred(&self, now: u32) -> impl Iterator<Item = usize> {
        let chunks = if self.moved(now) {
            self.chunks.len()
        } else {
            0
        };
        (0..chunks).filter(move |&c| self.chunk_moved(c, now))
    }

    /// The chunks that may touch `bounds`.
    pub(super) fn near(&self, bounds: &Bounds) -> impl Iterator<Item = usize> {
        let within = if self.bounds.meets(bounds) {
            self.spheres.len()
        } else {
            0
        };
        (self.spheres[..within].iter().enumerate())
            .filter(move |&(_, &(centre, radius))| bounds.distance(centre) <= radius)
            .map(|(c, _)| c)
    }

    fn chunk_moved(&self, c: usize, now: u32) -> bool {
        self.chunks[c].moved.now == now
    }

    /// Whether chunk `c` has gone so far in this frame, or is spent, that what it may hold is in doubt
    /// ([`held::strays`]).
    pub(super) fn strays(&self, c: usize, now: u32) -> bool {
        self.chunks[c].strayed == Some(now)
    }

    /// The world sphere about chunk `c` as it was drawn a frame before `now` and as it is.
    pub(super) fn swept(&self, c: usize, now: u32) -> (Vec3, f32) {
        let (last, frame) = self.frames(c, now);
        let (middle, reach) = own_sphere(&self.kind.layout.blocks[c]);
        let (from, to) = (last * middle, frame * middle);
        (from.midpoint(to), reach + from.distance(to) / 2.0)
    }

    /// How far outside chunk `c` world point `at` was at the least, as that was drawn a frame before `now` and as it
    /// is, m.
    pub(super) fn passed(&self, c: usize, at: Vec3, now: u32) -> f32 {
        let (last, frame) = self.frames(c, now);
        let block = &self.kind.layout.blocks[c];
        outside(block, last, at).0.min(outside(block, frame, at).0)
    }

    pub(super) fn frame(&self, c: usize) -> Isometry3d {
        self.chunks[c].frame
    }

    /// Where chunk `c` was drawn a frame before `now`, and where it is.
    pub(super) fn frames(&self, c: usize, now: u32) -> (Isometry3d, Isometry3d) {
        let chunk = &self.chunks[c];
        let last = if chunk.moved.now == now {
            chunk.last
        } else {
            chunk.frame
        };
        (last, chunk.frame)
    }

    /// The face of chunk `c` that world point `at` lies nearest: how far outside it, m, negative
    /// within the hull, and its outward unit normal.
    pub(super) fn nearest(&self, c: usize, at: Vec3) -> (f32, Vec3) {
        outside(&self.kind.layout.blocks[c], self.chunks[c].frame, at)
    }

    /// What share of the way from the first world point to the second it is before chunk `c` is entered by
    /// `deep` m; `None` where it is not, or was from the start.
    pub(super) fn enters(&self, c: usize, (from, to): (Vec3, Vec3), deep: f32) -> Option<f32> {
        let frame = self.chunks[c].frame;
        let [from, to] = [from, to].map(|at| Vec3::from(frame.inverse_transform_point(at)));
        let (mut enters, mut leaves) = (0.0_f32, 1.0_f32);
        for &(normal, offset) in &self.kind.layout.blocks[c].planes {
            let [before, after] = [from, to].map(|at| normal.dot(at) - offset + deep);
            if before > 0.0 && after > 0.0 {
                return None;
            }
            if before > 0.0 {
                enters = enters.max(before / (before - after));
            } else if after > 0.0 {
                leaves = leaves.min(before / (before - after));
            }
        }
        (0.0 < enters && enters < leaves).then_some(enters)
    }

    /// Where chunk `c` lies over what is under it, along its longest way in plan.
    pub(super) fn footprint(&self, c: usize) -> Bar {
        let frame = self.frame(c);
        let points: Vec<Vec3> = (self.kind.layout.blocks[c].points.iter())
            .map(|&point| frame * point)
            .collect();
        let pairs = points
            .iter()
            .flat_map(|&a| points.iter().map(move |&b| (a, b)));
        let (a, b) = pairs
            .max_by(|(a, b), (c, d)| {
                let long = |a: &Vec3, b: &Vec3| a.xz().distance_squared(b.xz());
                long(a, b).total_cmp(&long(c, d))
            })
            .expect("a hull has corners");
        let (middle, along) = (a.midpoint(b), (b - a).xz().normalize_or(Vec2::X));
        let across = (points.iter())
            .map(|&point| (point - middle).xz().perp_dot(along).abs())
            .fold(0.0, f32::max);
        Bar {
            middle,
            along,
            half: Vec2::new(across, (b - a).xz().length() / 2.0),
        }
    }

    /// Chunk `c`'s drawn velocity at world point `at`, m/s.
    pub(super) fn velocity(&self, c: usize, at: Vec3, step: Step) -> Vec3 {
        let chunk = &self.chunks[c];
        if chunk.moved.now == step.now && !chunk.gone {
            let before = chunk.last * Vec3::from(chunk.frame.inverse_transform_point(at));
            step.velocity(before, at)
        } else {
            Vec3::ZERO
        }
    }

    /// Refit the box about the drawn chunks.
    pub(super) fn enclose(&mut self) {
        self.bounds = Bounds::default();
        for (&(centre, radius), chunk) in self.spheres.iter().zip(&self.chunks) {
            if !chunk.gone {
                self.bounds.grow(centre, radius);
            }
        }
    }
}

/// The sphere about `block`'s box, in its own frame.
fn own_sphere(block: &Block) -> (Vec3, f32) {
    let middle = (block.min + block.max) / 2.0;
    (middle, (block.max - block.min).length() / 2.0)
}

/// That in the world, where `block` is drawn at `frame`.
fn sphere(block: &Block, frame: Isometry3d) -> (Vec3, f32) {
    let (middle, reach) = own_sphere(block);
    (frame * middle, reach)
}

/// The face of `block`, drawn at `frame`, that world point `at` lies nearest: how far outside it, m, and its outward
/// unit normal.
fn outside(block: &Block, frame: Isometry3d, at: Vec3) -> (f32, Vec3) {
    let at = Vec3::from(frame.inverse_transform_point(at));
    let (gap, normal) = (block.planes.iter())
        .map(|&(normal, offset)| (normal.dot(at) - offset, normal))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .expect("a hull has faces");
    (gap, frame.rotation * normal)
}

/// One running frame: its number and its length, s, over zero.
#[derive(Clone, Copy)]
pub(super) struct Step {
    pub(super) now: u32,
    pub(super) dt: f32,
}

impl Step {
    /// The velocity of a point drawn at `before`, then at `at`, m/s; a jump ([`JUMP_M_S`]) is none.
    pub(super) fn velocity(self, before: Vec3, at: Vec3) -> Vec3 {
        let velocity = (at - before) / self.dt;
        if velocity.length() > JUMP_M_S {
            Vec3::ZERO
        } else {
            velocity
        }
    }
}

/// The unit normal at plan point `at` of the surface whose `height` that is, as far apart as [`SLOPE_M`].
pub(super) fn slope(height: impl Fn(Vec2) -> f32, at: Vec2) -> Vec3 {
    let rise = |step: Vec2| height(at + step) - height(at - step);
    let (x, z) = (rise(Vec2::X * SLOPE_M), rise(Vec2::Y * SLOPE_M));
    Vec3::new(-x, 2.0 * SLOPE_M, -z).normalize()
}

/// Whether friction holds a crumb on a face of unit `normal`.
pub(super) fn holds(normal: Vec3, friction: f32) -> bool {
    normal.xz().length() <= friction * normal.y
}

/// A crumb on a support moving at `under` is struck along unit `normal` by an edge moving at
/// `edge`: its velocity after, or `None` where the edge does not close on it.
pub(super) fn strike(edge: Vec3, under: Vec3, normal: Vec3, matter: &Matter) -> Option<Vec3> {
    let closing = (edge - under).dot(normal);
    (closing > STILL_M_S).then(|| under + normal * closing * (1.0 + matter.shed.restitution))
}

/// How a crumb `thick` high, `aside` of the middle line of the sole that bears on it, travels over
/// its support of unit normal `face`, the sole moving at `sole` over that support: rolled, at half
/// the slip; and squeezed out as matter between two closing plates is, by the share of its height
/// they close times how far aside it lies. m/s.
pub(super) fn press(sole: Vec3, face: Vec3, aside: Vec3, thick: f32, dt: f32) -> (Vec3, Vec3) {
    let rolled = sole.reject_from_normalized(face) / 2.0;
    let closed = (-sole.dot(face) * dt / thick).clamp(0.0, 1.0);
    (rolled, aside * closed / dt)
}

/// How a crumb meets a shoe.
#[derive(Clone, Copy)]
pub(super) enum Touch {
    /// It lies between the sole and its support, this far aside of the sole's middle line, and its top
    /// stands through the sole by so much, m.
    Under(Vec3, f32),
    /// The sole's side edge meets it along this unit normal.
    Edge(Vec3),
}

/// One bearing shoe as drawn.
pub(super) struct Shoe {
    /// Its sole's middle, and its turn: across the belt, from the sole toward the wheels, and along.
    pub(super) sole: Isometry3d,
    /// That a frame ago.
    pub(super) last: Isometry3d,
    pub(super) velocity: Vec3,
}

/// What every shoe of a belt shares.
#[derive(Clone, Copy, Default)]
pub(super) struct Tread {
    pub(super) half_width: f32,
    pub(super) half_pitch: f32,
    pub(super) thickness: f32,
    /// How far from a sole's centre a crumb it meets can lie, m.
    pub(super) reach: f32,
}

impl Tread {
    /// How a crumb of half sides `half` at `at` meets `shoe`, `None` clear of it. One under a
    /// side edge is met at its shoulder, half way between the sole's normal and the edge's.
    pub(super) fn touch(&self, shoe: &Shoe, at: Vec3, half: Vec3) -> Option<Touch> {
        let Vec3 {
            x: side,
            y: up,
            z: along,
        } = shoe.sole.inverse_transform_point(at).into();
        if along.abs() > self.half_pitch
            || side.abs() > self.half_width + half.x
            || up + half.y < 0.0
            || up - half.y > self.thickness
        {
            return None;
        }
        Some(if side.abs() > self.half_width - half.x {
            Touch::Edge(shoe.sole.rotation * Vec3::new(side.signum(), -1.0, 0.0).normalize())
        } else {
            Touch::Under(shoe.sole.rotation * Vec3::X * side, up + half.y)
        })
    }
}

#[cfg(test)]
mod tests {
    use bevy::math::DVec3;

    use super::*;
    use crate::construction::tests::shipped_house;

    /// A SOLE THAT COMES DOWN ON A CRUMB SQUEEZES IT OUT, and one that lifts leaves it. A tank that
    /// rolls straight on has soles that stand still on what they bear on, so without this a crossing
    /// moves nothing; with either sign wrong it gathers rubble under the belt.
    #[test]
    fn a_closing_sole_squeezes_a_crumb_out_and_a_lifting_one_leaves_it() {
        // Fixture: a shoe over the origin, a brick under it aside of its middle, frames at 60 Hz.
        let tread = Tread {
            half_width: 0.36,
            half_pitch: 0.065,
            thickness: 0.1,
            ..default()
        };
        let sole = Isometry3d::from_translation(Vec3::Y * 0.05);
        let shoe = Shoe {
            sole,
            last: sole,
            velocity: Vec3::ZERO,
        };
        let (at, half) = (Vec3::new(0.2, 0.03, 0.0), Vec3::new(0.12, 0.03, 0.06));
        let Some(Touch::Under(aside, _)) = tread.touch(&shoe, at, half) else {
            panic!("the brick lies under the sole");
        };
        let squeezed = |sole: Vec3| press(sole, Vec3::Y, aside, 2.0 * half.y, 1.0 / 60.0).1;
        assert!(squeezed(Vec3::NEG_Y).x > 0.0);
        assert_eq!(squeezed(Vec3::Y).length(), 0.0);
    }

    /// WHAT A SPENT CHUNK LEAVES WITH IS HOW FAST IT WAS SEEN TO GO, HOWEVER UNEVEN THE FRAMES: its bricks would
    /// else shoot out of it after a long one. Mutant: its last way over the length of the frame it is spent
    /// in.
    #[test]
    fn a_spent_chunk_leaves_as_fast_as_it_went() {
        let goes = Vec3::new(3.0, -1.0, 0.0);
        // Fixture: a frame of 50 ms in which it goes, and one of 17 ms in which it is spent.
        let [stood, went] = [(0, 0.017), (1, 0.05)].map(|(now, dt)| Step { now, dt });
        let mut site = Site::new(shipped_house(), Isometry3d::IDENTITY, stood);
        let frame = Isometry3d::from_translation(goes * went.dt);
        site.lay(0, None, frame, went);
        site.spend(0, went.now + 1);
        let (velocity, spin) = site.left(0, Vec3::Y);
        assert!(velocity.distance(goes) < 1e-3, "{velocity} m/s");
        assert_eq!(spin, Vec3::ZERO);
    }

    /// A WAY INTO A CHUNK ENDS WHERE IT GOES IN, from every side, and one that passes it does not: a bit would
    /// else fall through a floor, or hang beside a wall. Mutants: how deep it may stand left out; where the
    /// way leaves it read for where it enters.
    #[test]
    fn a_way_into_a_chunk_ends_where_it_enters() {
        let kind = shipped_house();
        let step = Step { now: 0, dt: 0.017 };
        let at = Isometry3d::new(Vec3::new(4.0, 1.0, -2.0), Quat::from_rotation_z(0.4));
        let site = Site::new(kind.clone(), at, step);
        let deep = 0.004;
        for (c, block) in kind.layout.blocks.iter().enumerate() {
            let middle = at * block.matter(DVec3::ZERO).centroid().as_vec3();
            for (normal, on) in block.faces() {
                let normal = at.rotation * normal;
                let face = at * (on.iter().sum::<Vec3>() / on.len() as f32);
                let from = face + normal;
                let share = (site.enters(c, (from, middle), deep)).expect("it goes in");
                let (gap, _) = site.nearest(c, from.lerp(middle, share));
                assert!((gap + deep).abs() < 1e-3, "chunk {c}: {gap} m off");
                assert_eq!(site.enters(c, (from, face + normal * 0.01), deep), None);
                let out = normal.any_orthonormal_vector() * 50.0;
                assert_eq!(site.enters(c, (from + out, middle + out), deep), None);
                assert_eq!(site.enters(c, (middle, from), deep), None, "out of it");
            }
        }
    }
}
