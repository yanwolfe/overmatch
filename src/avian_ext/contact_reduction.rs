//! Body-pair contact reduction: the contacts between two bodies that add no support, removed, as a
//! pass the game runs on stock Avian (`reduce_contacts`, in `NarrowPhaseSystems::Last`). Game state
//! only. This module owns the law; the fork's `OVERMATCH_PATCH.md` ("Body-pair contact reduction")
//! records how the pass sits on Avian.
//!
//! Contacts between the same two bodies cluster by support normal: a cluster admits normals within
//! about 20 degrees of its seed and is reduced along the seed's, an approximation wherever its
//! normals differ. Along one normal, a small rigid motion of the two bodies changes every point's
//! gap by an affine function of the point's position across the normal, so a point adds support
//! no other could give for some motion exactly when its (position, gap) lies below the lower convex
//! hull of the others' (Farkas' lemma): the vertices of that lower hull are what a rigid body meets
//! first, for any tilt. Each cluster keeps them, to within [`HULL_TOLERANCE`] across the normal and
//! [`gap_tolerance`] along it: every removed point lies within the first of the kept outline and
//! no further than the second below the kept surface. The selection reads no closing speed: those
//! of a rigid motion are affine in position too, so they move no hull. Last step's impulse is read
//! only as hysteresis, the band `Bars` sets.
//!
//! The selection runs in integer arithmetic on positions and gaps in [`QUANTUM`]s: every predicate
//! is exact, and the two rankings that choose among valid outlines (the seeds and the vertex an arc
//! splits at) compare whole quanta, ties to the lesser identity. So a tie goes by identity, never
//! by rounding, coplanar points score alike whichever diagonal joins them, and the result does not
//! depend on the order the points arrive in. Per cluster: the strict convex hull of the positions;
//! Douglas–Peucker reduces it to the kept outline, splitting an arc while one of its vertices lies
//! beyond a tolerance of its chord or any point beyond the chord lies below it past the gap
//! tolerance; the outline is triangulated and flipped to the lower hull of its gaps; then relief:
//! of the points inside it lying below the surface past their tolerance, the one furthest past is
//! inserted and the surface flipped again, until none is. Insertion and lower flips only lower the
//! surface, so a point once within its tolerance stays within it and leaves its triangle's list of
//! candidates for good. An outline of two vertices is reduced along its line the same way. The
//! tolerances hold exactly on the quantum lattice. In real space each holds to about two quanta
//! more, from rounding positions (0.71 at most), gaps and bars (0.5 each) (DERIVED); the gap
//! tolerance against the kept surface's least height within a few quanta of the point, since
//! beside an outline edge straight to within a quantum that height jumps under a sub-quantum move.
//!
//! Not bounded by the law: soft contacts. Each kept point compresses by its share of the load, so
//! a body on fewer kept points rests deeper than on all of them, and a stack by many gap
//! tolerances. And a warm point inserted ahead of a deeper cold one may end above the hull the
//! cold one completes; it stays a vertex of the surface, which then lies above the hull there, so
//! its neighbours are judged against the higher surface: more points kept, never fewer.
//!
//! A group is left whole for the step when any point lands (closes faster than the slower body's
//! rest speed), or when it spans more than [`MAX_NORMALS`]. Where a contact Avian kept lands, all
//! of its group is found anew first (`super::narrow_phase::keep`), so whole means every point.
//!
//! The pass takes every touching, constraint-generating, hook-free pair between two
//! [`ReducibleContacts`] bodies after Avian's narrow phase has regenerated, matched and queued
//! them, reduces each body pair's group, puts the kept manifolds back and corrects the solver's
//! queue, so the constraint graph holds one constraint per kept manifold. Who relies on it: the
//! server's broken construction, whose pieces touch each other through many hull pairs and crushed
//! rubble through many triangles, each of which would cost the solver a manifold, and whose piles
//! rest and sleep on the kept points.
//!
//! A static body may take the mark where every law that reads its contacts reads them by their
//! resultant and their outline, as `debris::press` reads a patch a ground collider. Crushed rubble
//! takes it (`crate::fill`). The terrain could, and does not: few pieces meet more than four of its
//! triangles, and a piece rests deeper on fewer points. A standing construction cannot: the contact
//! law prices the very cells its points lie on (`construction::breakage::bounded`), so a cell whose
//! points went would hold nothing.

use core::borrow::{Borrow, BorrowMut};
use core::cmp::Ordering;

use avian3d::collision::contact_types::ContactId;
use avian3d::collision::narrow_phase::{
    ContactStatusChange, ContactStatusChangeQueue, NarrowPhaseSystems,
};
use avian3d::dynamics::solver::ContactSoftnessCoefficients;
use avian3d::dynamics::solver::softness_parameters::SoftnessCoefficients;
use avian3d::prelude::*;
use bevy::math::DVec3;
use bevy::prelude::*;
use bevy::tasks::{ComputeTaskPool, ParallelSliceMut};
use smallvec::{SmallVec, smallvec};

/// A body whose colliders never move on it, and whose contacts with another [`ReducibleContacts`]
/// body may be reduced. Every hook-free, constraint-generating pair between two such bodies shares
/// the reduction; a pair with an unmarked body or a contact-modification hook keeps every manifold.
/// Which static bodies take it: the module's doc. It carries a [`SleepThreshold`], whose linear
/// speed is a moving body's landing speed: Avian's default when the body sets none, as Avian's own
/// rest test reads it.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[require(SleepThreshold)]
pub struct ReducibleContacts;

/// Resolution: distinct support normals one body pair may reduce across. A pair past it stays
/// whole for the step, so the ceiling bounds the reducer's work and never removes a face.
pub const MAX_NORMALS: usize = 12;

/// Resolution: two normals within this cosine (20 degrees) act as one support direction. Wider
/// merges a wedge's two faces; narrower keeps every facet of a fractured seam separate.
const SAME_NORMAL_COS: f32 = 0.9397;

/// Resolution: metres, in the length unit, how far across the normal a removed point may lie from
/// the kept outline. Nothing was seen to turn on it from 2 to 20 mm: 8 of 9 fallen houses come to
/// rest at 2, 5 and 20 mm alike, and an awake piece costs the same (MEASURED 2027-01-02, kept
/// contacts left out of the choice).
pub const HULL_TOLERANCE: f32 = 0.01;

/// Resolution: metres, in the length unit, 2⁻²⁰ m. The selection's positions and gaps are
/// integers of this size, so its predicates are exact. The least bar a gap meets, a warm point's
/// against a kinematic body, is at least g·dt²/(18π²) for a step `dt` (DERIVED from the stiffness
/// in `reduce_contacts`' doc), so a quantum is under a tenth of it at any step over 15 ms. It is
/// about the resolution of an `f32` coordinate 8 m from the world origin, so it adds no error a
/// world position does not already carry further out.
pub const QUANTUM: f32 = 1.0 / 1_048_576.0;

/// Positions and gaps within one cluster stay under this many quanta (512 m at [`QUANTUM`]), the
/// bound under which every product the predicates form, at most four coordinate differences or a
/// squared determinant, stays under 2¹²² and fits an `i128`.
const SPAN: i64 = 1 << 29;

/// Resolution: world length, the gap tolerance τ_g = |g|/ω²: the depth at which a soft contact
/// holds a point's own effective weight, with ω² = bias·mass_scale/(impulse_scale·h) from the
/// soft-contact coefficients a pair solves with over the substep `h` (Avian's
/// `SoftnessParameters::compute_coefficients`). A gap differing from the kept surface by less is
/// one the solver's compliance does not resolve under a point's own weight. Zero gravity makes it
/// zero: every point below the kept surface is then kept.
pub fn gap_tolerance(gravity: f32, softness: SoftnessCoefficients, substep_secs: f32) -> f32 {
    let tolerance =
        gravity * softness.impulse_scale * substep_secs / (softness.bias * softness.mass_scale);
    assert!(
        tolerance.is_finite() && tolerance >= 0.0,
        "a soft contact has stiffness and a step: {softness:?} over {substep_secs} s under \
         {gravity} m/s²"
    );
    tolerance
}

/// One collider pair's manifolds, taken out for reduction with its neighbours of the same two
/// bodies.
#[derive(Clone, Debug)]
pub struct PairManifolds {
    /// The pair's colliders, lesser entity first: with its points' features, the identity that
    /// orders a selection.
    pub colliders: (Entity, Entity),
    /// True when this pair's bodies are in the opposite order to the group's, so that its
    /// normal points the other way.
    pub reversed: bool,
    /// The manifolds as the narrow phase produced them for this collider pair.
    pub manifolds: Vec<ContactManifold>,
}

/// What a reduction reads from the engine for one body pair.
#[derive(Clone, Copy, Debug)]
pub struct ReductionStep {
    /// [`PhysicsLengthUnit`], which [`HULL_TOLERANCE`] and [`QUANTUM`] scale by.
    pub length_unit: f32,
    /// The pair's [`gap_tolerance`], world length.
    pub gap_tolerance: f32,
}

/// What one or more reductions did: the groups and why some stayed whole, the points relief kept,
/// and the warm-start selection counters. As a resource, the last physics step's totals, which the
/// game's tick trace reads.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReductionCounts {
    /// Body-pair groups of at least two manifolds offered for reduction.
    pub groups: u32,
    /// Of those, groups left whole because a point landed.
    pub landing_whole: u32,
    /// Groups left whole because they spanned more than [`MAX_NORMALS`].
    pub ceiling_whole: u32,
    /// Points kept inside their cluster's outline, as lying below its surface past their tolerance.
    pub relief_kept: u32,
    /// Points holding a matched warm start that reduction removed.
    pub warm_removed: u32,
    /// Points kept with no warm start.
    pub cold_kept: u32,
}

impl core::ops::AddAssign for ReductionCounts {
    fn add_assign(&mut self, other: Self) {
        self.groups += other.groups;
        self.landing_whole += other.landing_whole;
        self.ceiling_whole += other.ceiling_whole;
        self.relief_kept += other.relief_kept;
        self.warm_removed += other.warm_removed;
        self.cold_kept += other.cold_kept;
    }
}

struct Candidate {
    /// Pair in collider order, manifold in feature order, both features, then position in the
    /// manifold: what tells two equal points apart the same way on every step, where depth and
    /// solver order change. Where features are unknown or repeat, the tie falls to the order the
    /// narrow phase generated, deterministic for the same geometry but not tied to the contact.
    identity: [u32; 5],
    world: Vec3,
    depth: f32,
    /// It carried load last step: any warm-start impulse above zero.
    warm: bool,
    normal: usize,
    keep: bool,
}

/// Reduces `pairs`, the touching collider pairs between one pair of bodies, in place, leaving a
/// group whole for the reasons the module names; `rest_speed` is the landing threshold. A manifold
/// left with no points is removed.
///
/// Contacts Avian kept from the step before (`super::narrow_phase`) are chosen from again like new
/// ones, so what is left of them may lie more than one tolerance inside the outline they were found
/// with. Left out of the choice instead, they bring no more heaps to rest (MEASURED 2027-01-02, ten
/// starts of three fallen houses: 28 of 30 left out, 29 of 30 chosen again).
pub fn reduce_body_pair<T: BorrowMut<PairManifolds>>(
    pairs: &mut [T],
    rest_speed: f32,
    step: ReductionStep,
) -> ReductionCounts {
    let manifolds = pairs.iter().flat_map(|pair| &pair.borrow().manifolds);
    if manifolds.clone().count() < 2 {
        return ReductionCounts::default();
    }
    let mut counts = ReductionCounts {
        groups: 1,
        ..default()
    };
    assert!(
        rest_speed.is_finite(),
        "a rest speed is a body's finite sleep threshold: {rest_speed} m/s"
    );
    // The game's crumble law stops a landing at every point, so a landing group keeps them all.
    if manifolds
        .flat_map(|manifold| &manifold.points)
        .any(|point| {
            assert!(
                point.normal_speed.is_finite(),
                "the narrow phase measures a finite closing speed: {point:?}"
            );
            point.normal_speed < -rest_speed
        })
    {
        counts.landing_whole = 1;
        return counts;
    }

    pairs.sort_unstable_by_key(|pair| pair.borrow().colliders);
    // Manifolds in pair order, then by their least features, then as generated: the seeding order.
    let mut order: SmallVec<[(usize, usize, (u32, u32)); 16]> = SmallVec::new();
    for (p, pair) in pairs.iter().enumerate() {
        for (m, manifold) in pair.borrow().manifolds.iter().enumerate() {
            let features = manifold
                .points
                .iter()
                .map(|point| (point.feature_id1.0, point.feature_id2.0))
                .min()
                .expect("a manifold holds a point");
            order.push((p, m, features));
        }
    }
    order.sort_unstable_by_key(|&(p, m, features)| (p, features, m));
    let mut normals: SmallVec<[Vec3; MAX_NORMALS]> = SmallVec::new();
    // Per manifold in generated order: its cluster and its rank in its pair's seeding order.
    let mut seeded: SmallVec<[SmallVec<[(usize, u32); 2]>; 16]> = pairs
        .iter()
        .map(|pair| smallvec![(0, 0); pair.borrow().manifolds.len()])
        .collect();
    for (rank, &(p, m, _)) in order.iter().enumerate() {
        let pair: &PairManifolds = pairs[p].borrow();
        let normal = pair.manifolds[m].normal;
        let oriented = if pair.reversed { -normal } else { normal };
        let known = normals
            .iter()
            .position(|known| known.dot(oriented) >= SAME_NORMAL_COS);
        let cluster = match known {
            Some(cluster) => cluster,
            None if normals.len() == MAX_NORMALS => {
                counts.ceiling_whole = 1;
                return counts;
            }
            None => {
                normals.push(oriented);
                normals.len() - 1
            }
        };
        seeded[p][m] = (cluster, rank as u32);
    }

    let mut candidates: SmallVec<[Candidate; 32]> = SmallVec::new();
    for (p, pair) in pairs.iter().enumerate() {
        for (m, manifold) in pair.borrow().manifolds.iter().enumerate() {
            let (normal, rank) = seeded[p][m];
            for (index, point) in manifold.points.iter().enumerate() {
                assert!(
                    point.warm_start_normal_impulse.is_finite(),
                    "the solver stores a finite impulse: {point:?}"
                );
                candidates.push(Candidate {
                    identity: [
                        p as u32,
                        rank,
                        point.feature_id1.0,
                        point.feature_id2.0,
                        index as u32,
                    ],
                    world: point.point,
                    depth: point.penetration,
                    warm: point.warm_start_normal_impulse > 0.0,
                    normal,
                    keep: false,
                });
            }
        }
    }

    let bars = Bars::new(step);
    for (index, &normal) in normals.iter().enumerate() {
        counts.relief_kept += select(&mut candidates, index, normal, bars);
    }

    // Candidates were pushed in this same order.
    let mut keep = candidates.iter().map(|candidate| candidate.keep);
    for pair in pairs.iter_mut() {
        let pair: &mut PairManifolds = pair.borrow_mut();
        for manifold in &mut pair.manifolds {
            manifold
                .points
                .retain(|_| keep.next().expect("one candidate per point"));
        }
        pair.manifolds
            .retain(|manifold| !manifold.points.is_empty());
    }
    let count = |test: fn(&Candidate) -> bool| candidates.iter().filter(|c| test(c)).count() as u32;
    counts.warm_removed = count(|c| !c.keep && c.warm);
    counts.cold_kept = count(|c| c.keep && !c.warm);
    counts
}

/// The tolerances in quanta, halved. Resolution: a warm point's bar is half its tolerance, a cold
/// point's the whole, so a choice that noise decided changes only when the noise moves it by half
/// a tolerance: among near-coplanar points the first pick falls to micron noise, and the band
/// holds it from step to step.
#[derive(Clone, Copy)]
struct Bars {
    quantum: f64,
    across: i64,
    along: i64,
}

impl Bars {
    fn new(step: ReductionStep) -> Self {
        let quantum = f64::from(QUANTUM * step.length_unit);
        let half = |length: f32| quantise(f64::from(length) / 2.0, quantum);
        Self {
            quantum,
            across: half(HULL_TOLERANCE * step.length_unit),
            along: half(step.gap_tolerance),
        }
    }

    fn across(self, warm: bool) -> i64 {
        if warm { self.across } else { 2 * self.across }
    }

    fn along(self, warm: bool) -> i64 {
        if warm { self.along } else { 2 * self.along }
    }
}

/// `length` in quanta, rounded half away from zero, so a mirrored length rounds mirrored.
fn quantise(length: f64, quantum: f64) -> i64 {
    let quanta = (length / quantum).round();
    assert!(
        quanta.abs() < SPAN as f64,
        "a cluster lies within two touching bodies, each far under 512 m across, and its \
         tolerances are millimetres, so within {SPAN} quanta of its origin: {length} m"
    );
    quanta as i64
}

/// One point of a cluster: its position across the normal and its gap along it, in quanta.
#[derive(Clone, Copy)]
struct Site {
    at: [i64; 2],
    gap: i64,
    warm: bool,
    identity: [u32; 5],
    candidate: usize,
}

/// Twice the signed area of `a`, `b`, `c`: positive counter-clockwise, zero collinear.
fn orient(a: [i64; 2], b: [i64; 2], c: [i64; 2]) -> i128 {
    let ab = [i128::from(b[0] - a[0]), i128::from(b[1] - a[1])];
    let ac = [i128::from(c[0] - a[0]), i128::from(c[1] - a[1])];
    ab[0] * ac[1] - ab[1] * ac[0]
}

fn dot(a: [i64; 2], b: [i64; 2], c: [i64; 2], d: [i64; 2]) -> i128 {
    i128::from(b[0] - a[0]) * i128::from(d[0] - c[0])
        + i128::from(b[1] - a[1]) * i128::from(d[1] - c[1])
}

/// Orders `n₁ / d₁` against `n₂ / d₂`, both denominators positive, exactly: whole parts first,
/// then the remainders, whose cross products stay under the product of the denominators.
fn ratio_order((n1, d1): (i128, i128), (n2, d2): (i128, i128)) -> Ordering {
    assert!(
        d1 > 0 && d2 > 0,
        "a depth is measured over a triangle's doubled area or a span's length, both positive: \
         {d1}, {d2}"
    );
    n1.div_euclid(d1)
        .cmp(&n2.div_euclid(d2))
        .then_with(|| (n1.rem_euclid(d1) * d2).cmp(&(n2.rem_euclid(d2) * d1)))
}

/// Marks what `normal_index`'s cluster keeps and returns how many of those relief kept.
fn select(candidates: &mut [Candidate], normal_index: usize, normal: Vec3, bars: Bars) -> u32 {
    let members = (0..candidates.len()).filter(|&i| candidates[i].normal == normal_index);
    let origin = members
        .clone()
        .min_by_key(|&i| candidates[i].identity)
        .map(|i| candidates[i].world.as_dvec3())
        .expect("a cluster holds the points of its seeding manifold");
    let (u, v) = normal.any_orthonormal_pair();
    let (u, v) = (u.as_dvec3(), v.as_dvec3());
    let mut sites: SmallVec<[Site; 32]> = members
        .map(|i| {
            let candidate = &candidates[i];
            let offset: DVec3 = candidate.world.as_dvec3() - origin;
            Site {
                at: [
                    quantise(offset.dot(u), bars.quantum),
                    quantise(offset.dot(v), bars.quantum),
                ],
                gap: quantise(-f64::from(candidate.depth), bars.quantum),
                warm: candidate.warm,
                identity: candidate.identity,
                candidate: i,
            }
        })
        .collect();
    // At one position the nearest gap stands for the rest: a point straight above another adds no
    // support it lacks.
    sites.sort_unstable_by(|a, b| {
        a.at.cmp(&b.at)
            .then(a.gap.cmp(&b.gap))
            .then(b.warm.cmp(&a.warm))
            .then(a.identity.cmp(&b.identity))
    });
    sites.dedup_by(|later, earlier| later.at == earlier.at);

    let (kept, relief) = kept(&sites, bars);
    for k in kept {
        candidates[sites[k].candidate].keep = true;
    }
    relief
}

/// The sites a cluster keeps, ordered by position with no duplicate, and how many of them relief
/// inserted.
fn kept(sites: &[Site], bars: Bars) -> (SmallVec<[usize; 16]>, u32) {
    let hull = strict_hull(sites);
    match hull.len() {
        1 => (hull, 0),
        2 => line(
            sites,
            hull[0],
            hull[1],
            (0..sites.len()).filter(|i| !hull.contains(i)),
            bars,
        ),
        _ => {
            let (outline, inside) = outline(sites, &hull, bars);
            if outline.len() == 2 {
                line(sites, outline[0], outline[1], inside.into_iter(), bars)
            } else {
                surface(sites, &outline, &inside, bars)
            }
        }
    }
}

/// Andrew's monotone chain over `sites`, sorted by position: the strict convex hull,
/// counter-clockwise; a site exactly on an edge is not a vertex. Collinear sites give their two
/// ends.
fn strict_hull(sites: &[Site]) -> SmallVec<[usize; 16]> {
    if sites.len() < 3 {
        return (0..sites.len()).collect();
    }
    let mut hull: SmallVec<[usize; 16]> = SmallVec::new();
    let turn = |hull: &[usize], next: usize| {
        let at = |k: usize| sites[hull[hull.len() - k]].at;
        orient(at(2), at(1), sites[next].at)
    };
    for i in 0..sites.len() {
        while hull.len() >= 2 && turn(&hull, i) <= 0 {
            hull.pop();
        }
        hull.push(i);
    }
    let lower = hull.len() + 1;
    for i in (0..sites.len() - 1).rev() {
        while hull.len() >= lower && turn(&hull, i) <= 0 {
            hull.pop();
        }
        hull.push(i);
    }
    hull.pop();
    hull
}

/// `q` against the segment from `a` to `b`: the squared distance across and the gap's depth below
/// the chord at the nearest point of the segment, each as an exact ratio.
struct Chord {
    across_squared: (i128, i128),
    below: (i128, i128),
}

impl Chord {
    fn of(a: &Site, b: &Site, q: &Site) -> Self {
        let length_squared = dot(a.at, b.at, a.at, b.at);
        let along = dot(a.at, q.at, a.at, b.at);
        let across_squared = if along <= 0 {
            (dot(a.at, q.at, a.at, q.at), 1)
        } else if along >= length_squared {
            (dot(b.at, q.at, b.at, q.at), 1)
        } else {
            let across = orient(a.at, b.at, q.at);
            (across * across, length_squared)
        };
        let nearest = along.clamp(0, length_squared);
        let below = (
            i128::from(a.gap - q.gap) * length_squared + nearest * i128::from(b.gap - a.gap),
            length_squared,
        );
        Self {
            across_squared,
            below,
        }
    }

    /// Whether `q` lies beyond its across bar of the segment.
    fn beyond(&self, bars: Bars, warm: bool) -> bool {
        let bar = i128::from(bars.across(warm));
        self.across_squared.0 > bar * bar * self.across_squared.1
    }

    /// Whether `q` lies below the chord past its gap bar.
    fn deeper(&self, bars: Bars, warm: bool) -> bool {
        self.below.0 > i128::from(bars.along(warm)) * self.below.1
    }

    /// How far past its bars `q` lies, in whole quanta: the larger of across over the across
    /// tolerance and along over the gap tolerance, both multiplied by the two tolerances so a zero
    /// gap tolerance divides nothing. A ranking only: which vertex an arc splits at, never whether
    /// it splits.
    fn score(&self, bars: Bars, warm: bool) -> i128 {
        let across =
            (self.across_squared.0 / self.across_squared.1).isqrt() - i128::from(bars.across(warm));
        let along = self.below.0.div_euclid(self.below.1) - i128::from(bars.along(warm));
        (across * i128::from(2 * bars.along)).max(along * i128::from(2 * bars.across))
    }
}

/// Douglas–Peucker over the strict hull `hull` (counter-clockwise, at least three vertices), from
/// two far-apart vertices. An arc between kept vertices splits at its best-scoring vertex while
/// one of its vertices lies beyond a bar of its chord, or a site beyond the chord that is no hull
/// vertex lies below it past its gap bar (such a site lies across within the arc's vertices'
/// reach). Measuring each vertex against the chord of its kept neighbours, rather than popping
/// near-collinear ones as the chain goes, is what bounds the sum of the removals by one tolerance.
/// Returns the kept outline, counter-clockwise, and the sites inside it that are no hull vertex.
fn outline(
    sites: &[Site],
    hull: &[usize],
    bars: Bars,
) -> (SmallVec<[usize; 16]>, SmallVec<[usize; 32]>) {
    let n = hull.len();
    let site = |k: usize| &sites[hull[k % n]];
    let best = |a: &(usize, i128), b: &(usize, i128)| {
        a.1.cmp(&b.1)
            .then(site(b.0).identity.cmp(&site(a.0).identity))
    };
    // A warm vertex's lead: half the across tolerance, in whole quanta like the distances.
    let bonus = |k: usize| i128::from(if site(k).warm { bars.across } else { 0 });
    let farthest = |from: [i64; 2], skip: Option<usize>| {
        (0..n)
            .filter(|&k| Some(k) != skip)
            .map(|k| {
                let [dx, dy] = [0, 1].map(|axis| i128::from(site(k).at[axis] - from[axis]));
                (k, (dx * dx + dy * dy).isqrt() + bonus(k))
            })
            .max_by(best)
            .expect("a hull has at least three vertices")
            .0
    };
    // The vertices' centroid, rounded half away from zero, so a mirrored hull's mirrors it.
    let centroid = hull
        .iter()
        .fold([0, 0], |sum, &i| {
            [sum[0] + sites[i].at[0], sum[1] + sites[i].at[1]]
        })
        .map(|sum| (2 * sum + sum.signum() * n as i64) / (2 * n as i64));
    let first = farthest(centroid, None);
    let second = farthest(site(first).at, Some(first));

    let mut on_hull: SmallVec<[bool; 32]> = smallvec![false; sites.len()];
    for &i in hull {
        on_hull[i] = true;
    }
    let mut inside: SmallVec<[usize; 32]> = SmallVec::new();
    // An arc runs counter-clockwise from one kept vertex to the next, its other vertices and its
    // sliver (the sites beyond its chord) on the chord's right.
    let (mut right, mut left): (SmallVec<[usize; 8]>, SmallVec<[usize; 8]>) = Default::default();
    for i in (0..sites.len()).filter(|&i| !on_hull[i]) {
        match orient(site(first).at, site(second).at, sites[i].at).cmp(&0) {
            Ordering::Less => right.push(i),
            Ordering::Greater => left.push(i),
            Ordering::Equal => inside.push(i),
        }
    }
    let wrap = |from: usize, to: usize| if to > from { to } else { to + n };
    let mut arcs: SmallVec<[(usize, usize, SmallVec<[usize; 8]>); 16]> = smallvec![
        (first, wrap(first, second), right),
        (second, wrap(second, first), left)
    ];
    let mut kept: SmallVec<[usize; 16]> = smallvec![first, second];
    while let Some((from, to, sliver)) = arcs.pop() {
        let (a, b) = (site(from), site(to));
        let vertices = (from + 1)..to;
        let split = vertices.clone().any(|k| {
            let chord = Chord::of(a, b, site(k));
            chord.beyond(bars, site(k).warm) || chord.deeper(bars, site(k).warm)
        }) || sliver
            .iter()
            .any(|&i| Chord::of(a, b, &sites[i]).deeper(bars, sites[i].warm));
        if !split {
            continue;
        }
        let k = vertices
            .map(|k| (k, Chord::of(a, b, site(k)).score(bars, site(k).warm)))
            .max_by(best)
            .expect(
                "an arc with a site beyond its chord has a vertex: no site lies beyond a hull edge",
            )
            .0;
        kept.push(k);
        let middle = site(k).at;
        let (mut before, mut after): (SmallVec<[usize; 8]>, SmallVec<[usize; 8]>) =
            Default::default();
        for i in sliver {
            if orient(a.at, middle, sites[i].at) < 0 {
                before.push(i);
            } else if orient(middle, b.at, sites[i].at) < 0 {
                after.push(i);
            } else {
                inside.push(i);
            }
        }
        arcs.push((from, k, before));
        arcs.push((k, to, after));
    }
    kept.sort_unstable_by_key(|&k| k % n);
    (kept.iter().map(|&k| hull[k % n]).collect(), inside)
}

/// A site lying below a triangle or span past its gap bar, `n / d` below it.
#[derive(Clone, Copy)]
struct Deeper {
    site: usize,
    n: i128,
    d: i128,
}

/// Of the candidate lists, the candidate furthest past its bar, as its list and its slot there;
/// ties to the lesser identity.
fn deepest<'a>(
    sites: &[Site],
    bars: Bars,
    lists: impl Iterator<Item = &'a SmallVec<[Deeper; 4]>>,
) -> Option<(usize, usize)> {
    let past = |deeper: &Deeper| {
        let bar = i128::from(bars.along(sites[deeper.site].warm));
        (deeper.n - bar * deeper.d, deeper.d)
    };
    lists
        .enumerate()
        .flat_map(|(list, deeper)| {
            deeper
                .iter()
                .enumerate()
                .map(move |(slot, deeper)| (list, slot, deeper))
        })
        .max_by(|x, y| {
            ratio_order(past(x.2), past(y.2))
                .then(sites[y.2.site].identity.cmp(&sites[x.2.site].identity))
        })
        .map(|(list, slot, _)| (list, slot))
}

/// Relief along the line from `a` to `b`, the kept ends, over `on`, the sites on it between them:
/// the lower hull of their gaps along the line, to within the gap tolerance.
fn line(
    sites: &[Site],
    a: usize,
    b: usize,
    on: impl Iterator<Item = usize>,
    bars: Bars,
) -> (SmallVec<[usize; 16]>, u32) {
    let along = |q: usize| dot(sites[a].at, sites[q].at, sites[a].at, sites[b].at);
    let depth = |low: usize, high: usize, q: usize| {
        let (low_at, high_at, at) = (along(low), along(high), along(q));
        let d = high_at - low_at;
        let n = i128::from(sites[low].gap - sites[q].gap) * (high_at - at)
            + i128::from(sites[high].gap - sites[q].gap) * (at - low_at);
        (n > i128::from(bars.along(sites[q].warm)) * d).then_some(Deeper { site: q, n, d })
    };
    // The kept sites in order along the line; span `k` runs from station `k` to `k + 1`.
    let mut stations: SmallVec<[usize; 16]> = smallvec![a, b];
    let mut spans: SmallVec<[SmallVec<[Deeper; 4]>; 8]> =
        smallvec![on.filter_map(|q| depth(a, b, q)).collect()];
    while let Some((span, slot)) = deepest(sites, bars, spans.iter()) {
        let p = spans[span].swap_remove(slot).site;
        stations.insert(span + 1, p);
        let (low, high) = (stations[span], stations[span + 2]);
        let (mut before, mut after): (SmallVec<[Deeper; 4]>, SmallVec<[Deeper; 4]>) =
            Default::default();
        for q in spans[span].drain(..).map(|deeper| deeper.site) {
            if along(q) < along(p) {
                before.extend(depth(low, p, q));
            } else {
                after.extend(depth(p, high, q));
            }
        }
        spans[span] = before;
        spans.insert(span + 1, after);
    }
    let relief = stations.len() as u32 - 2;
    (stations, relief)
}

/// One triangle of a cluster's surface, counter-clockwise.
struct Triangle {
    corners: [usize; 3],
    /// The triangle across the edge opposite each corner; `None` on the outline.
    across: [Option<usize>; 3],
    /// The sites inside it lying below its plane past their gap bar.
    deeper: SmallVec<[Deeper; 4]>,
}

fn rotate<T: Copy>(x: [T; 3], i: usize) -> [T; 3] {
    [x[i], x[(i + 1) % 3], x[(i + 2) % 3]]
}

/// A cluster's kept sites as a triangulated surface over its outline, kept at the lower hull of
/// their gaps by edge flips, each triangle holding its relief candidates.
struct Surface<'a> {
    sites: &'a [Site],
    bars: Bars,
    triangles: SmallVec<[Triangle; 16]>,
    /// The triangles one insertion replaced or created, and the candidates they held.
    touched: SmallVec<[usize; 8]>,
    pool: SmallVec<[usize; 16]>,
}

/// Relief over the kept outline `outline` (counter-clockwise, at least three vertices, convex):
/// returns it with every site relief inserted, and their count.
fn surface(
    sites: &[Site],
    outline: &[usize],
    inside: &[usize],
    bars: Bars,
) -> (SmallVec<[usize; 16]>, u32) {
    let m = outline.len();
    let mut surface = Surface {
        sites,
        bars,
        triangles: (0..m - 2)
            .map(|j| Triangle {
                corners: [outline[0], outline[j + 1], outline[j + 2]],
                across: [None, (j + 3 < m).then_some(j + 1), j.checked_sub(1)],
                deeper: SmallVec::new(),
            })
            .collect(),
        touched: SmallVec::new(),
        pool: SmallVec::new(),
    };
    surface.settle((0..m - 3).map(|j| (j, 1)).collect());
    surface.touched.clear();
    for &q in inside {
        let t = (0..surface.triangles.len())
            .find(|&t| surface.contains(t, q))
            .expect("a site inside the outline lies in one of its triangles");
        surface.judge(t, q);
    }
    let mut kept: SmallVec<[usize; 16]> = outline.iter().copied().collect();
    while let Some((t, slot)) = deepest(
        sites,
        bars,
        surface.triangles.iter().map(|triangle| &triangle.deeper),
    ) {
        let p = surface.triangles[t].deeper.swap_remove(slot).site;
        kept.push(p);
        surface.insert(p, t);
    }
    let relief = (kept.len() - m) as u32;
    (kept, relief)
}

impl Surface<'_> {
    fn at(&self, site: usize) -> [i64; 2] {
        self.sites[site].at
    }

    /// Whether `q` lies in triangle `t`, its edges included.
    fn contains(&self, t: usize, q: usize) -> bool {
        let [a, b, c] = self.triangles[t].corners.map(|corner| self.at(corner));
        let q = self.at(q);
        orient(a, b, q) >= 0 && orient(b, c, q) >= 0 && orient(c, a, q) >= 0
    }

    /// How far `q` lies below the plane of `corners` (counter-clockwise), times twice their area.
    /// The plane extends past the triangle, so this also tests a flip.
    fn below(&self, corners: [usize; 3], q: usize) -> i128 {
        let [a, b, c] = corners;
        let (pa, pb, pc, pq) = (self.at(a), self.at(b), self.at(c), self.at(q));
        let rise = |corner: usize| i128::from(self.sites[corner].gap - self.sites[q].gap);
        rise(a) * orient(pq, pb, pc) + rise(b) * orient(pa, pq, pc) + rise(c) * orient(pa, pb, pq)
    }

    /// Files `q`, which lies in `t`, as a candidate of `t` if it lies below it past its bar.
    fn judge(&mut self, t: usize, q: usize) {
        let corners = self.triangles[t].corners;
        let n = self.below(corners, q);
        let d = orient(
            self.at(corners[0]),
            self.at(corners[1]),
            self.at(corners[2]),
        );
        if n > i128::from(self.bars.along(self.sites[q].warm)) * d {
            self.triangles[t].deeper.push(Deeper { site: q, n, d });
        }
    }

    /// Records `t` as replaced by this insertion and pools its candidates.
    fn touch(&mut self, t: usize) {
        if !self.touched.contains(&t) {
            self.touched.push(t);
            self.pool
                .extend(self.triangles[t].deeper.drain(..).map(|deeper| deeper.site));
        }
    }

    /// The slot of `u`'s edge that it shares with `t`.
    fn slot(&self, u: usize, t: usize) -> usize {
        self.triangles[u]
            .across
            .iter()
            .position(|&across| across == Some(t))
            .expect("neighbours link both ways")
    }

    /// Across the edge `t` shares with `u`: `u`'s corner opposite it, then its neighbours across
    /// its other two edges, in [`rotate`]'s order from that corner.
    fn opposite(&self, u: usize, t: usize) -> (usize, Option<usize>, Option<usize>) {
        let j = self.slot(u, t);
        let [d, _, _] = rotate(self.triangles[u].corners, j);
        let [_, m_b, m_a] = rotate(self.triangles[u].across, j);
        (d, m_b, m_a)
    }

    /// Points `n`'s neighbour link from `old` to `new`.
    fn repoint(&mut self, n: Option<usize>, old: usize, new: usize) {
        if let Some(n) = n {
            let slot = self.slot(n, old);
            self.triangles[n].across[slot] = Some(new);
        }
    }

    fn push(&mut self, corners: [usize; 3], across: [Option<usize>; 3]) -> usize {
        self.triangles.push(Triangle {
            corners,
            across,
            deeper: SmallVec::new(),
        });
        self.touched.push(self.triangles.len() - 1);
        self.triangles.len() - 1
    }

    fn set(&mut self, t: usize, corners: [usize; 3], across: [Option<usize>; 3]) {
        self.triangles[t].corners = corners;
        self.triangles[t].across = across;
    }

    /// Inserts `p`, a candidate of `t`, flips the surface back to the lower hull and refiles the
    /// candidates of every triangle the insertion replaced.
    fn insert(&mut self, p: usize, t: usize) {
        self.touch(t);
        let corners = self.triangles[t].corners.map(|corner| self.at(corner));
        let q = self.at(p);
        let sides = [
            orient(corners[1], corners[2], q),
            orient(corners[2], corners[0], q),
            orient(corners[0], corners[1], q),
        ];
        let edges = match sides.iter().position(|&side| side == 0) {
            None => self.split_triangle(t, p),
            Some(i) => self.split_edge(t, i, p),
        };
        self.settle(edges);
        let (mut touched, mut pool) = (
            core::mem::take(&mut self.touched),
            core::mem::take(&mut self.pool),
        );
        for q in pool.drain(..) {
            let t = touched
                .iter()
                .copied()
                .find(|&t| self.contains(t, q))
                .expect("a candidate lies in the triangles that replaced its own");
            self.judge(t, q);
        }
        touched.clear();
        // Back for the next insertion, their buffers kept.
        (self.touched, self.pool) = (touched, pool);
    }

    /// Splits `t` at `p`, inside it, into three; returns their edges opposite `p`.
    fn split_triangle(&mut self, t: usize, p: usize) -> SmallVec<[(usize, usize); 8]> {
        let [v0, v1, v2] = self.triangles[t].corners;
        let [n0, n1, n2] = self.triangles[t].across;
        let (t1, t2) = (self.triangles.len(), self.triangles.len() + 1);
        self.set(t, [v0, v1, p], [Some(t1), Some(t2), n2]);
        self.push([v1, v2, p], [Some(t2), Some(t), n0]);
        self.push([v2, v0, p], [Some(t), Some(t1), n1]);
        self.repoint(n0, t, t1);
        self.repoint(n1, t, t2);
        smallvec![(t, 2), (t1, 2), (t2, 2)]
    }

    /// Splits `t` at `p`, on its edge opposite corner `i`, and the triangle across that edge;
    /// returns the new triangles' edges opposite `p`.
    fn split_edge(&mut self, t: usize, i: usize, p: usize) -> SmallVec<[(usize, usize); 8]> {
        let [c, a, b] = rotate(self.triangles[t].corners, i);
        let [u, n_a, n_b] = rotate(self.triangles[t].across, i);
        let tb = self.triangles.len();
        let Some(u) = u else {
            // On the outline: two triangles.
            self.set(t, [c, a, p], [None, Some(tb), n_b]);
            self.push([c, p, b], [None, n_a, Some(t)]);
            self.repoint(n_a, t, tb);
            return smallvec![(t, 2), (tb, 1)];
        };
        self.touch(u);
        let (d, m_b, m_a) = self.opposite(u, t);
        let ua = tb + 1;
        self.set(t, [c, a, p], [Some(ua), Some(tb), n_b]);
        self.push([c, p, b], [Some(u), n_a, Some(t)]);
        self.set(u, [d, b, p], [Some(tb), Some(ua), m_a]);
        self.push([d, p, a], [Some(t), m_b, Some(u)]);
        self.repoint(n_a, t, tb);
        self.repoint(m_b, u, ua);
        smallvec![(t, 2), (tb, 1), (u, 2), (ua, 1)]
    }

    /// Flips edges until each one in `edges`, and each one a flip exposes, is locally lower: the
    /// corner across it lies on or above the plane of the triangle on this side. A flip needs a
    /// strictly convex quadrilateral; one that has none stays, its surface above the hull there.
    /// Each flip strictly lowers the surface, so the flips end.
    fn settle(&mut self, mut edges: SmallVec<[(usize, usize); 8]>) {
        while let Some((t, i)) = edges.pop() {
            if let Some(u) = self.flip(t, i) {
                edges.extend([(t, 0), (t, 2), (u, 0), (u, 2)]);
            }
        }
    }

    /// Flips the edge of `t` opposite corner `i` if the corner across it lies below `t`'s plane
    /// and the quadrilateral is strictly convex; returns the triangle across, now beside `t`.
    fn flip(&mut self, t: usize, i: usize) -> Option<usize> {
        // An outline edge has nothing across it.
        let u = self.triangles[t].across[i]?;
        let [c, a, b] = rotate(self.triangles[t].corners, i);
        let [_, n_a, n_b] = rotate(self.triangles[t].across, i);
        let (d, m_b, m_a) = self.opposite(u, t);
        if self.below([c, a, b], d) <= 0
            || orient(self.at(c), self.at(a), self.at(d)) <= 0
            || orient(self.at(d), self.at(b), self.at(c)) <= 0
        {
            return None;
        }
        self.touch(t);
        self.touch(u);
        self.set(t, [c, a, d], [m_b, Some(u), n_b]);
        self.set(u, [d, b, c], [n_a, Some(t), m_a]);
        self.repoint(m_b, u, t);
        self.repoint(n_a, t, u);
        Some(u)
    }
}

/// Resolution: below this many body-pair groups in a step the pass reduces them on its own
/// thread, a task scope costing about as much as reducing a few groups. The 0.7 fork's floor, not
/// re-measured on 0.8.
pub(crate) const PARALLEL_GROUPS: usize = 8;

/// Installs the pass and its counters.
pub(super) fn plugin(app: &mut App) {
    app.init_resource::<ReductionCounts>();
    app.get_schedule_mut(PhysicsSchedule)
        .expect("avian_ext::plugin is added after Avian's PhysicsPlugins")
        .add_systems(reduce_contacts.in_set(NarrowPhaseSystems::Last));
}

/// How fast `body`, of sleep threshold `rest`, closes on another where it lands rather than rests,
/// m/s: a static body lands on nothing, so a pair lands at the other's speed.
pub(super) fn landing_speed(
    body: &RigidBody,
    rest: Option<&SleepThreshold>,
    unit: &PhysicsLengthUnit,
) -> f32 {
    if body.is_static() {
        return f32::INFINITY;
    }
    let rest =
        rest.expect("a marked body carries a `SleepThreshold`: `ReducibleContacts` requires it");
    rest.linear * unit.0
}

/// One collider pair's manifolds, taken out of the contact graph for its body pair's reduction.
pub(crate) struct Taken {
    /// The two bodies, lesser entity first: the group key.
    bodies: (Entity, Entity),
    /// Where the manifolds return: an index into the active pairs.
    pair_index: usize,
    /// The pair's manifold count as the narrow phase left it.
    raw_count: usize,
    manifolds: PairManifolds,
}

impl Borrow<PairManifolds> for Taken {
    fn borrow(&self) -> &PairManifolds {
        &self.manifolds
    }
}

impl BorrowMut<PairManifolds> for Taken {
    fn borrow_mut(&mut self) -> &mut PairManifolds {
        &mut self.manifolds
    }
}

/// The pass. Runs after Avian's narrow phase has regenerated the manifolds and queued its status
/// changes, before the solver drains the queue. Groups own disjoint pairs and reduce in parallel;
/// their effects (the manifolds put back, the queue corrections) commit in pair order.
///
/// A pair left with no manifold is found anew in the next step whatever Avian would keep
/// (`super::narrow_phase`): it would give its bodies nothing however they came to lie.
///
/// Each group's gap tolerance follows the soft-contact coefficients its pair solves with: Avian's
/// `non_dynamic` ones where one of the two bodies is not dynamic, its `dynamic` ones otherwise
/// (`ContactConstraint::generate`; no body here carries a `Dominance`). Those coefficients follow
/// the step: ω = 2π·1.5·min(1/(2dt), 0.25/h), doubled for `non_dynamic`
/// (`update_contact_softness`), so between dynamic bodies τ_g is 0.11 mm at 64 Hz × 6 and 0.43 mm
/// at 32 Hz × 6, and a quarter of that against a static or kinematic body (DERIVED).
///
/// The queue correction: Avian queued each touching pair's manifold count change against last
/// step's reduced count. A pair whose count the pass changed has its change folded into that
/// entry, the entry dropped at zero, or a new entry where Avian queued none; never a second entry,
/// whose flush would push constraints for manifolds the pair no longer has. A pair starting to
/// generate constraints needs none: the flush reads its reduced count.
#[expect(
    clippy::too_many_arguments,
    reason = "a system reading the contact graph and queue, the marked bodies, the soft-contact coefficients, substep, gravity and unit, and writing the counts"
)]
pub(crate) fn reduce_contacts(
    mut graph: ResMut<ContactGraph>,
    mut queue: ResMut<ContactStatusChangeQueue>,
    bodies: Query<(&RigidBody, &SleepThreshold), With<ReducibleContacts>>,
    softness: Res<ContactSoftnessCoefficients>,
    substep: Res<Time<Substeps>>,
    gravity: Res<Gravity>,
    unit: Res<PhysicsLengthUnit>,
    mut counts: ResMut<ReductionCounts>,
    mut taken: Local<Vec<Taken>>,
) {
    *counts = ReductionCounts::default();
    // A marked body's landing speed and whether it is dynamic; `None` for any other body.
    let marked = |body: Entity| {
        (bodies.get(body).ok()).map(|(rigid_body, rest)| {
            let lands = landing_speed(rigid_body, Some(rest), &unit);
            (lands, rigid_body.is_dynamic())
        })
    };
    for (pair_index, pair) in graph.active_pairs_mut().iter_mut().enumerate() {
        // A standalone collider has no body to pair.
        let Some((body1, body2)) = pair.body1.zip(pair.body2) else {
            continue;
        };
        if pair.manifolds.is_empty()
            || !pair.is_touching()
            || !pair.generates_constraints()
            || pair.flags.contains(ContactPairFlags::MODIFY_CONTACTS)
            || marked(body1).is_none()
            || marked(body2).is_none()
        {
            continue;
        }
        let manifolds = core::mem::take(&mut pair.manifolds);
        taken.push(Taken {
            bodies: (body1.min(body2), body1.max(body2)),
            pair_index,
            raw_count: manifolds.len(),
            manifolds: PairManifolds {
                colliders: (
                    pair.collider1.min(pair.collider2),
                    pair.collider1.max(pair.collider2),
                ),
                reversed: body2 < body1,
                manifolds,
            },
        });
    }
    if taken.is_empty() {
        return;
    }
    taken.sort_unstable_by_key(|entry| (entry.bodies, entry.manifolds.colliders));

    let tolerance =
        |coefficients| gap_tolerance(gravity.0.length(), coefficients, substep.delta_secs());
    let (dynamic, non_dynamic) = (tolerance(softness.dynamic), tolerance(softness.non_dynamic));
    let mut groups: Vec<(f32, ReductionStep, &mut [Taken])> = taken
        .chunk_by_mut(|a, b| a.bodies == b.bodies)
        .map(|group| {
            let [first, second] = [group[0].bodies.0, group[0].bodies.1]
                .map(|body| marked(body).expect("a taken pair's bodies are marked"));
            let step = ReductionStep {
                length_unit: unit.0,
                gap_tolerance: if first.1 == second.1 {
                    dynamic
                } else {
                    non_dynamic
                },
            };
            (first.0.min(second.0), step, group)
        })
        .collect();
    let reduce = |groups: &mut [(f32, ReductionStep, &mut [Taken])]| {
        groups.iter_mut().fold(
            ReductionCounts::default(),
            |mut sum, (rest_speed, step, group)| {
                sum += reduce_body_pair(group, *rest_speed, *step);
                sum
            },
        )
    };
    let totals = if groups.len() < PARALLEL_GROUPS {
        vec![reduce(&mut groups)]
    } else {
        groups.par_splat_map_mut(ComputeTaskPool::get(), None, |_, chunk| reduce(chunk))
    };
    for total in totals {
        *counts += total;
    }

    // Commit in pair order: the manifolds, then each changed count against the queue.
    taken.sort_unstable_by_key(|entry| entry.pair_index);
    let pairs = graph.active_pairs_mut();
    let mut corrections: Vec<(ContactId, Entity, Entity, i32)> = Vec::new();
    for entry in taken.drain(..) {
        let pair = &mut pairs[entry.pair_index];
        let delta = entry.manifolds.manifolds.len() as i32 - entry.raw_count as i32;
        pair.manifolds = entry.manifolds.manifolds;
        if pair.manifolds.is_empty() {
            pair.recycling_cache = None;
        }
        if delta != 0 {
            let (body1, body2) = pair.body1.zip(pair.body2).expect("taken with both bodies");
            corrections.push((pair.contact_id, body1, body2, delta));
        }
    }
    let mut by_contact: Vec<usize> = (0..corrections.len()).collect();
    by_contact.sort_unstable_by_key(|&i| corrections[i].0);
    let mut queued = vec![false; corrections.len()];
    queue.retain_mut(|change| {
        let (contact, upstream) = match change {
            ContactStatusChange::StartedGeneratingConstraints(contact) => (*contact, None),
            ContactStatusChange::ManifoldCountChanged { contact, delta, .. } => {
                (*contact, Some(delta))
            }
            ContactStatusChange::StoppedGeneratingConstraints { .. } => return true,
        };
        let Ok(at) = by_contact.binary_search_by_key(&contact, |&i| corrections[i].0) else {
            // A pair the pass left unchanged.
            return true;
        };
        let correction = by_contact[at];
        queued[correction] = true;
        match upstream {
            None => true,
            Some(delta) => {
                *delta += corrections[correction].3;
                *delta != 0
            }
        }
    });
    for (&(contact, body1, body2, delta), queued) in corrections.iter().zip(queued) {
        if !queued {
            queue.push(ContactStatusChange::ManifoldCountChanged {
                contact,
                body1,
                body2,
                delta,
            });
        }
    }
}
