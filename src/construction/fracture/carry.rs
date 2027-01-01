//! Carry: whether the joints of a standing construction, each within what it bears, can hold its
//! blocks, in the game's environment destruction model (game state only). The design, its
//! alternatives and its measures: `.agents/scratch/breaking-one-design-2026-12-30.md`, section 4, and
//! `.agents/scratch/what-stays-up-2026-12-30.md` ("the paper").
//!
//! THE LAW ([`Question`]). It hears the blocks' weights `W` and nothing else. Among all forces `x` the
//! joints can bear, `least ≤ x ≤ most`, the blocks take the motion nearest to free fall those bounds
//! allow (Gauss' least constraint): `a = M⁻¹ (W + G x)` of the least `½ a·M a`, `G` what a unit of each
//! force is to the blocks. That motion is unique; the forces are not, and nothing reads them. No
//! stiffness enters, so no joint is asked for more than it bears.
//!
//! THE READING ([`Question::leaves`], [`ask`]). A joint whose faces neither part nor slide passes no
//! motion: it locks its blocks into one body, and what is locked to the ground is held, whatever its
//! own acceleration reads. A body goes when nothing it touches moves faster; the others are asked
//! again without it, until nothing moves.
//!
//! An asking gives way after every step, so that those out on one thread share it.

use std::ops::Range;

use bevy::math::{DMat3, DVec3, Vec3};
use bevy::tasks::futures_lite::future::yield_now;
use smallvec::SmallVec;

use super::bondsolve::{self, Wrench};
use super::elimination::{Elimination, Matrix, Push, SIX, Six, dot, less};
use super::{Block, Plane, Side, State, Structure, root};

/// Resolution, of g: the motion that counts as none, at a joint's faces and for a body. Five times
/// what a finished solve leaves on a held block, a fiftieth of what blocks take 5 % past a limit
/// (MEASURED, the paper). What moves slower reads as held: a wall hanging on 2 cm ledges until about 2 %
/// past what holds it, where its halves turn at 0.0025 g per metre for each hundredth (DERIVED).
const NONE: f64 = 1e-4;

/// Resolution, of g: what an unfinished answer may be wrong by. The interior point leaves up to 3.7e-3
/// on held blocks (MEASURED, the paper).
const ERROR: f64 = 0.05;

/// Resolution: a friction cone as the pyramid of this many edges inside it, and a slide's circle as
/// the polygon this many half ways make inside it.
const RAYS: usize = 8;
const SPANS: usize = 4;

/// Resolution, of the heaviest block's mass: what a sliver weighs into a motion
/// ([`Question::hold`]). Next to nothing beside a block, and enough that `f64` finds its own motion
/// under [`ANSWER_MOST`].
const SLIVER: f64 = 1e-4;

/// Resolution, of the heaviest block's mass: the force a joint's faces answer an acceleration of
/// 1 m/s² with, at first and at most. It paces [`Question::newton`]; its answer does not depend on it.
const ANSWER: f64 = 3e4;
const ANSWER_MOST: f64 = 3e6;

/// Resolution, of the heaviest block's weight: a motion's forces balance to within this.
const BALANCED: f64 = 1e-9;

/// Resolution, of g: a solve has ended once no force would change for more than this at its joint's
/// faces.
const ENDED: f64 = 1e-9;

/// Resolution: Newton steps between two rounds of [`Question::newton`]; past them its forces move
/// unbalanced.
const INNER: usize = 200;

/// Resolution, m/s²: a step under this moves no block in `f64`.
const STILL: f64 = 1e-14;

/// Resolution: how far a run of [`Question::newton`] goes before it is given up, and how much stiffer
/// each round answers.
struct Course {
    stiffer: f64,
    rounds: usize,
    steps: usize,
}

/// The ways a solve is sought, in turn ([`Question::settle`]).
struct Courses {
    /// From the last asking's forces, or from nothing.
    again: Course,
    /// The steps of [`Question::interior`].
    interior: usize,
    /// From the interior point's forces.
    finish: Course,
    /// From nothing, the last resort.
    afresh: Course,
}

/// `again` goes about the steps the interior point takes, which were 97 at most on recorded states
/// (MEASURED, the paper); an untouched wall of 820 blocks that does not end on at all, and Newton's
/// method does from nothing, in 14 steps (MEASURED, hosted). `finish` answers at its own size of step
/// from the start, since its forces are near.
const COURSES: Courses = Courses {
    again: Course {
        stiffer: 3.0,
        rounds: 200,
        steps: 60,
    },
    interior: 150,
    finish: Course {
        stiffer: 1.0,
        rounds: 100,
        steps: 300,
    },
    afresh: Course {
        stiffer: 3.0,
        rounds: 400,
        steps: 2500,
    },
};

/// Resolution: [`Question::interior`]'s, which counts forces in the heaviest block's weight. The give
/// it adds per unit of force, m/s², which keeps the forces of a wedged block finite; and the motion,
/// m/s², and the mean product of room and price it ends at.
const GIVE: f64 = 1e-8;
const PRICED: f64 = 1e-7;
const CLOSED: f64 = 1e-13;

fn gravity() -> f64 {
    f64::from(crate::physical_laws::gravity_mps2())
}

/// The order a kind's blocks are taken out of the solve in: at each step the one whose going joins the
/// fewest pairs anew. One a kind: a site's own joints are to the ground, and join no pair. Found as the
/// kind loads, not baked: 4.7 ms for the largest, 639 blocks (MEASURED, hosted, `perf`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Plan {
    order: Elimination,
    /// Per chunk its place in the order, and per place its chunk.
    place: Vec<usize>,
    chunk: Vec<usize>,
}

impl Plan {
    pub(crate) fn new(structure: &Structure) -> Self {
        let count = structure.chunks.len();
        let mut near = vec![Few::none(count); count];
        for joint in structure.joints.iter() {
            if let Side::Chunk(b) = joint.b {
                near[joint.a].add(b);
                near[b].add(joint.a);
            }
        }
        // What going would join, and what it is joined to; `None` once gone.
        let price = |near: &[Few], c: usize| {
            let around: Vec<usize> = near[c].iter().collect();
            let apart = |&a: &usize| near[c].missing(&near[a]) - 1; // Less itself.
            Some((around.iter().map(apart).sum::<usize>(), around.len()))
        };
        let mut prices: Vec<_> = (0..count).map(|c| price(&near, c)).collect();
        let (mut place, mut chunk, mut met) = (vec![0; count], Vec::new(), Vec::new());
        while let Some((_, c)) = (prices.iter().enumerate())
            .filter_map(|(c, price)| price.map(|price| (price, c)))
            .min()
        {
            prices[c] = None;
            place[c] = chunk.len();
            chunk.push(c);
            let around: Vec<usize> = near[c].iter().collect();
            let mut touched = near[c].clone();
            for &a in &around {
                near[a].remove(c);
            }
            for (k, &a) in around.iter().enumerate() {
                for &b in &around[k + 1..] {
                    if !near[a].has(b) {
                        near[a].add(b);
                        near[b].add(a);
                        touched.add_shared(&near[a], &near[b]);
                    }
                }
            }
            for c in touched.iter() {
                prices[c] = price(&near, c);
            }
            met.push(around);
        }
        let later = (met.into_iter())
            .map(|around| {
                let mut later: Vec<usize> = around.into_iter().map(|c| place[c]).collect();
                later.sort_unstable();
                later
            })
            .collect();
        Self {
            order: Elimination::new(later),
            place,
            chunk,
        }
    }
}

/// A set of chunks, a bit each.
#[derive(Clone)]
struct Few(Vec<u64>);

impl Few {
    fn none(of: usize) -> Self {
        Self(vec![0; of.div_ceil(64)])
    }

    fn has(&self, c: usize) -> bool {
        (self.0[c / 64] >> (c % 64)) & 1 == 1
    }

    fn add(&mut self, c: usize) {
        self.0[c / 64] |= 1 << (c % 64);
    }

    fn remove(&mut self, c: usize) {
        self.0[c / 64] &= !(1 << (c % 64));
    }

    /// Adds what `a` and `b` share.
    fn add_shared(&mut self, a: &Self, b: &Self) {
        (self.0.iter_mut().zip(a.0.iter().zip(&b.0))).for_each(|(own, (a, b))| *own |= a & b);
    }

    /// How many of its own `other` lacks.
    fn missing(&self, other: &Self) -> usize {
        let lacks = |(own, other): (&u64, &u64)| (own & !other).count_ones() as usize;
        self.0.iter().zip(&other.0).map(lacks).sum()
    }

    fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.0.iter().enumerate().flat_map(|(word, bits)| {
            let more = |bits: &u64| Some(bits & (bits - 1)).filter(|&bits| bits != 0);
            std::iter::successors(Some(*bits).filter(|&bits| bits != 0), more)
                .map(move |bits| 64 * word + bits.trailing_zeros() as usize)
        })
    }
}

/// What the question keeps of a kind, found once as it loads.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Kept {
    pub(crate) plan: Plan,
    /// What holds it untouched on level ground: where the first asking of each instance starts.
    pub(crate) rests: Forces,
}

/// One asking's answer.
#[derive(Clone, Debug)]
pub(crate) enum Answer {
    /// The joints can hold every block that stands.
    Holds(Forces),
    LetGo {
        gone: Gone,
        forces: Forces,
        /// Whether the last round held the rest. Where it did not end, the rounds before it stand, and
        /// the rest is to be asked about again.
        rests: bool,
    },
    /// A first round that did not end, of this many blocks and forces: it lets go of nothing.
    Open { blocks: usize, forces: usize },
}

/// What the joints of an owner cannot hold.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Gone {
    /// Ascending.
    pub(crate) blocks: Vec<usize>,
    /// Those blocks' joints that passed motion as they went, ascending: every one between a block that
    /// goes and one that stays or went in another round.
    pub(crate) joints: Vec<usize>,
}

/// The forces an asking ended with, by joint: where the next one starts, and never a result.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Forces {
    joints: Vec<Held>,
    by: Vec<f64>,
}

/// Whether the joints of `structure` can hold the blocks that stand in `state`, and which must go;
/// `whole` are the kind's blocks and `plan` its order. `last` is what the owner's last asking ended
/// with.
pub(crate) async fn ask(
    structure: &Structure,
    whole: &[Block],
    plan: &Plan,
    state: &State,
    last: Option<&Forces>,
) -> Answer {
    seek(structure, whole, plan, state, last, &COURSES).await
}

/// [`ask`], by `courses`.
async fn seek(
    structure: &Structure,
    whole: &[Block],
    plan: &Plan,
    state: &State,
    last: Option<&Forces>,
    courses: &Courses,
) -> Answer {
    let blocks: Vec<Body> = (plan.chunk.iter())
        .map(|&c| Body::of(structure, whole, c))
        .collect();
    let mut stands: Vec<bool> = (0..plan.chunk.len()).map(|c| state.standing(c)).collect();
    let (mut gone, mut before) = (Gone::default(), None);
    let (forces, rests) = loop {
        let question = Question::new(structure, plan, &blocks, state, &stands);
        let from = (before.as_ref().or(last))
            .map_or_else(|| question.nothing(), |last| question.onto(last));
        let Some(solved) = question.settle(&from, courses).await else {
            let Some(forces) = before else {
                return Answer::Open {
                    blocks: stands.iter().filter(|stands| **stands).count(),
                    forces: question.pushes.len(),
                };
            };
            break (forces, false);
        };
        let (places, parted) = question.leaves(&solved);
        let forces = Forces {
            joints: question.joints,
            by: solved.forces,
        };
        if places.is_empty() {
            break (forces, true);
        }
        for place in places {
            stands[plan.chunk[place]] = false;
            gone.blocks.push(plan.chunk[place]);
        }
        gone.joints.extend(parted);
        before = Some(forces);
    };
    if gone.blocks.is_empty() {
        return Answer::Holds(forces);
    }
    gone.blocks.sort_unstable();
    gone.joints.sort_unstable();
    Answer::LetGo {
        gone,
        forces,
        rests,
    }
}

/// A block, or a sliver between two faces ([`Question::hold`]), as a rigid body about its centre.
struct Body {
    centre: DVec3,
    kg: f64,
    /// kg m², and its inverse.
    inertia: DMat3,
    yields: DMat3,
    /// To its farthest corner, m.
    radius: f64,
}

impl Body {
    fn of(structure: &Structure, whole: &[Block], c: usize) -> Self {
        let block = structure.block(c, whole);
        let centre = structure.chunks[c].centroid.as_dvec3();
        let kg = f64::from(structure.chunks[c].mass);
        let matter = block.matter(centre);
        let inertia = matter.tensor() * (kg / matter.volume);
        let reach = |p: &Vec3| p.as_dvec3().distance(centre);
        Self {
            centre,
            kg,
            inertia,
            yields: inertia.inverse(),
            radius: block.points.iter().map(reach).fold(0.0, f64::max),
        }
    }

    /// Of `kg` at `centre`, as wide about it as `radius`.
    fn sliver(centre: DVec3, kg: f64, radius: f64) -> Self {
        let turns = kg * radius * radius;
        Self {
            centre,
            kg,
            inertia: DMat3::from_diagonal(DVec3::splat(turns)),
            yields: DMat3::from_diagonal(DVec3::splat(turns.recip())),
            radius,
        }
    }

    /// The push that gives it `motion`.
    fn heavy(&self, motion: &Six) -> Six {
        let (linear, angular) = halves(motion);
        six(linear * self.kg, self.inertia * angular)
    }

    /// The motion `push` gives it.
    fn given(&self, push: &Six) -> Six {
        let (linear, angular) = halves(push);
        six(linear / self.kg, self.yields * angular)
    }

    /// A bound from above on the acceleration of any point of it under `motion`, m/s².
    fn speed(&self, motion: &Six) -> f64 {
        let (linear, angular) = halves(motion);
        linear.length() + angular.length() * self.radius
    }
}

fn six(linear: DVec3, angular: DVec3) -> Six {
    let ([a, b, c], [d, e, f]) = (linear.to_array(), angular.to_array());
    [a, b, c, d, e, f]
}

fn halves(six: &Six) -> (DVec3, DVec3) {
    let [a, b, c, d, e, f] = *six;
    (DVec3::new(a, b, c), DVec3::new(d, e, f))
}

/// The largest size in `v`; no number where one of them is none.
fn largest(v: &[f64]) -> f64 {
    v.iter().fold(0.0, |most: f64, x| {
        if most.is_nan() || x.abs() <= most {
            most
        } else {
            x.abs()
        }
    })
}

/// One joint of a question.
#[derive(Clone, Debug, PartialEq)]
struct Held {
    joint: usize,
    /// The places in the plan of its two blocks, `a` first; `None` for the ground and what the soil
    /// holds whole.
    ends: [Option<usize>; 2],
    /// Whether it was asked about as a whole bond.
    whole: bool,
    /// Its forces.
    forces: Range<usize>,
}

/// Can these forces hold these weights? One round of an asking.
struct Question<'a> {
    /// The plan's order after the slivers.
    order: Elimination,
    /// Its bodies, by their places in that order: the slivers of its spent bonds ([`Self::hold`]), then
    /// the blocks.
    slivers: Vec<Body>,
    blocks: &'a [Body],
    /// What pulls on each body, N; nothing on a sliver, or on a block that is gone or that the soil
    /// holds whole.
    weights: Vec<Six>,
    /// The largest of them.
    heaviest: f64,
    joints: Vec<Held>,
    /// Per force, what a newton of it is to the bodies, and the least and most its joint bears, N.
    pushes: Vec<Push>,
    bounds: Vec<[f64; 2]>,
}

/// What a joint's forces act between, `a` first: a body's place and centre, or what cannot move.
type Ends = [Option<(usize, DVec3)>; 2];

/// What a solve came to: the forces, N, the bodies' motion, m/s² and 1/s², and whether it ended.
struct Solved {
    forces: Vec<f64>,
    motion: Vec<Six>,
    ended: bool,
}

impl<'a> Question<'a> {
    fn new(
        structure: &Structure,
        plan: &Plan,
        blocks: &'a [Body],
        state: &State,
        stands: &[bool],
    ) -> Self {
        let free = |c: usize| (!structure.buried(c)).then(|| plan.place[c]);
        let held: Vec<(usize, [Option<usize>; 2])> = (structure.joints.iter().enumerate())
            .filter(|(_, joint)| stands[joint.a] && joint.across(joint.a).is_none_or(|b| stands[b]))
            .map(|(j, joint)| (j, [free(joint.a), joint.across(joint.a).and_then(free)]))
            // Between the ground and the ground there is nothing to hold.
            .filter(|(_, ends)| *ends != [None, None])
            .collect();
        let spent = |j: usize| state.cracked[j] || state.separated[j];
        let split: Vec<SmallVec<[usize; 2]>> = (held.iter())
            .filter(|&&(j, _)| spent(j) && structure.joints[j].seam().is_some())
            .map(|(_, ends)| {
                let mut on: SmallVec<[usize; 2]> = ends.iter().flatten().copied().collect();
                on.sort_unstable();
                on
            })
            .collect();
        let weigh = |(body, &c): (&Body, &usize)| {
            let kg = if stands[c] && !structure.buried(c) {
                body.kg
            } else {
                0.0
            };
            six(DVec3::NEG_Y * kg * gravity(), DVec3::ZERO)
        };
        let weights: Vec<Six> = std::iter::repeat_n([0.0; SIX], split.len())
            .chain(blocks.iter().zip(&plan.chunk).map(weigh))
            .collect();
        let mut question = Self {
            order: plan.order.preceded(&split),
            slivers: Vec::with_capacity(split.len()),
            blocks,
            heaviest: largest(weights.as_flattened()),
            weights,
            joints: Vec::new(),
            pushes: Vec::new(),
            bounds: Vec::new(),
        };
        for (j, ends) in held {
            let on = ends.map(|end| end.map(|k| (split.len() + k, blocks[k].centre)));
            let first = question.pushes.len();
            let whole = question.hold(structure, j, on, spent(j));
            question.joints.push(Held {
                joint: j,
                ends,
                whole,
                forces: first..question.pushes.len(),
            });
        }
        question
    }

    /// Adds every force joint `j` can bear between `ends`, and says whether it is a whole bond. A
    /// spent one is its dry face and the bond it was in a row, with a sliver between them: it bears
    /// what the face bears and never more than the bond did, so no crack holds what a whole joint
    /// lets go. Friction alone would, on a press the question chose (the design's "One slide law").
    fn hold(&mut self, structure: &Structure, j: usize, ends: Ends, spent: bool) -> bool {
        let joint = &structure.joints[j];
        let normal = bondsolve::joint_normal(structure, joint);
        let patch = structure.geometry.patch(joint, j);
        let friction = bondsolve::pair_friction(structure, joint);
        // A seam holds while any of its planes does: it is held to the one that bears the most pull.
        let pull = |plane: &Plane| plane.share * f64::from(plane.seam.tensile);
        let plane = (joint.planes(normal).into_iter()).max_by(|a, b| pull(a).total_cmp(&pull(b)));
        let Some(plane) = plane else {
            self.face(patch.centre, &patch.corners(normal), normal, friction, ends);
            return false;
        };
        let bears = patch.bears(f64::from(joint.area), normal, &plane);
        let [a, mut b] = ends;
        if spent {
            let sliver = SLIVER * self.heaviest / gravity();
            let between = Some((self.slivers.len(), patch.centre));
            (self.slivers).push(Body::sliver(patch.centre, sliver, bears.arm));
            self.face(
                patch.centre,
                &patch.corners(normal),
                normal,
                friction,
                [between, b],
            );
            b = between;
        }
        self.bond(patch.centre, plane.normal, &bears, [a, b]);
        !spent
    }

    /// Adds what a dry face about `centre` bears: a push at any of its `corners`, and `friction` on it.
    fn face(&mut self, centre: DVec3, corners: &[DVec3], normal: DVec3, friction: f64, ends: Ends) {
        let round = std::f64::consts::TAU / RAYS as f64;
        for &at in corners {
            for way in ways(normal, RAYS, round) {
                let ray = Wrench::at(normal + way * friction, at);
                self.force(centre, ends, ray, [0.0, f64::INFINITY]);
            }
        }
    }

    /// Adds what a whole bond about `centre` `bears`, along `normal` and across it. Its slide is its
    /// cohesion's alone: friction on its press would be friction on a press the question chose.
    ///
    /// Resolution: a slide and a twist are each allowed in full, together up to 1.6 times what the
    /// cohesion of a square face bears (DERIVED, that cohesion everywhere against the motion). The
    /// solve bounds each force by itself, and spans that lean into the twist and stay as round are twice
    /// as many.
    fn bond(&mut self, centre: DVec3, normal: DVec3, bears: &bondsolve::Bearing, ends: Ends) {
        for &(at, pull) in &bears.pulls {
            self.force(centre, ends, Wrench::at(normal, at), [-pull, f64::INFINITY]);
        }
        let half = std::f64::consts::PI / SPANS as f64;
        let span = bears.slide * (0.5 * half).sin();
        for way in ways(normal, SPANS, half) {
            self.force(centre, ends, Wrench::at(way, DVec3::ZERO), [-span, span]);
        }
        let twist = Wrench {
            linear: DVec3::ZERO,
            angular: normal * bears.arm,
        };
        self.force(centre, ends, twist, [-bears.slide, bears.slide]);
    }

    /// Adds the force `wrench`, about `centre`, on the first of `ends` and back on the other.
    fn force(&mut self, centre: DVec3, ends: Ends, wrench: Wrench, bounds: [f64; 2]) {
        let on = |(end, side): (Option<(usize, DVec3)>, f64)| {
            let (body, about) = end?;
            let felt = wrench.about(centre - about);
            Some((body, six(felt.linear * side, felt.angular * side)))
        };
        let on = ends.into_iter().zip([1.0, -1.0]).filter_map(on);
        self.pushes.push(self.order.push(on));
        self.bounds.push(bounds);
    }

    fn bodies(&self) -> impl Iterator<Item = &Body> {
        self.slivers.iter().chain(self.blocks)
    }

    /// The forces of `last` on the joints that still hold as they did, and none on the others. A site's
    /// cut may give a joint more or fewer corners than its kind has.
    fn onto(&self, last: &Forces) -> Vec<f64> {
        let mut by = vec![0.0; self.pushes.len()];
        for held in &self.joints {
            let was = last
                .joints
                .binary_search_by_key(&held.joint, |was| was.joint);
            if let Ok(was) = was.map(|at| &last.joints[at])
                && was.whole == held.whole
                && was.forces.len() == held.forces.len()
            {
                by[held.forces.clone()].copy_from_slice(&last.by[was.forces.clone()]);
            }
        }
        by
    }

    /// No force but a little on every dry face, so that the first step holds everything.
    fn nothing(&self) -> Vec<f64> {
        (self.bounds.iter())
            .map(|[least, _]| f64::from(*least == 0.0))
            .collect()
    }

    /// How fast each force's point gives way to it by `motion`, m/s².
    fn speeds(&self, motion: &[Six]) -> Vec<f64> {
        self.pushes.iter().map(|push| push.along(motion)).collect()
    }

    /// Per body, what `of` makes of its `x`.
    fn each(&self, x: &[Six], of: impl Fn(&Body, &Six) -> Six) -> Vec<Six> {
        (self.bodies().zip(x))
            .map(|(body, x)| of(body, x))
            .collect()
    }

    /// The motion the weights and `forces` give together.
    fn given(&self, forces: &[f64]) -> Vec<Six> {
        let mut on = self.order.together(&self.pushes, forces);
        less(on.as_flattened_mut(), self.weights.as_flattened(), -1.0);
        self.each(&on, Body::given)
    }

    /// `m` as `share` of the bodies' masses and each force's square `by` what it counts for, factored;
    /// whether it could be.
    fn factored(&self, m: &mut Matrix, share: f64, by: impl Iterator<Item = f64>) -> bool {
        m.clear();
        for (own, body) in m.own.iter_mut().zip(self.bodies()) {
            for k in 0..3 {
                own[k][k] = share * body.kg;
                let column = (body.inertia.col(k) * share).to_array();
                own[3 + k][3..].copy_from_slice(&column);
            }
        }
        for (push, by) in self.pushes.iter().zip(by).filter(|&(_, by)| by != 0.0) {
            m.add(push, by);
        }
        self.order.factor(m, 0.0)
    }

    /// The answer from the forces `from`, by `courses`; none where no solve ends. One the interior
    /// point alone ended is not `ended`: Newton's forces could not be finished, but blocks go by its
    /// fast motions, past what it may be wrong by.
    async fn settle(&self, from: &[f64], courses: &Courses) -> Option<Solved> {
        let solved = self.newton(from, &courses.again).await;
        if solved.ended {
            return Some(solved);
        }
        let near = self.interior(courses.interior).await;
        let solved = self.newton(&near.forces, &courses.finish).await;
        if solved.ended {
            return Some(solved);
        }
        let read = near.ended;
        let near = Solved {
            ended: false,
            ..near
        };
        if read && !self.leaves(&near).0.is_empty() {
            return Some(near);
        }
        let solved = self.newton(&self.nothing(), &courses.afresh).await;
        solved.ended.then_some(solved)
    }

    /// The method of multipliers. A round finds the motion at which the forces, each answering how
    /// fast its joint's faces give way and clipped to its bounds, balance the bodies; the forces it
    /// ends with are what the next answers from. Newton's method finds a round's motion, each step
    /// going as far its way as lowers the whole most.
    async fn newton(&self, from: &[f64], course: &Course) -> Solved {
        let within = |i: usize, force: f64| {
            let [least, most] = self.bounds[i];
            // Not `clamp`: it checks the bounds, forty times a force a step.
            if force < least {
                least
            } else if force > most {
                most
            } else {
                force
            }
        };
        let clipped = |forces: &[f64]| -> Vec<f64> {
            (forces.iter().enumerate())
                .map(|(i, &force)| within(i, force))
                .collect()
        };
        let weights = self.weights.as_flattened();
        let balanced = BALANCED * self.heaviest;
        let mut forces = clipped(from);
        let mut motion = vec![[0.0; SIX]; self.order.bodies()];
        let mut matrix = self.order.matrix();
        let mass = self.heaviest / gravity();
        let (mut answer, mut steps) = (ANSWER * mass, 0);
        let answered = |forces: &[f64], motion: &[Six], answer: f64| {
            let mut forces = forces.to_vec();
            less(&mut forces, &self.speeds(motion), answer);
            forces
        };
        'rounds: for _ in 0..course.rounds {
            let mut balances = false;
            for _ in 0..INNER {
                if steps == course.steps {
                    break 'rounds;
                }
                let asked = answered(&forces, &motion, answer);
                let heavy = self.each(&motion, Body::heavy);
                // What the weights and forces push past the motion, N.
                let mut owed = self.order.together(&self.pushes, &clipped(&asked));
                less(owed.as_flattened_mut(), weights, -1.0);
                less(owed.as_flattened_mut(), heavy.as_flattened(), 1.0);
                if largest(owed.as_flattened()) <= balanced {
                    balances = true;
                    break;
                }
                let gives = (asked.iter().zip(&self.bounds))
                    .map(|(&force, &[least, most])| force > least && force < most)
                    .map(|gives| if gives { answer } else { 0.0 });
                if !self.factored(&mut matrix, 1.0, gives) {
                    break 'rounds;
                }
                steps += 1;
                yield_now().await;
                let mut way = owed;
                self.order.solve(&matrix, &mut way);
                let by = self.speeds(&way);
                let rises = dot(
                    way.as_flattened(),
                    self.each(&way, Body::heavy).as_flattened(),
                );
                let starts = dot(way.as_flattened(), heavy.as_flattened())
                    - dot(way.as_flattened(), weights);
                // How the whole changes this far along the way: it only rises.
                let slope = |far: f64| {
                    let bears = (asked.iter().zip(&by).enumerate())
                        .map(|(i, (force, by))| by * within(i, force - far * answer * by));
                    starts + far * rises - bears.sum::<f64>()
                };
                let far = crossing(slope);
                less(motion.as_flattened_mut(), way.as_flattened(), -far);
                if far * largest(way.as_flattened()) <= STILL {
                    break;
                }
            }
            let next = clipped(&answered(&forces, &motion, answer));
            let changed = (next.iter().zip(&forces))
                .map(|(next, force)| (next - force).abs())
                .fold(0.0, f64::max);
            forces = next;
            if balances && changed <= answer * ENDED * gravity() {
                return Solved {
                    forces,
                    motion,
                    ended: true,
                };
            }
            answer = (answer * course.stiffer).min(ANSWER_MOST * mass);
        }
        Solved {
            forces,
            motion,
            ended: false,
        }
    }

    /// Near the same answer by an interior point (Mehrotra's predictor and corrector), in about as
    /// many steps whether the blocks hold or move, `steps` at most.
    async fn interior(&self, steps: usize) -> Solved {
        let unit = self.heaviest;
        let (mut forces, mut bounds) = (Vec::new(), Vec::new());
        for (force, limits) in self.bounds.iter().enumerate() {
            let [least, most] = limits.map(|limit| limit / unit);
            let room = if most.is_finite() {
                0.5 * (most - least)
            } else {
                1.0
            };
            forces.push(least + room);
            bounds.push(Bound::new(force, 1.0, room));
            if most.is_finite() {
                bounds.push(Bound::new(force, -1.0, room));
            }
        }
        let newtons = |forces: &[f64]| forces.iter().map(|force| force * unit).collect::<Vec<_>>();
        let count = bounds.len() as f64;
        let mean = |products: f64| products / count;
        let mut matrix = self.order.matrix();
        let mut ended = false;
        for _ in 0..steps {
            // What each force's faces give way by past its bounds' prices.
            let mut short = self.speeds(&self.given(&newtons(&forces)));
            (short.iter_mut().zip(&forces)).for_each(|(v, force)| *v = -(*v + GIVE * force));
            let mut stiff = vec![GIVE; forces.len()];
            for bound in &bounds {
                short[bound.force] += bound.side * bound.price;
                stiff[bound.force] += bound.price / bound.room;
            }
            let gap = mean(bounds.iter().map(|b| b.room * b.price).sum());
            if largest(&short) <= PRICED && gap <= CLOSED {
                ended = true;
                break;
            }
            if gap.is_nan() || gap < 0.01 * CLOSED {
                break; // Nothing has a bound, or (Resolution) the motion comes no nearer than this.
            }
            let gives: Vec<f64> = stiff.iter().map(|stiff| stiff.recip()).collect();
            if !self.factored(&mut matrix, unit.recip(), gives.iter().copied()) {
                break;
            }
            yield_now().await;
            // First at no room or no price at all, then at as much of both as that step leaves.
            bounds.iter_mut().for_each(|b| b.toward = -b.room * b.price);
            self.step(&matrix, &gives, &short, &mut bounds);
            let far = farthest(&bounds).min(1.0);
            let left = mean(bounds.iter().map(|b| b.after(far)).sum());
            let centre = (left.max(0.0) / gap).powi(3) * gap;
            (bounds.iter_mut()).for_each(|b| b.toward += centre - b.room_by * b.price_by);
            let by = self.step(&matrix, &gives, &short, &mut bounds);
            // Resolution: short of the nearest bound, and no step at all where that is as good as met.
            let far = (0.995 * farthest(&bounds)).min(1.0);
            if !largest(&by).is_finite() || far < 1e-12 {
                break;
            }
            less(&mut forces, &by, -far);
            for bound in &mut bounds {
                bound.room += far * bound.room_by;
                bound.price += far * bound.price_by;
            }
        }
        let mut forces = newtons(&forces);
        // A force nearer its bound than that bound's price sits on it.
        for bound in bounds.iter().filter(|b| b.room < b.price) {
            forces[bound.force] = self.bounds[bound.force][usize::from(bound.side < 0.0)];
        }
        Solved {
            motion: self.given(&forces),
            forces,
            ended,
        }
    }

    /// The change of the forces that takes `short` out and each bound's room and price `toward` their
    /// product, to first order; `matrix` is factored at each force's `gives`.
    fn step(
        &self,
        matrix: &Matrix,
        gives: &[f64],
        short: &[f64],
        bounds: &mut [Bound],
    ) -> Vec<f64> {
        let mut pull = short.to_vec();
        for bound in &*bounds {
            pull[bound.force] += bound.side * bound.toward / bound.room;
        }
        let given = |pull: &[f64]| -> Vec<f64> {
            pull.iter()
                .zip(gives)
                .map(|(pull, give)| pull * give)
                .collect()
        };
        let mut motion = self.order.together(&self.pushes, &given(&pull));
        self.order.solve(matrix, &mut motion);
        less(&mut pull, &self.speeds(&motion), 1.0);
        let by = given(&pull);
        for bound in bounds {
            bound.room_by = bound.side * by[bound.force];
            bound.price_by = (bound.toward - bound.price * bound.room_by) / bound.room;
        }
        by
    }

    /// The places of the blocks that go now, and those of their joints that pass motion.
    fn leaves(&self, solved: &Solved) -> (Vec<usize>, Vec<usize>) {
        let none = NONE * gravity();
        let ground = self.blocks.len();
        let speeds = self.speeds(&solved.motion);
        let passes = |held: &Held| speeds[held.forces.clone()].iter().any(|v| v.abs() > none);
        let mut parent: Vec<usize> = (0..=ground).collect();
        for held in self.joints.iter().filter(|held| !passes(held)) {
            let [a, b] = held
                .ends
                .map(|end| root(&mut parent, end.unwrap_or(ground)));
            parent[a] = b;
        }
        let body: Vec<usize> = (0..=ground).map(|k| root(&mut parent, k)).collect();
        let moves = &solved.motion[self.slivers.len()..];
        let mut fastest = vec![0.0_f64; ground + 1];
        for (k, (block, motion)) in self.blocks.iter().zip(moves).enumerate() {
            fastest[body[k]] = fastest[body[k]].max(block.speed(motion));
        }
        fastest[body[ground]] = 0.0;
        // What an unfinished answer may be wrong by waits for the next round.
        let least = if solved.ended {
            none
        } else {
            ERROR * gravity()
        };
        let mut goes: Vec<bool> = fastest.iter().map(|&speed| speed > least).collect();
        for held in &self.joints {
            if let [Some(a), Some(b)] = held.ends {
                for (one, other) in [(body[a], body[b]), (body[b], body[a])] {
                    goes[one] &= fastest[other] <= fastest[one] + none;
                }
            }
        }
        let gone = |end: &Option<usize>| end.is_some_and(|k| goes[body[k]]);
        let parted = (self.joints.iter())
            .filter(|held| held.ends.iter().any(gone) && passes(held))
            .map(|held| held.joint)
            .collect();
        ((0..ground).filter(|&k| goes[body[k]]).collect(), parted)
    }
}

/// `count` unit ways in the plane of unit `normal`, each `turn` on from the last.
fn ways(normal: DVec3, count: usize, turn: f64) -> impl Iterator<Item = DVec3> {
    let (u, v) = normal.any_orthonormal_pair();
    (0..count).map(move |k| {
        let (sin, cos) = (turn * k as f64).sin_cos();
        u * cos + v * sin
    })
}

/// How far along a step, all of it at most, a rising `slope` meets zero, to a last place of the step.
fn crossing(slope: impl Fn(f64) -> f64) -> f64 {
    if slope(1.0) <= 0.0 {
        return 1.0;
    }
    let (mut under, mut over) = (0.0, 1.0);
    for _ in 0..40 {
        let middle = 0.5 * (under + over);
        if slope(middle) > 0.0 {
            over = middle;
        } else {
            under = middle;
        }
    }
    over
}

/// One bound of one force as the interior point keeps it, never on it: the room left to it, and the
/// price it asks for that room, m/s². Their product goes to nothing.
struct Bound {
    force: usize,
    /// 1 for the least a joint bears, −1 for the most.
    side: f64,
    room: f64,
    price: f64,
    /// What a step is to add to the product, and what it adds to each.
    toward: f64,
    room_by: f64,
    price_by: f64,
}

impl Bound {
    fn new(force: usize, side: f64, room: f64) -> Self {
        Self {
            force,
            side,
            room,
            price: 1.0,
            toward: 0.0,
            room_by: 0.0,
            price_by: 0.0,
        }
    }

    /// The product this far along the step.
    fn after(&self, far: f64) -> f64 {
        (self.room + far * self.room_by) * (self.price + far * self.price_by)
    }
}

/// How far along their step the bounds keep every room and price.
fn farthest(bounds: &[Bound]) -> f64 {
    (bounds.iter())
        .flat_map(|b| [(b.room, b.room_by), (b.price, b.price_by)])
        .filter(|&(_, by)| by < 0.0)
        .map(|(left, by)| left / -by)
        .fold(f64::INFINITY, f64::min)
}

#[cfg(test)]
mod tests;
