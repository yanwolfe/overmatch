//! Field-driven VIEW wheel articulation (architecture §3): road wheels read the terrain oracle
//! directly and ease toward it — wheels first, then the route wraps them (`ground → wheels →
//! route`, acyclic). Pure functions; the caller owns where the lift is stored and which
//! transforms it writes (GLB view nodes in the game — never sim entities).
//!
//! The wheel's cosmetic travel spans the whole CONTACT ENVELOPE ([`WheelParams::travel`]): from the
//! DROOP ("green") envelope, where the chain-clamped springs put a wheel over a dip or in the air,
//! up to the bump stop, where an obstacle bottoms it.
//! `wheel_lift_target` therefore reports the height over rest the ground asks for, negative on open
//! ground (the wheel wants to drop to green) and positive under terrain, within that band.
//!
//! A wheel swings fore and aft on its arm as it travels, so the ground is read in columns fixed to
//! the hull over the whole width the wheel's lower arc sweeps, and the height is solved from their
//! depths: no reading follows the wheel's present place, which would feed the answer back into the
//! question.
//!
//! Rise is a fast critically-damped ease integrated IMPLICITLY (unconditionally stable at any
//! ω·Δt); fall is ballistic (the wheel drops at gravity, not at a tuned rate), toward the target —
//! so an airborne wheel droops to green at gravity rather than snapping. One signed velocity
//! scalar of cosmetic state, shared by both branches.

use bevy::math::{Affine3A, Vec2, Vec3};

use super::circles::{Lift, SwingArm, Travel};
use super::oracle::DepthOracle;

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

/// Running-gear animation taste, shared by every wheel view. Admitted before view startup.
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

/// View wheel-lift parameters. `reach` is the wheel's ground surface (wheel radius + the track
/// plate riding between it and the ground); the lateral stations are the shoe's physics
/// collocation columns.
pub struct WheelParams<'a> {
    pub reach: f32,
    /// What carries the wheel over its travel.
    pub arm: SwingArm,
    /// Rise ease rate (rad/s) — [`wheel_lift_rise_omega`] for every production consumer.
    pub ease_omega: f32,
    /// The contact envelope: the side's own travel with the belt on (`Ride::travel`).
    pub travel: Travel,
    pub lateral_spans: &'a [(f32, f32)],
    /// How far either side of its station a probe reads (m): past the travel and the height of the
    /// lower arc together, or a hole reads shallower than the wheel hangs.
    pub probe_reach: f32,
}

/// The height over rest (m) the ground asks of a wheel, within its travel: full droop over open
/// ground, the bump stop under a tall step. `axle` is the wheel's REST axle in hull-local space;
/// `down` is the hull's world down.
///
/// Each column of ground forbids the heights at which the lower arc covers it and stands in it. The
/// answer is the highest forbidden one, where a wheel its spring presses down comes to rest; for a
/// wheel that rises straight it is the deepest press at rest. The lowest clear height is another
/// matter: near the droop of a steep arm the wheel moves into a column faster than it rises over it,
/// so clear heights lie under forbidden ones too. For the same reason the answer can jump while a
/// wall passes the wheel.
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
    let half_width = ARC_END * reach;
    let rim = |across: f32| -(reach * reach - across * across).sqrt();
    let (forward, aft) = arm.swept(travel);
    let beyond = |end: f32, swung: f32| {
        let count = (swung.abs() / (WIDEST_GAP * reach)).ceil();
        (0..count as usize).map(move |i| end + swung * (i as f32 + 0.5) / count)
    };
    let columns = (WHEEL_ARC.into_iter().map(|sine| sine * reach))
        .chain(beyond(-half_width, forward))
        .chain(beyond(half_width, aft));
    let mut target = -travel.droop();
    for column in columns {
        let station = rim(column.clamp(-half_width, half_width));
        let depth = (params.lateral_spans.iter())
            .flat_map(|&(lo, hi)| [lo, (lo + hi) * 0.5, hi])
            .map(|offset| {
                let local = axle + Vec3::new(offset, station, column);
                oracle.depth_along(affine.transform_point3(local), down, params.probe_reach)
            })
            .fold(f32::NEG_INFINITY, f32::max);
        let ground = Vec2::new(column, station + depth);
        let presses = |dy: f32| {
            let moved = arm.moved(travel.at(dy));
            let across = column - moved.x;
            across.abs() <= half_width + TOUCH && moved.y + rim(across) <= ground.y + TOUCH
        };
        // The highest height this column forbids is the bump stop, or one where the arc's end or
        // its rim leaves the column.
        let edges = [
            arm.heights_at(column - half_width),
            arm.heights_at(column + half_width),
            arm.heights_from(ground, reach),
        ];
        for dy in std::iter::once(travel.rise()).chain(edges.into_iter().flatten().flatten()) {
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
        let wdt = params.ease_omega * dt;
        *dvel = (*dvel + params.ease_omega * params.ease_omega * err * dt)
            / (1.0 + 2.0 * wdt + wdt * wdt);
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

    /// FIXTURE: a wheel on an arm level and so long that it rises straight.
    fn params(droop: f32, rise: f32) -> WheelParams<'static> {
        WheelParams {
            reach: 0.4,
            arm: SwingArm::fixture(Vec2::new(1e4, 0.0)),
            ease_omega: wheel_lift_rise_omega(),
            travel: Travel::fixture(droop, rise),
            lateral_spans: &[(-0.08, 0.08)],
            probe_reach: crate::track::contact::forces::PROBE_REACH,
        }
    }

    /// FIXTURE: a wheel behind its pivot (`side` 1) or ahead of it (−1), on an arm that stands
    /// steep at full droop, 0.15 m nearer the pivot than at rest, and passes level on the way up.
    fn swinging(side: f32) -> WheelParams<'static> {
        WheelParams {
            arm: SwingArm::fixture(Vec2::new(0.3 * side, -0.15)),
            ..params(0.15, 0.2)
        }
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
        let params = WheelParams {
            lateral_spans: &[(-0.4, -0.2), (0.2, 0.4)],
            ..params(0.2, 0.2)
        };
        assert_eq!(target(&oracle, Vec3::ZERO, &params), -0.2);
        assert!(oracle.0.borrow().iter().all(|x| x.abs() >= 0.2));
    }

    /// Over open ground every column reads clearance, so the target lands at exactly full droop, NOT
    /// the rest line — the whole point of the envelope: a wheel over a dip drops to green rather than
    /// hanging at rest.
    #[test]
    fn over_open_ground_the_wheel_droops_to_the_end_of_its_travel() {
        // Rest axle high above a distant floor: the lowest arc point is well clear.
        let axle = Vec3::new(0.0, 3.0, 0.0);
        for p in [params(0.17, 0.12), swinging(1.0), swinging(-1.0)] {
            assert_eq!(target(&ground(|_| 0.0), axle, &p), -p.travel.droop());
        }
    }

    /// With the tread + plate exactly kissing flat ground (axle at `reach` above the surface) the
    /// deepest station sits on the plane — zero penetration, zero clearance — so the target is ~0
    /// (rest), inside the envelope. Flat ground is as deep wherever an arm carries the wheel.
    #[test]
    fn on_flat_ground_kissing_the_tread_the_target_is_about_zero() {
        for p in [params(0.17, 0.12), swinging(1.0), swinging(-1.0)] {
            let axle = Vec3::new(0.0, p.reach, 0.0);
            let target = target(&ground(|_| 0.0), axle, &p);
            assert!(target.abs() < 1e-6, "kissing target {target} should be ~0");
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
    /// millimetre of its travel over the columns the solve read. Nothing here says the target moves
    /// smoothly with the edge: near droop a wall makes it jump.
    #[test]
    fn a_swinging_wheel_clears_every_column_and_hangs_no_higher_than_one_holds_it() {
        for side in [1.0, -1.0] {
            let p = swinging(side);
            for edge in (-14..=14).map(|step| step as f32 * 0.043) {
                for (shape, height) in uneven(edge).into_iter().enumerate() {
                    let ground = ground(height);
                    let target = target(&ground, Vec3::ZERO, &p);
                    let read = ground.read.borrow();
                    let presses = |dy: f32, slack: f32| {
                        let axle = p.arm.moved(p.travel.at(dy));
                        read.iter().any(|&(station, depth)| {
                            let across = station.z - axle.x;
                            across.abs() <= ARC_END * p.reach + slack
                                && axle.y - (p.reach * p.reach - across * across).sqrt()
                                    <= station.y + depth + slack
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
