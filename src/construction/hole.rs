//! The hole an opening leaves in a wall, about the game's environment destruction (game state only).
//!
//! The opening law ([`super::fracture::opening`]) says how wide a push opens a wall on the face it
//! came to and on its back. That is one solid through the wall ([`Cut`]): a bore as wide as the
//! front, widening to the back over its last stretch ([`opening::flare`]). Every chunk it takes
//! matter from keeps it as a [`Hole`], the record's entry, and every reader asks the [`Solid`] that
//! entry stands for: the pool what it took ([`Solid::takes`]), a round, a fragment, a blast's ray
//! and the sight what is left on their line ([`left`]), the view what to draw.
//!
//! No reader's answer leaves the peer that asked, so peers need not agree on one to the last bit.
//!
//! ACCEPTED: a chunk's collider stays whole until the chunk goes, so a hull can touch the unseen
//! middle of a breach; no convex hull holds one.

use std::f32::consts::PI;

use bevy::ecs::system::SystemParam;
use bevy::math::{DVec2, DVec3};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use smallvec::SmallVec;

use super::breakage::{Breakage, ChunkCollider};
use super::fracture::{Block, opening, plane_axes};

/// Resolution: how far an opening square to its wall goes on past the faces it opens, m: over the
/// millimetre its ends are kept to and the facets of a bake.
pub(crate) const PAST_M: f64 = 5e-3;

/// Resolution: the least stretch of a line, m, that a hole takes or leaves: a hole is kept to the
/// millimetre, so a thinner one is rounding.
const LEAST_M: f64 = 1e-3;

/// Resolution: how many lines read what a hole takes of a chunk, in its bore and about it. DERIVED, on
/// openings 1 to 57 cm in radius in walls cut anywhere: to a fiftieth of its volume at worst.
const IN_BORE: usize = 192;
const ABOUT_BORE: usize = 256;

/// One hole in one chunk, as the record carries it: in millimetres about the baked chunk's centroid
/// ([`super::schema::Chunk::centroid`]) in the construction frame. A coordinate saturates at the
/// `i16` range, ±32.767 m. Its way is kept apart from its depth: between two ends kept to the
/// millimetre a pit a centimetre deep would tilt by degrees.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Hole {
    /// Where its axis begins, on the face the push came to.
    pub(crate) from: [i16; 3],
    /// The axis's way into the wall: a unit vector in parts of `i16::MAX`.
    pub(crate) way: [i16; 3],
    /// How far it runs from there, to the back that let go or to where a blind bore ends.
    pub(crate) long: u16,
    /// Its radius at `from`.
    pub(crate) front: u16,
    /// Its radius at its end; 0 for a blind bore, which the wall closes there.
    pub(crate) back: u16,
    /// The mean speed of what left by the back, whole m/s.
    pub(crate) speed: u16,
    /// Whether a burst cut it, whose opening stands square to its wall; else a round, along its way.
    pub(crate) burst: bool,
}

/// An opening in the construction frame, before any chunk keeps it: a [`Hole`]'s facts in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cut {
    pub(crate) from: Vec3,
    pub(crate) to: Vec3,
    pub(crate) front: f32,
    pub(crate) back: f32,
    pub(crate) speed: f32,
    pub(crate) burst: bool,
}

impl Cut {
    /// It as the chunk of baked centroid `centroid` keeps it; `None` where it rounds to nothing, which
    /// no centroid decides.
    pub(crate) fn hole(&self, centroid: Vec3) -> Option<Hole> {
        let parts = |v: Vec3, of: f32| (v * of).round().to_array().map(|x| x as i16);
        let whole = |x: f32| x.round() as u16;
        let along = self.to - self.from;
        let hole = Hole {
            from: parts(self.from - centroid, 1000.0),
            way: parts(along.normalize_or_zero(), f32::from(i16::MAX)),
            long: whole(along.length() * 1000.0),
            front: whole(self.front * 1000.0),
            back: whole(self.back * 1000.0),
            speed: whole(self.speed),
            burst: self.burst,
        };
        hole.opens().then_some(hole)
    }

    pub(crate) fn solid(&self) -> Solid {
        let along = (self.to - self.from).as_dvec3();
        Solid::new(
            self.from.as_dvec3(),
            along.normalize(),
            along.length(),
            (f64::from(self.front), f64::from(self.back)),
            self.burst,
        )
    }
}

impl Hole {
    /// Whether it opens anything: it has a way, a length and a front, and is no wider there than at its
    /// back.
    pub(crate) fn opens(&self) -> bool {
        self.way != [0; 3]
            && self.long > 0
            && self.front > 0
            && (self.back == 0 || self.back >= self.front)
    }

    /// Whether `self` and `other`, held by chunks of baked centroids `centroid` and `others`, are one opening.
    pub(crate) fn same(&self, centroid: Vec3, other: &Self, others: Vec3) -> bool {
        /// Resolution: two places kept to the millimetre about two centroids lie no farther apart, m.
        const ROUNDED_M: f32 = 2e-3;
        let at =
            |hole: &Self, centroid: Vec3| centroid + Vec3::from(hole.from.map(f32::from)) / 1e3;
        let alike = Self {
            from: self.from,
            ..*other
        } == *self;
        alike && at(self, centroid).distance(at(other, others)) < ROUNDED_M
    }

    /// From the face the push came to, to its back or its end, m.
    pub(crate) fn long(&self) -> f32 {
        f32::from(self.long) / 1000.0
    }

    /// What it takes of its chunk, in a frame that holds the chunk's baked centroid at `centroid`.
    pub(crate) fn solid(&self, centroid: Vec3) -> Solid {
        let m = |mm: u16| f64::from(mm) / 1000.0;
        Solid::new(
            centroid.as_dvec3() + DVec3::from(self.from.map(f64::from)) / 1000.0,
            DVec3::from(self.way.map(f64::from)).normalize(),
            m(self.long),
            (m(self.front), m(self.back)),
            self.burst,
        )
    }

    /// What was crushed of `block`, whose chunk's baked centroid is `centroid`: the middle of it, and how
    /// much, m³. `None` where a burst threw it out whole.
    pub(crate) fn crushed(&self, centroid: Vec3, block: &Block) -> Option<(Vec3, f32)> {
        if self.burst && self.back > 0 {
            return None;
        }
        let Solid {
            from, axis, front, ..
        } = self.solid(centroid);
        let (near, far) = block.span(from.as_vec3(), axis.as_vec3())?;
        let far = far.min(self.long());
        (near < far).then(|| {
            let middle = from + axis * f64::from(near.midpoint(far));
            (middle.as_vec3(), PI * (front * front) as f32 * (far - near))
        })
    }
}

/// What an opening takes of a wall: a bore of radius `front` from before the face it opens, and the
/// cone that widens from it to `back` and goes on past the back; a blind one the bore alone, closed
/// where it ends.
///
/// Resolution: a round's goes on past a face by its own radius there, so a face up to 45° off square
/// to the round's way opens whole; farther off it keeps a lip of the face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Solid {
    pub(crate) from: DVec3,
    /// Unit, from the pushed face to the back.
    pub(crate) axis: DVec3,
    /// Along the axis from `from`, m: where it begins, before the face; where it begins to widen;
    /// where it ends.
    pub(crate) opens: f64,
    pub(crate) flares: f64,
    pub(crate) ends: f64,
    pub(crate) front: f64,
    pub(crate) back: f64,
    /// How much its radius grows a metre past `flares`, as far as `back`.
    pub(crate) slope: f64,
    pub(crate) made: Made,
}

/// How a hole was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Made {
    /// A round crushed the bore and threw out what widens from it.
    Bored,
    /// The same without a back: the wall closes it at its end.
    Blind,
    /// A burst threw out all of it.
    Thrown,
}

/// A line's stretch in a convex body, by its parameter, narrowed a boundary at a time: the body's
/// outward normal where the line goes in and where it comes out.
#[derive(Clone, Copy)]
struct Span {
    enters: f64,
    leaves: f64,
    into: DVec3,
    out: DVec3,
}

impl Span {
    const WHOLE: Self = Self {
        enters: f64::NEG_INFINITY,
        leaves: f64::INFINITY,
        into: DVec3::ZERO,
        out: DVec3::ZERO,
    };

    fn enter(&mut self, t: f64, normal: DVec3) {
        if t > self.enters {
            (self.enters, self.into) = (t, normal);
        }
    }

    fn leave(&mut self, t: f64, normal: DVec3) {
        if t < self.leaves {
            (self.leaves, self.out) = (t, normal);
        }
    }

    fn held(self) -> Option<Self> {
        (self.enters < self.leaves).then_some(self)
    }
}

/// A rate under this, of a unit line, reaches no boundary of a hole; dividing by it would overflow
/// (Resolution).
const PARALLEL: f64 = 1e-12;

impl Solid {
    fn new(from: DVec3, axis: DVec3, long: f64, (front, back): (f64, f64), burst: bool) -> Self {
        let past = |radius: f64| if burst { PAST_M } else { radius.max(PAST_M) };
        let made = match (back == 0.0, burst) {
            (true, _) => Made::Blind,
            (false, false) => Made::Bored,
            (false, true) => Made::Thrown,
        };
        let blind = made == Made::Blind;
        let widens = if blind {
            0.0
        } else {
            f64::from(opening::flare(front as f32, back as f32, long as f32))
        };
        Self {
            from,
            axis,
            opens: -past(front),
            flares: long - widens,
            ends: if blind { long } else { long + past(back) },
            front,
            back: if blind { front } else { back },
            slope: if widens > 0.0 {
                (back - front) / widens
            } else {
                0.0
            },
            made,
        }
    }

    /// It carried on past the faces it opens to where the matter of `corners` ends: what is drawn on a
    /// hull can stand off it.
    pub(crate) fn through(self, corners: &[Vec3]) -> Self {
        let (near, far) = (corners.iter())
            .map(|p| (p.as_dvec3() - self.from).dot(self.axis))
            .fold((self.opens, self.ends), |(near, far), s| {
                (near.min(s), far.max(s))
            });
        Self {
            opens: near,
            ends: if self.made == Made::Blind {
                self.ends
            } else {
                far
            },
            ..self
        }
    }

    /// Where the axis of a round `radius` wide can go in it, the round touching none of its sides;
    /// `None` where it does not fit its front. SIMPLIFIED: as for one that goes along it.
    fn passing(self, radius: f64) -> Option<Self> {
        (self.front > radius).then_some(Self {
            front: self.front - radius,
            back: self.back - radius,
            ..self
        })
    }

    /// Its radius `along` the axis from its front, between its ends.
    fn radius(&self, along: f64) -> f64 {
        (self.front + self.slope * (along - self.flares).max(0.0)).min(self.back)
    }

    /// Whether it comes within `beyond` of the hull of `planes`, outward normals with their offsets. It may say
    /// so of one that passes an edge of the hull a little farther off.
    pub(crate) fn near(&self, planes: &[(Vec3, f32)], beyond: f32) -> bool {
        let [start, end] =
            [self.opens, self.ends].map(|along| (self.from + self.axis * along).as_vec3());
        let wide = self.back as f32 + beyond;
        (planes.iter()).all(|&(n, o)| n.dot(start).min(n.dot(end)) - o <= wide)
    }

    /// Whether `p` lies in it.
    pub(crate) fn holds(&self, p: Vec3) -> bool {
        let from = p.as_dvec3() - self.from;
        let along = from.dot(self.axis);
        (self.opens..=self.ends).contains(&along)
            && (from - self.axis * along).length_squared() <= self.radius(along).powi(2)
    }

    /// The line's stretches in its two convex parts, which overlap: the bore run on to its end, and
    /// the cone with what goes on past the back.
    fn spans(&self, origin: DVec3, dir: DVec3) -> [Option<Span>; 2] {
        let wide = self.back > self.front;
        [
            self.part(origin, dir, self.opens, |span| {
                self.round(origin, dir, self.front, 0.0, span)
            }),
            wide.then(|| {
                self.part(origin, dir, self.flares, |span| {
                    self.round(origin, dir, self.front, self.slope, span)
                        .and_then(|span| self.round(origin, dir, self.back, 0.0, span))
                })
            })
            .flatten(),
        ]
    }

    /// The line's stretch between the planes square to the axis at `near` and at its end, narrowed by
    /// `sides`.
    fn part(
        &self,
        origin: DVec3,
        dir: DVec3,
        near: f64,
        sides: impl Fn(Span) -> Option<Span>,
    ) -> Option<Span> {
        let (along, rate) = ((origin - self.from).dot(self.axis), dir.dot(self.axis));
        let mut span = Span::WHOLE;
        if rate.abs() < PARALLEL {
            if !(near..=self.ends).contains(&along) {
                return None;
            }
        } else {
            let (first, last) = ((near - along) / rate, (self.ends - along) / rate);
            if rate > 0.0 {
                span.enter(first, -self.axis);
                span.leave(last, self.axis);
            } else {
                span.enter(last, self.axis);
                span.leave(first, -self.axis);
            }
        }
        sides(span.held()?)
    }

    /// `span` narrowed to the line's stretch within the radius that is `radius` up to `flares` and
    /// grows by `slope` past it. `span` lies where that radius is none under 0.
    fn round(
        &self,
        origin: DVec3,
        dir: DVec3,
        radius: f64,
        slope: f64,
        mut span: Span,
    ) -> Option<Span> {
        let from = origin - self.from;
        let (along, rate) = (from.dot(self.axis), dir.dot(self.axis));
        let (off, way) = (from - self.axis * along, dir - self.axis * rate);
        let (wide, grows) = (radius + slope * (along - self.flares), slope * rate);
        // Within where `a t² + 2 b t + c ≤ 0`.
        let a = way.length_squared() - grows * grows;
        let b = off.dot(way) - wide * grows;
        let c = off.length_squared() - wide * wide;
        let normal = |t: f64| {
            let out = (off + way * t).normalize_or_zero();
            (out - self.axis * slope) / slope.hypot(1.0)
        };
        if a.abs() < PARALLEL {
            if b.abs() < PARALLEL {
                return (c <= 0.0).then_some(span);
            }
            let t = -c / (2.0 * b);
            if b > 0.0 {
                span.leave(t, normal(t));
            } else {
                span.enter(t, normal(t));
            }
            return span.held();
        }
        let root = b * b - a * c;
        if root <= 0.0 {
            return (a < 0.0).then_some(span);
        }
        let (one, other) = ((-b - root.sqrt()) / a, (-b + root.sqrt()) / a);
        let (first, last) = (one.min(other), one.max(other));
        if a > 0.0 {
            span.enter(first, normal(first));
            span.leave(last, normal(last));
        } else if grows > 0.0 {
            // Steeper than the cone: in it for good from where it meets its wall.
            span.enter(last, normal(last));
        } else {
            span.leave(first, normal(first));
        }
        span.held()
    }

    /// What it takes of `block` that none of `before` took, all in one frame: the middle of it, and how
    /// much, m³. `None` where that is nothing.
    pub(crate) fn takes(&self, block: &Block, before: &[Solid]) -> Option<(Vec3, f32)> {
        /// The plane's most even spread of points: powers of the plastic number, `x³ = x + 1`.
        const EVEN: DVec2 = DVec2::new(0.754_877_666_246_692_7, 0.569_840_290_998_053_2);
        let (axis, start) = (
            self.axis.as_vec3(),
            (self.from + self.axis * self.opens).as_vec3(),
        );
        let (u, v) = plane_axes(axis);
        let mut with: SmallVec<[Solid; 8]> = before.into();
        with.push(*self);
        // How long it is along the line, and that times how far along its middle lies.
        let matter = |solids: &[Solid], at: Vec3, (near, far): (f32, f32)| -> DVec2 {
            (left(solids, at, axis, (f64::from(near), f64::from(far))).iter())
                .map(|left| DVec2::new(left.enters.at, left.leaves.at))
                .map(|ends| (ends.y - ends.x) * DVec2::new(1.0, 0.5 * (ends.x + ends.y)))
                .sum()
        };
        // The chunk's own outline across the axis: a small one of a wide hole's is read as finely.
        let (low, high) = (block.points.iter())
            .map(|&p| Vec2::new((p - start).dot(u), (p - start).dot(v)))
            .fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(low, high), p| {
                (low.min(p), high.max(p))
            });
        // Its volume, and that times where its middle lies.
        let over = |inner: f32, outer: f32, lines: usize| -> (f32, Vec3) {
            let low = low.max(Vec2::splat(-outer));
            let wide = high.min(Vec2::splat(outer)) - low;
            if wide.min_element() <= 0.0 {
                return (0.0, Vec3::ZERO); // It lies beside that part of the hole.
            }
            let (taken, moment) = (0..lines)
                .filter_map(|k| {
                    let even = (0.5 + EVEN * k as f64).fract().as_vec2();
                    let across = low + wide * even;
                    let off = across.length();
                    if off < inner || off >= outer {
                        return None;
                    }
                    let at = start + u * across.x + v * across.y;
                    let span = block.span(at, axis)?;
                    let taken = matter(before, at, span) - matter(&with, at, span);
                    Some((at, taken))
                })
                .fold((0.0, Vec3::ZERO), |(taken, moment), (at, line)| {
                    let moved = at * line.x as f32 + axis * line.y as f32;
                    (taken + line.x, moment + moved)
                });
            let each = wide.element_product() / lines as f32;
            (each * taken as f32, each * moment)
        };
        let (front, back) = (self.front as f32, self.back as f32);
        let (bore, about) = (over(0.0, front, IN_BORE), over(front, back, ABOUT_BORE));
        let m3 = bore.0 + about.0;
        (m3 > 0.0).then(|| ((bore.1 + about.1) / m3, m3))
    }
}

/// Where a stretch of matter on a line ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct End {
    /// The line's parameter there.
    pub(crate) at: f64,
    /// The matter's outward unit normal where a hole bounds it; `None` at its own face.
    pub(crate) rim: Option<Vec3>,
}

/// A stretch of matter on a line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Left {
    pub(crate) enters: End,
    pub(crate) leaves: End,
}

/// What `holes` leave of the matter that the line `origin + t dir`, `dir` unit, holds from `near` to
/// `far`, in order.
pub(crate) fn left(
    holes: &[Solid],
    origin: Vec3,
    dir: Vec3,
    (near, far): (f64, f64),
) -> SmallVec<[Left; 2]> {
    let (origin, dir) = (origin.as_dvec3(), dir.as_dvec3());
    let mut gone: SmallVec<[Span; 8]> = (holes.iter())
        .flat_map(|hole| hole.spans(origin, dir))
        .flatten()
        .filter(|span| span.leaves > near && span.enters < far)
        .collect();
    gone.sort_unstable_by(|a, b| a.enters.total_cmp(&b.enters));
    let mut matter = SmallVec::new();
    let mut enters = End {
        at: near,
        rim: None,
    };
    for span in gone {
        if span.leaves.min(far) - span.enters.max(enters.at) < LEAST_M {
            continue;
        }
        if span.enters - enters.at >= LEAST_M {
            let leaves = End {
                at: span.enters,
                rim: Some((-span.into).as_vec3()),
            };
            matter.push(Left { enters, leaves });
        }
        enters = End {
            at: span.leaves,
            rim: Some((-span.out).as_vec3()),
        };
    }
    if enters.rim.is_none() || far - enters.at >= LEAST_M {
        let leaves = End { at: far, rim: None };
        matter.push(Left { enters, leaves });
    }
    matter
}

/// The holes cut in a collider, whose frame holds their chunk's baked centroid at `centroid`, as what
/// is `radius` wide goes through them.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Bored<'a> {
    holes: &'a [Hole],
    centroid: Vec3,
    radius: f32,
}

impl<'a> Bored<'a> {
    pub(crate) fn new(holes: &'a [Hole], centroid: Vec3) -> Self {
        Self {
            holes,
            centroid,
            radius: 0.0,
        }
    }

    /// They as a round `radius` wide, m, finds them: its axis's line is asked for the round's.
    pub(crate) fn passing(self, radius: f32) -> Self {
        Self { radius, ..self }
    }

    pub(crate) fn is_whole(&self) -> bool {
        self.holes.is_empty()
    }

    /// What they leave of a line's stretch in the collider, in its frame ([`left`]).
    pub(crate) fn left(&self, origin: Vec3, dir: Vec3, stretch: (f64, f64)) -> SmallVec<[Left; 2]> {
        let holes: SmallVec<[Solid; 8]> = (self.holes.iter())
            .filter_map(|hole| hole.solid(self.centroid).passing(f64::from(self.radius)))
            .collect();
        left(&holes, origin, dir, stretch)
    }
}

/// The holes of every collider of the world.
#[derive(SystemParam)]
pub(crate) struct Bores<'w, 's> {
    chunks: Query<'w, 's, (&'static ChunkCollider, &'static ChildOf)>,
    owners: Query<'w, 's, &'static Breakage>,
}

impl Bores<'_, '_> {
    /// Those of `collider`. None is cut in one that is no chunk, nor in a chunk no construction's laws
    /// run on (the track sandbox's).
    pub(crate) fn of(&self, collider: Entity) -> Bored<'_> {
        (self.chunks.get(collider).ok())
            .and_then(|(&ChunkCollider(c), parent)| {
                let owner = self.owners.get(parent.parent()).ok()?;
                Some(owner.bored(usize::from(c)))
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fixture: a wall 1.2 m wide and high, 25 cm through, its near face at z = 0.
    const WIDE: f32 = 0.6;
    const THICK: f32 = 0.25;

    fn slab(lo: f32, hi: f32) -> Block {
        Block::cuboid(Vec3::new(lo, -WIDE, 0.0), Vec3::new(hi, WIDE, THICK))
    }

    fn cut(x: f32, front: f32, back: f32) -> Cut {
        Cut {
            from: Vec3::new(x, 0.0, 0.0),
            to: Vec3::new(x, 0.0, THICK),
            front,
            back,
            speed: 10.0,
            burst: false,
        }
    }

    /// A bore and the cone at its back, m³.
    fn volume(front: f32, back: f32) -> f32 {
        let widens = opening::flare(front, back, THICK);
        PI * front * front * (THICK - widens)
            + PI / 3.0 * widens * (front * front + front * back + back * back)
    }

    fn m3(taken: Option<(Vec3, f32)>) -> f32 {
        taken.map_or(0.0, |(_, m3)| m3)
    }

    fn near(got: f32, want: f32) -> bool {
        (got / want - 1.0).abs() < 0.02
    }

    /// The pool's law: an opening's volume is its shape's, however the wall is cut into chunks. A
    /// mutant that reads a chunk's whole hull, or drops the cone, fails here.
    #[test]
    fn an_opening_takes_the_same_volume_however_its_wall_is_cut() {
        for (front, back) in [(0.05, 0.18), (0.3, 0.55), (0.05, 0.05)] {
            let hole = cut(0.03, front, back).solid();
            let whole = m3(hole.takes(&slab(-WIDE, WIDE), &[]));
            let halves = [slab(-WIDE, 0.0), slab(0.0, WIDE)].map(|half| m3(hole.takes(&half, &[])));
            let halves: f32 = halves.iter().sum();
            assert!(near(whole, volume(front, back)), "{whole}");
            assert!(near(halves, whole), "{halves} {whole}");
        }
        let bore = cut(0.03, 0.05, 0.05).solid();
        let (middle, _) = bore
            .takes(&slab(-WIDE, WIDE), &[])
            .expect("it goes through");
        let halfway = Vec3::new(0.03, 0.0, THICK / 2.0);
        assert!(middle.distance(halfway) < 0.002, "{middle}");
    }

    /// Two holes that overlap take their matter once: in either order they leave the same.
    #[test]
    fn overlapping_holes_take_their_matter_once() {
        let wall = slab(-WIDE, WIDE);
        let (one, other) = (cut(0.0, 0.05, 0.2).solid(), cut(0.1, 0.05, 0.2).solid());
        assert!(m3(one.takes(&wall, &[one])) < 1e-6);
        let both = m3(one.takes(&wall, &[])) + m3(other.takes(&wall, &[one]));
        let turned = m3(other.takes(&wall, &[])) + m3(one.takes(&wall, &[other]));
        assert!(near(both, turned), "{both} {turned}");
        assert!(both < 0.9 * 2.0 * volume(0.05, 0.2), "{both}");
    }

    /// What a round, a fragment and the sight meet: nothing along a line in the opening, all of the
    /// wall beside it, and on the rim what the cone left, met by the cone's own wall.
    #[test]
    fn a_line_meets_what_the_hole_left() {
        let hole = cut(0.0, 0.05, 0.2).solid();
        let on = |x: f32| {
            left(
                &[hole],
                Vec3::new(x, 0.0, 0.0),
                Vec3::Z,
                (0.0, f64::from(THICK)),
            )
        };
        assert!(on(0.0).is_empty());
        assert!(on(0.049).is_empty());
        let beside = on(0.21);
        assert_eq!(beside.len(), 1);
        assert_eq!((beside[0].enters.rim, beside[0].leaves.rim), (None, None));
        let rim = on(0.1);
        let [left] = rim[..] else {
            panic!("one stretch: {rim:?}")
        };
        assert_eq!((left.enters.at, left.enters.rim), (0.0, None));
        // At 45° to 20 cm at the back, it is 10 cm wide 10 cm before it.
        assert!((left.leaves.at - 0.15).abs() < 1e-6, "{left:?}");
        let wall = left.leaves.rim.expect("the cone's wall");
        assert!(wall.abs_diff_eq(Vec3::new(-1.0, 0.0, 1.0).normalize(), 1e-5));
        // Across the wall through the cone: matter, the hole, matter.
        let across = super::left(
            &[hole],
            Vec3::new(-WIDE, 0.0, 0.2),
            Vec3::X,
            (0.0, f64::from(2.0 * WIDE)),
        );
        let gap = across[1].enters.at - across[0].leaves.at;
        assert_eq!(across.len(), 2);
        assert!((gap - 0.3).abs() < 1e-6, "{gap}");
    }

    /// A ROUND GOES WHERE THE WHOLE OF IT FITS: the sign for its way asks one line, and a round meets
    /// the rim of a hole by its side. Mutants: a hole asked whole; the cone narrowed and not the bore.
    #[test]
    fn a_round_goes_only_through_what_it_fits() {
        let holes = [cut(0.0, 0.05, 0.2).hole(Vec3::ZERO).expect("it opens")];
        let meets = |x: f32, radius: f32| {
            let bored = Bored::new(&holes, Vec3::ZERO).passing(radius);
            let left = bored.left(Vec3::new(x, 0.0, 0.0), Vec3::Z, (0.0, f64::from(THICK)));
            !left.is_empty()
        };
        assert!(!meets(0.0, 0.044) && !meets(0.005, 0.044));
        assert!(meets(0.007, 0.044) && !meets(0.007, 0.0));
        assert!(meets(0.0, 0.06) && !meets(0.0, 0.0));
    }

    /// A blind bore is closed where it ends; one through is open there.
    #[test]
    fn a_blind_bore_ends_in_matter() {
        let bore = Cut {
            to: Vec3::Z * 0.1,
            back: 0.0,
            ..cut(0.0, 0.05, 0.0)
        };
        let (origin, whole) = (Vec3::ZERO, (0.0, f64::from(THICK)));
        let left = left(&[bore.solid()], origin, Vec3::Z, whole);
        assert_eq!(left.len(), 1);
        assert!((left[0].enters.at - 0.1).abs() < 1e-6);
        assert_eq!(left[0].enters.rim, Some(Vec3::NEG_Z));
        assert!(bore.solid().holds(Vec3::Z * 0.09) && !bore.solid().holds(Vec3::Z * 0.11));
    }

    /// The record keeps a hole to the millimetre about its chunk; the sound reads the bore back from
    /// it, and nothing from a burst's.
    #[test]
    fn a_hole_says_what_was_crushed_to_make_it() {
        let centroid = Vec3::new(0.1, 0.2, 0.125);
        let hole = cut(0.0, 0.05, 0.18).hole(centroid).expect("it opens");
        let (middle, m3) = (hole.crushed(centroid, &slab(-WIDE, WIDE))).expect("a round's");
        assert!(middle.abs_diff_eq(Vec3::Z * THICK / 2.0, 1e-3));
        assert!(near(m3, PI * 0.05 * 0.05 * THICK), "{m3}");
        let burst = Hole {
            burst: true,
            ..hole
        };
        assert_eq!(burst.crushed(centroid, &slab(-WIDE, WIDE)), None);
        assert_eq!(cut(0.0, 0.0004, 0.0004).hole(centroid), None);
    }
}
