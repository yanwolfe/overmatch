//! The motion law of small rubble, over what is drawn: the chunks at their drawn poses and the
//! terrain. The same terms for every material, every tank and every construction:
//!
//! - **gravity**, on a crumb in the air;
//! - **landing** ([`land`]): the normal speed is lost but for the material's restitution, and
//!   Coulomb friction takes the tangential speed. One law gives flight, bounce, slide and rest: a
//!   face steeper than friction holds is slid down, any other is come to rest on;
//! - **riding**: a crumb at rest is fixed to a point of its chunk, moves with that chunk's drawn
//!   pose, and leaves once the face it lies on tilts past what friction holds;
//! - **a blow** ([`strike`]): a moving shoe's edge is far heavier than a crumb, which leaves along
//!   the contact's normal at the shoe's speed and restitution's share more;
//! - **a press** ([`press`]): between a bearing sole and what it lies on, a crumb rolls, so it
//!   travels at the mean of the two, and a sole that closes on it squeezes it out sideways;
//! - **a shove**: a chunk that moves onto a crumb at rest drives it out of the face it lies nearest,
//!   as an edge does; one that comes down on it buries it;
//! - **tipping**: in the air a crumb turns to lie flat, at the rate of a look (`tips_rad_s`).
//!
//! Crumbs do not meet each other, and no shoe splits one: a half brick takes 57 kN (DERIVED: a tenth
//! of its compressive strength over its length squared), several times what a station bears.

use std::sync::Arc;

use bevy::prelude::*;

use super::bodies::Shape;
use super::matter::Matter;
use crate::construction::ConstructionKind;
use crate::construction::fracture::Block;
use crate::fill::ShownGround;
use crate::track::derive::G;

/// Resolution: a speed under this is rest, m/s: a bounce of it rises under 5 mm (DERIVED, `v²/2g`),
/// and frame-to-frame differences of drawn poses hold less.
pub(super) const STILL_M_S: f32 = 0.3;
/// Resolution: a point drawn faster than this has jumped, m/s: a correction, not motion. DERIVED twice
/// a belt at 70 km/h, or a fall of 80 m.
const JUMP_M_S: f32 = 40.0;
/// Resolution: how far a crumb is set off the face it met, m, so that the next sweep starts
/// outside the hull at `f32` map coordinates.
pub(super) const CLEAR_M: f32 = 0.002;
/// Resolution: how far apart the terrain is read for its slope, m: about a crumb's length.
const SLOPE_M: f32 = 0.1;
/// Resolution: how far over and under a pressed crumb its support is looked for, m: about half a
/// brick.
pub(super) const LIFT_M: f32 = 0.12;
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

/// One law chunk as drawn: its construction frame's pose now and at the last running frame.
#[derive(Clone, Copy)]
struct Drawn {
    frame: Isometry3d,
    last: Isometry3d,
    /// The fallen piece that draws it; `None` while the construction does.
    by: Option<Entity>,
    moved: u32,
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
    pub(super) fn new(kind: Arc<ConstructionKind>, frame: Isometry3d, now: u32) -> Self {
        let still = Drawn {
            frame,
            last: frame,
            by: None,
            moved: now,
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
            moved: now,
            kind,
        }
    }

    /// Chunk `c` is drawn `by` that piece with its construction frame at `frame`. A change of
    /// drawer is no motion: a late joiner first sees a fallen chunk standing.
    pub(super) fn lay(&mut self, c: usize, by: Option<Entity>, frame: Isometry3d, now: u32) {
        let chunk = &mut self.chunks[c];
        if chunk.frame == frame && chunk.by == by && !chunk.gone {
            return;
        }
        *chunk = Drawn {
            frame,
            last: if chunk.by == by { chunk.frame } else { frame },
            by,
            moved: now,
            gone: false,
        };
        self.spheres[c] = sphere(&self.kind.layout.blocks[c], frame);
        self.moved = now;
    }

    /// Chunk `c` is spent.
    pub(super) fn spend(&mut self, c: usize, now: u32) {
        let chunk = &mut self.chunks[c];
        if !chunk.gone {
            if !(now.wrapping_sub(1)..=now).contains(&chunk.moved) {
                chunk.last = chunk.frame; // It had come to rest.
            }
            (chunk.gone, chunk.moved, self.moved) = (true, now, now);
        }
    }

    /// How chunk `c`, spent in this frame, was moving when it was last drawn: its velocity at world
    /// point `at`, m/s, and its turning, rad/s.
    pub(super) fn left(&self, c: usize, at: Vec3, step: Step) -> (Vec3, Vec3) {
        let chunk = &self.chunks[c];
        let before = chunk.last * Vec3::from(chunk.frame.inverse_transform_point(at));
        let velocity = step.velocity(before, at);
        if velocity == Vec3::ZERO {
            return default();
        }
        let by = chunk.frame.rotation * chunk.last.rotation.inverse();
        let by = if by.w < 0.0 { -by } else { by };
        (velocity, by.to_scaled_axis() / step.dt)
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

    pub(super) fn chunk_moved(&self, c: usize, now: u32) -> bool {
        self.chunks[c].moved == now
    }

    pub(super) fn frame(&self, c: usize) -> Isometry3d {
        self.chunks[c].frame
    }

    /// Where chunk `c` was drawn a frame before `now`, and where it is.
    pub(super) fn frames(&self, c: usize, now: u32) -> (Isometry3d, Isometry3d) {
        let chunk = &self.chunks[c];
        let last = if chunk.moved == now {
            chunk.last
        } else {
            chunk.frame
        };
        (last, chunk.frame)
    }

    /// The face of chunk `c` that world point `at` lies nearest: how far outside it, m, negative
    /// within the hull, and its outward unit normal.
    pub(super) fn nearest(&self, c: usize, at: Vec3) -> (f32, Vec3) {
        let frame = self.chunks[c].frame;
        let at = Vec3::from(frame.inverse_transform_point(at));
        let (gap, normal) = (self.kind.layout.blocks[c].planes.iter())
            .map(|&(normal, offset)| (normal.dot(at) - offset, normal))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .expect("a hull has faces");
        (gap, frame.rotation * normal)
    }

    /// Chunk `c`'s drawn velocity at world point `at`, m/s.
    pub(super) fn velocity(&self, c: usize, at: Vec3, step: Step) -> Vec3 {
        let chunk = &self.chunks[c];
        if chunk.moved == step.now && !chunk.gone {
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

/// The world sphere about `block`'s box, drawn at `frame`.
fn sphere(block: &Block, frame: Isometry3d) -> (Vec3, f32) {
    let middle = (block.min + block.max) / 2.0;
    (frame * middle, (block.max - block.min).length() / 2.0)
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

/// Where a sweep met a face.
#[derive(Clone, Copy, Debug)]
pub(super) struct Hit {
    /// The share of the sweep done.
    pub(super) share: f32,
    /// The crumb's centre there, clear of the face.
    pub(super) at: Vec3,
    /// The face's outward unit normal.
    pub(super) normal: Vec3,
    /// The site and chunk met; `None` is the terrain.
    pub(super) on: Option<(usize, usize)>,
}

/// The first face a crumb reaching `half` above its centre meets going from `from` to `to`: at once
/// one it starts within `half` of and goes into, so that a unit of a crushed chunk lands on what that
/// chunk lay on. A hull it starts deeper in is not met: it falls out of one that flew over it.
pub(super) fn sweep(
    sites: &[Site],
    ground: ShownGround,
    (from, to): (Vec3, Vec3),
    half: f32,
) -> Option<Hit> {
    let length = from.distance(to);
    let dir = (to - from).normalize_or_zero();
    let (middle, reach) = ((from + to) / 2.0, length / 2.0 + half);
    let mut first = length;
    let mut hit = None;
    for (s, site) in sites.iter().enumerate() {
        if site.bounds.distance(middle) > reach {
            continue;
        }
        for (c, &(centre, radius)) in site.spheres.iter().enumerate() {
            let within = radius + reach;
            if centre.distance_squared(middle) > within * within || site.chunks[c].gone {
                continue;
            }
            let frame = site.chunks[c].frame;
            let start = Vec3::from(frame.inverse_transform_point(from));
            let block = &site.kind.layout.blocks[c];
            let Some((near, _, face)) = block.cut(start, frame.rotation.inverse() * dir, half)
            else {
                continue;
            };
            // `Block::cut` enters at 0 a shape it starts inside.
            let (normal, sunk) = if near > 0.0 {
                (frame.rotation * face, 0.0)
            } else {
                let (gap, normal) = site.nearest(c, from);
                if gap <= -half || dir.dot(normal) >= 0.0 {
                    continue;
                }
                (normal, half - gap)
            };
            if near <= first {
                first = near;
                hit = Some(Hit {
                    share: near / length,
                    at: from + dir * near + normal * (sunk + CLEAR_M),
                    normal,
                    on: Some((s, c)),
                });
            }
        }
    }
    let over = |p: Vec3| p.y - half - ground.height_at(p.xz());
    let (above, below) = (over(from), over(to));
    if below < 0.0 {
        let share = (above / (above - below)).clamp(0.0, 1.0);
        if hit.is_none() || share * length < first {
            let p = from.lerp(to, share);
            hit = Some(Hit {
                share,
                at: p.with_y(ground.height_at(p.xz()) + half + CLEAR_M),
                normal: slope(ground, p.xz()),
                on: None,
            });
        }
    }
    hit
}

/// The unit normal of the ground at plan point `at`, as far apart as [`SLOPE_M`].
pub(super) fn slope(ground: ShownGround, at: Vec2) -> Vec3 {
    let rise = |step: Vec2| ground.height_at(at + step) - ground.height_at(at - step);
    let (x, z) = (rise(Vec2::X * SLOPE_M), rise(Vec2::Y * SLOPE_M));
    Vec3::new(-x, 2.0 * SLOPE_M, -z).normalize()
}

/// Whether friction holds a crumb on a face of unit `normal`.
pub(super) fn holds(normal: Vec3, friction: f32) -> bool {
    normal.xz().length() <= friction * normal.y
}

/// A crumb's velocity after gravity's pull over `dt`.
pub(super) fn pull(velocity: Vec3, dt: f32) -> Vec3 {
    velocity - Vec3::Y * G * dt
}

/// A crumb at `velocity` lands on a face of unit `normal` moving at `under`: its velocity after,
/// or `None` where it comes to rest on the face.
pub(super) fn land(velocity: Vec3, under: Vec3, normal: Vec3, matter: &Matter) -> Option<Vec3> {
    let closing = velocity - under;
    let into = (-closing.dot(normal)).max(0.0);
    let bounce = matter.shed.restitution * into;
    let bounce = if bounce > STILL_M_S { bounce } else { 0.0 };
    let along = closing - normal * closing.dot(normal);
    // Coulomb: the tangential impulse is at most friction times the normal one.
    let grip = matter.friction * (into + bounce);
    let speed = along.length();
    if speed <= grip && bounce == 0.0 {
        return None;
    }
    let kept = along * (1.0 - grip / speed.max(grip).max(f32::MIN_POSITIVE));
    Some(under + kept + normal * bounce)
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
    /// It lies between the sole and its support, this far aside of the sole's middle line.
    Under(Vec3),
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
            Touch::Under(shoe.sole.rotation * Vec3::X * side)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brick() -> &'static Matter {
        super::super::matter::matter("Brick").expect("the shipped brick sheds rubble")
    }

    /// Whether a crumb let go at rest on a face tilted `degrees` stays, under gravity and landings.
    fn stays(degrees: f32) -> bool {
        // Fixture frame, s; any frame gives the same verdict.
        let dt = 1.0 / 120.0;
        let normal = Quat::from_rotation_z(degrees.to_radians()) * Vec3::Y;
        land(pull(Vec3::ZERO, dt), Vec3::ZERO, normal, brick()).is_none()
    }

    /// REST AND RIDING AGREE ON ONE ANGLE, friction's: a crumb comes to rest exactly on the faces it
    /// may ride. Were [`land`] to grip harder than [`holds`], a crumb would settle on a steep face
    /// and drop off at that chunk's first tremble; were it to grip less, a crumb could never settle
    /// on a face it is allowed to ride and would be stepped for ever.
    #[test]
    fn a_crumb_rests_on_the_faces_it_may_ride_and_no_others() {
        let limit = brick().friction.atan().to_degrees();
        for (degrees, expected) in [(0.0, true), (limit - 1.0, true), (limit + 1.0, false)] {
            let normal = Quat::from_rotation_z(degrees.to_radians()) * Vec3::Y;
            assert_eq!(stays(degrees), expected, "landing at {degrees} degrees");
            assert_eq!(
                holds(normal, brick().friction),
                expected,
                "riding at {degrees} degrees"
            );
        }
        // Past the vertical there is no face to lie on.
        assert!(!holds(Vec3::NEG_Y, brick().friction));
    }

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
        let Some(Touch::Under(aside)) = tread.touch(&shoe, at, half) else {
            panic!("the brick lies under the sole");
        };
        let squeezed = |sole: Vec3| press(sole, Vec3::Y, aside, 2.0 * half.y, 1.0 / 60.0).1;
        assert!(squeezed(Vec3::NEG_Y).x > 0.0);
        assert_eq!(squeezed(Vec3::Y).length(), 0.0);
    }

    /// A SWEEP MEETS A HULL FROM OUTSIDE, HOWEVER NEAR ITS FACE IT STARTS. A crushed chunk's units
    /// start all over the volume it held, down to the face it lay on: not met there, they would fall
    /// through what bore it. A chunk that flew over a crumb between two frames holds it deep inside:
    /// met from there, it would hang in it for good.
    #[test]
    fn a_sweep_meets_a_hull_from_outside_however_near_it_starts() {
        let kind = crate::construction::tests::shipped_house();
        // The chunk whose face looks up most, alone.
        let (c, normal, corners) = (kind.layout.blocks.iter().enumerate())
            .flat_map(|(c, block)| block.faces().into_iter().map(move |(n, on)| (c, n, on)))
            .max_by(|a, b| a.1.y.total_cmp(&b.1.y))
            .expect("the house has chunks");
        let top = corners.iter().sum::<Vec3>() / corners.len() as f32;
        let mut sites = [Site::new(kind.clone(), Isometry3d::IDENTITY, 0)];
        for other in (0..kind.layout.blocks.len()).filter(|&other| other != c) {
            sites[0].spend(other, 0);
        }
        sites[0].enclose();
        // Fixture: flat ground far under the house.
        let ground = crate::terrain_grid::HeightGrid::new(
            vec![-50.0; 4].into(),
            2,
            crate::terrain_grid::FIXTURE_EXTENT,
        );
        let bare = crate::fill::ShownFill::default();
        let ground = ShownGround {
            terrain: &ground,
            rubble: &bare.0,
        };
        // Fixture: a crumb that reaches 3 mm, thinner than any chunk, falls a metre.
        let half = 0.003;
        let met = |over: f32| {
            let from = top + normal * over;
            sweep(&sites, ground, (from, from - Vec3::Y), half)
        };
        for over in [0.5, half / 2.0] {
            let hit = met(over).expect("the face lies under it");
            assert_eq!(hit.on, Some((0, c)), "from {over} m over it");
            let (gap, _) = sites[0].nearest(c, hit.at);
            assert!(gap > half, "set {gap} m off it");
        }
        assert!(met(-3.0 * half).is_none(), "from deep inside");
    }
}
