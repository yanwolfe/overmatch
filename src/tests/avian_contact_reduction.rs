//! Guards for body-pair contact reduction, the game's pass on Avian
//! (`crate::avian_ext::contact_reduction`; fork: `OVERMATCH_PATCH.md`, "Body-pair contact
//! reduction"). The game's environment destruction relies on it to keep two pieces' many hull pairs
//! from each costing the solver a manifold, and its piles to rest and sleep on what it keeps; game
//! state only. The grids, boxes, legs and poses are fixture data: any spread of hull pairs
//! exercises the same law.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use avian3d::collision::contact_types::{ContactId, PackedFeatureId};
use avian3d::dynamics::solver::constraint_graph::ConstraintGraph;
use avian3d::dynamics::solver::{ContactSoftnessCoefficients, SolverConfig};
use avian3d::prelude::*;
use bevy::prelude::*;

use crate::avian_ext::contact_reduction::{
    HULL_TOLERANCE, MAX_NORMALS, PARALLEL_GROUPS, PairManifolds, QUANTUM, ReducibleContacts,
    ReductionCounts, ReductionStep, gap_tolerance, reduce_body_pair,
};

/// Fixture: Avian's default rest speed, m/s.
const REST: f32 = 0.15;

/// The owner's gap tolerances between two dynamic bodies, and of one on a body that is not:
/// [`gap_tolerance`] over the soft-contact coefficients, gravity and substep of a physics app at the
/// owner's step.
fn owner_tolerances() -> [f32; 2] {
    static TOLERANCES: std::sync::OnceLock<[f32; 2]> = std::sync::OnceLock::new();
    *TOLERANCES.get_or_init(|| {
        let mut app = app();
        steps(&mut app, 2);
        let world = app.world();
        let softness = world.resource::<ContactSoftnessCoefficients>();
        [softness.dynamic, softness.non_dynamic].map(|softness| {
            gap_tolerance(
                world.resource::<Gravity>().0.length(),
                softness,
                world.resource::<Time<Substeps>>().delta_secs(),
            )
        })
    })
}

/// [`owner_tolerances`] between two dynamic bodies.
fn owner_tolerance() -> f32 {
    owner_tolerances()[0]
}

/// The reducer's step in unit lengths at `gap_tolerance`.
fn at_tolerance(gap_tolerance: f32) -> ReductionStep {
    ReductionStep {
        length_unit: 1.0,
        gap_tolerance,
    }
}

/// The reducer's step at the owner's gap tolerance.
fn step() -> ReductionStep {
    at_tolerance(owner_tolerance())
}

fn point(at: Vec3, depth: f32) -> ContactPoint {
    ContactPoint::new(at, at, at, depth)
}

/// A square patch of four points about `centre` with one normal, as a hull pair produces.
fn patch(centre: Vec3, normal: Vec3, half: f32, depth: f32) -> ContactManifold {
    let (a, b) = normal.any_orthonormal_pair();
    let corners = [a + b, a - b, -a - b, -a + b].map(|corner| point(centre + corner * half, depth));
    ContactManifold::new(corners, normal)
}

/// A rectangle of four coplanar points in the XZ plane, facing up.
fn flat_patch(centre: Vec3, half: f32, depth: f32) -> ContactManifold {
    let corners = [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)]
        .map(|(x, z)| point(centre + Vec3::new(x, 0.0, z) * half, depth));
    ContactManifold::new(corners, Vec3::Y)
}

fn lone(at: Vec3, depth: f32) -> ContactManifold {
    ContactManifold::new([point(at, depth)], Vec3::Y)
}

fn entity(raw: u32) -> Entity {
    Entity::from_raw_u32(raw).expect("a fixture id")
}

/// One collider pair per manifold, the n-th holding collider ids `n` and `n + 1000`.
fn pairs_of(manifolds: impl IntoIterator<Item = ContactManifold>) -> Vec<PairManifolds> {
    manifolds
        .into_iter()
        .enumerate()
        .map(|(n, manifold)| PairManifolds {
            colliders: (entity(n as u32 + 1), entity(n as u32 + 1001)),
            reversed: false,
            manifolds: vec![manifold],
        })
        .collect()
}

/// One collider pair per point, each a lone upward contact.
fn lone_pairs(points: &[ContactPoint]) -> Vec<PairManifolds> {
    lone_pairs_along(points, Vec3::Y)
}

/// One collider pair per point, as [`pairs_of`] numbers them, each a lone contact along `normal`.
fn lone_pairs_along(points: &[ContactPoint], normal: Vec3) -> Vec<PairManifolds> {
    pairs_of(
        points
            .iter()
            .map(|&point| ContactManifold::new([point], normal)),
    )
}

/// Fixture: a normal off every axis, about 22° off +Y.
fn off_axis() -> Vec3 {
    Vec3::new(0.3, 0.9, -0.2).normalize()
}

fn reduce(pairs: &mut [PairManifolds]) {
    reduce_body_pair(pairs, REST, step());
}

/// Four lone resting points at the corners of a square `half` across each way.
fn corners(half: f32) -> impl Iterator<Item = ContactManifold> {
    [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)]
        .into_iter()
        .map(move |(x, z)| lone(Vec3::new(x, 0.0, z) * half, 0.0))
}

fn kept(pairs: &[PairManifolds]) -> impl Iterator<Item = &ContactPoint> {
    pairs
        .iter()
        .flat_map(|pair| &pair.manifolds)
        .flat_map(|manifold| &manifold.points)
}

fn count(pairs: &[PairManifolds]) -> usize {
    kept(pairs).count()
}

fn kept_at(pairs: &[PairManifolds], at: Vec3) -> bool {
    kept(pairs).any(|p| p.point == at)
}

/// The first collider of every pair that kept a point, in order.
fn holders(pairs: &[PairManifolds]) -> Vec<Entity> {
    let mut held: Vec<Entity> = pairs
        .iter()
        .filter(|pair| !pair.manifolds.is_empty())
        .map(|pair| pair.colliders.0)
        .collect();
    held.sort();
    held
}

/// Sets every point of `manifold` as having carried load last step.
fn carried(manifold: ContactManifold) -> ContactManifold {
    carrying(manifold, 1.0)
}

/// Sets every point of `manifold` as having carried `impulse` last step.
fn carrying(mut manifold: ContactManifold, impulse: f32) -> ContactManifold {
    for point in &mut manifold.points {
        point.warm_start_normal_impulse = impulse;
    }
    manifold
}

/// Quanta a bar may exceed its tolerance by: the reducer rounds each half bar to the nearest
/// quantum.
const SLACK: f64 = 1.0;

/// Quanta a point of a cluster turned off +Y lies, in the reducer's frame, from where the unturned
/// lattice puts it: the reducer rounds each position to the nearest quantum (0.71 at most) after an
/// `f32` turn and an `f32` frame (under a quantum within 2 m of the origin) (DERIVED). Gaps do not
/// move.
const DRIFT: i64 = 2;

/// `length` moved to the nearest point of the quantum lattice.
fn snap(length: f32) -> f32 {
    (length / QUANTUM).round() * QUANTUM
}

/// A point in quanta: x and z across the normal, then its gap, −penetration.
type Lattice = [i64; 3];

/// `point` in quanta. The fixtures put every point on the quantum lattice, so this is exact and the
/// checker reads the very geometry the reducer selects on.
fn lattice(point: &ContactPoint) -> Lattice {
    let quanta = |length: f32| {
        let quanta = length / QUANTUM;
        assert_eq!(
            quanta,
            quanta.round(),
            "fixture: {length} m lies on the lattice"
        );
        quanta as i64
    };
    [
        quanta(point.point.x),
        quanta(point.point.z),
        quanta(-point.penetration),
    ]
}

/// Twice the signed area of `a`, `b`, `c` across the normal: positive counter-clockwise.
fn area(a: Lattice, b: Lattice, c: Lattice) -> i128 {
    i128::from(b[0] - a[0]) * i128::from(c[1] - a[1])
        - i128::from(b[1] - a[1]) * i128::from(c[0] - a[0])
}

/// A place across the normal, exactly: `x / over` quanta.
#[derive(Clone, Copy)]
struct Place {
    x: [i128; 2],
    over: i128,
}

/// How far `q` lies from the segment from `a` to `b`, in quanta, and the segment's nearest place.
fn nearest(a: Lattice, b: Lattice, q: Lattice) -> (f64, Place) {
    let ab = [0, 1].map(|axis| i128::from(b[axis] - a[axis]));
    let over = (ab[0] * ab[0] + ab[1] * ab[1]).max(1);
    let along = (i128::from(q[0] - a[0]) * ab[0] + i128::from(q[1] - a[1]) * ab[1]).clamp(0, over);
    let x = [0, 1].map(|axis| i128::from(a[axis]) * over + along * ab[axis]);
    let [dx, dz] = [0, 1].map(|axis| x[axis] as f64 / over as f64 - q[axis] as f64);
    (dx.hypot(dz), Place { x, over })
}

/// A kept set's lower hull, read independently of the reducer and exactly: its outline, and its
/// height ([`LowerHull::height`]), never the reducer's own triangulation.
struct LowerHull {
    kept: Vec<Lattice>,
    outline: Vec<Lattice>,
    /// The slopes at which [`LowerHull::height`] can peak, each `[n₀, n₁] / over`: of a plane
    /// through three kept points, of one through two and flat along an axis, and flat.
    slopes: Vec<([i128; 2], i128)>,
}

impl LowerHull {
    fn of(kept: Vec<Lattice>) -> Self {
        let mut sorted = kept.clone();
        sorted.sort_unstable();
        let mut outline: Vec<Lattice> = Vec::new();
        for chain in [sorted.clone(), sorted.iter().rev().copied().collect()] {
            let start = outline.len();
            for p in chain {
                while outline.len() >= start + 2
                    && area(outline[outline.len() - 2], outline[outline.len() - 1], p) <= 0
                {
                    outline.pop();
                }
                outline.push(p);
            }
            outline.pop();
        }
        if outline.is_empty() {
            outline = kept.clone();
        }
        let mut slopes = vec![([0, 0], 1)];
        for (i, &a) in kept.iter().enumerate() {
            for (j, &b) in kept.iter().enumerate().skip(i + 1) {
                let rise = i128::from(b[2] - a[2]);
                for axis in 0..2 {
                    let run = i128::from(b[axis] - a[axis]);
                    if run != 0 {
                        let mut n = [0, 0];
                        n[axis] = rise * run.signum();
                        slopes.push((n, run.abs()));
                    }
                }
                for &c in &kept[j + 1..] {
                    let det = area(a, b, c);
                    if det != 0 {
                        let [rb, rc] = [b, c].map(|p| i128::from(p[2] - a[2]));
                        let [db, dc] =
                            [b, c].map(|p| [0, 1].map(|axis| i128::from(p[axis] - a[axis])));
                        let n = [rb * dc[1] - rc * db[1], db[0] * rc - dc[0] * rb];
                        slopes.push((n.map(|n| n * det.signum()), det.abs()));
                    }
                }
            }
        }
        Self {
            kept,
            outline,
            slopes,
        }
    }

    /// How far `q` lies outside the kept outline, and below the kept lower hull at the outline's
    /// nearest place, read at its least within `shift` quanta each way; both in quanta.
    fn measure(&self, q: Lattice, shift: i64) -> (f64, f64) {
        let n = self.outline.len();
        let edge = |k: usize| (self.outline[k], self.outline[(k + 1) % n]);
        let (across, at) = if n >= 3
            && (0..n).all(|k| {
                let (a, b) = edge(k);
                area(a, b, q) >= 0
            }) {
            let x = [q[0], q[1]].map(i128::from);
            (0.0, Place { x, over: 1 })
        } else {
            (0..n)
                .map(|k| {
                    let (a, b) = edge(k);
                    nearest(a, b, q)
                })
                .min_by(|x, y| x.0.total_cmp(&y.0))
                .expect("a kept set holds a point")
        };
        (across, self.height(at, shift) - q[2] as f64)
    }

    /// The hull's least height within `shift` quanta each way of `at`, a place in the outline: by
    /// duality, the most that a plane with every kept point on or above it reaches at `at`, less
    /// `shift` times the sizes of its two slopes. That is concave and piecewise linear in the
    /// slope, so it peaks at one of [`LowerHull::slopes`].
    fn height(&self, at: Place, shift: i64) -> f64 {
        self.slopes
            .iter()
            .map(|&(n, over)| {
                // The plane at `at`, times `scale`: its lowest through any kept point.
                let scale = over * at.over;
                let lowest = self
                    .kept
                    .iter()
                    .map(|&p| {
                        let run = |axis: usize| at.x[axis] - i128::from(p[axis]) * at.over;
                        i128::from(p[2]) * scale + n[0] * run(0) + n[1] * run(1)
                    })
                    .min()
                    .expect("a kept set holds a point");
                let tilt = i128::from(shift) * (n[0].abs() + n[1].abs()) * at.over;
                (lowest - tilt) as f64 / scale as f64
            })
            .fold(f64::MIN, f64::max)
    }
}

/// Asserts the law's bound over `pairs`, made by [`lone_pairs_along`] from `all` (normal +Y) or
/// from a turned copy and reduced: every point lies within [`HULL_TOLERANCE`] of the kept outline
/// and no further than `along` below the kept lower hull at the outline's nearest place, read on
/// `all`'s lattice, give or take [`SLACK`].
///
/// A turned copy reaches the reducer up to `drift` quanta off that lattice, gaps unmoved. Across,
/// a point and the chord the reducer measured it from each move by `drift`. Along, the hull's
/// height is not continuous in the kept positions: at an outline edge with a kept point a fraction
/// of a quantum inside it, the height is the edge's chord, and that fraction inward it falls to
/// the point's gap, so a sub-quantum move can shift it by the gaps' whole spread. So the height is
/// read at its least within `4 * drift` each way: the combination of kept points the reducer
/// holds a point within `along` of moves by `drift`, the point by `drift`, and the point's nearest
/// place in the outline by up to `2 * drift` more (DERIVED, for outline edges far longer than the
/// across tolerance).
fn assert_within(
    all: &[ContactPoint],
    pairs: &[PairManifolds],
    along: f32,
    drift: i64,
    case: &str,
) {
    // Point `n`'s pair is the one of collider `n + 1`; reduction reorders the pairs.
    let held = |n: usize| {
        pairs
            .iter()
            .any(|pair| pair.colliders.0 == entity(n as u32 + 1) && !pair.manifolds.is_empty())
    };
    let hull = LowerHull::of(
        (0..all.len())
            .filter(|&n| held(n))
            .map(|n| lattice(&all[n]))
            .collect(),
    );
    let quantum = f64::from(QUANTUM);
    for point in all {
        let (across, under) = hull.measure(lattice(point), 4 * drift);
        assert!(
            across <= f64::from(HULL_TOLERANCE) / quantum + SLACK + 2.0 * drift as f64,
            "{case}: {} lies {} m outside the kept outline",
            point.point,
            across * quantum
        );
        assert!(
            under <= f64::from(along) / quantum + SLACK,
            "{case}: {} lies {} m below the kept hull",
            point.point,
            under * quantum
        );
    }
}

/// Fixture: a cheap deterministic spread over `n` choices.
fn pick(i: usize, salt: usize, n: usize) -> usize {
    ((i.wrapping_mul(2_654_435_761) ^ salt.wrapping_mul(0x9E37_79B9)).wrapping_mul(2_246_822_519)
        >> 7)
        % n
}

/// Fixture: lone upward contacts on an `nx` by `nz` grid at `spacing` about the origin, each its
/// own collider pair: gaps spread over 0, ±τ/2 and ±2τ (`salt` picks), tilted by `tilt` (gap change
/// per metre along x and z), the grid turned `twist` about the normal, about a third of the points
/// warm, and every point closing or opening at a rigid rock of `rock` rad/s about the z axis;
/// positions and gaps snapped to the quantum lattice.
#[derive(Clone, Copy, Debug)]
struct Grid {
    nx: usize,
    nz: usize,
    spacing: f32,
    salt: usize,
    tilt: [f32; 2],
    twist: f32,
    rock: f32,
}

impl Grid {
    fn points(self, tolerance: f32) -> Vec<ContactPoint> {
        let heights = [0.0, 0.5, -0.5, 2.0, -2.0];
        let turn = Quat::from_rotation_y(self.twist);
        let centred = |i: usize, n: usize| (i as f32 - (n - 1) as f32 / 2.0) * self.spacing;
        (0..self.nx * self.nz)
            .map(|i| {
                let (x, z) = (centred(i % self.nx, self.nx), centred(i / self.nx, self.nz));
                let depth = heights[pick(i, self.salt, heights.len())] * tolerance
                    + self.tilt[0] * x
                    + self.tilt[1] * z;
                let at = turn * Vec3::new(x, 0.0, z);
                let mut contact = point(Vec3::new(snap(at.x), 0.0, snap(at.z)), snap(depth));
                contact.normal_speed = self.rock * x;
                if pick(i, self.salt + 1, 3) == 0 {
                    contact.warm_start_normal_impulse = 1.0;
                }
                contact
            })
            .collect()
    }
}

/// Whatever a cluster's shape, tilt, turn, warm set and rocking, every point lies within
/// [`HULL_TOLERANCE`] of the kept outline and within the gap tolerance below the kept lower hull,
/// read independently of the reducer; at zero gravity, below it by no more than rounding. The grid
/// of one row reduces along its line. Each grid is also reduced turned onto a normal off every axis
/// (fixture), which puts the reducer's projection into its own frame and its rounding under the
/// checker, read on the unturned lattice. Who relies on it: a pile on reduced pairs rests
/// where it would on all of them, to within what the solver resolves. A mutant dropping a
/// lower-hull vertex, keeping only the outline, or building the hull on gaps advanced by their
/// closing speed breaks it.
#[test]
fn every_point_lies_within_the_tolerances_of_the_kept_hull() {
    for tolerance in [owner_tolerance(), 0.0] {
        for (nx, nz, spacing) in [(4, 4, 0.5), (7, 7, 0.3), (12, 3, 0.2), (12, 1, 0.25)] {
            // A turned row is a thin outline, which the reducer measures along its line and the
            // checker across it too; the row stays straight and the strips cover thin outlines.
            let twists: &[f32] = if nz == 1 { &[0.0] } else { &[0.0, 0.37] };
            for salt in 0..3 {
                for tilt in [[0.0, 0.0], [0.03, -0.02]] {
                    for &twist in twists {
                        for rock in [0.0, 0.1] {
                            let grid = Grid {
                                nx,
                                nz,
                                spacing,
                                salt,
                                tilt,
                                twist,
                                rock,
                            };
                            let all = grid.points(tolerance);
                            for (normal, drift) in [(Vec3::Y, 0), (off_axis(), DRIFT)] {
                                let turn = Quat::from_rotation_arc(Vec3::Y, normal);
                                let turned: Vec<ContactPoint> = all
                                    .iter()
                                    .map(|&point| ContactPoint {
                                        point: turn * point.point,
                                        ..point
                                    })
                                    .collect();
                                let mut pairs = lone_pairs_along(&turned, normal);
                                reduce_body_pair(&mut pairs, REST, at_tolerance(tolerance));
                                assert_within(
                                    &all,
                                    &pairs,
                                    tolerance,
                                    drift,
                                    &format!("{grid:?} along {normal} at {tolerance} m"),
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The kept set is a function of the contacts' shape alone: tilting the pair (an affine change of
/// every gap), turning it about the normal, or rocking it (the closing speeds of a rigid motion,
/// opening on one side) keeps the same points. Fixture: a flat 5×5 grid 2 m across with one point
/// on the rock's zero line 2τ deeper and two points 3τ higher, every point past or short of its
/// bar by at least τ, so rounding decides nothing. Who relies on it: warm-start continuity, which
/// a pile needs to sleep; a kept set that moved with a sway would hand the solver cold points
/// every step. A mutant building the hull on gaps advanced by a step of closing speed lowers the
/// surface at the zero line by half the closing edge's advance, more than τ by the asserted
/// precondition, and drops the deep point in the rocking cases.
#[test]
fn the_kept_set_ignores_tilt_turn_and_closing_speed() {
    let tolerance = owner_tolerance();
    // Fixture: the rock's rate, rad/s about the grid's z axis, and the grid's half width, m.
    let (rocking, half) = (0.1, 1.0);
    let hidden = rocking * half * crate::sim_tick::SIM_STEP.dt() / 2.0;
    assert!(
        hidden > tolerance,
        "fixture: a step of rocking hides {hidden} m at the zero line, within τ = {tolerance} m"
    );
    let build = |tilt: [f32; 2], twist: f32, rock: f32| {
        let turn = Quat::from_rotation_y(twist);
        let points: Vec<ContactPoint> = (0..25)
            .map(|i| {
                let (x, z) = ((i % 5) as f32 * 0.5 - half, (i / 5) as f32 * 0.5 - half);
                let relief = match i {
                    17 => 2.0,
                    6 | 13 => -3.0,
                    _ => 0.0,
                };
                let depth = relief * tolerance + tilt[0] * x + tilt[1] * z;
                let mut contact = point(turn * Vec3::new(x, 0.0, z), depth);
                contact.normal_speed = rock * x;
                contact
            })
            .collect();
        let mut pairs = lone_pairs(&points);
        reduce(&mut pairs);
        holders(&pairs)
    };
    let still = build([0.0, 0.0], 0.0, 0.0);
    assert_eq!(still.len(), 5, "fixture: four corners and the deep point");
    for (tilt, twist, rock) in [
        ([0.03, -0.02], 0.0, 0.0),
        ([0.0, 0.0], FRAC_PI_2, 0.0),
        ([0.0, 0.0], PI, 0.0),
        ([0.0, 0.0], 0.37, 0.0),
        ([0.0, 0.0], 0.0, rocking),
        ([0.03, -0.02], 0.37, rocking),
    ] {
        assert_eq!(
            build(tilt, twist, rock),
            still,
            "tilt {tilt:?}, turn {twist} rad, rock {rock} rad/s"
        );
    }
}

/// Exact predicates make a tie exact: on a tilted seam whose points are coplanar, two equal dimples
/// tie and the one of lesser identity is kept, in every frame. Fixture: a 5×5 grid on the quantum
/// lattice at about 0.3 m, tilted by whole quanta per step, so its points are exactly coplanar
/// while their products are not round in floating point; two interior points a diagonal step
/// apart, 1.5τ deeper; whichever goes in first leaves the other 0.75τ below the surface, so one is
/// kept. Turned by quarter turns and mirrored, all exact, which moves the triangle each dimple is
/// measured in, the pair keeps the same points. Who relies on it: warm-start continuity, as above;
/// a selection that rounding decides moves with the bodies' pose. A mutant with floating-point
/// predicates breaks it.
#[test]
fn a_near_coplanar_seam_selects_alike_in_every_frame() {
    let deep = snap(1.5 * owner_tolerance());
    let step = snap(0.3);
    let rise = [7919.0 * QUANTUM, -3803.0 * QUANTUM];
    let build = |frame: fn(f32, f32) -> (f32, f32)| {
        let points: Vec<ContactPoint> = (0..25)
            .map(|i| {
                let (column, row) = ((i % 5) as f32 - 2.0, (i / 5) as f32 - 2.0);
                let (x, z) = frame(column * step, row * step);
                let dimple = if i == 11 || i == 17 { deep } else { 0.0 };
                point(
                    Vec3::new(x, 0.0, z),
                    column * rise[0] + row * rise[1] + dimple,
                )
            })
            .collect();
        let mut pairs = lone_pairs(&points);
        reduce(&mut pairs);
        holders(&pairs)
    };
    let frames: [fn(f32, f32) -> (f32, f32); 8] = [
        |x, z| (x, z),
        |x, z| (z, -x),
        |x, z| (-x, -z),
        |x, z| (-z, x),
        |x, z| (-x, z),
        |x, z| (z, x),
        |x, z| (x, -z),
        |x, z| (-z, -x),
    ];
    let still = build(frames[0]);
    assert_eq!(still.len(), 5, "fixture: the corners and one dimple");
    for (k, &frame) in frames.iter().enumerate().skip(1) {
        assert_eq!(build(frame), still, "frame {k}");
    }
}

/// Last step's impulse is hysteresis and nothing else: a warm point enters at half the gap
/// tolerance below the kept surface, a cold one at the whole, and outside that band warmth
/// changes nothing. Fixture: one interior point of a flat square, at depths below, in and above
/// the band. Who relies on it: the solver's warm start, held where noise would trade a point back
/// and forth, while load alone never keeps a point the shape does not need. A mutant keeping every
/// warm point, or letting warmth lower the bar to nothing, breaks the cases outside the band; one
/// without the half breaks the band.
#[test]
fn warmth_moves_only_a_point_inside_the_band() {
    let tolerance = owner_tolerance();
    let inner = Vec3::new(0.2, 0.0, -0.1);
    let kept_at_depth = |depth: f32, warm: bool| {
        let probe = lone(inner, depth * tolerance);
        let probe = if warm { carried(probe) } else { probe };
        let mut pairs = pairs_of(corners(1.0).chain([probe]));
        reduce(&mut pairs);
        kept_at(&pairs, inner)
    };
    for depth in [0.0, 0.25, 1.5] {
        assert_eq!(
            kept_at_depth(depth, true),
            kept_at_depth(depth, false),
            "warmth changed the choice at {depth} τ"
        );
    }
    assert!(kept_at_depth(1.5, false), "a point past the tolerance went");
    assert!(
        kept_at_depth(0.75, true) && !kept_at_depth(0.75, false),
        "inside the band, only a warm point stays"
    );
}

/// A flat seam of many hull pairs costs the solver the corners of its footprint and the points
/// lying below the corners' plane past the gap tolerance; the points along an edge, and an interior
/// point within the tolerance, add no support. Fixture: one interior point 10 mm deeper, then the
/// same point within half the tolerance. A mutant keeping any edge point, losing a corner a body
/// could tip about, or dropping the deep point breaks it.
#[test]
fn a_flat_many_hull_seam_keeps_its_corners_and_what_lies_below_them() {
    let build = |depth: f32| {
        let mut manifolds: Vec<ContactManifold> = (-2..=2)
            .flat_map(|x| {
                (-2..=2).map(move |z| flat_patch(Vec3::new(x as f32, 0.0, z as f32), 0.4, 0.0))
            })
            .collect();
        let at = manifolds[11].points[1].point;
        manifolds[11].points[1] = point(at, depth);
        let mut pairs = pairs_of(manifolds);
        reduce(&mut pairs);
        pairs
    };
    let deep = build(0.01);
    assert_eq!(count(&deep), 5);
    assert!(
        kept_at(&deep, Vec3::new(0.4, 0.0, -1.4)),
        "the deep point was lost"
    );
    for corner in [(2.4, 2.4), (2.4, -2.4), (-2.4, -2.4), (-2.4, 2.4)] {
        assert!(
            kept_at(&deep, Vec3::new(corner.0, 0.0, corner.1)),
            "{corner:?} was lost"
        );
    }
    assert_eq!(count(&build(0.5 * owner_tolerance())), 4);
}

/// The footprint of a compound body is not four-sided in general. Five small coplanar patches
/// place a fifth corner beyond the diamond of the other four, supporting a centre of mass at
/// (1.4, 1.4) that the diamond does not reach (its x+z boundary is about 2.02). A mutant
/// capping points per normal below the hull's vertex count loses that corner and a supported
/// body tips.
#[test]
fn a_footprint_keeps_every_vertex_of_its_hull() {
    let at = |x: f32, z: f32| Vec3::new(x, 0.0, z);
    let mut pairs = pairs_of(
        [
            at(-2.0, 0.0),
            at(2.0, 0.0),
            at(0.0, 2.0),
            at(0.0, -2.0),
            at(1.5, 1.5),
        ]
        .map(|centre| flat_patch(centre, 0.01, 0.0)),
    );
    reduce(&mut pairs);
    let reach = kept(&pairs)
        .map(|p| p.point.x + p.point.z)
        .fold(f32::MIN, f32::max);
    assert!(
        reach > 2.8,
        "the far corner went, footprint reaches x+z {reach}"
    );
    for side in [(-1.0, 0.0), (1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        let reach = kept(&pairs)
            .map(|p| p.point.x * side.0 + p.point.z * side.1)
            .fold(f32::MIN, f32::max);
        assert!(
            reach >= 2.0,
            "a cardinal patch went: {side:?} reaches {reach}"
        );
    }
}

/// Distinct support normals each keep their own contact: a body braced on a floor and two walls
/// must not lose one face to another. A mutant clustering everything under one normal breaks it.
#[test]
fn distinct_support_normals_each_survive() {
    let normals = [Vec3::Y, Vec3::X, Vec3::Z];
    let mut pairs = pairs_of(normals.iter().flat_map(|&normal| {
        (0..4).map(move |step| {
            patch(
                normal * 3.0 + normal.any_orthonormal_vector() * step as f32,
                normal,
                0.4,
                0.0,
            )
        })
    }));
    reduce(&mut pairs);
    for normal in normals {
        let count = pairs
            .iter()
            .flat_map(|pair| &pair.manifolds)
            .filter(|manifold| manifold.normal == normal)
            .map(|manifold| manifold.points.len())
            .sum::<usize>();
        assert!(count >= 3, "{normal:?} kept {count}");
    }
}

/// A group past the normal ceiling is left whole: the ceiling bounds work and may never cost a
/// face, because a shallow face can be the brace that holds a body up. A mutant dropping the
/// thirteenth normal's points, or reducing the first twelve, breaks it.
#[test]
fn past_the_normal_ceiling_a_group_stays_whole() {
    let spokes = (0..=MAX_NORMALS).map(|i| {
        let turn = i as f32 * TAU / (MAX_NORMALS + 1) as f32;
        Vec3::new(turn.cos(), 0.3, turn.sin()).normalize()
    });
    let mut pairs = pairs_of(spokes.flat_map(|normal| {
        (0..3).map(move |step| patch(normal * (2.0 + step as f32), normal, 0.3, 0.0))
    }));
    reduce(&mut pairs);
    assert_eq!(
        count(&pairs),
        (MAX_NORMALS + 1) * 3 * 4,
        "a point past the ceiling was removed"
    );
}

/// A collider pair ordered the other way round reports its normal flipped; the same face must
/// still cluster as one support and an opposite face must not. A mutant that ignores `reversed`
/// breaks one side of this.
#[test]
fn a_reversed_pair_clusters_on_its_oriented_normal() {
    let side = |id: u32, x: f32, reversed: bool, normal: Vec3| PairManifolds {
        colliders: (entity(id), entity(id + 1000)),
        reversed,
        manifolds: vec![{
            let mut manifold = flat_patch(Vec3::X * x, 0.3, 0.0);
            manifold.normal = normal;
            manifold
        }],
    };
    // One face, reported both ways round: its four outer corners and no more.
    let mut pairs = vec![
        side(1, 1.0, false, Vec3::Y),
        side(2, 2.0, true, -Vec3::Y),
        side(3, 3.0, false, Vec3::Y),
        side(4, 4.0, true, -Vec3::Y),
    ];
    reduce(&mut pairs);
    assert_eq!(count(&pairs), 4, "one face became two");
    // A face reported the opposite way is a second support: both keep their corners.
    let mut opposed = vec![
        side(1, 1.0, false, Vec3::Y),
        side(2, 3.0, false, Vec3::Y),
        side(3, 1.0, true, Vec3::Y),
        side(4, 3.0, true, Vec3::Y),
    ];
    reduce(&mut opposed);
    assert_eq!(
        count(&opposed),
        2 * 4,
        "an opposite support was merged into the first"
    );
}

/// One point closing past the rest speed makes the whole body pair a landing for the step, read
/// per chunk by the game's crumble law: every other point survives with it, since the law stops
/// the group at each. A mutant keeping only the closing point, or the hull, breaks it.
#[test]
fn a_landing_point_leaves_the_whole_pair_whole() {
    let mut manifolds: Vec<ContactManifold> = (0..6)
        .map(|i| flat_patch(Vec3::X * i as f32, 0.4, 0.0))
        .collect();
    manifolds[3].points[0].normal_speed = -(REST * 2.0);
    let mut pairs = pairs_of(manifolds);
    reduce(&mut pairs);
    assert_eq!(count(&pairs), 6 * 4, "a landing pair lost a point");
}

/// A point outside the footprint is an outline vertex, which some tilt meets first: it is kept
/// open, touching or loaded alike, so a body tipping that way finds its support already in the
/// solver. A mutant that drops an open point because it carries nothing yet breaks it.
#[test]
fn an_outline_vertex_is_kept_whatever_its_gap() {
    let outside = Vec3::new(2.0, 0.0, 0.0);
    for vertex in [
        lone(outside, -0.004),
        lone(outside, 0.0),
        carried(lone(outside, -0.004)),
    ] {
        let mut pairs = pairs_of(corners(1.0).chain([vertex]));
        reduce(&mut pairs);
        assert!(kept_at(&pairs, outside), "an outline vertex went");
    }
}

/// Across the normal as along it, a loaded vertex enters the outline at half the distance a cold
/// one needs, and inside half it goes like any other. Without the half a vertex near the limit
/// flips each step and loses its warm start. A mutant comparing the raw reach drops the loaded one
/// in the band; one keeping every loaded vertex keeps the one inside half.
#[test]
fn a_loaded_vertex_holds_inside_the_tolerance_a_cold_one_cannot_pass() {
    let build = |reach: f32, load: bool| {
        let vertex = lone(Vec3::new(0.0, 0.0, 5.0 + reach), 0.0);
        let mut pairs = pairs_of(corners(5.0).chain([if load { carried(vertex) } else { vertex }]));
        reduce(&mut pairs);
        pairs
    };
    let vertex = |reach: f32| Vec3::new(0.0, 0.0, 5.0 + reach);
    let inside = 0.75 * HULL_TOLERANCE;
    assert!(
        !kept_at(&build(inside, false), vertex(inside)),
        "a cold near-collinear vertex stayed"
    );
    assert!(
        kept_at(&build(inside, true), vertex(inside)),
        "a loaded vertex left inside its band"
    );
    let within = 0.25 * HULL_TOLERANCE;
    assert!(
        !kept_at(&build(within, true), vertex(within)),
        "a loaded vertex inside half the tolerance stayed"
    );
    let beyond = 1.5 * HULL_TOLERANCE;
    assert!(
        kept_at(&build(beyond, false), vertex(beyond)),
        "a real corner was dropped"
    );
}

/// Points outside a loaded footprint that stop short of contact widen the outline and never evict
/// the loaded points inside it, which lie below the outline's surface: the body stands on them,
/// and the sleep rule relies on a resting piece staying at rest. A kept point hands the solver the
/// impulse it came with. On a flat seam, loaded points enclosed by loaded points still go. Fixture:
/// the outer points 1 mm short. A mutant taking the outline alone removes the loaded corners; one
/// clearing kept warm starts fails the impulses; one keeping every loaded point keeps the enclosed
/// four.
#[test]
fn an_unloaded_point_does_not_evict_a_loaded_vertex() {
    let near = -0.001;
    let outer = || {
        [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)]
            .into_iter()
            .map(|(x, z)| Vec3::new(x, 0.0, z) * 2.0)
    };
    // Fixture: loads from a trace to many times the rest.
    let loads = [1e-4, 0.3, 2.0, 40.0];
    let loaded = || {
        corners(1.0)
            .zip(loads)
            .map(|(corner, load)| carrying(corner, load))
    };
    let mut pairs = pairs_of(loaded().chain(outer().map(|at| lone(at, near))));
    let counts = reduce_body_pair(&mut pairs, REST, step());
    assert_eq!(counts.warm_removed, 0, "a loaded vertex was evicted");
    assert_eq!(count(&pairs), 8, "the outline and the points below it stay");
    let mut handed: Vec<f32> = kept(&pairs)
        .map(|point| point.warm_start_normal_impulse)
        .filter(|&impulse| impulse > 0.0)
        .collect();
    handed.sort_by(f32::total_cmp);
    assert_eq!(handed, loads, "a kept point lost its warm start");

    let mut pairs = pairs_of(loaded().chain(outer().map(|at| carried(lone(at, 0.0)))));
    let counts = reduce_body_pair(&mut pairs, REST, step());
    assert_eq!(counts.warm_removed, 4, "an enclosed loaded point stayed");
    assert!(outer().all(|at| kept_at(&pairs, at)));
}

/// A selection is a function of the contacts, never of the order the solver happened to hand
/// them over: two collider pairs reporting one corner resolve by collider identity, so an active
/// pair order that changes does not trade the point and lose its warm start. A mutant taking
/// the slice order breaks it.
#[test]
fn a_selection_ignores_the_order_of_its_pairs() {
    let build = || {
        pairs_of(
            (0..5)
                .map(|x| flat_patch(Vec3::X * x as f32, 0.5, 0.0))
                .chain([flat_patch(Vec3::X * 4.0, 0.5, 0.0)]),
        )
    };
    let ids = |pairs: &[PairManifolds]| {
        let mut held: Vec<(Entity, Vec3)> = pairs
            .iter()
            .flat_map(|pair| {
                pair.manifolds
                    .iter()
                    .flat_map(move |m| m.points.iter().map(move |p| (pair.colliders.0, p.point)))
            })
            .collect();
        held.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then(a.1.x.total_cmp(&b.1.x))
                .then(a.1.z.total_cmp(&b.1.z))
        });
        held
    };
    let mut forward = build();
    reduce(&mut forward);
    let mut backward = build();
    backward.reverse();
    reduce(&mut backward);
    assert_eq!(ids(&forward), ids(&backward));
}

/// Which manifold seeds a support normal comes from collider identity, not depth: normals at 0,
/// 19 and 38 degrees make two clusters when the 0-degree manifold seeds first and one when the
/// 19-degree does, so a seed that follows depth reselects whenever depths trade places. In two
/// clusters one end patch is a hull of its own and keeps its four corners; merged, each end lies
/// at the far end of one hull and keeps two. Fixture: the deepest patch 1 mm deeper. A mutant
/// seeding by depth breaks it.
#[test]
fn cluster_seeds_do_not_follow_depth() {
    let tilted = |degrees: f32, x: f32, depth: f32| {
        let turn = degrees.to_radians();
        let mut manifold = flat_patch(Vec3::X * x, 0.5, depth);
        manifold.normal = Vec3::new(turn.sin(), turn.cos(), 0.0);
        manifold
    };
    for deep in 0..3 {
        let depth = |n: usize| if n == deep { 0.001 } else { 0.0 };
        let mut pairs = pairs_of([
            tilted(0.0, -3.0, depth(0)),
            tilted(19.0, 0.0, depth(1)),
            tilted(38.0, 3.0, depth(2)),
        ]);
        reduce(&mut pairs);
        let end = |side: f32| kept(&pairs).filter(|p| p.point.x * side >= 2.5).count();
        assert!(
            end(-1.0) == 4 || end(1.0) == 4,
            "the clusters followed depth (deepest {deep}): ends kept {} and {}",
            end(-1.0),
            end(1.0)
        );
    }
}

/// The tolerance is measured to the kept segment, not its line: a vertex past a kept end lies off
/// the outline by more than its distance to the line. Loaded A seeds beside B, and P beyond A's
/// end lies 0.99 of the tolerance from line AB but 1.1 from the segment. Turned onto a normal off
/// every axis, the reducer's projection into its own frame keeps that metric: one shrinking
/// distances by a tenth drops P. A mutant measuring to the line drops P.
#[test]
fn a_vertex_past_a_kept_end_is_measured_to_the_segment() {
    let off = Vec3::new(-0.49, 0.0, 0.99) * HULL_TOLERANCE;
    for normal in [Vec3::Y, off_axis()] {
        let turn = Quat::from_rotation_arc(Vec3::Y, normal);
        let at = |position: Vec3| ContactManifold::new([point(turn * position, 0.0)], normal);
        let mut pairs = pairs_of([carried(at(Vec3::ZERO)), at(Vec3::X), at(off)]);
        reduce(&mut pairs);
        assert!(
            kept_at(&pairs, turn * off),
            "along {normal}: a vertex off the outline was dropped"
        );
    }
}

/// Within one collider pair, manifolds seed in the order of their features, not the order the
/// narrow phase listed them: listing a 19-degree manifold before its pair's 0-degree one must not
/// merge the clusters (see [`cluster_seeds_do_not_follow_depth`]). A mutant seeding manifolds as
/// listed breaks it.
#[test]
fn manifolds_seed_in_feature_order() {
    let tilted = |degrees: f32, x: f32, feature: u32| {
        let turn = degrees.to_radians();
        let mut manifold = flat_patch(Vec3::X * x, 0.5, 0.0);
        manifold.normal = Vec3::new(turn.sin(), turn.cos(), 0.0);
        for point in &mut manifold.points {
            point.feature_id1 = PackedFeatureId::from(feature);
        }
        manifold
    };
    let mut pairs = vec![PairManifolds {
        colliders: (entity(1), entity(2)),
        reversed: false,
        manifolds: vec![
            tilted(19.0, 0.0, 2),
            tilted(38.0, 3.0, 3),
            tilted(0.0, -3.0, 1),
        ],
    }];
    reduce(&mut pairs);
    let end = |side: f32| kept(&pairs).filter(|p| p.point.x * side >= 2.5).count();
    assert!(
        end(-1.0) == 4 || end(1.0) == 4,
        "the listed order seeded the clusters: ends kept {} and {}",
        end(-1.0),
        end(1.0)
    );
}

fn app() -> App {
    let mut app = super::avian_child_pose_churn::physics_app();
    app.insert_resource(Gravity(Vec3::NEG_Y * 9.81));
    app
}

/// A static floor of `n`×`n` 1 m box hulls about the origin; returns the root.
fn floor_of(app: &mut App, n: i32) -> Entity {
    let root = app
        .world_mut()
        .spawn((RigidBody::Static, Transform::default()))
        .id();
    for x in 0..n {
        for z in 0..n {
            app.world_mut().spawn((
                ChildOf(root),
                Collider::cuboid(1.0, 1.0, 1.0),
                Transform::from_xyz(
                    x as f32 - (n - 1) as f32 / 2.0,
                    -0.5,
                    z as f32 - (n - 1) as f32 / 2.0,
                ),
            ));
        }
    }
    root
}

/// A dynamic body of fixed mass whose centre of mass sits `extra` from its origin.
fn body_at(app: &mut App, at: Vec3, reducible: bool, extra: Vec3) -> Entity {
    let mut body = app.world_mut().spawn((
        RigidBody::Dynamic,
        Transform::from_translation(at),
        CenterOfMass(extra),
        Mass(1000.0),
        AngularInertia::new(Vec3::splat(2000.0)),
        NoAutoMass,
        NoAutoAngularInertia,
        NoAutoCenterOfMass,
    ));
    if reducible {
        body.insert(ReducibleContacts);
    }
    body.id()
}

/// A body of a 4×4 grid of 1 m box hulls standing on the floor, its hulls' seams offset from the
/// floor's so every box meets several. `hooked` spawns its hulls with the contact hook, as the
/// game's belts and standing walls do.
fn slab_at(app: &mut App, at: Vec3, reducible: bool, extra: Vec3, hooked: bool) -> Entity {
    let root = body_at(app, at, reducible, extra);
    for x in 0..4 {
        for z in 0..4 {
            let hooks = if hooked {
                ActiveCollisionHooks::MODIFY_CONTACTS
            } else {
                ActiveCollisionHooks::empty()
            };
            app.world_mut().spawn((
                ChildOf(root),
                Collider::cuboid(1.0, 1.0, 1.0),
                Transform::from_xyz(x as f32 - 1.5, 0.0, z as f32 - 1.5),
                hooks,
            ));
        }
    }
    root
}

fn slab(app: &mut App, reducible: bool, extra: Vec3, hooked: bool) -> Entity {
    slab_at(app, Vec3::new(0.3, 0.5, 0.3), reducible, extra, hooked)
}

/// A marked dynamic base resting on the static floor and a body of box hulls on top of it, the
/// base's and body's hull seams offset so each box meets several; a rest touching only the upper
/// interface is what reduction bounds. Returns `(base, body)`.
fn stack(app: &mut App, reducible: bool, extra: Vec3, hooked: bool) -> (Entity, Entity) {
    let base = wide_base(app);
    let body = slab_at(app, Vec3::new(0.3, 1.5, 0.3), reducible, extra, hooked);
    (base, body)
}

/// A wide, heavy, marked dynamic slab on the floor: a stable table the test body stands on.
fn wide_base(app: &mut App) -> Entity {
    wide_base_of(app, RigidBody::Dynamic)
}

/// [`wide_base`], its body of type `kind`.
fn wide_base_of(app: &mut App, kind: RigidBody) -> Entity {
    let root = app
        .world_mut()
        .spawn((
            kind,
            Transform::from_xyz(0.0, 0.5, 0.0),
            ReducibleContacts,
            Mass(50_000.0),
            AngularInertia::new(Vec3::splat(500_000.0)),
            CenterOfMass(Vec3::ZERO),
            NoAutoMass,
            NoAutoAngularInertia,
            NoAutoCenterOfMass,
        ))
        .id();
    for x in 0..8 {
        for z in 0..8 {
            app.world_mut().spawn((
                ChildOf(root),
                Collider::cuboid(1.0, 1.0, 1.0),
                Transform::from_xyz(x as f32 - 3.5, 0.0, z as f32 - 3.5),
            ));
        }
    }
    root
}

/// Touching pairs involving `body`, awake or asleep: a pair keeps its manifolds when its island
/// sleeps, so a count does not depend on when the fixture comes to rest.
fn body_pairs(app: &App, body: Entity) -> Vec<&ContactPair> {
    let graph = app.world().resource::<ContactGraph>();
    graph
        .active_pairs()
        .iter()
        .chain(graph.sleeping_pairs())
        .filter(move |pair| pair.is_touching() && [pair.body1, pair.body2].contains(&Some(body)))
        .collect()
}

fn steps(app: &mut App, count: usize) {
    for _ in 0..count {
        app.update();
    }
}

fn contact_counts(pairs: &[&ContactPair]) -> (usize, usize, usize) {
    pairs
        .iter()
        .fold((0, 0, 0), |(pairs, manifolds, points), pair| {
            (
                pairs + 1,
                manifolds + pair.manifolds.len(),
                points
                    + pair
                        .manifolds
                        .iter()
                        .map(|manifold| manifold.points.len())
                        .sum::<usize>(),
            )
        })
}

/// Whether `at`, seen from above, lies over the convex outline of `points`: on the inner side of
/// every line through two points that has all the points on one side.
fn over_outline(points: &[Vec3], at: Vec3) -> bool {
    let flat = |p: Vec3| Vec2::new(p.x, p.z);
    let at = flat(at);
    points.len() >= 3
        && points.iter().all(|&a| {
            points.iter().all(|&b| {
                let side = |p: Vec2| (flat(b) - flat(a)).perp_dot(p - flat(a));
                a == b || !points.iter().all(|&p| side(flat(p)) >= 0.0) || side(at) >= 0.0
            })
        })
}

/// Steps `app` and checks, on every step `body` touches, that its centre of mass (`extra` from its
/// origin) lies over the outline of the contact points kept for it. Statics owns the criterion: a
/// body whose centre of mass is over its support outline does not tip, so a reduction that left it
/// outside would tip a supported body.
fn stays_over_its_outline(app: &mut App, body: Entity, extra: Vec3, count: usize) {
    let mut checked = 0;
    for _ in 0..count {
        app.update();
        let points: Vec<Vec3> = body_pairs(app, body)
            .iter()
            .flat_map(|pair| &pair.manifolds)
            .flat_map(|manifold| &manifold.points)
            .map(|point| point.point)
            .collect();
        if points.is_empty() {
            continue;
        }
        let world = app.world();
        let com =
            world.get::<Position>(body).unwrap().0 + world.get::<Rotation>(body).unwrap().0 * extra;
        assert!(
            over_outline(&points, com),
            "the centre of mass {com} left the kept outline {points:?}"
        );
        checked += 1;
    }
    assert!(checked > 10, "fixture: the body touched on {checked} steps");
}

/// A body on many hull pairs of another body, reduced, stays supported with its centre of mass
/// well off-centre over a corner of its footprint, and its flat interface reduces to its four
/// corners. A selection keeping one-sided points leaves the centre of mass outside; a missing
/// reduction fails the count. The unreduced twin shows the fixture has many manifolds to reduce.
#[test]
fn a_body_on_reduced_contacts_stays_supported_with_a_bounded_count() {
    let extra = Vec3::new(1.2, 0.0, 1.2);
    let mut reduced = app();
    floor_of(&mut reduced, 14);
    let (_, body) = stack(&mut reduced, true, extra, false);
    stays_over_its_outline(&mut reduced, body, extra, 20);
    let (pairs, manifolds, points) = contact_counts(&body_pairs(&reduced, body));
    assert!(pairs > 4, "fixture: many hull pairs touch, got {pairs}");
    assert_eq!(points, 4, "{points} points over {pairs} pairs");
    assert!(manifolds < pairs, "reduction removed whole manifolds");

    let mut full = app();
    floor_of(&mut full, 14);
    let (_, unmarked) = stack(&mut full, false, extra, false);
    steps(&mut full, 20);
    let (_, full_manifolds, full_points) = contact_counts(&body_pairs(&full, unmarked));
    assert!(
        full_manifolds > manifolds && full_points > points,
        "fixture: the unreduced twin carries more ({full_manifolds} manifolds, {full_points} points against {manifolds}, {points})"
    );
}

/// A compound footprint need not be four-sided. Five thin legs stand on a marked dynamic base,
/// four at the cardinal points and one out at (1.5, 1.5), with the centre of mass at (1.4, 1.4):
/// only the fifth leg's corner of the footprint holds it. A selection that keeps the four cardinal
/// extremes leaves the centre of mass outside the kept outline.
#[test]
fn a_body_held_by_its_fifth_corner_stays_up() {
    let mut world = app();
    floor_of(&mut world, 14);
    wide_base(&mut world);
    let extra = Vec3::new(1.4, 0.0, 1.4);
    let body = body_at(&mut world, Vec3::new(0.3, 1.5, 0.3), true, extra);
    for (x, z) in [(-2.0, 0.0), (2.0, 0.0), (0.0, 2.0), (0.0, -2.0), (1.5, 1.5)] {
        world.world_mut().spawn((
            ChildOf(body),
            Collider::cuboid(0.1, 1.0, 0.1),
            Transform::from_xyz(x, 0.0, z),
        ));
    }
    stays_over_its_outline(&mut world, body, extra, 40);
}

/// Fixture: drops above rest (m), horizontal offsets of the body over the base's hull seams (m),
/// and how far short of the base the four outer legs stop (m).
const DROPS: [f32; 8] = [0.0, 0.002, 0.005, 0.01, 0.02, 0.04, 0.08, 0.16];
const OFFSETS: [f32; 2] = [0.0, 0.3];
const SHORT: f32 = 0.0015;

/// How a legged body came to rest, at its last awake step: its sink (how far its long legs' ends
/// lie below the base's top, read from the two bodies' poses), the soft compression its loaded
/// points hold by the solver's own law (the mean over the points that carried impulse of
/// δ = F/(m_eff·ω²), from each point's solved impulse, effective mass and soft-contact
/// coefficients), which of its eight legs carried impulse, and how many points it touched through.
struct Rest {
    sink: f32,
    compression: f32,
    bearing: [bool; 8],
    points: usize,
}

/// A body on the marked base, of type `under`, standing on four long legs at (±1, ±1), with four
/// more at (±2, ±2) that stop [`SHORT`] above the base, released `drop` above rest at `offset` and
/// stepped until it sleeps; panics if it stays awake.
fn legged_rest(under: RigidBody, reducible: bool, drop: f32, offset: f32) -> Rest {
    let mut world = app();
    floor_of(&mut world, 14);
    let base = wide_base_of(&mut world, under);
    let body = body_at(
        &mut world,
        Vec3::new(offset, 1.5 + drop, offset),
        reducible,
        Vec3::ZERO,
    );
    let legs: Vec<Entity> = [(1.0, 1.0), (2.0, 1.0 - 2.0 * SHORT)]
        .into_iter()
        .flat_map(|(reach, height)| {
            [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)]
                .map(|(x, z)| (Vec3::new(x * reach, 0.0, z * reach), height))
        })
        .map(|(at, height)| {
            world
                .world_mut()
                .spawn((
                    ChildOf(body),
                    Collider::cuboid(0.1, height, 0.1),
                    Transform::from_translation(at),
                ))
                .id()
        })
        .collect();
    let mut last = None;
    for _ in 0..crate::sim_tick::seconds(4) {
        world.update();
        if world.world().get::<Sleeping>(body).is_some() {
            return last.expect("fixture: the body is awake on its first step");
        }
        let height = |entity| world.world().get::<Position>(entity).unwrap().0.y;
        let mut rest = Rest {
            // The long legs' ends sit half a metre under the body's origin, the base's top half a
            // metre over its own.
            sink: 1.0 - (height(body) - height(base)),
            compression: 0.0,
            bearing: [false; 8],
            points: 0,
        };
        let pairs = body_pairs(&world, body);
        for pair in &pairs {
            let leg = legs
                .iter()
                .position(|&leg| leg == pair.collider1 || leg == pair.collider2)
                .expect("fixture: the body touches through its legs");
            for point in pair.manifolds.iter().flat_map(|manifold| &manifold.points) {
                rest.points += 1;
                rest.bearing[leg] |= point.warm_start_normal_impulse > 0.0;
            }
        }
        // A soft contact at rest holds its accumulated impulse λ over a substep where its bias
        // cancels it: m_s·m_eff·b·δ = i_s·λ, which is δ = F/(m_eff·ω²) with F = λ/h.
        let ids: Vec<ContactId> = pairs.iter().map(|pair| pair.contact_id).collect();
        let deltas: Vec<f32> = world
            .world()
            .resource::<ConstraintGraph>()
            .colors
            .iter()
            .flat_map(|color| &color.contact_constraints)
            .filter(|constraint| ids.contains(&constraint.contact_id))
            .flat_map(|constraint| &constraint.points)
            .map(|point| &point.normal_part)
            .filter(|part| part.impulse > 0.0)
            .map(|part| {
                part.impulse * part.softness.impulse_scale
                    / (part.softness.mass_scale * part.softness.bias * part.effective_mass)
            })
            .collect();
        rest.compression = deltas.iter().sum::<f32>() / deltas.len().max(1) as f32;
        last = Some(rest);
    }
    panic!(
        "the body stayed awake (reduced {reducible}, dropped {drop} m at {offset} m), {} m/s",
        world.world().get::<LinearVelocity>(body).unwrap().length()
    );
}

/// A reduced body comes to rest where the whole body does and falls asleep there, from any drop:
/// the same legs carry it, and its rigid rest pose lies within the gap tolerance of the whole
/// body's. The rigid pose is the sink, read from the poses, less the compression the solver's law
/// gives its loaded points from their solved impulses (fewer kept points carry more each and
/// compress deeper): a body on legs that stop short sinks further than that compression explains.
/// Who relies on it: the server's rubble, whose piles rest and sleep on reduced pairs, with each
/// other and with what is crushed under them. Fixture: on a moving base and on a static one, the
/// sixteen cells of [`DROPS`] by [`OFFSETS`] at the owner's step, the outer legs stopping [`SHORT`]
/// above the base. A selection that lets the outer legs enclose the touching ones, or that reads last
/// step's impulse as load, rests the body on short legs in some cells.
#[test]
fn a_reduced_body_rests_where_the_whole_one_does_and_sleeps() {
    let bases = [RigidBody::Dynamic, RigidBody::Static];
    for (under, tolerance) in bases.into_iter().zip(owner_tolerances()) {
        for (offset, drop) in OFFSETS.iter().flat_map(|&o| DROPS.map(|d| (o, d))) {
            let reduced = legged_rest(under, true, drop, offset);
            let whole = legged_rest(under, false, drop, offset);
            let cell = format!("on a {under:?} base, dropped {drop} m at {offset} m");
            assert!(
                reduced.points < whole.points,
                "fixture, {cell}: {} points reduced from {}",
                reduced.points,
                whole.points
            );
            assert_eq!(reduced.bearing, whole.bearing, "{cell}: other legs bear");
            let rigid = |rest: &Rest| rest.sink - rest.compression;
            assert!(
                (rigid(&reduced) - rigid(&whole)).abs() <= tolerance,
                "{cell}: the reduced body rests {} m from the whole one's rigid pose",
                rigid(&reduced) - rigid(&whole)
            );
        }
    }
}

/// Two bodies resting reduced touch through pairs left with no manifold; those pairs stay in the
/// island and leave it cleanly when the contact ends, or a re-touch finds a stale link and the
/// island panics. A mutant skipping the unlink breaks this at the second touch.
#[test]
fn a_pair_reduced_to_nothing_leaves_and_rejoins_its_island() {
    let mut app = app();
    floor_of(&mut app, 14);
    let (_, body) = stack(&mut app, true, Vec3::ZERO, false);
    steps(&mut app, 20);
    assert!(
        body_pairs(&app, body)
            .iter()
            .any(|pair| pair.manifolds.is_empty()),
        "fixture: some touching pair lost all its manifolds"
    );
    for _ in 0..2 {
        app.world_mut().get_mut::<Position>(body).unwrap().0.y += 3.0;
        steps(&mut app, 20);
        app.world_mut().get_mut::<Position>(body).unwrap().0.y = 1.5;
        steps(&mut app, 20);
    }
}

/// A pair reduced to nothing belongs to its island like any other: when a removed neighbour
/// splits the island, the rebuild must carry such a pair along, or its stale links panic when it
/// later ends. A mutant that rebuilds only contacts with constraint handles breaks this.
#[test]
fn an_island_split_keeps_pairs_reduced_to_nothing() {
    let mut app = app();
    floor_of(&mut app, 16);
    let row = |app: &mut App, x: f32| slab_at(app, Vec3::new(x, 0.5, 0.3), true, Vec3::ZERO, false);
    let left = row(&mut app, -4.0);
    row(&mut app, 0.0);
    let right = row(&mut app, 4.0);
    // Fixture: 0.3125 s, inside Avian's half-second time to sleep, so the slabs are awake and
    // their pairs active when read.
    let settle = crate::sim_tick::ticks(std::time::Duration::from_micros(312_500));
    steps(&mut app, settle as usize);
    assert!(
        app.world()
            .resource::<ContactGraph>()
            .active_pairs()
            .iter()
            .any(|pair| pair.is_touching() && pair.manifolds.is_empty()),
        "fixture: a pair between neighbouring slabs lost all its manifolds"
    );
    // The rest timer then lets the island split around the removed contact.
    app.world_mut().get_mut::<Position>(right).unwrap().0.y += 20.0;
    steps(&mut app, 40);
    // Ending a contact the split had to carry walks its island links.
    app.world_mut().get_mut::<Position>(left).unwrap().0.y += 20.0;
    steps(&mut app, 40);
}

/// Reduction applies only between two marked bodies: an unmarked side, dynamic (a tank) or static (a
/// standing wall), and any pair carrying a contact hook (a belt) keep every manifold, so their
/// contacts match an unreduced world, while a marked static side (crushed rubble) reduces like a
/// moving one. Mutants: reducing by default; ignoring a side's marker; passing over a static side.
#[test]
fn only_marked_body_pairs_reduce() {
    let per_pair = |pairs: Vec<&ContactPair>| {
        assert!(pairs.len() > 4, "fixture: {} hull pairs", pairs.len());
        pairs
            .iter()
            .all(|pair| pair.manifolds.len() == 1 && pair.manifolds[0].points.len() == 4)
    };
    // A marked body on a static floor, unmarked and marked.
    for marked in [false, true] {
        let mut on_floor = app();
        let floor = floor_of(&mut on_floor, 14);
        if marked {
            (on_floor.world_mut().entity_mut(floor)).insert(ReducibleContacts);
        }
        let body = slab(&mut on_floor, true, Vec3::ZERO, false);
        steps(&mut on_floor, 20);
        let pairs = body_pairs(&on_floor, body);
        if marked {
            let (_, _, points) = contact_counts(&pairs);
            assert_eq!(points, 4, "a flat rest on a marked static floor");
        } else {
            assert!(per_pair(pairs), "an unmarked static side was reduced");
        }
    }

    // An unmarked body on a marked one.
    let mut unmarked = app();
    floor_of(&mut unmarked, 14);
    let (_, body) = stack(&mut unmarked, false, Vec3::ZERO, false);
    steps(&mut unmarked, 20);
    assert!(
        per_pair(body_pairs(&unmarked, body)),
        "an unmarked side was reduced"
    );

    // A marked body whose hulls carry the contact hook.
    let mut hooked = app();
    floor_of(&mut hooked, 14);
    let (_, body) = stack(&mut hooked, true, Vec3::ZERO, true);
    steps(&mut hooked, 20);
    assert!(
        per_pair(body_pairs(&hooked, body)),
        "a hooked pair was reduced"
    );
}

/// Every touching, constraint-generating active pair of `app` whose constraint count differs from
/// its manifold count, as `(contact, constraints, manifolds)`.
fn graph_mismatches(app: &App) -> Vec<(ContactId, usize, usize)> {
    let constraints = app.world().resource::<ConstraintGraph>();
    app.world()
        .resource::<ContactGraph>()
        .active_pairs()
        .iter()
        .filter(|pair| {
            pair.is_touching()
                && pair.generates_constraints()
                && pair.body1.is_some()
                && pair.body2.is_some()
        })
        .map(|pair| {
            (
                pair.contact_id,
                constraints.contact_handles(pair.contact_id).len(),
                pair.manifolds.len(),
            )
        })
        .filter(|(_, constraints, manifolds)| constraints != manifolds)
        .collect()
}

/// The solver needs one constraint per kept manifold: the pass corrects Avian's queued count
/// change for every pair it reduces, through settling, a lift and a drop. Enough slabs stand on the
/// base for the groups to reduce in parallel. A mutant queueing its own change beside Avian's, or
/// none, leaves the graph a constraint per removed or regained manifold off.
#[test]
fn the_constraint_graph_holds_one_constraint_per_kept_manifold() {
    let mut app = app();
    floor_of(&mut app, 14);
    wide_base(&mut app);
    // Fixture: a 3×3 grid of slabs, 4 m apart, on the 8 m base.
    let slabs: Vec<Entity> = (-1..=1)
        .flat_map(|x| (-1..=1).map(move |z| (x, z)))
        .map(|(x, z)| {
            slab_at(
                &mut app,
                Vec3::new(3.0 * x as f32 + 0.3, 1.5, 3.0 * z as f32 + 0.3),
                true,
                Vec3::ZERO,
                false,
            )
        })
        .collect();
    let mut widest = 0;
    let mut check = |app: &mut App, count: usize| {
        for _ in 0..count {
            app.update();
            widest = widest.max(app.world().resource::<ReductionCounts>().groups);
            let off = graph_mismatches(app);
            assert!(off.is_empty(), "(contact, constraints, manifolds): {off:?}");
        }
    };
    check(&mut app, 20);
    app.world_mut().get_mut::<Position>(slabs[4]).unwrap().0.y += 0.5;
    check(&mut app, 30);
    assert!(
        widest as usize >= PARALLEL_GROUPS,
        "fixture: {widest} groups in the widest step"
    );
}

/// A group stays whole while a point closes faster than the slower of its two bodies' rest speeds
/// (`SleepThreshold::linear`), so every point of a landing is kept. Fixture: a slab of rest speed
/// 10 m/s dropped 5 cm onto the base, closing at about 1 m/s (DERIVED: sqrt(2·g·h)), the base's
/// rest speed above and below that. A mutant judging at the faster body's speed, or at one fixed
/// speed, misjudges one case.
#[test]
fn a_landing_is_judged_at_the_slower_bodys_rest_speed() {
    let rest = |linear: f32| SleepThreshold {
        linear,
        angular: linear,
    };
    for (base_rest, lands) in [(10.0, false), (0.15, true)] {
        let mut app = app();
        floor_of(&mut app, 14);
        let base = wide_base(&mut app);
        app.world_mut().entity_mut(base).insert(rest(base_rest));
        let slab = slab_at(&mut app, Vec3::new(0.3, 1.55, 0.3), true, Vec3::ZERO, false);
        app.world_mut().entity_mut(slab).insert(rest(10.0));
        let (mut groups, mut landings) = (0, 0);
        for _ in 0..20 {
            app.update();
            let counts = app.world().resource::<ReductionCounts>();
            groups += counts.groups;
            landings += counts.landing_whole;
        }
        assert!(groups > 0, "fixture: the slab's group reduced");
        assert_eq!(
            landings > 0,
            lands,
            "base rest speed {base_rest} m/s: {landings} landing steps"
        );
    }
}

/// The gap tolerance is the depth at which Avian's soft contact holds a point's own weight, g/ω²,
/// with ω worked by hand from Avian's solver settings at the owner's step; and a pair against a
/// kinematic body reduces at its own stiffer contacts' tolerance, a quarter of the dynamic one.
/// Fixture: a body standing on a middle leg 3τ/8 longer than its four corner legs, on a base that
/// is kinematic, then dynamic. The middle leg's points lie past the kinematic pair's bars (τ/4
/// cold, τ/8 warm) and within the dynamic pair's (τ, τ/2), so one stays against the kinematic base
/// and none against the dynamic one. Who relies on it: every bound the law states is in this
/// tolerance, and a marked body on a kinematic one (none spawns in the game today) is reduced at
/// the stiffness it is solved with. A mutant in the tolerance's formula fails the hand value; one
/// reading the dynamic coefficients for every pair, or the kinematic ones, keeps the wrong count
/// on one base.
#[test]
fn the_gap_tolerance_is_avians_compliance_at_each_pairs_stiffness() {
    let mut owner = app();
    steps(&mut owner, 2);
    let world = owner.world();
    let gravity = world.resource::<Gravity>().0.length();
    let dt = crate::sim_tick::SIM_STEP.dt();
    let substep = dt / crate::sim_tick::SIM_STEP.substeps.get() as f32;
    let factor = world.resource::<SolverConfig>().contact_frequency_factor;
    let omega = TAU * factor * (0.5 / dt).min(0.25 / substep);
    let by_hand = |omega: f32| gravity / (omega * omega);
    let (dynamic, kinematic) = (by_hand(omega), by_hand(2.0 * omega));
    let coefficients = world.resource::<ContactSoftnessCoefficients>();
    for (hand, softness, pair) in [
        (dynamic, coefficients.dynamic, "dynamic"),
        (kinematic, coefficients.non_dynamic, "kinematic"),
    ] {
        let tolerance = gap_tolerance(
            gravity,
            softness,
            world.resource::<Time<Substeps>>().delta_secs(),
        );
        // Resolution: f32 rounding through Avian's coefficients and the hand value, a few dozen
        // operations at 6e-8 each.
        assert!(
            (tolerance - hand).abs() <= 1e-5 * hand,
            "{pair}: {tolerance} m against {hand} m by hand"
        );
    }

    let reach = 3.0 / 8.0 * dynamic;
    assert!(
        kinematic < reach && reach < dynamic / 2.0,
        "fixture: the middle leg's {reach} m lies past the kinematic pair's cold bar, {kinematic} \
         m, and within the dynamic pair's warm one, {} m",
        dynamic / 2.0
    );
    let kept = |kinematic_base: bool| {
        let mut app = app();
        floor_of(&mut app, 14);
        let base = wide_base(&mut app);
        if kinematic_base {
            app.world_mut()
                .entity_mut(base)
                .insert(RigidBody::Kinematic);
        }
        // Over the base's hull centres; the middle leg touches, the corner legs hover by `reach`.
        let body = body_at(&mut app, Vec3::new(0.5, 1.5 + reach, 0.5), true, Vec3::ZERO);
        for (x, z, height) in [
            (-1.0, -1.0, 1.0),
            (-1.0, 1.0, 1.0),
            (1.0, -1.0, 1.0),
            (1.0, 1.0, 1.0),
            (0.0, 0.0, 1.0 + 2.0 * reach),
        ] {
            app.world_mut().spawn((
                ChildOf(body),
                Collider::cuboid(0.1, height, 0.1),
                Transform::from_xyz(x, 0.0, z),
            ));
        }
        steps(&mut app, 10);
        contact_counts(&body_pairs(&app, body)).2
    };
    assert_eq!(
        kept(true),
        5,
        "against a kinematic base: the outline's corners and one point of the middle leg"
    );
    assert_eq!(
        kept(false),
        4,
        "against a dynamic base: the outline's corners alone"
    );
}

/// WHAT LIES ON ANOTHER BODY AND IS STRUCK LANDS ON ALL THE POINTS THE TWO MEET AT, not on the few
/// its rest was reduced to: the law of a landing shares a blow out by its points
/// (`debris::crumble`). Fixture: the stack at rest, its body then set moving down at 1 m/s, or
/// turning so that it lands along one side alone. Mutants: a landing not looked for among kept
/// points; only the collider pairs that land forgotten.
#[test]
fn a_blow_on_kept_contacts_lands_on_every_point() {
    let points = |app: &App, body| contact_counts(&body_pairs(app, body)).2;
    for (down, turn) in [(1.0, 0.0), (0.0, 0.2)] {
        // At rest, and the most in the steps after the blow: the first may only wake it.
        let [(rest, struck), (_, whole)] = [true, false].map(|reducible| {
            let mut app = app();
            floor_of(&mut app, 14);
            let (_, body) = stack(&mut app, reducible, Vec3::ZERO, false);
            steps(&mut app, 20);
            let rest = points(&app, body);
            let mut moves = app.world_mut().entity_mut(body);
            moves.insert(LinearVelocity(Vec3::NEG_Y * down));
            moves.insert(AngularVelocity(Vec3::NEG_Z * turn));
            let struck = (0..3).map(|_| {
                app.update();
                points(&app, body)
            });
            (rest, struck.max().unwrap())
        });
        assert!(rest < whole, "fixture: {rest} of {whole} points at rest");
        assert_eq!(struck, whole, "{down} m/s down, {turn} rad/s: points met");
    }
}

/// A PAIR NEVER KEEPS THE NOTHING IT WAS LEFT: on it the body would sink while it moves less than the
/// recycle distance. Fixture: the stack, its body lifted by that distance and dropped back onto the
/// base. Mutant: the pass leaves an emptied pair its recycling cache.
#[test]
fn a_pair_left_empty_is_found_anew() {
    let mut app = app();
    floor_of(&mut app, 14);
    let (_, body) = stack(&mut app, true, Vec3::ZERO, false);
    steps(&mut app, 20);
    let height = |app: &App| app.world().get::<Position>(body).unwrap().0.y;
    let settled = height(&app);
    let lift = app.world().resource::<NarrowPhaseConfig>().recycle_distance;
    app.world_mut().get_mut::<Position>(body).unwrap().0.y += lift;
    let mut lowest = f32::MAX;
    for _ in 0..30 {
        app.update();
        lowest = lowest.min(height(&app));
    }
    let tolerance = app
        .world()
        .resource::<NarrowPhaseConfig>()
        .contact_tolerance;
    assert!(
        lowest > settled - tolerance,
        "the body sank {} m below its rest",
        settled - lowest
    );
}
