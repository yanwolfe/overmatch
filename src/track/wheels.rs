//! Field-driven VIEW wheel articulation (architecture §3): road wheels read the terrain oracle
//! directly and ease toward it — wheels first, then the route wraps them (`ground → wheels →
//! route`, acyclic). Pure functions; the caller owns where the lift is stored and which
//! transforms it writes (GLB view nodes in the game — never sim entities).
//!
//! The wheel's cosmetic travel spans the whole CONTACT ENVELOPE ([`WheelParams::travel`]): from the
//! DROOP ("green") envelope, where the chain-clamped springs put a wheel over a dip or in the air,
//! up to the bump stop, where an obstacle bottoms it.
//!
//! A wheel swings fore and aft on its arm as it travels, so the ground is read in columns fixed to
//! the hull ([`Column`]) over the whole width the wheel's lower arc sweeps, and the height is solved
//! from their depths: no reading follows the wheel's present place, which would feed the answer back
//! into the question.
//!
//! Rise is a fast critically-damped ease integrated IMPLICITLY (unconditionally stable at any
//! ω·Δt); fall is ballistic (the wheel drops at gravity, not at a tuned rate), toward the target —
//! so an airborne wheel droops to green at gravity rather than snapping. One signed velocity
//! scalar of cosmetic state, shared by both branches.

use bevy::math::{Affine3A, Vec2, Vec3};

use super::circles::{Lift, SwingArm, Travel};
use super::contact::forces::PROBE_REACH;
use super::gear_phase::spin_angle;
use super::oracle::DepthOracle;
use crate::spec::WheelTread;

/// Resolution: where along a wheel's lower arc its ground is read at rest, as sines of the angle from
/// straight down, every 5° to ±50° — fixed samples, so the wheel's terrain read is deterministic
/// like every other oracle consumer. Density matters: the lift target is FROZEN between an edge
/// crossing two adjacent probes, then catches up in one step — 5° keeps that step under the honest
/// circle-on-edge ramp.
const WHEEL_ARC: [f32; 21] = [
    -0.766, -0.707, -0.643, -0.574, -0.500, -0.423, -0.342, -0.259, -0.174, -0.087, 0.0, 0.087,
    0.174, 0.259, 0.342, 0.423, 0.500, 0.574, 0.643, 0.707, 0.766,
];

/// The lower arc's end, as a share of the wheel's reach: the arc presses on the ground no farther out.
const ARC_END: f32 = WHEEL_ARC[WHEEL_ARC.len() - 1];

/// The arc's widest gap between two columns, at its bottom, as a share of the wheel's reach. The
/// columns a swinging wheel needs beyond the arc at rest stand no farther apart.
const WIDEST_GAP: f32 = WHEEL_ARC[WHEEL_ARC.len() / 2 + 1];

/// Resolution: how near (m) a wheel counts as touching. The heights solved for lie on the edge of
/// what a column forbids, and f32 puts them a few micrometres to either side of it.
const TOUCH: f32 = 1e-5;

/// Running-gear animation taste, shared by every wheel view: how fast a rise eases (rad/s). Admitted
/// before view startup.
pub fn wheel_lift_rise_omega() -> f32 {
    static DATA: std::sync::LazyLock<crate::provenance::Labelled<f32>> = std::sync::LazyLock::new(
        || {
            const PATH: &str = "assets/driving/wheel_view.ron";
            let value: crate::provenance::Labelled<f32> = crate::provenance::from_shipped_str(
                PATH,
                include_str!("../../assets/driving/wheel_view.ron"),
            )
            .unwrap_or_else(|error| panic!("{error}"));
            assert!(
                value.value.is_finite()
                    && value.value > 0.0
                    && matches!(value.label, crate::provenance::Provenance::Taste(_)),
                "{PATH}: rise frequency must be positive, finite and Taste; state the running-gear animation's rise rate"
            );
            value
        },
    );
    DATA.value
}

/// One road wheel of a kind as the views place it: what carries it, what it rolls on and where it
/// reads the ground, all worked out once
/// ([`RunningGear::wheel`](super::running_gear::RunningGear::wheel)).
#[cfg_attr(test, derive(Clone))]
pub struct WheelParams {
    /// What carries the wheel over its travel.
    pub(crate) arm: SwingArm,
    /// The contact envelope: the side's own travel with the belt on (`Ride::travel`).
    pub(crate) travel: Travel,
    /// Axle to the belt's inner face, which it rolls on (m).
    tread_radius: f32,
    /// Axle to the ground under it: the tread and the track plate between (m).
    reach: f32,
    /// Where across the hull it reads each column, from its axle (m): the edges and the middle of
    /// each tread, never the gap between two.
    across: Vec<f32>,
    /// The one its arc covers at the greatest height first.
    columns: Vec<Column>,
    /// How far either side of its station a probe reads (m): past the travel and the height of the
    /// lower arc together, or a hole reads shallower than the wheel hangs.
    probe_reach: f32,
}

/// A column of ground, fixed to the hull, that a wheel's lower arc covers somewhere in its travel.
#[cfg_attr(test, derive(Clone))]
struct Column {
    /// Aft of the rest axle (m).
    aft: f32,
    /// Its probes' height over the rest axle (m): the arc's at rest, level with its end beyond it.
    station: f32,
    /// The heights over rest (m) at which the arc's end passes it, and the bump stop if the arc
    /// covers it there; the greatest first, over which it cannot hold the wheel. Never empty.
    edges: Vec<f32>,
}

impl WheelParams {
    /// The wheel with `tread` on `arm`, a track plate `plate` thick (m) between it and the ground.
    pub(crate) fn new(arm: SwingArm, travel: Travel, tread: &WheelTread, plate: f32) -> Self {
        let reach = tread.radius + plate;
        let half_width = ARC_END * reach;
        let (forward, aft) = arm.swept(travel);
        let beyond = |end: f32, swung: f32| {
            let count = (swung.abs() / (WIDEST_GAP * reach)).ceil();
            (0..count as usize).map(move |i| end + swung * (i as f32 + 0.5) / count)
        };
        let mut columns: Vec<Column> = (WHEEL_ARC.into_iter().map(|sine| sine * reach))
            .chain(beyond(-half_width, forward))
            .chain(beyond(half_width, aft))
            .map(|aft| {
                let mut edges: Vec<f32> = [aft - half_width, aft + half_width]
                    .into_iter()
                    .filter_map(|axle| arm.heights_at(axle))
                    .flatten()
                    .chain([travel.rise()])
                    .filter(|dy| (-travel.droop()..=travel.rise()).contains(dy))
                    .filter(|&dy| (aft - arm.moved(travel.at(dy)).x).abs() <= half_width + TOUCH)
                    .collect();
                edges.sort_by(|a, b| b.total_cmp(a));
                Column {
                    aft,
                    station: rim(reach, aft.clamp(-half_width, half_width)),
                    edges,
                }
            })
            .filter(|column| !column.edges.is_empty())
            .collect();
        columns.sort_by(|a, b| b.edges[0].total_cmp(&a.edges[0]));
        Self {
            arm,
            travel,
            tread_radius: tread.radius,
            reach,
            across: (tread.spans.iter())
                .flat_map(|&(lo, hi)| [lo, (lo + hi) * 0.5, hi])
                .collect(),
            columns,
            probe_reach: PROBE_REACH + travel.droop(),
        }
    }

    /// How far from the wheel's arc at rest its probes read (m): no column stands farther out than
    /// the arm carries the axle.
    pub(crate) fn probes_within(&self) -> f32 {
        self.arm.farthest(self.travel) + self.probe_reach
    }

    /// How far the wheel has turned (rad) at `lift` with the belt at `phase` (m). It rolls on the
    /// belt's ground run, which the phase carries toward `+z`, so what turns it is the belt that has
    /// passed under its axle: an arm that swings the wheel aft turns it back.
    pub(crate) fn spin(&self, lift: Lift, phase: f64) -> f32 {
        let aft = self.arm.moved(lift).x;
        spin_angle(phase - f64::from(aft), self.tread_radius)
    }
}

/// The height over its axle (m) of a wheel's ground surface `reach` out, `along` the hull from it.
fn rim(reach: f32, along: f32) -> f32 {
    -(reach * reach - along * along).sqrt()
}

/// The height over rest (m) the ground asks of a wheel, within its travel: full droop over open
/// ground, the bump stop under a tall step. `axle` is the wheel's REST axle in hull-local space;
/// `down` is the hull's world down.
///
/// Each column of ground forbids the heights at which the lower arc covers it and stands in it. The
/// answer is the highest forbidden one, where a wheel its spring presses down comes to rest; for a
/// wheel that rises straight it is the deepest press at rest. The answer can jump while a wall
/// passes the wheel: near the droop of a steep arm the wheel moves into a column faster than it rises
/// over it.
pub fn wheel_lift_target<O: DepthOracle>(
    oracle: &O,
    affine: &Affine3A,
    down: Vec3,
    axle: Vec3,
    params: &WheelParams,
) -> f32 {
    let &WheelParams {
        reach, arm, travel, ..
    } = params;
    let mut target = -travel.droop();
    for column in &params.columns {
        if column.edges[0] <= target {
            break; // Neither this column nor any after it can hold the wheel higher.
        }
        let depth = (params.across.iter())
            .map(|&across| {
                let local = axle + Vec3::new(across, column.station, column.aft);
                oracle.depth_along(affine.transform_point3(local), down, params.probe_reach)
            })
            .fold(f32::NEG_INFINITY, f32::max);
        let ground = Vec2::new(column.aft, column.station + depth);
        let presses = |dy: f32| {
            let moved = arm.moved(travel.at(dy));
            let along = column.aft - moved.x;
            along.abs() <= ARC_END * reach + TOUCH
                && moved.y + rim(reach, along) <= ground.y + TOUCH
        };
        // The highest height this column forbids is one where the arc's end passes it, the bump
        // stop, or one where the arc's rim leaves it.
        let leaves = arm.heights_from(ground, reach).into_iter().flatten();
        for dy in column.edges.iter().copied().chain(leaves) {
            if dy > target && dy <= travel.rise() && presses(dy) {
                target = dy;
            }
        }
    }
    target
}

/// Advance one wheel's lift state toward `target`: implicit critically-damped rise
/// (`v' = (v + ω²·e·Δt) / (1 + ωΔt)²` — stable for any ωΔt, settles ≈ 4.7/ω), ballistic fall
/// (an upward launch decelerates first). `lift`/`dvel` are the caller's stored state.
///
/// The RISE rate ([`wheel_lift_rise_omega`]) is a playtest verdict, so it is NOT free to unify with
/// the drawn belt's own instant-rise belly memory (`wrap::ConformEase`) on doctrinal grounds — even
/// though the instant rise is the physically honest one. The asymmetry it leaves — belt up now,
/// wheel up over ~100 ms — is bounded on the drawn side by `wrap::conformed_pts`' running-gear
/// clamp, which caps the belly at the CURRENT circles whether or not they have arrived. MEASURED
/// 2026-07-27 over the crest sweep, the lag is worth 0.23 mm of belt-vs-rim margin with that clamp
/// in place, against the 112.78 mm the missing clamp was worth.
pub fn wheel_lift_step(
    lift: &mut Lift,
    dvel: &mut f32,
    target: f32,
    dt: f32,
    params: &WheelParams,
) {
    let dy = lift.height();
    let err = target - dy;
    let next = if err >= 0.0 {
        let omega = wheel_lift_rise_omega();
        let wdt = omega * dt;
        *dvel = (*dvel + omega * omega * err * dt) / (1.0 + 2.0 * wdt + wdt * wdt);
        (dy + *dvel * dt).min(target)
    } else {
        *dvel -= super::derive::G * dt;
        let fallen = dy + *dvel * dt;
        if fallen <= target {
            *dvel = 0.0;
        }
        fallen.max(target)
    };
    *lift = params.travel.at(next);
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use bevy::math::Quat;

    use super::*;

    /// Ground of one height per `z`, read with the oracle's DIRECTIONAL-cast semantics: penetration
    /// along a downward probe is `height − station.y` (positive when the station sits below the
    /// surface), saturated to ±`reach` like a real contact cast. It keeps every station it was read
    /// at, with the depth.
    struct Ground<F> {
        height: F,
        read: RefCell<Vec<(Vec3, f32)>>,
    }

    fn ground<F: Fn(f32) -> f32>(height: F) -> Ground<F> {
        Ground {
            height,
            read: RefCell::new(Vec::new()),
        }
    }

    impl<F: Fn(f32) -> f32> DepthOracle for Ground<F> {
        fn depth_along(&self, station: Vec3, _: Vec3, reach: f32) -> f32 {
            let depth = ((self.height)(station.z) - station.y).clamp(-reach, reach);
            self.read.borrow_mut().push((station, depth));
            depth
        }
    }

    fn target(oracle: &impl DepthOracle, axle: Vec3, params: &WheelParams) -> f32 {
        wheel_lift_target(oracle, &Affine3A::IDENTITY, Vec3::NEG_Y, axle, params)
    }

    /// FIXTURE: a wheel of 0.3 m on `arm`, 0.1 m of track plate under it, its travel `droop` down and
    /// `rise` up.
    fn hung(arm: Vec2, [droop, rise]: [f32; 2], spans: &[(f32, f32)]) -> WheelParams {
        let tread = WheelTread {
            radius: 0.3,
            spans: spans.to_vec(),
        };
        let travel = Travel::fixture(droop, rise);
        WheelParams::new(SwingArm::fixture(arm), travel, &tread, 0.1)
    }

    /// FIXTURE: a wheel on an arm level and so long that it rises straight.
    fn params(droop: f32, rise: f32) -> WheelParams {
        hung(Vec2::new(1e4, 0.0), [droop, rise], &[(-0.08, 0.08)])
    }

    /// FIXTURE: a wheel behind its pivot (`side` 1) or ahead of it (−1), on an arm that stands
    /// steep at full droop, 0.15 m nearer the pivot than at rest, and passes level on the way up.
    fn swinging(side: f32) -> WheelParams {
        hung(Vec2::new(0.3 * side, -0.15), [0.15, 0.2], &[(-0.08, 0.08)])
    }

    /// A wheel must not lift onto an obstacle between its two declared tread spans. The view
    /// relies on the contact surfaces rather than the union of their lateral bounds.
    #[test]
    fn probes_preserve_the_gap_between_tread_surfaces() {
        struct Between(RefCell<Vec<f32>>);
        impl DepthOracle for Between {
            fn depth_along(&self, station: Vec3, _: Vec3, _: f32) -> f32 {
                self.0.borrow_mut().push(station.x);
                if station.x.abs() < 0.1 { 1.0 } else { -1.0 }
            }
        }
        let oracle = Between(RefCell::new(Vec::new()));
        let params = hung(Vec2::new(1e4, 0.0), [0.2, 0.2], &[(-0.4, -0.2), (0.2, 0.4)]);
        assert_eq!(target(&oracle, Vec3::ZERO, &params), -0.2);
        assert!(oracle.0.borrow().iter().all(|x| x.abs() >= 0.2));
    }

    /// Over open ground every column reads clearance, so the target lands at exactly full droop, NOT
    /// the rest line — the whole point of the envelope: a wheel over a dip drops to green rather than
    /// hanging at rest. Mutant: a probe that reads no farther on a softer suspension, whose end holds
    /// the wheel up as a floor would.
    #[test]
    fn over_open_ground_the_wheel_droops_to_the_end_of_its_travel() {
        // Rest axle high above a distant floor: the lowest arc point is well clear.
        let axle = Vec3::new(0.0, 3.0, 0.0);
        let soft = params(PROBE_REACH + 0.2, 0.12);
        for p in [params(0.17, 0.12), soft, swinging(1.0), swinging(-1.0)] {
            assert_eq!(target(&ground(|_| 0.0), axle, &p), -p.travel.droop());
        }
    }

    /// With the tread + plate exactly kissing flat ground (axle at `reach` above the surface) the
    /// deepest station sits on the plane — zero penetration, zero clearance — so the target is ~0
    /// (rest), inside the envelope. Flat ground is as deep wherever an arm carries the wheel, and the
    /// columns that only a drooping wheel reaches are not read: they could hold it no higher.
    #[test]
    fn on_flat_ground_kissing_the_tread_the_target_is_about_zero() {
        for p in [params(0.17, 0.12), swinging(1.0), swinging(-1.0)] {
            let axle = Vec3::new(0.0, p.reach, 0.0);
            let flat = ground(|_| 0.0);
            let target = target(&flat, axle, &p);
            assert!(target.abs() < 1e-6, "kissing target {target} should be ~0");
            let read = flat.read.borrow();
            for column in p.columns.iter().filter(|column| column.edges[0] <= target) {
                assert!(
                    read.iter().all(|(station, _)| station.z != column.aft),
                    "the ray {} m aft could not hold the wheel over {target}",
                    column.aft
                );
            }
        }
    }

    /// A tall step buries the lower arc at every height of the travel, so the target is exactly the
    /// bump stop.
    #[test]
    fn a_tall_step_holds_the_target_at_the_bump_stop() {
        for p in [params(0.17, 0.12), swinging(1.0), swinging(-1.0)] {
            // Ground a whole reach above the axle — the bottom stations are deep inside it.
            let axle = Vec3::new(0.0, 0.4, 0.0);
            assert_eq!(target(&ground(|_| axle.y + 0.4), axle, &p), p.travel.rise());
        }
    }

    /// FIXTURE: a curb, a wall, a bump, a hole and a slope at `edge`, under a wheel of 0.4 m whose
    /// rest axle stands at the origin.
    fn uneven(edge: f32) -> [Box<dyn Fn(f32) -> f32>; 5] {
        [
            Box::new(move |z| if z < edge { -0.3 } else { -0.45 }),
            Box::new(move |z| if z < edge { -0.55 } else { 0.1 }),
            Box::new(move |z| if (z - edge).abs() < 0.05 { -0.32 } else { -0.6 }),
            Box::new(move |z| if (z - edge).abs() < 0.3 { -0.8 } else { -0.4 }),
            Box::new(move |z| -0.5 + 1.2 * (z - edge).max(0.0)),
        ]
    }

    /// On an arm that carries its wheel straight up, the target is the deepest press any probe reads
    /// at rest, within the travel: the swing alone parts the solve from its readings. A mutant that
    /// takes the lower of a column's two crossings, or reads the ground off by a station, fails.
    #[test]
    fn a_wheel_that_rises_straight_asks_for_its_deepest_press() {
        for edge in (-10..=10).map(|step| step as f32 * 0.043) {
            for height in uneven(edge) {
                let ground = ground(height);
                let p = params(0.17, 0.12);
                let target = target(&ground, Vec3::ZERO, &p);
                let deepest = (ground.read.borrow().iter())
                    .map(|&(_, depth)| depth)
                    .fold(f32::NEG_INFINITY, f32::max);
                assert!(
                    (target - p.travel.at(deepest).height()).abs() < 1e-5,
                    "edge at {edge}: {target} for a press of {deepest}"
                );
            }
        }
    }

    /// The wheel eases down onto its target, so no height above it may stand in the ground, and the
    /// target itself touches it or is full droop: the wheel hangs no higher than the ground holds it.
    /// Mutants: a wheel solved as if it rose straight, the lowest clear height, and an arc's end that
    /// never leaves a column. Checked by standing the wheel at every
    /// millimetre of its travel over every column, whether the solve read it or passed it over.
    /// Nothing here says the target moves smoothly with the edge: near droop a wall makes it jump.
    #[test]
    fn a_swinging_wheel_clears_every_column_and_hangs_no_higher_than_one_holds_it() {
        for side in [1.0, -1.0] {
            let p = swinging(side);
            for edge in (-14..=14).map(|step| step as f32 * 0.043) {
                for (shape, height) in uneven(edge).into_iter().enumerate() {
                    let ground = ground(height);
                    let target = target(&ground, Vec3::ZERO, &p);
                    let presses = |dy: f32, slack: f32| {
                        let axle = p.arm.moved(p.travel.at(dy));
                        p.columns.iter().any(|column| {
                            let across = column.aft - axle.x;
                            across.abs() <= ARC_END * p.reach + slack
                                && axle.y - (p.reach * p.reach - across * across).sqrt()
                                    <= (ground.height)(column.aft) + slack
                        })
                    };
                    let case = format!("side {side}, shape {shape}, edge at {edge}: {target}");
                    assert!(
                        target == -p.travel.droop() || presses(target, 1e-4),
                        "nothing holds the wheel up, {case}"
                    );
                    let above = (0..350)
                        .map(|step| p.travel.rise() - step as f32 * 1e-3)
                        .take_while(|&dy| dy > target);
                    for dy in above {
                        assert!(!presses(dy, -1e-4), "in the ground at {dy}, {case}");
                    }
                }
            }
        }
    }

    /// A wheel rolls on the belt under it, whether its arm carries it along the belt or the belt runs:
    /// the point of its rim that stands on the belt moves with the belt. Mutants: a spin that reads
    /// the phase alone, and one that turns the wheel the other way as it swings; both slide it.
    /// FIXTURE: a wheel that droops from rest in 1 mm steps, on a still belt and on one that runs
    /// either way.
    #[test]
    fn a_wheel_that_swings_rolls_on_the_belt_under_it() {
        for (side, run) in [1.0_f32, -1.0]
            .into_iter()
            .flat_map(|side| [0.0_f32, 2e-3, -2e-3].map(|run| (side, run)))
        {
            let p = swinging(side);
            // The wheel's place along the hull and its turn after `step` steps.
            let at = |step: u8| {
                let lift = p.travel.at(-1e-3 * f32::from(step));
                let turn = p.spin(lift, f64::from(run) * f64::from(step));
                (p.arm.moved(lift).x, Quat::from_rotation_x(turn))
            };
            let mut swung = 0.0_f32;
            for step in 0..150 {
                let ((from, before), (to, after)) = (at(step), at(step + 1));
                let foot = after * before.inverse() * (Vec3::NEG_Y * p.tread_radius);
                let moved = to - from + foot.z;
                swung += (to - from).abs();
                // Resolution: f32 rounding of a rim point and of a wrapped angle.
                assert!(
                    (moved - run).abs() < 1e-5,
                    "side {side}, step {step}: the rim moves {moved} m on a belt that moves {run} m"
                );
            }
            assert!(
                swung > 0.1,
                "fixture: the arm swings its wheel along the belt"
            );
        }
    }

    /// A drooping wheel swings out from over its rest place, and what it meets there holds it as
    /// ground under it does. FIXTURE: a tall wall that the arc at rest stands clear of and the arc
    /// at full droop does not. The wheel stops where its arc's end comes to the wall, to within the
    /// gap between two columns; probes under the arc at rest alone let it hang inside the wall.
    #[test]
    fn a_wall_beside_the_resting_wheel_holds_up_the_one_that_swings_into_it() {
        for side in [1.0, -1.0] {
            let p = swinging(side);
            let clear = 0.08;
            let face = ARC_END * p.reach + clear;
            let wall = ground(|z| if -side * z > face { 0.4 } else { -2.0 });
            let target = target(&wall, Vec3::ZERO, &p);
            let swung = -side * p.arm.moved(p.travel.at(target)).x;
            assert!(
                (swung - clear).abs() <= WIDEST_GAP * p.reach,
                "side {side}: the wheel hangs at {target}, {swung} m towards a wall {clear} m away"
            );
        }
    }
}
