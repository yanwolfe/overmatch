//! The joint drivetrain integrates both belts and the crank from construction data.
//! `prepare_orders` runs the Driver once per tick; `advance` solves its orders once per solver
//! interval, the drivetrain's one interval (`crate::sim_tick::SIM_STEP`).
//! `TransmissionState` is its mechanical state. The Driver's
//! gear choice and the ledger it reads are [`super::driver`]; the pulls it judges gears by,
//! [`viable_pull`], [`landing_pull`] and [`candidate_pull`], are the drivetrain's and live here.
//! Forces are N, torques N m, belt speeds m/s and crank speed rad/s. The design narrative lives in
//! `transmission-design.md`, "Bounded drivetrain rows".
//!
//! The rejected `STEER_SERVO_BAND` proportional servo loses authority with vehicle scale;
//! steering instead spends a bounded row impulse in the joint block.

pub(crate) use super::block::WarmStart;

use std::num::NonZeroU8;

use bevy::ecs::error::BevyError;

use super::contact::forces::GripParams;
use super::drive::DriveIntent;
use super::driver::{Travel, TurnGear};
use super::side::Side;
use crate::spec::TransmissionSpec;

mod advance;
#[cfg(test)]
pub(crate) use advance::prepare_orders;
pub(crate) use advance::{DriveState, DriveTick, Orders};
mod steering;
#[cfg(test)]
pub(crate) use steering::detents;
pub use steering::{Detent, SteerState, Turn};
use steering::{DrivePath, Fitting, Pulled, Steering, TurnPower};
pub(crate) use steering::{SteerOrder, SteeringSpec, TurnLimit};

#[cfg(feature = "bitprobe")]
use crate::bitprobe::TransmissionProbe;

/// Engine and Driver stand-ins, admitted before the drivetrain can be constructed.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct EngineControl {
    governor_cut_rpm: crate::provenance::Labelled<f32>,
    overrev_margin_rpm: crate::provenance::Labelled<f32>,
    idle_catch_droop_rpm: crate::provenance::Labelled<f32>,
    idle_guard_band_rpm: crate::provenance::Labelled<f32>,
    rev_match_band_rpm: crate::provenance::Labelled<f32>,
    drag_throttle_release: crate::provenance::Labelled<f32>,
    motoring_drag_base_share: crate::provenance::Labelled<f32>,
}

const ENGINE_CONTROL_PATH: &str = "assets/driving/engine.ron";

impl EngineControl {
    fn validate(&self) {
        for (field, number) in [
            ("governor_cut_rpm", &self.governor_cut_rpm),
            ("overrev_margin_rpm", &self.overrev_margin_rpm),
            ("idle_catch_droop_rpm", &self.idle_catch_droop_rpm),
            ("idle_guard_band_rpm", &self.idle_guard_band_rpm),
            ("rev_match_band_rpm", &self.rev_match_band_rpm),
            ("drag_throttle_release", &self.drag_throttle_release),
            ("motoring_drag_base_share", &self.motoring_drag_base_share),
        ] {
            assert!(
                number.value.is_finite()
                    && number.value > 0.0
                    && matches!(number.label, crate::provenance::Provenance::StandIn(_)),
                "{ENGINE_CONTROL_PATH}: {field} must be finite, positive and labelled StandIn; author the missing engine or Driver law"
            );
        }
        assert!(
            self.drag_throttle_release.value <= 1.0 && self.motoring_drag_base_share.value < 1.0,
            "{ENGINE_CONTROL_PATH}: drag_throttle_release and motoring_drag_base_share must be shares below one; fix their authored domains"
        );
        assert!(
            self.idle_guard_band_rpm.value >= self.idle_catch_droop_rpm.value,
            "{ENGINE_CONTROL_PATH}: idle_guard_band_rpm must be at least idle_catch_droop_rpm; widen the guard or narrow the catch so recovery saturates by the guard point"
        );
    }
}

fn engine_control() -> &'static EngineControl {
    static DATA: std::sync::LazyLock<EngineControl> = std::sync::LazyLock::new(|| {
        let data: EngineControl = crate::provenance::from_shipped_str(
            ENGINE_CONTROL_PATH,
            include_str!("../../assets/driving/engine.ron"),
        )
        .unwrap_or_else(|error| panic!("{error}"));
        data.validate();
        data
    });
    &DATA
}

pub(crate) fn dead() -> f32 {
    driver_actuation().dead.value
}
pub(crate) fn park_engage_speed() -> f32 {
    driver_actuation().park_engage_speed.value
}
/// The share of the ground's grip the Driver spends on cornering.
pub(crate) fn corner_share() -> f32 {
    driver_actuation().corner_share.value
}
/// Time the Driver's foot takes from an untouched brake pedal to its full travel (s).
pub(crate) fn brake_apply_s() -> f32 {
    driver_actuation().brake_apply_s.value
}

/// Shared Driver actuation parameters, admitted before play. Labels live with their data.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct DriverActuation {
    reversal_hold_s: crate::provenance::Labelled<f32>,
    dead: crate::provenance::Labelled<f32>,
    park_engage_speed: crate::provenance::Labelled<f32>,
    neutral_speed_m_s: crate::provenance::Labelled<f32>,
    brake_apply_s: crate::provenance::Labelled<f32>,
    corner_share: crate::provenance::Labelled<f32>,
}

fn driver_actuation() -> &'static DriverActuation {
    static DATA: std::sync::LazyLock<DriverActuation> = std::sync::LazyLock::new(|| {
        const PATH: &str = "assets/driving/actuation.ron";
        let data: DriverActuation = crate::provenance::from_shipped_str(
            PATH,
            include_str!("../../assets/driving/actuation.ron"),
        )
        .unwrap_or_else(|error| panic!("{error}"));
        for (field, number) in [
            ("dead", &data.dead),
            ("park_engage_speed", &data.park_engage_speed),
            ("neutral_speed_m_s", &data.neutral_speed_m_s),
            ("brake_apply_s", &data.brake_apply_s),
            ("corner_share", &data.corner_share),
        ] {
            assert!(
                number.value.is_finite()
                    && number.value > 0.0
                    && matches!(number.label, crate::provenance::Provenance::Taste(_)),
                "{PATH}: {field} must be finite, positive and labelled Taste; author the Driver's feel"
            );
        }
        for (field, share) in [("dead", &data.dead), ("corner_share", &data.corner_share)] {
            assert!(
                share.value <= 1.0,
                "{PATH}: {field} must be a share; author it in (0, 1]"
            );
        }
        assert!(
            data.reversal_hold_s.value.is_finite()
                && data.reversal_hold_s.value > 0.0
                && data.reversal_hold_s.value * (1.0 / crate::sim_tick::SIM_STEP.dt())
                    <= f32::from(u8::MAX)
                && matches!(
                    data.reversal_hold_s.label,
                    crate::provenance::Provenance::Taste(_)
                ),
            "{PATH}: reversal_hold_s must be positive, fit the fixed-tick countdown and be labelled Taste; author the stop-to-reverse pause"
        );
        data
    });
    &DATA
}

/// The engine's declared operating envelope: a piecewise-linear torque curve (N·m over rpm,
/// ascending, clamped at the ends) under a fuel governor at `governed_rpm`.
#[derive(Clone, Debug)]
pub struct EngineParams {
    pub idle_rpm: f32,
    pub governed_rpm: f32,
    /// Declared do-not-exceed crank speed, independent of torque-curve sampling.
    pub crank_limit_rpm: f32,
    /// `(rpm, N·m)` authoring points, ascending rpm.
    pub torque_nm: Vec<(f32, f32)>,
}

/// Delivered-torque polynomial in local rpm, after splitting at curve and fuel-cut knots.
struct TorqueSpan {
    start_rpm: f64,
    width_rpm: f64,
    torque: [f64; 3],
}

/// The joint transmission's declared data — everything vehicle spec, nothing tuned-to-feel.
/// Built from the sheet's block by [`TransmissionParams::admit`].
#[derive(Clone, Debug)]
pub struct TransmissionParams {
    pub engine: EngineParams,
    /// Total reduction (engine rev per sprocket rev), in 1-based forward order.
    /// DERIVED from each authored gear speed, anchor rpm and sprocket radius.
    pub gears_fwd: Vec<f32>,
    pub gears_rev: Vec<f32>,
    /// Sprocket pitch radius (m): belt speed = engine speed / G × r_s.
    pub sprocket_radius: f32,
    /// Declared highest start gear and largest one-window gear step.
    pub launch_gears: u8,
    pub max_step: u8,
    steering: Steering,
    /// Per-side service/parking brake capacity at the sprocket (N).
    pub brake_capacity_n: f32,
    /// Static/dynamic multiplier for a latched, at-rest stop. Sliding uses that stop's own
    /// force rating; the service pedal scales the side stops' dynamic rating.
    pub brake_static_factor: f32,
    /// The motoring drag's mid-band anchor, a share of peak torque ([`engine_drag`]).
    pub drag_fraction: f32,
    /// Crank + flywheel + clutch rotational inertia J (kg·m²).
    pub engine_inertia: f32,
    /// Main clutch torque capacity (N·m), the engaged coupling's transmitted-torque clamp.
    pub clutch_capacity: f32,
    /// DERIVED torque-interruption ticks from authored `shift_secs`: at least one, so every gear
    /// change opens the clutch.
    pub shift_ticks: NonZeroU8,
    /// DERIVED rpm of maximum fuel-governed torque: the launch and steering rev target.
    pub peak_torque_rpm: f32,
    /// Raw curve peak torque, the declared motoring-drag anchor.
    pub peak_torque_nm: f32,
}

/// What the hull and running gear bring to the sheet's transmission.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DriveMount {
    pub(crate) sprocket_radius_m: f32,
    /// Track half-tread `b` (m): the spec's `plane_x`.
    pub(crate) half_tread_m: f32,
    /// DERIVED per-side belt translation + reflected wheel inertia (kg); the coupling uses twice
    /// this value.
    pub(crate) belt_inertia: f32,
    pub(crate) mass_kg: f32,
}

pub(crate) const RPM_TO_RAD: f32 = std::f32::consts::TAU / 60.0;

/// A refusal of the sheet's transmission `field`, saying what to author.
pub(crate) fn refused(field: impl std::fmt::Display, fix: impl std::fmt::Display) -> BevyError {
    format!("track.powertrain.transmission.{field}: {fix}").into()
}

impl TransmissionParams {
    /// Validate the sheet's block on its mount and derive the runtime parameters. Speeds, radii and
    /// the anchor rpm are the source data; reductions and crank ratios derive here, so two numbers
    /// that must agree stay one number.
    pub(crate) fn admit(spec: &TransmissionSpec, mount: DriveMount) -> Result<Self, BevyError> {
        let _ = driver_actuation();
        let TransmissionSpec {
            engine,
            gearbox,
            steering,
            brakes,
        } = spec;
        let DriveMount {
            sprocket_radius_m,
            half_tread_m,
            belt_inertia,
            mass_kg,
        } = mount;
        let positive = |value: f32| value.is_finite() && value > 0.0;
        for (facts, derived, value) in [
            (
                "track.sprocket.teeth / the model's pin pitch",
                "sprocket pitch radius (m)",
                sprocket_radius_m,
            ),
            ("track.pin_plane_x", "half-tread (m)", half_tread_m),
            (
                "track.shoes[].mass / track.link_count / spin_inertia_kgm2 of the wheels",
                "belt inertia a side (kg)",
                belt_inertia,
            ),
        ] {
            if !positive(value) {
                return Err(format!(
                    "{facts}: author facts that make a finite positive {derived}, not {value}"
                )
                .into());
            }
        }
        let brake_capacity_n = brakes.capacity_n(mass_kg)?;
        let brake_static_factor = brakes.static_factor.0;
        let (forward, reverse) = (&gearbox.forward_speeds_kmh.0, &gearbox.reverse_speeds_kmh.0);
        for (field, speeds) in [
            ("gearbox.forward_speeds_kmh", forward),
            ("gearbox.reverse_speeds_kmh", reverse),
        ] {
            // The runtime addresses a gear by a one-based u8.
            if speeds.is_empty()
                || speeds.len() > usize::from(u8::MAX)
                || !speeds.iter().all(|&speed| positive(speed))
                || !speeds.windows(2).all(|pair| pair[0] < pair[1])
            {
                return Err(refused(
                    field,
                    "author 1 to 255 ascending, finite positive speeds (km/h)",
                ));
            }
        }
        let torque_nm = &engine.torque_curve.0;
        let [idle_rpm, governed_rpm, rated_rpm, crank_limit_rpm] = [
            &engine.idle_rpm,
            &engine.governed_rpm,
            &engine.rated_rpm,
            &engine.crank_limit_rpm,
        ]
        .map(|rpm| rpm.0);
        for (field, domain, ok) in [
            (
                // The authored idle guard needs positive crank-speed headroom.
                // The game's damage model can still reach rest.
                "engine.idle_rpm",
                "a finite speed past assets/driving/engine.ron's idle_guard_band_rpm",
                idle_rpm.is_finite() && idle_rpm > engine_control().idle_guard_band_rpm.value,
            ),
            (
                "engine.rated_rpm",
                "a finite positive speed",
                positive(rated_rpm),
            ),
            (
                "engine.governed_rpm",
                "a speed past idle_rpm and no higher than rated_rpm",
                idle_rpm < governed_rpm && governed_rpm <= rated_rpm,
            ),
            (
                "engine.crank_limit_rpm",
                "a finite speed at or beyond completed fuel cut (governed_rpm + \
                 assets/driving/engine.ron's governor_cut_rpm), so fuel is shut off at the limit",
                crank_limit_rpm.is_finite()
                    && crank_limit_rpm - governed_rpm >= engine_control().governor_cut_rpm.value,
            ),
            (
                "engine.torque_curve",
                "two or more finite (rpm, N m) points, ascending from a positive rpm, no torque \
                 below zero",
                torque_nm.len() >= 2
                    && torque_nm.windows(2).all(|w| w[0].0 < w[1].0)
                    && torque_nm
                        .iter()
                        .all(|&(rpm, torque)| positive(rpm) && torque.is_finite() && torque >= 0.0),
            ),
            (
                // The end-clamped tail does not define the crank limit.
                "engine.torque_curve",
                "points that bracket governed_rpm: the first under it, the last at or past it",
                torque_nm
                    .first()
                    .is_some_and(|&(rpm, _)| rpm < governed_rpm)
                    && torque_nm
                        .last()
                        .is_some_and(|&(rpm, _)| rpm >= governed_rpm),
            ),
            (
                "engine.drag_fraction",
                "a share of peak torque above 0, up to 1: every engine drags",
                engine.drag_fraction.0 > 0.0 && engine.drag_fraction.0 <= 1.0,
            ),
            (
                "engine.inertia_kgm2",
                "a finite positive inertia (kg m^2)",
                positive(engine.inertia_kgm2.0),
            ),
            (
                "engine.clutch_capacity_nm",
                "a finite positive torque (N m)",
                positive(engine.clutch_capacity_nm.0),
            ),
            (
                "gearbox.launch_gears",
                "one gear or more",
                gearbox.launch_gears.0 > 0,
            ),
            (
                "gearbox.max_step",
                "one gear or more",
                gearbox.max_step.0 > 0,
            ),
            (
                "brakes.static_factor",
                "a finite factor of 1 or more, its product with the sliding capacity finite",
                brake_static_factor >= 1.0 && (brake_capacity_n * brake_static_factor).is_finite(),
            ),
        ] {
            if !ok {
                return Err(refused(field, format_args!("author {domain}")));
            }
        }

        // The rounded countdown must fit its u8 state field.
        let shift_ticks = Some(gearbox.shift_secs.0 * (1.0 / crate::sim_tick::SIM_STEP.dt()))
            .filter(|ticks| ticks.is_finite() && ticks.round() <= f32::from(u8::MAX))
            .and_then(|ticks| NonZeroU8::new(ticks.round() as u8))
            .ok_or_else(|| {
                refused(
                    "gearbox.shift_secs",
                    "author a cut of 1 to 255 fixed ticks, so every gear change opens the clutch",
                )
            })?;
        let omega_rated = rated_rpm * RPM_TO_RAD;
        let gear = |v_kmh: &f32| omega_rated * sprocket_radius_m / (v_kmh / 3.6);
        let gears_fwd: Vec<f32> = forward.iter().map(gear).collect();
        let gears_rev: Vec<f32> = reverse.iter().map(gear).collect();
        let steering = Steering::admit(
            steering,
            &Fitting {
                mount,
                gears_fwd: &gears_fwd,
                gears_rev: &gears_rev,
                brake_capacity_n,
                brake_static_factor,
            },
        )?;
        let mut derived = Self {
            engine: EngineParams {
                idle_rpm,
                governed_rpm,
                crank_limit_rpm,
                torque_nm: torque_nm.clone(),
            },
            gears_fwd,
            gears_rev,
            sprocket_radius: sprocket_radius_m,
            launch_gears: gearbox.launch_gears.0,
            max_step: gearbox.max_step.0,
            steering,
            brake_capacity_n,
            brake_static_factor,
            drag_fraction: engine.drag_fraction.0,
            engine_inertia: engine.inertia_kgm2.0,
            clutch_capacity: engine.clutch_capacity_nm.0,
            shift_ticks,
            peak_torque_rpm: idle_rpm,
            peak_torque_nm: torque_nm
                .iter()
                .map(|point| point.1)
                .fold(0.0_f32, f32::max),
        };
        derived.peak_torque_rpm = derived.delivered_peak_rpm();
        derived.check_derived(belt_inertia)?;
        derived.check_row_conditioning(belt_inertia)?;
        Ok(derived)
    }

    /// Construction data becomes the full row family here; runtime removes inactive members.
    /// Certifies the unloaded metric only: both effective belt inertias equal `belt_inertia`.
    /// Runtime requires a resolvable optimal independent KKT basis, including any crank-limit
    /// border, in the actual metric M_i = belt_inertia + reaction_slopes[i] * dt. There is no authored
    /// upper bound on those contact slopes. For the mean clutch/steering pair at equal M, the
    /// Gram determinant is (1/(2M) + k²c²/(2M)) / engine_inertia + k²/(4M²): increasing M
    /// can reduce rank separation, so this admission is not a loaded-metric certificate.
    /// Sign reflections preserve conditioning; positive magnitudes cover both ladders and signs.
    fn check_row_conditioning(&self, belt_inertia: f32) -> Result<(), BevyError> {
        let inertias = [self.engine_inertia, belt_inertia, belt_inertia].map(f64::from);
        let paths = self.steering.paths();
        for gear in self.gears_fwd.iter().chain(&self.gears_rev) {
            let k = f64::from(*gear / self.sprocket_radius);
            for path in &paths {
                // Brakes and crank-speed ceilings act along an output's own belts.
                let mut rows = match path {
                    DrivePath::Tied { ratio, .. } => vec![
                        clutch_row(k, MEAN),
                        tie_row(f64::from(*ratio)),
                        belt_row(MEAN),
                    ],
                    // The shaft's own row (`prepare_rows`) meets belts alone, at fixed coefficients.
                    DrivePath::Sided { .. } => SIDES.map(|side| clutch_row(k, side)).to_vec(),
                };
                rows.extend(SIDES.map(belt_row));
                if !super::block::conditioning_resolvable(
                    &inertias, &rows, 0, // This construction's crank coordinate.
                ) {
                    return Err("transmission.steering / gearbox.forward_speeds_kmh / gearbox.reverse_speeds_kmh / engine.rated_rpm / engine.inertia_kgm2 / track.shoes[].mass / track.link_count / roadwheels[].spin_inertia_kgm2 / roadwheels[].tread.radius / track.sprocket.spin_inertia_kgm2 / track.idler.spin_inertia_kgm2 / track.sprocket.teeth / track.idler.radius: row conditioning falls below the solver rank resolution; separate near-dependent ratios or correct the inertias".into());
                }
            }
        }
        Ok(())
    }

    /// `state`, which a peer sent, is one a tank with this transmission can be in.
    pub(crate) fn admit_state(&self, state: &TransmissionState) -> Result<(), ForeignState> {
        let TransmissionState { gear, reverse, .. } = *state;
        let ladder = if reverse {
            &self.gears_rev
        } else {
            &self.gears_fwd
        };
        if !(1..=ladder.len()).contains(&usize::from(gear)) {
            return Err(ForeignState::Gear {
                gear,
                reverse,
                gears: ladder.len(),
            });
        }
        if !self.steering.holds(state.steer) {
            return Err(ForeignState::Steering);
        }
        let finite = |field| match field {
            TransmissionProjectionValue::F32(value) => value.is_finite(),
            TransmissionProjectionValue::U8(_) | TransmissionProjectionValue::Bool(_) => true,
        };
        if !transmission_state_projection(state).into_iter().all(finite) {
            return Err(ForeignState::NotFinite);
        }
        Ok(())
    }

    pub(crate) fn ratio(&self, reverse: bool, gear: u8) -> f32 {
        let ladder = if reverse {
            &self.gears_rev
        } else {
            &self.gears_fwd
        };
        *ladder
            .get(usize::from(
                gear.checked_sub(1).expect("an engaged gear is one-based"),
            ))
            .expect("an engaged gear belongs to its admitted ladder")
    }

    /// The authored scalars can each be finite while their ratios, squared coupling terms or
    /// force capacities overflow/underflow. Refuse those coupled outputs before publication.
    fn check_derived(&self, belt_inertia: f32) -> Result<(), BevyError> {
        // Resolution: h*max|dT/domega|/J <= 1 keeps a falling torque branch from reversing
        // a crank-speed perturbation in one explicit interval, h the owner's solver interval.
        // Fuel cut makes each span quadratic; its derivative is linear, so the largest magnitude
        // occurs at a span endpoint.
        let interval = crate::sim_tick::SIM_STEP.solver_dt();
        let slope = self
            .torque_spans()
            .into_iter()
            .map(|span| {
                let [_, b, c] = span.torque;
                b.abs().max((b + 2.0 * c * span.width_rpm).abs())
            })
            .fold(0.0_f64, f64::max);
        // The idle catch is another falling branch; construction losses add their viscous
        // slope when the pedal does not compensate them. Full task rate bounds the catch.
        let idle_slope = f64::from(self.torque_at(self.engine.idle_rpm))
            / f64::from(engine_control().idle_catch_droop_rpm.value);
        let drag_slope = f64::from(
            self.peak_torque_nm * self.drag_fraction * (1.0 - motoring_drag_base_share()),
        ) / f64::from((self.engine.idle_rpm + self.engine.governed_rpm) * 0.5);
        // Fuel cut removes reconstructed losses as well as net curve torque. Across any
        // pedal share, the falling gross branch is bounded by the net slope plus that loss cut.
        let cut_end = self.engine.governed_rpm + engine_control().governor_cut_rpm.value;
        let loss_cut_slope = f64::from(engine_drag(self, cut_end * RPM_TO_RAD).abs())
            / f64::from(engine_control().governor_cut_rpm.value);
        let minimum_inertia = ((slope + loss_cut_slope).max(idle_slope) + drag_slope)
            * f64::from(interval)
            / f64::from(RPM_TO_RAD);
        if !minimum_inertia.is_finite() || f64::from(self.engine_inertia) < minimum_inertia {
            return Err("engine.inertia_kgm2 / torque_curve: solver-interval torque slope is unresolved (torque_curve with governor_cut_rpm, idle_catch_droop_rpm and motoring drag); correct the curve or crank inertia from construction data, widen the named assets/driving/engine.ron control widths, or raise SIM_STEP's solver resolution".into());
        }
        let fail = |field: &str| {
            BevyError::from(format!(
                "track.powertrain.transmission: non-finite or nonpositive derived {field}; correct gearbox speeds, sprocket radius or inertia"
            ))
        };
        for &gear in self.gears_fwd.iter().chain(&self.gears_rev) {
            let coupling = gear / self.sprocket_radius;
            let inverse_inertia =
                1.0 / self.engine_inertia + coupling * coupling / (2.0 * belt_inertia);
            let force = self.peak_torque_nm.min(self.clutch_capacity) * coupling;
            if ![gear, coupling, inverse_inertia, force]
                .into_iter()
                .all(|value| value.is_finite() && value > 0.0)
            {
                return Err(fail("gear reduction, coupling divisor or drive force"));
            }
        }
        // Full net torque bounds positive crank acceleration; a free interval can add T_peak*h/J.
        let free_bound =
            self.overrev_rpm() * RPM_TO_RAD + self.peak_torque_nm / self.engine_inertia * interval;
        let energy_bound = 0.5 * self.engine_inertia * free_bound * free_bound;
        if !energy_bound.is_finite() || energy_bound <= 0.0 {
            return Err(fail(
                "engine.inertia_kgm2 / engine.torque_curve crank energy",
            ));
        }
        if !self.roundoff_force_scale().is_finite()
            || self.roundoff_force_scale() <= 0.0
            || !(2.0 * belt_inertia).is_finite()
            || !(2.0 * self.brake_capacity_n).is_finite()
            || ![self.governed_speed(false), self.governed_speed(true)]
                .into_iter()
                .all(|speed| speed.is_finite() && speed > 0.0)
        {
            return Err(fail(
                "neutral speed, governed speed, paired force capacity or arithmetic scale",
            ));
        }
        Ok(())
    }

    /// DERIVED top-gear speed (m/s) at the fuel governor's rpm for the selected ladder.
    /// External loads may drive the belts faster.
    pub fn governed_speed(&self, reverse: bool) -> f32 {
        let ladder = if reverse {
            &self.gears_rev
        } else {
            &self.gears_fwd
        };
        let top = ladder
            .last()
            .expect("authoring requires a nonempty gear ladder");
        self.engine.governed_rpm * RPM_TO_RAD * self.sprocket_radius / top
    }

    /// Engine torque (N·m) at `rpm`: piecewise-linear over the authored points (end-clamped),
    /// under the fuel-governor cut past `governed_rpm`.
    pub fn torque_at(&self, rpm: f32) -> f32 {
        self.raw_torque_at(rpm) * self.fuel_cut(rpm)
    }

    fn raw_torque_at(&self, rpm: f32) -> f32 {
        let pts = &self.engine.torque_nm;
        if rpm <= pts[0].0 {
            pts[0].1
        } else if rpm >= pts[pts.len() - 1].0 {
            pts[pts.len() - 1].1
        } else {
            let mut t = pts[0].1;
            for w in pts.windows(2) {
                let ((r0, t0), (r1, t1)) = (w[0], w[1]);
                if rpm >= r0 && rpm <= r1 {
                    t = t0 + (t1 - t0) * ((rpm - r0) / (r1 - r0));
                    break;
                }
            }
            t
        }
    }

    /// Split at every slope change of the raw curve or fuel ramp. In local rpm x,
    /// delivered torque is a + b*x + c*x^2; the end-clamped raw tail needs no extra knots.
    fn torque_spans(&self) -> Vec<TorqueSpan> {
        let end = self.engine.governed_rpm + engine_control().governor_cut_rpm.value;
        let mut points: Vec<_> = self
            .engine
            .torque_nm
            .iter()
            .map(|&(rpm, _)| rpm)
            .chain([0.0, self.engine.governed_rpm, end])
            .filter(|rpm| *rpm <= end)
            .collect();
        points.sort_by(f32::total_cmp);
        points.dedup();
        points
            .windows(2)
            .map(|pair| {
                let [start, end] = [pair[0], pair[1]];
                let width = f64::from(end) - f64::from(start);
                let raw = f64::from(self.raw_torque_at(start));
                let raw_slope = (f64::from(self.raw_torque_at(end)) - raw) / width;
                let cut = f64::from(self.fuel_cut(start));
                let cut_slope = (f64::from(self.fuel_cut(end)) - cut) / width;
                TorqueSpan {
                    start_rpm: f64::from(start),
                    width_rpm: width,
                    torque: [
                        raw * cut,
                        raw_slope * cut + raw * cut_slope,
                        raw_slope * cut_slope,
                    ],
                }
            })
            .collect()
    }

    /// A fuel-ramp span can peak between knots. Check its endpoints and quadratic vertex;
    /// ties retain the lowest rpm at or above idle, without requesting unavailable fuel.
    fn delivered_peak_rpm(&self) -> f32 {
        let idle = f64::from(self.engine.idle_rpm);
        self.torque_spans()
            .into_iter()
            .filter(|span| span.start_rpm + span.width_rpm >= idle)
            .fold(
                (idle, f64::from(self.torque_at(self.engine.idle_rpm))),
                |best, span| {
                    let lo = (idle - span.start_rpm).clamp(0.0, span.width_rpm);
                    let [a, b, c] = span.torque;
                    let vertex = if c < 0.0 {
                        (-b / (2.0 * c)).clamp(lo, span.width_rpm)
                    } else {
                        lo
                    };
                    [lo, span.width_rpm, vertex]
                        .into_iter()
                        .fold(best, |best, x| {
                            let torque = a + x * (b + c * x);
                            if torque > best.1 {
                                (span.start_rpm + x, torque)
                            } else {
                                best
                            }
                        })
                },
            )
            .0 as f32
    }

    fn fuel_cut(&self, rpm: f32) -> f32 {
        (1.0 - (rpm - self.engine.governed_rpm) / engine_control().governor_cut_rpm.value)
            .clamp(0.0, 1.0)
    }

    /// The crank speed (rpm) the clutch guard holds an overrun to.
    pub(crate) fn overrev_rpm(&self) -> f32 {
        self.engine.crank_limit_rpm + engine_control().overrev_margin_rpm.value
    }

    pub(crate) fn launch_omega(&self, command: f32) -> f32 {
        (self.engine.idle_rpm + command * (self.peak_torque_rpm - self.engine.idle_rpm))
            * RPM_TO_RAD
    }

    /// Torque scale of the crank-acceleration subtraction, J*omega/h at the over-rev bound, over
    /// the solver interval h the load gate certifies ([`Self::check_derived`]): the interval the
    /// crank's speed change is divided by. Its f32 roundoff follows construction, not hull weight.
    pub(crate) fn roundoff_torque_scale(&self) -> f32 {
        self.engine_inertia * self.overrev_rpm() * RPM_TO_RAD
            / crate::sim_tick::SIM_STEP.solver_dt()
    }

    /// [`Self::roundoff_torque_scale`] at the belt, through the largest admitted crank-to-belt
    /// ratio.
    pub(crate) fn roundoff_force_scale(&self) -> f32 {
        let ratio = self
            .gears_fwd
            .iter()
            .chain(&self.gears_rev)
            .copied()
            .fold(0.0, f32::max);
        self.roundoff_torque_scale() * ratio / self.sprocket_radius
    }
}

/// Solved clutch feedback for the Driver and displays: ordered open, slipping or locked.
/// A guard or reduced capacity never turns a closed order into free gear selection.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum ClutchState {
    Out,
    Slip,
    In,
}

/// A free choice, at spawn and whenever a staffed tank has come to rest, is distinct from take-up of
/// an already selected ratio. A paid shift keeps its selected gear through closing, unless the tank
/// comes to rest in it. Only a lock under propulsive demand ends the launch floor; an idle lock leaves a
/// free choice free. The other free choice, a travel key's in the gear a turn alone has just put in, is
/// [`super::driver::TurnGear`]'s.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum LaunchState {
    Unchosen,
    TakingUp,
    Locked,
}

/// Complete path-dependent drivetrain state, built at spawn and replicated atomically.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct TransmissionState {
    /// 1-based gear in the active ladder.
    pub gear: u8,
    /// Remaining torque-interruption ticks of an in-flight shift.
    pub shift_ticks: u8,
    pub steer: SteerState,
    /// Which ladder is engaged (reverse uses the R ladder).
    pub reverse: bool,
    /// Park lever: set at rest, against released motion back over the gear outside a neutral
    /// pivot, or by a cut that brings the hull to rest or back. It holds both ways during reversal
    /// pause/cut, through such a cut and without intent; launch carries only the rollback shortfall.
    /// A breached lever retains its dynamic brake capacity.
    pub park: bool,
    /// Travel of the Driver's service brake pedal in [0, 1]: the share of the side stops' sliding
    /// capacity that slows the hull. The foot moves it at a finite rate (`foot`).
    pub brake_pedal: f32,
    /// Engine crank speed ω_e (rad/s). Initialized explicitly from
    /// vehicle data by [`Self::from_spec`]; the regenerative tick path has no in-band sentinel.
    pub omega_e: f32,
    /// Clutch row outcome, replicated with the crank and gear.
    pub clutch: ClutchState,
    /// Remaining stopped ticks before a held opposite request may change direction.
    /// Any motion refreshes it; release cancels it without releasing park.
    pub reversal_hold_ticks: u8,
    pub launch: LaunchState,
}

/// Why a transmission state belongs to no tank of a kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ForeignState {
    /// The ladder `reverse` names has `gears` gears, and the state is in none of them.
    Gear {
        gear: u8,
        reverse: bool,
        gears: usize,
    },
    /// The state is another steering mechanism's.
    Steering,
    /// A pedal, a held belt or the crank is at no finite value.
    NotFinite,
}

impl std::fmt::Display for ForeignState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Gear {
                gear,
                reverse,
                gears,
            } => {
                let ladder = if *reverse { "reverse" } else { "forward" };
                write!(f, "in {ladder} gear {gear} of {gears}")
            }
            Self::Steering => f.write_str("in the state of another steering mechanism"),
            Self::NotFinite => f.write_str("with a pedal, held belt or crank at no finite value"),
        }
    }
}

/// One field in the authoritative canonical transmission projection. Float values retain their raw
/// bits.
#[derive(Clone, Copy, Debug)]
pub(crate) enum TransmissionProjectionValue {
    U8(u8),
    Bool(bool),
    F32(f32),
}

/// The exhaustive canonical transmission inventory in its canonical replication/hash/trace order.
/// Adding state fails this destructure until the field is classified exactly once here.
pub(crate) fn transmission_state_projection(
    state: &TransmissionState,
) -> [TransmissionProjectionValue; 12] {
    let TransmissionState {
        gear,
        shift_ticks,
        steer,
        reverse,
        park,
        brake_pedal,
        omega_e,
        clutch,
        reversal_hold_ticks,
        launch,
    } = *state;
    let (detent, behind, mean_hold) = steer.words();
    use TransmissionProjectionValue::{Bool, F32, U8};
    [
        U8(gear),
        U8(shift_ticks),
        U8(detent),
        F32(behind),
        Bool(reverse),
        Bool(park),
        F32(brake_pedal),
        F32(omega_e),
        U8(match clutch {
            ClutchState::Out => 0,
            ClutchState::Slip => 1,
            ClutchState::In => 2,
        }),
        U8(reversal_hold_ticks),
        Bool(mean_hold),
        U8(match launch {
            LaunchState::Unchosen => 0,
            LaunchState::TakingUp => 1,
            LaunchState::Locked => 2,
        }),
    ]
}

impl TransmissionState {
    /// Construct complete regenerative transmission state synchronously from validated vehicle
    /// data. The crank starts at the authored idle speed.
    pub fn from_spec(tp: &TransmissionParams) -> Self {
        Self {
            gear: 1,
            shift_ticks: 0,
            steer: tp.steering.untouched(),
            reverse: false,
            park: true,
            brake_pedal: 0.0,
            omega_e: tp.engine.idle_rpm * RPM_TO_RAD,
            clutch: ClutchState::Out,
            reversal_hold_ticks: 0,
            launch: LaunchState::Unchosen,
        }
    }
}

/// Shared gear/rpm readout for displays; the drivetrain owns their interpretation.
#[derive(Clone, Debug, PartialEq)]
pub struct DriveReadout {
    /// Engine rpm from crank state ω_e, including
    /// sub-idle lugging and, in the game's damage model, a crank at rest when combustion
    /// cannot sustain idle.
    pub rpm: f32,
    /// The chosen gear as a display label, `F1..Fn` forward and `R1..Rn` reverse; `None` while the
    /// Driver has chosen none ([`LaunchState::Unchosen`]).
    pub gear_label: Option<String>,
}

/// Read actual crank rpm, including slip, shift matching and backward back-drive, and the
/// engaged ladder's gear label.
pub fn readout(st: &TransmissionState, tp: &TransmissionParams) -> DriveReadout {
    let ladder: &[f32] = if st.reverse {
        &tp.gears_rev
    } else {
        &tp.gears_fwd
    };
    assert!(
        (1..=ladder.len() as u8).contains(&st.gear),
        "an active gear belongs to its admitted ladder"
    );
    let gear = st.gear;
    let rpm = st.omega_e / RPM_TO_RAD;
    DriveReadout {
        rpm,
        gear_label: (st.launch != LaunchState::Unchosen)
            .then(|| format!("{}{gear}", if st.reverse { 'R' } else { 'F' })),
    }
}

/// The game's damage model: independent staffing, task throughput and local module condition.
/// The drivetrain consumes the task rate once; source condition also remains available when
/// the task has no throughput. Brakes and construction losses retain their own laws.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct DriveSupply {
    pub control_authority: bool,
    pub task_rate: f32,
    /// The engine's HP pool holds anything ([`crate::damage::module_quality`]); the power
    /// readout reads this source even when the task has no throughput.
    pub engine_in_action: bool,
    /// The transmission's held HP share; clutch and steering capacity read this source.
    pub transmission_condition: f32,
}

impl DriveSupply {
    /// The game's damage model: only staffed controls can serve the available Drive task.
    /// The server's control work and the HUD consume this same rate.
    pub(crate) fn served_task_rate(self) -> f32 {
        if self.control_authority {
            self.task_rate
        } else {
            0.0
        }
    }

    /// The game's damage model: the sandbox lab's staffed, full-rate, whole-source fixture.
    pub const WHOLE: Self = Self {
        control_authority: true,
        task_rate: 1.0,
        engine_in_action: true,
        transmission_condition: 1.0,
    };
}

/// Shaped drive axes, requested intent, pre-tick belt speeds and ground reactions.
/// The mixed side commands are probe telemetry only.
#[derive(Clone, Copy, Debug)]
pub struct TransmissionInput {
    /// The game's damage model: what the crew, engine and transmission each supply this tick.
    pub supply: DriveSupply,
    /// Requested pedal before shaping; gear choices must not read the actuator ramp.
    pub intent: DriveIntent,
    pub throttle: f32,
    pub steer: f32,
    pub side_commands: [f32; 2],
    pub speeds: [f32; 2],
    /// The ground reaction each belt meets if it holds its speed through the tick, the hull's own
    /// motion over the tick included (N).
    pub reactions: [f32; 2],
    /// Each reaction's slope against its own belt's speed over the tick (N s/m); the belt solves
    /// against it implicitly.
    pub reaction_slopes: [f32; 2],
    /// What the Driver feels of the hull this tick; `None` until the ledger has closed two ticks.
    pub sensed: Option<super::driver::Sensed>,
}

/// What the joint solve produced: the integrated next belt speeds, the per-side sprocket
/// forces actually applied (telemetry — the `engine` slot of the harness rows), and the
/// operating point for HUD/legend display.
#[derive(Clone, Copy, Debug, Default)]
pub struct TransmissionReport {
    pub next_speeds: [f32; 2],
    /// Assignment trials in the mechanical solve (candidate pricing reports its own work).
    #[cfg(feature = "bitprobe")]
    pub assignments_tried: usize,
    /// Mechanical rows evaluated; candidate pricing is counted separately.
    #[cfg(feature = "bitprobe")]
    pub rows: usize,
    /// Each side's capacity-limited brake supplied the exact stop force: a held constraint.
    pub held: [bool; 2],
    /// A holding brake (a side's stop brake or the held mean path) met a stop beyond its
    /// capacity: what it holds slides under it.
    pub brakes_slide: bool,
    pub forces: [f32; 2],
    /// What of `forces` came through the engaged gear, no brake's share in it (N).
    pub gear_forces: [f32; 2],
    pub rpm: f32,
    pub gear: u8,
    pub reverse: bool,
    pub shifting: bool,
    /// This tick asked the engaged ladder for drive: a propulsive pedal past the dead band.
    pub pulling: bool,
    /// First gear drove a turn with no travel key this tick, or was put in for one.
    pub(super) turns_alone: Option<TurnGear>,
    /// The turn held a belt back with no travel key to let it go.
    pub(super) drags_belt: bool,
    /// The Driver judged the gears for a travel key, whatever came of it.
    pub(super) judged: bool,
    /// The clutch sent drive to the belts this tick: torque along the engaged ladder. A crank
    /// spooling to its launch rpm, an open clutch and overrun send none.
    pub driving: bool,
    /// The clutch held the crank to the belts throughout the reported interval. A tick report
    /// requires every substep locked before the Driver counts it as that gear's held sample.
    pub locked: bool,
    /// The steering order turned nothing ([`SteerOrder::straight`]).
    pub straight: bool,
    /// Combustion power capacity at the pre-tick operating point (W).
    pub power_available: f32,
    /// What the engine burned ([`burn_share`]).
    pub burn: f32,
    /// The last mechanical interval; its named work counters cover the enclosing tick.
    #[cfg(feature = "bitprobe")]
    pub(crate) bitprobe: TransmissionProbe,
}

impl TransmissionReport {
    /// The turn's own gear the next tick finds ([`super::driver::Sensed`]), given what this one `found`:
    /// until the Driver has judged the gears for a travel key, once. A cut, the brake and a moment let go
    /// end nothing, since none of them judges a gear.
    pub(super) fn leaves_turned_alone(&self, found: Option<TurnGear>) -> Option<TurnGear> {
        let gear = match (self.turns_alone, found) {
            (Some(TurnGear::Put(ticks)), _) => TurnGear::Put(ticks),
            (Some(TurnGear::Kept), found) => found.unwrap_or(TurnGear::Kept),
            (None, _) if self.judged => return None,
            (None, found) => found?,
        };
        Some(match gear {
            TurnGear::Put(ticks) if !self.shifting => TurnGear::Put(ticks + 1),
            gear => gear,
        })
    }
}

/// Authored Coulomb share of the motoring-drag anchor, shared with the law's instruments.
pub(crate) fn motoring_drag_base_share() -> f32 {
    engine_control().motoring_drag_base_share.value
}

/// Authored command share at which the pedal blend recovers the whole net curve, shared with the
/// law's fixtures.
pub(super) fn drag_throttle_release() -> f32 {
    engine_control().drag_throttle_release.value
}

/// The game's damage model: construction motoring drag at the crank (N m), independent of
/// pedal and combustion. It is `drag_fraction × peak torque` at the middle of the idle to
/// governed band; the affine Coulomb/viscous shape rises with speed, odd in crank speed.
/// [`free_crank_impulse`] stops it at rest. A descent settles only where this drag and rolling
/// resistance balance the grade before the clutch guard caps what the clutch passes.
/// Combustion reconstructs the gross torque behind the authored net curve (`engine_torques`).
fn engine_drag(tp: &TransmissionParams, omega_e: f32) -> f32 {
    let omega_mid = (tp.engine.idle_rpm + tp.engine.governed_rpm) * 0.5 * RPM_TO_RAD;
    let rise = motoring_drag_base_share()
        + (1.0 - motoring_drag_base_share()) * (omega_e.abs() / omega_mid);
    tp.peak_torque_nm * tp.drag_fraction * rise * omega_e.signum()
}

/// The game's damage model: the full-load curve is net of construction losses. Reconstruct
/// the combustion torque it implies, scale only that source, and charge drag whole. The pedal
/// blend retains the healthy net curve at every command. The crank and gear selector share
/// these three torques (N m), so an emptied engine keeps friction even under full command.
fn engine_torques(
    tp: &TransmissionParams,
    supply: DriveSupply,
    omega: f32,
    command: f32,
) -> [f32; 3] {
    let drag = engine_drag(tp, omega);
    if omega < 0.0 {
        return [0.0, 0.0, drag]; // A backward crank cannot fire.
    }
    let pedal = (command / drag_throttle_release()).clamp(0.0, 1.0);
    // Cubic smoothstep has zero endpoint slopes: 3p² - 2p³.
    let released = pedal * pedal * (3.0 - 2.0 * pedal);
    let rpm = omega / RPM_TO_RAD;
    let curve = tp.torque_at(rpm);
    let cut_drag = drag * tp.fuel_cut(rpm);
    let rate = if supply.engine_in_action {
        supply.served_task_rate()
    } else {
        0.0
    };
    let induced = rate * (command * curve + released * cut_drag);
    let idle_capacity = idle_catch_capacity(tp, supply);
    // Both requests move one rack: the catch asks no more than the served rack gives at full
    // command, so full pedal leaves it nothing to add at any task rate, and it supplies only what
    // the command has not supplied.
    let catch = (idle_capacity * (tp.engine.idle_rpm * RPM_TO_RAD - omega)
        / (engine_control().idle_catch_droop_rpm.value * RPM_TO_RAD))
        .clamp(0.0, idle_capacity)
        .min(rate * (curve + cut_drag));
    [induced, (catch - induced).max(0.0), drag]
}

/// How much of what a healthy engine burns at these revs with its rack full open the two torques of
/// `[induced, idle catch, drag]` ([`engine_torques`]) come from. The whole leaves the governor's cut
/// out: an engine that its governor holds burns less than it could.
fn burn_share(tp: &TransmissionParams, omega: f32, [induced, idle, drag]: [f32; 3]) -> f32 {
    (induced + idle) / (tp.raw_torque_at(omega / RPM_TO_RAD) + drag.abs())
}

/// The [`burn_share`] that holds a free crank at its idling revs against its own drag.
pub(crate) fn idling_burn(tp: &TransmissionParams) -> f32 {
    let omega = tp.engine.idle_rpm * RPM_TO_RAD;
    let drag = engine_drag(tp, omega);
    burn_share(tp, omega, [drag, 0.0, drag])
}

/// The game's driving and damage model: the Driver's idle catch is work by the Drive task,
/// consuming the served task throughput, like commanded fueling.
fn idle_catch_capacity(tp: &TransmissionParams, supply: DriveSupply) -> f32 {
    if supply.engine_in_action {
        supply.served_task_rate() * tp.torque_at(tp.engine.idle_rpm)
    } else {
        0.0
    }
}

/// Instrument for the accepted Driver law: price the crank at the shaft speed, or the
/// commanded launch speed while slipping, bounded by the clutch. A cut cannot reverse a free
/// crank, so pricing uses the saturated catch floor. This shared price does not select a gear
/// or change delivery.
#[cfg(any(test, feature = "bitprobe"))]
pub(crate) fn price_driver_force(
    tp: &TransmissionParams,
    supply: DriveSupply,
    shaft: f32,
    gear: f32,
    command: f32,
    clutch: ClutchState,
) -> f32 {
    let capacity = supply.transmission_condition * tp.clutch_capacity * gear / tp.sprocket_radius;
    free_driver_force(tp, supply, shaft, gear, command, clutch).clamp(-capacity, capacity)
}

#[cfg(any(test, feature = "bitprobe"))]
fn free_driver_force(
    tp: &TransmissionParams,
    supply: DriveSupply,
    shaft: f32,
    gear: f32,
    command: f32,
    clutch: ClutchState,
) -> f32 {
    let launch_rpm = tp.launch_omega(command) / RPM_TO_RAD;
    let floor = idle_floor(tp, supply, 0.0).unwrap_or(f32::NEG_INFINITY);
    let shaft_rpm = (shaft * gear / tp.sprocket_radius / RPM_TO_RAD).max(floor / RPM_TO_RAD);
    // A take-up price starts at its launch floor; a locked price follows the shaft.
    let rpm = if clutch != ClutchState::In {
        launch_rpm.max(shaft_rpm)
    } else {
        shaft_rpm
    };
    let [induced, idle, drag] = engine_torques(tp, supply, rpm * RPM_TO_RAD, command);
    (induced + idle - drag) * gear / tp.sprocket_radius
}

/// Required driving weight and belt inertia. Support-only contact parameters cannot enter
/// the Driver without grip construction.
#[derive(Clone, Copy)]
pub(crate) struct DriveConstruction {
    grip: GripParams,
    pub(crate) belt_inertia: f32,
}

impl DriveConstruction {
    pub(crate) fn new(grip: GripParams, belt_inertia: f32) -> Self {
        Self { grip, belt_inertia }
    }

    pub(crate) fn weight_n(self) -> f32 {
        2.0 * self.grip.side_weight
    }

    pub(crate) fn grip(self) -> GripParams {
        self.grip
    }
}

/// Coupled translation mass (kg): nominal hull mass and both belt inertias.
pub(crate) fn coupled_mass(fp: &DriveConstruction) -> f32 {
    let hull = fp.weight_n() / super::derive::G;
    hull + 2.0 * fp.belt_inertia
}

/// The Driver's force comparison resolution: cancellation in the crank acceleration follows
/// `J·ω/h` over the solver interval, reflected through the gearbox, independently of weight.
#[derive(bevy::prelude::Resource, Clone, Copy)]
pub(crate) struct DriverResolution {
    pub(crate) crank_roundoff_share: f32,
}

impl DriverResolution {
    /// The margin `M` a gear's spare must exceed (N).
    pub(crate) fn margin_n(&self, tp: &TransmissionParams) -> f32 {
        self.crank_roundoff_share * tp.roundoff_force_scale()
    }

    pub(crate) fn load() -> Self {
        static DATA: std::sync::LazyLock<DriverResolution> = std::sync::LazyLock::new(|| {
            #[derive(serde::Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Source {
                crank_roundoff_share: crate::provenance::Labelled<f32>,
            }
            const PATH: &str = "assets/driving/driver.ron";
            let source: Source = crate::provenance::from_shipped_str(
                PATH,
                include_str!("../../assets/driving/driver.ron"),
            )
            .unwrap_or_else(|error| panic!("{error}"));
            let share = source.crank_roundoff_share;
            assert!(
                matches!(share.label, crate::provenance::Provenance::Resolution(_))
                    && share.value.is_finite()
                    && share.value > 0.0,
                "{PATH}: crank_roundoff_share must be finite, positive and Resolution; remeasure the same-instant crank residual"
            );
            DriverResolution {
                crank_roundoff_share: share.value,
            }
        });
        *DATA
    }
}

pub(super) fn force_margin(tp: &TransmissionParams) -> f32 {
    DriverResolution::load().margin_n(tp)
}

/// Candidate acceleration price with the hull carried in the belt inertia, over one solver
/// interval as delivery is. The physical row assembly owns delivery; candidate pricing supplies a
/// hypothetical starting operating point.
#[expect(
    clippy::too_many_arguments,
    reason = "the force law reads construction, supply, shaft speed, ratio, command, load and clutch"
)]
pub(super) fn candidate_pull(
    tp: &TransmissionParams,
    fp: &DriveConstruction,
    supply: DriveSupply,
    shaft: f32,
    ratio: f32,
    command: f32,
    load: f32,
    clutch: ClutchState,
) -> f32 {
    // An unlocked candidate starts at its launch floor; a locked candidate starts on its shaft.
    let mut price_construction = *fp;
    price_construction.belt_inertia = coupled_mass(fp) * 0.5;
    let shaft_omega = shaft * ratio / tp.sprocket_radius;
    let omega = if clutch == ClutchState::In {
        shaft_omega
    } else {
        shaft_omega.max(tp.launch_omega(command))
    };
    let mut state = TransmissionState {
        omega_e: omega,
        park: false,
        launch: if clutch == ClutchState::In {
            LaunchState::Locked
        } else {
            LaunchState::TakingUp
        },
        ..TransmissionState::from_spec(tp)
    };
    let input = TransmissionInput {
        supply,
        intent: DriveIntent::Axes(super::drive::DriveAxes {
            throttle: command,
            steer: 0.0,
        }),
        throttle: command,
        steer: 0.0,
        side_commands: [command; 2],
        speeds: [shaft; 2],
        reactions: [load * 0.5; 2],
        reaction_slopes: [0.0; 2],
        sensed: None,
    };
    let h = crate::sim_tick::SIM_STEP.solver_dt();
    let controls = Controls {
        input,
        dir: 1.0,
        propulsive: command,
        hold_back: false,
        ceiling: false,
        shifting: false,
        turns_alone: None,
        drags_belt: false,
        judged: false,
        order: tp.steer_order(0.0, false, TurnLimit::Unfelt),
        clutch_open: false,
        ratio,
    };
    let [fuel, catch, drag] = engine_torques(tp, supply, omega, command);
    let (report, _, _) = advance_rows(
        &price_construction,
        tp,
        &mut state,
        &controls,
        free_crank_impulse(tp, omega, fuel + catch, drag, h),
        &mut WarmStart::default(),
        h,
    );
    report.forces.iter().sum()
}

/// Sustained pedal pull: a locked crank may lug; a take-up is priced at its launch floor.
pub(crate) fn viable_pull(
    tp: &TransmissionParams,
    supply: DriveSupply,
    at: f32,
    ratio: f32,
    command: f32,
    prior: ClutchState,
) -> f32 {
    let shaft = at * ratio / tp.sprocket_radius;
    let crank = if prior == ClutchState::In {
        let floor = idle_floor(tp, supply, 0.0).unwrap_or(0.0);
        floor..=shaft.max(floor)
    } else {
        let launch = tp.launch_omega(command).max(shaft);
        launch..=launch
    };
    pedal_pull(tp, supply, command, crank, ratio)
}

/// Free gear price at the signed shaft speed and launch floor; overspeed landings are refused.
pub(crate) fn landing_pull(
    tp: &TransmissionParams,
    supply: DriveSupply,
    at: f32,
    ratio: f32,
    command: f32,
) -> Option<f32> {
    let shaft = at * ratio / tp.sprocket_radius;
    if shaft > tp.engine.crank_limit_rpm * RPM_TO_RAD {
        return None;
    }
    let crank = shaft.max(tp.launch_omega(command));
    Some(pedal_pull(tp, supply, command, crank..=crank, ratio))
}

/// The pull (N) through `ratio` of the most the pedal's own fuel nets over crank speeds `crank`
/// (rad/s), the clutch capping the torque either way.
fn pedal_pull(
    tp: &TransmissionParams,
    supply: DriveSupply,
    command: f32,
    crank: std::ops::RangeInclusive<f32>,
    ratio: f32,
) -> f32 {
    let capacity = supply.transmission_condition * tp.clutch_capacity;
    pedal_peak(tp, supply, command, crank).clamp(-capacity, capacity) * ratio / tp.sprocket_radius
}

/// The most torque the pedal's own fuel nets at the crank over crank speeds `crank` (rad/s, N m).
/// Between the curve's points and the governor ramp's ends the net torque is quadratic in crank
/// speed (a linear curve under a linear fuel ramp, less affine drag), so each span's ends and its
/// parabola's vertex bound it.
fn pedal_peak(
    tp: &TransmissionParams,
    supply: DriveSupply,
    command: f32,
    crank: std::ops::RangeInclusive<f32>,
) -> f32 {
    let (low, high) = crank.into_inner();
    let net = |omega: f32| {
        let [fuel, _, drag] = engine_torques(tp, supply, omega, command);
        fuel - drag
    };
    let governed = tp.engine.governed_rpm;
    // The curve's points and the governor ramp's ends, each ascending, merged in order.
    let mut curve = tp.engine.torque_nm.iter().map(|&(rpm, _)| rpm).peekable();
    let mut ramp = [governed, governed + engine_control().governor_cut_rpm.value]
        .into_iter()
        .peekable();
    let knots = std::iter::from_fn(|| match (curve.peek(), ramp.peek()) {
        (Some(c), Some(r)) if r < c => ramp.next(),
        (Some(_), _) => curve.next(),
        (None, _) => ramp.next(),
    });
    knots
        .map(|rpm| rpm * RPM_TO_RAD)
        .filter(|&omega| omega > low && omega < high)
        .chain([high])
        .scan(low, |from, to| Some([std::mem::replace(from, to), to]))
        .flat_map(|span| {
            let [ends @ .., mid] = [span[0], span[1], 0.5 * (span[0] + span[1])].map(net);
            // The span's parabola in `t` from -1 to 1 across it: `mid + slope t + bend t²`.
            let (slope, bend) = (0.5 * (ends[1] - ends[0]), 0.5 * (ends[0] + ends[1]) - mid);
            let vertex = (bend < 0.0 && slope.abs() < -2.0 * bend)
                .then(|| mid - slope * slope / (4.0 * bend));
            ends.into_iter().chain(vertex)
        })
        .fold(f32::NEG_INFINITY, f32::max)
}

/// How much each belt's speed counts in an output's: a shaft turning both belts, or one a side.
const MEAN: [f64; 2] = [0.5, 0.5];
const SIDES: [[f64; 2]; 2] = [[1.0, 0.0], [0.0, 1.0]];

// Row geometry in crank/left/right speed coordinates; signed ratios select runtime direction.

/// The crank against an output through `shaft_ratio` (rad/s of crank per m/s of belt).
fn clutch_row(shaft_ratio: f64, w: [f64; 2]) -> [f64; 3] {
    [1.0, -shaft_ratio * w[0], -shaft_ratio * w[1]]
}

/// Half the belts' difference against `ratio` of the crank.
fn tie_row(ratio: f64) -> [f64; 3] {
    [-ratio, 0.5, -0.5]
}

/// An output's belts against the hull.
fn belt_row(w: [f64; 2]) -> [f64; 3] {
    [0.0, w[0], w[1]]
}

/// The rating (N of mean force) of the latched brake on the belts' mean, none while the side brakes
/// work.
fn mean_stop(st: &TransmissionState, order: &SteerOrder) -> Option<f32> {
    st.steer.holds_mean().then(|| {
        order
            .mean_stop_n()
            .expect("only a gearbox with a brake of its own latches it")
    })
}

/// What holds a turn's pulled belt over one interval: its clutch or its brake, since a side's lever
/// frees the one before it works the other. The clutch follows the shaft through the interval and the
/// brake the other belt's speed at its start, so together they would fight.
#[derive(Clone, Copy, Debug)]
enum Hold {
    /// The clutch drives the belt up to `behind` the shaft (m/s).
    Drive { behind: f64 },
    /// The brake slows the belt to the speed `to` along travel (m/s), taking no more than `most` (N s)
    /// off it.
    Slow { to: f64, most: f64 },
    /// The brake holds the belt at rest, taking no more than this impulse off it (N s).
    Rest { most: f64 },
    /// The clutch passes the belt up to this impulse (N s), what the other cannot push alone.
    Share { most: f64 },
}

impl Hold {
    /// The hold on `pulled` of `belts`, left then right, travelling along `dir`, over `dt` s: the
    /// clutch's where the ground and the foot, which takes `slowing` (N s) off the belt, would leave it
    /// slower than its hold, or where the other belt cannot push the tank on alone.
    fn of(pulled: Pulled, belts: &[super::block::Speed], slowing: f64, dir: f64, dt: f64) -> Self {
        let belt = &belts[pulled.side.index()];
        let other = dir * belts[1 - pulled.side.index()].value;
        let behind = f64::from(pulled.behind(other as f32));
        let to = other - behind;
        let most = f64::from(pulled.spare_n) * dt;
        if to > 0.0 && dir * belt.value + (dir * belt.free_impulse - slowing) / belt.inertia < to {
            Self::Drive { behind }
        } else if most < 0.0 {
            Self::Share { most: -most }
        } else if to <= 0.0 {
            Self::Rest { most }
        } else {
            Self::Slow { to, most }
        }
    }
}

/// The brakes' rows over an interval of `dt` s, with their static/dynamic capacity and the
/// mean brake's make-before-break transfer; `capacity` is a side brake's impulse over it, and
/// `shares` what each has in use.
fn passive_rows(
    tp: &TransmissionParams,
    st: &TransmissionState,
    controls: &Controls,
    shares: [f32; 2],
    capacity: f64,
    dt: f64,
) -> Vec<super::block::Row> {
    use super::block::{Bounds, Inline, Row};
    let static_factor = f64::from(tp.brake_static_factor);
    if let Some(rating_n) = mean_stop(st, &controls.order) {
        let rating = f64::from(rating_n) * dt;
        return vec![Row {
            jacobian: Inline::from_slice(&belt_row(MEAN)),
            target: 0.0,
            bounds: Bounds::symmetric(rating * static_factor),
            dynamic: Some(Bounds::symmetric(rating)),
        }];
    }
    // Park and a launch hold with the lining's static capacity; the foot and a turn slide it.
    let lever = st.park || controls.hold_back;
    SIDES
        .into_iter()
        .zip(shares)
        .filter(|&(_, share)| lever || share > 0.0)
        .map(|(output, share)| {
            let applied = f64::from(share) * capacity;
            // The foot and a turn slow motion along the gear; a lever refuses motion back against
            // it.
            let bounds = |held: f64| {
                let slows = if st.park { held } else { applied };
                let holds = if lever { held } else { applied };
                if controls.dir > 0.0 {
                    Bounds {
                        lower: -slows,
                        upper: holds,
                    }
                } else {
                    Bounds {
                        lower: -holds,
                        upper: slows,
                    }
                }
            };
            Row {
                jacobian: Inline::from_slice(&belt_row(output)),
                target: 0.0,
                bounds: bounds(if lever {
                    capacity * static_factor
                } else {
                    capacity
                }),
                dynamic: lever.then(|| bounds(capacity)),
            }
        })
        .collect()
}

/// The crank guards' one impulse budget beside its free `crank_impulse`, shared by every row that
/// loads the crank: it bounds the actual sum of the reactions, never reserved path ratings.
fn crank_guard(
    tp: &TransmissionParams,
    st: &TransmissionState,
    controls: &Controls,
    crank_impulse: f64,
) -> super::block::Bounds {
    let crank_free = f64::from(st.omega_e) + crank_impulse / f64::from(tp.engine_inertia);
    let over = tp.overrev_rpm() * RPM_TO_RAD;
    let floor = if st.launch != LaunchState::Locked && controls.propulsive >= dead() {
        tp.launch_omega(controls.propulsive)
    } else {
        idle_floor(tp, controls.input.supply, st.omega_e).unwrap_or(-over)
    };
    super::block::Bounds {
        lower: -(f64::from(tp.engine_inertia) * (crank_free - f64::from(floor)).max(0.0)),
        upper: f64::from(tp.engine_inertia) * (f64::from(over) - crank_free).max(0.0),
    }
}

/// What the main clutch passes over an interval of `dt` s.
fn main_clutch(tp: &TransmissionParams, controls: &Controls, dt: f64) -> super::block::Bounds {
    let supply = controls.input.supply;
    let capacity = if controls.clutch_open {
        0.0
    } else {
        f64::from(tp.clutch_capacity * supply.transmission_condition) * dt
    };
    // Without an operator the spring clutch is passive and closed both ways: served fuel and idle
    // catch are then zero. An operated released pedal cannot drive.
    let released = supply.control_authority && controls.propulsive < dead();
    super::block::Bounds {
        lower: if controls.clutch_open || released {
            0.0
        } else {
            -capacity
        },
        upper: capacity,
    }
}

/// The crank and belts share bounded rows; contact impulses enter their free momenta.
#[derive(Clone, Debug)]
pub(crate) struct MechanicalRows {
    pub(crate) speeds: Vec<super::block::Speed>,
    pub(crate) rows: Vec<super::block::Row>,
    pub(crate) limits: Vec<super::block::ImpulseLimit>,
    main: super::block::Bounds,
    /// The clutch rows, each with whether its clutch is closed rather than holding a belt; none with
    /// the crank off the shaft.
    clutches: Vec<(usize, bool)>,
    tie: Option<usize>,
    stops: std::ops::Range<usize>,
}

impl MechanicalRows {
    pub(crate) fn solve(&self, impulses: [f64; 2], warm: &mut WarmStart) -> super::block::Solution {
        let mut speeds: super::block::Inline<_> = self.speeds.iter().copied().collect();
        for (speed, impulse) in speeds[1..].iter_mut().zip(impulses) {
            speed.free_impulse += impulse;
        }
        super::block::solve_limited(&speeds, &self.rows, &self.limits, warm)
    }
}

/// The bounded rows of one mechanical interval of `h` s.
fn prepare_rows(
    fp: &DriveConstruction,
    tp: &TransmissionParams,
    st: &TransmissionState,
    controls: &Controls,
    crank_impulse: f64,
    h: f32,
) -> MechanicalRows {
    use super::block::{Bounds, ImpulseLimit, Inline, Row, Speed};
    let inp = &controls.input;
    let dt = f64::from(h);
    let k = f64::from(controls.ratio / tp.sprocket_radius);
    let dir = f64::from(controls.dir);
    let mut speeds = vec![Speed {
        value: f64::from(st.omega_e),
        inertia: f64::from(tp.engine_inertia),
        free_impulse: crank_impulse,
    }];
    for i in 0..2 {
        let inertia = f64::from(fp.belt_inertia) + f64::from(inp.reaction_slopes[i]) * dt;
        assert!(
            inertia.is_finite() && inertia > 0.0,
            "a sampled ground slope cannot cancel its belt inertia"
        );
        speeds.push(Speed {
            value: f64::from(inp.speeds[i]),
            inertia,
            free_impulse: -f64::from(inp.reactions[i]) * dt,
        });
    }
    let guard = crank_guard(tp, st, controls, crank_impulse);
    let main = main_clutch(tp, controls, dt);
    let condition = inp.supply.transmission_condition;
    let row = |jacobian: [f64; 3], bounds| Row {
        jacobian: Inline::from_slice(&jacobian),
        target: 0.0,
        bounds,
        dynamic: None,
    };
    // A row that drives a belt along travel, or slows it, and never the other.
    let only = |most: f64| Bounds {
        lower: -most,
        upper: 0.0,
    };
    let order = &controls.order;
    let capacity = f64::from(tp.brake_capacity_n) * dt;
    let mut shares = order.foot(st.brake_pedal, inp.speeds.map(|speed| controls.dir * speed));
    let hold = order.pulled().map(|pulled| {
        let slowing = f64::from(shares[pulled.side.index()]) * capacity;
        (
            pulled.side,
            Hold::of(pulled, &speeds[1..], slowing, dir, dt),
        )
    });
    if let Some((side, Hold::Rest { most })) = hold {
        let share = &mut shares[side.index()];
        *share = share.max((most / capacity).min(1.0) as f32);
    }
    // The drive's own rows, what bounds the crank's impulse through them, and each output the crank
    // can overrun with the share of its brakes in use.
    let (mut rows, clutches, tie, crank, outputs) = match order.path {
        DrivePath::Tied {
            ratio, capacity_n, ..
        } => (
            vec![
                row(clutch_row(dir * k, MEAN), main),
                row(
                    tie_row(f64::from(ratio)),
                    Bounds::symmetric(2.0 * f64::from(capacity_n * condition) * dt),
                ),
            ],
            vec![(0, true)],
            Some(1),
            guard,
            vec![(MEAN, shares[0].max(shares[1]))],
        ),
        DrivePath::Sided { capacity_n, .. } => {
            let passes = f64::from(capacity_n * condition) * dt;
            let (mut rows, mut clutches) = (Vec::new(), Vec::new());
            if main.lower == main.upper {
                // A main clutch passing nothing takes the crank off the shaft, which still carries
                // from belt to belt what a side clutch passes. Rows on the crank would state the
                // same and leave the belts its roundoff.
                match hold {
                    None => rows.push(row(tie_row(0.0), Bounds::symmetric(2.0 * passes))),
                    Some((side, Hold::Drive { behind })) => {
                        let ahead = dir * f64::from(side.sign());
                        rows.push(Row {
                            target: 0.5 * behind,
                            ..row(tie_row(0.0).map(|w| ahead * w), only(2.0 * passes))
                        });
                    }
                    Some((side, Hold::Share { most })) => {
                        let ahead = dir * f64::from(side.sign());
                        rows.push(row(
                            tie_row(0.0).map(|w| ahead * w),
                            only(2.0 * passes.min(most)),
                        ));
                    }
                    Some((_, Hold::Slow { .. } | Hold::Rest { .. })) => {}
                }
            } else {
                for side in Side::ALL {
                    let jacobian = clutch_row(dir * k, SIDES[side.index()]);
                    match hold {
                        Some((pulled, Hold::Drive { behind })) if pulled == side => {
                            clutches.push((rows.len(), false));
                            rows.push(Row {
                                target: k * behind,
                                ..row(jacobian, only(passes / k))
                            });
                        }
                        Some((pulled, Hold::Share { most })) if pulled == side => {
                            clutches.push((rows.len(), false));
                            rows.push(row(jacobian, only(passes.min(most) / k)));
                        }
                        Some((pulled, _)) if pulled == side => {}
                        _ => {
                            clutches.push((rows.len(), true));
                            rows.push(row(jacobian, Bounds::symmetric(passes / k)));
                        }
                    }
                }
            }
            (
                rows,
                clutches,
                None,
                // The main clutch is in series above both side clutches, so it bounds their sum.
                Bounds {
                    lower: guard.lower.max(main.lower),
                    upper: guard.upper.min(main.upper),
                },
                Side::ALL
                    .into_iter()
                    .filter(|&side| hold.is_none_or(|(pulled, _)| pulled != side))
                    .map(|side| (SIDES[side.index()], shares[side.index()]))
                    .collect(),
            )
        }
    };
    let first_stop = rows.len();
    rows.extend(passive_rows(tp, st, controls, shares, capacity, dt));
    let stops = first_stop..rows.len();
    // Belts the brakes only slow, to a speed along travel: the crank's ceiling and a turn's hold.
    // They work with the capacity the foot leaves: one device, used once.
    let ceiling = controls.ceiling && !controls.clutch_open && !st.steer.holds_mean() && !st.park;
    let limit = f64::from(tp.engine.crank_limit_rpm * RPM_TO_RAD) / k;
    let slowed = outputs
        .into_iter()
        .filter(|_| ceiling)
        .map(|(output, used)| (output, used, limit, capacity));
    let held = hold.and_then(|(side, hold)| match hold {
        Hold::Slow { to, most } => Some((SIDES[side.index()], shares[side.index()], to, most)),
        Hold::Drive { .. } | Hold::Rest { .. } | Hold::Share { .. } => None,
    });
    for (output, used, target, most) in slowed.chain(held) {
        let spare = (capacity * (1.0 - f64::from(used))).min(most);
        if spare > 0.0 {
            rows.push(Row {
                target,
                ..row(
                    belt_row(output.map(|w| dir * w)),
                    only(spare / output[0].max(output[1])),
                )
            });
        }
    }

    let limits = vec![ImpulseLimit {
        coefficients: rows.iter().map(|r| r.jacobian[0]).collect(),
        bounds: crank,
    }];
    MechanicalRows {
        speeds,
        rows,
        limits,
        main,
        clutches,
        tie,
        stops,
    }
}

/// The outcome of `mechanical`'s rows solved over their interval of `h` s.
fn finish_rows(
    st: &mut TransmissionState,
    controls: &Controls,
    mechanical: &MechanicalRows,
    solved: &super::block::Solution,
    h: f32,
) -> (TransmissionReport, f32, f32) {
    let MechanicalRows {
        rows,
        main,
        clutches,
        tie,
        stops,
        ..
    } = mechanical;
    let mut stops = stops.clone();
    let dt = f64::from(h);
    let forces_of_first = |count: usize| {
        let mut forces = [0.0_f64; 2];
        for (row, outcome) in rows.iter().zip(&solved.rows).take(count) {
            for (force, coefficient) in forces.iter_mut().zip(&row.jacobian[1..]) {
                *force += coefficient * outcome.impulse / dt;
            }
        }
        forces.map(|force| force as f32)
    };
    let forces = forces_of_first(rows.len());
    let gear_forces = forces_of_first(stops.start); // The gear's rows come before every brake's.
    // A held belt's clutch slips by intent; the crank is held by the side still closed.
    let locked = main.lower != main.upper
        && clutches
            .iter()
            .filter(|&&(_, closed)| closed)
            .all(|&(i, _)| !rows[i].slips(&solved.speeds));
    st.clutch = if controls.clutch_open {
        ClutchState::Out
    } else if locked {
        ClutchState::In
    } else {
        ClutchState::Slip
    };
    if locked && controls.propulsive >= dead() {
        st.launch = LaunchState::Locked;
    }
    assert!(
        solved.speeds.iter().all(|v| (*v as f32).is_finite()),
        "the solved crank and belt speeds must fit their finite public representation"
    );
    st.omega_e = solved.speeds[0] as f32;
    let through: f64 = clutches.iter().map(|&(i, _)| solved.rows[i].impulse).sum();
    // An open or released main clutch passes no drive: what remains runs from one belt to the other
    // through the shaft between closed side clutches.
    let driving = main.lower < 0.0 && through < 0.0;
    let next_speeds = [solved.speeds[1] as f32, solved.speeds[2] as f32];
    let held = [0, 1].map(|side| {
        !st.steer.holds_mean()
            && next_speeds[side] == 0.0
            && stops.clone().any(|i| rows[i].jacobian[side + 1] != 0.0)
    });
    let brakes_slide =
        stops.any(|i| solved.rows[i].impulse != 0.0 && rows[i].starts_sliding(&solved.speeds));
    let steer_force = tie.map_or(0.0, |i| (solved.rows[i].impulse / dt) as f32);
    let clutch_torque = -through / dt;
    (
        TransmissionReport {
            next_speeds,
            #[cfg(feature = "bitprobe")]
            assignments_tried: solved.assignments_tried,
            #[cfg(feature = "bitprobe")]
            rows: rows.len(),
            held,
            brakes_slide,
            forces,
            gear_forces,
            rpm: st.omega_e / RPM_TO_RAD,
            gear: st.gear,
            reverse: st.reverse,
            shifting: controls.shifting,
            pulling: controls.propulsive >= dead(),
            turns_alone: controls.turns_alone,
            drags_belt: controls.drags_belt,
            judged: controls.judged,
            driving,
            locked,
            straight: controls.order.straight(),
            ..TransmissionReport::default()
        },
        clutch_torque as f32,
        steer_force,
    )
}

fn advance_rows(
    fp: &DriveConstruction,
    tp: &TransmissionParams,
    st: &mut TransmissionState,
    controls: &Controls,
    crank_impulse: f64,
    warm: &mut WarmStart,
    h: f32,
) -> (TransmissionReport, f32, f32) {
    let mechanical = prepare_rows(fp, tp, st, controls, crank_impulse, h);
    let solved = mechanical.solve([0.0; 2], warm);
    finish_rows(st, controls, &mechanical, &solved, h)
}

fn requests_other_ladder(command: f32, reverse: bool) -> bool {
    command.abs() >= dead() && (command < 0.0) != reverse
}

/// Both side stops must have landed exactly at rest before the stopped reversal countdown runs.
/// Motion refreshes the countdown; release cancels it without releasing the stop. The countdown
/// is in the Driver's ticks, `SIM_STEP`'s.
fn swap_ladder_direction(
    tp: &TransmissionParams,
    st: &mut TransmissionState,
    inp: &TransmissionInput,
    command: f32,
    brake: bool,
) {
    if !requests_other_ladder(command, st.reverse) || brake {
        st.reversal_hold_ticks = 0;
    } else if inp.speeds != [0.0; 2] || st.steer.holds_mean() {
        st.reversal_hold_ticks = (driver_actuation().reversal_hold_s.value
            / crate::sim_tick::SIM_STEP.dt())
        .ceil() as u8;
    } else if st.reversal_hold_ticks > 0 {
        st.reversal_hold_ticks -= 1;
    } else if st.shift_ticks == 0 {
        st.reverse = command < 0.0;
        st.gear = 1;
        st.shift_ticks = tp.shift_ticks.get();
    }
}

/// One tick of the Driver's foot on the service brake: toward the travel `asked` for and never
/// past it, pressing over [`brake_apply_s`] and lifting at the pedals' shared rate.
fn foot(pedal: f32, asked: f32) -> f32 {
    let rate = if asked > pedal {
        1.0 / brake_apply_s()
    } else {
        super::drive::drive_feel().rise_per_second.0
    };
    super::drive::approach(pedal, asked, rate * crate::sim_tick::SIM_STEP.dt())
}

#[derive(Clone, Copy, Debug)]
struct Controls {
    input: TransmissionInput,
    dir: f32,
    propulsive: f32,
    /// The side stops refuse motion back against the gear at whole capacity, whatever the pedal:
    /// a launch never rolls back, and a light stop up a slope ends held.
    hold_back: bool,
    ceiling: bool,
    shifting: bool,
    turns_alone: Option<TurnGear>,
    drags_belt: bool,
    judged: bool,
    order: SteerOrder,
    clutch_open: bool,
    ratio: f32,
}

/// Orders depend on intent. Static mean support survives until side stops can latch at rest;
/// a hold starting with nonzero mean slip has no static support to preserve, so every exit is immediate.
fn driver(
    fp: &DriveConstruction,
    tp: &TransmissionParams,
    st: &mut TransmissionState,
    inp: &TransmissionInput,
) -> Controls {
    let mut input = *inp;
    let staffed = input.supply.control_authority;
    let work = input.supply.served_task_rate() > 0.0;
    if !staffed {
        input.throttle = 0.0;
    }
    if !work {
        input.steer = 0.0;
    }
    let (command, brake) = match input.intent {
        DriveIntent::Axes(axes) => (if staffed { axes.throttle } else { 0.0 }, false),
        DriveIntent::Brake => (0.0, true),
    };
    let requested = command.abs() >= dead();
    let mean = (input.speeds[0] + input.speeds[1]) * 0.5;
    // The tick's one order. A swap of ladders, below, needs both belts parked at rest, where no turn
    // moves them.
    let against = brake || requests_other_ladder(command, st.reverse);
    let dir = if st.reverse { -1.0 } else { 1.0 };
    // What first gear pulls from rest on the pedal, the most of any gear: the engaged one's own would
    // change the tank's arc with every gear change.
    let pull = {
        let pedal = command.abs().min(1.0);
        let launch = tp.launch_omega(pedal);
        let ratio = tp.ratio(st.reverse, 1);
        pedal_pull(tp, input.supply, pedal, launch..=launch, ratio)
    };
    let travel = if against {
        Travel::Against
    } else if requested && pull > 0.0 {
        Travel::Onward {
            dir,
            passes_n: if st.shift_ticks > 0 {
                0.0
            } else {
                pull.min((tp.steering).side_passes_n(input.supply.transmission_condition))
            },
        }
    } else {
        Travel::Free
    };
    let mut order = tp.steer_order(
        input.steer,
        st.reverse,
        super::driver::turn_limit(fp, input.sensed, travel),
    );
    // The last of a stop: the slower belt of a geared turn, or the faster on side clutches, which tie
    // no difference, runs below first gear's idle speed. A tank going straight is refused a geared
    // turn at a speed higher by half its belt difference, so steering that has centred, which evens
    // the belts, does not flicker back. Without that difference a tight geared turn never gets here:
    // its inner belt rests against the stop while the crank drives the outer.
    let landing = input.speeds[0].abs().max(input.speeds[1].abs()) - order.tied_difference()
        < tp.engine.idle_rpm * RPM_TO_RAD * tp.sprocket_radius / tp.ratio(st.reverse, 1);
    // A braked tank steers until then; both belts must land at rest for park and a reversal.
    if (landing && against) || (st.steer.holds_mean() && mean == 0.0 && requested) {
        input.steer = 0.0;
        order = tp.steer_order(0.0, st.reverse, TurnLimit::Unfelt);
    }
    // Without a pedal, only a turn that asks something of the engine moves the tank: the crank's own
    // turn, or a drive in first gear, which the Driver works as it does a travel key.
    let unpedalled = !brake && !requested;
    let steer_only = unpedalled && matches!(order.power, TurnPower::Crank(_));
    let low = match order.power {
        TurnPower::LowGear(share) if unpedalled && staffed => Some(share),
        _ => None,
    };
    let travels = requested || low.is_some();
    // Rest ends a launch, so the next pull takes the gear it calls for and not the one the tank came to
    // rest in, nor the one a cut was buying for a tank that rolled. Only a gear taking up under a pull
    // keeps its choice: a hull held at rest would otherwise hunt between gears.
    let at_rest = input.speeds == [0.0; 2] || (st.steer.holds_mean() && mean == 0.0);
    let taking_up =
        st.launch == LaunchState::TakingUp && st.shift_ticks == 0 && travels && !against;
    if staffed && at_rest && !taking_up {
        st.launch = LaunchState::Unchosen;
    }
    let turns_alone = low.and_then(|_| super::driver::low_gear(st, tp, input.speeds));
    let low = low.filter(|_| turns_alone.is_some() && st.shift_ticks == 0);
    // A turn on the spot: the crank turns a tank that no longer rolls on along its gear, or goes round
    // a belt already at rest.
    let slower = (dir * input.speeds[0]).min(dir * input.speeds[1]);
    let pivots =
        steer_only && (mean.abs() < driver_actuation().neutral_speed_m_s.value || slower <= 0.0);
    // Keep a retiring mean hold only while it has static support to preserve. The straight
    // steering tie arrests differential motion before exact-rest transfer to both side discs.
    if st.steer.holds_mean() && !steer_only && (mean != 0.0 || input.speeds == [0.0; 2]) {
        st.park = true;
        st.steer.release_mean();
    }
    if staffed {
        if travels {
            if requests_other_ladder(command, st.reverse) && input.speeds == [0.0; 2] {
                st.park = true;
            }
            if !requests_other_ladder(command, st.reverse) && st.shift_ticks == 0 {
                st.park = false;
            }
            // A cut opens the clutch: the latch holds a hull the cut brings to rest or back.
            if st.shift_ticks != 0 && (input.speeds == [0.0; 2] || mean * dir < 0.0) {
                st.park = true;
            }
        } else if steer_only {
            if pivots {
                tp.steering.latch_mean(&mut st.steer);
            }
            // Steering intent releases the side stops; a constructed hold takes their mean.
            st.park = false;
        } else if !st.steer.holds_mean() && (input.speeds == [0.0; 2] || mean * dir < 0.0) {
            st.park = true;
        }
    }
    if work {
        swap_ladder_direction(tp, st, &input, command, brake);
    }
    let opposing = requests_other_ladder(command, st.reverse);
    let dir = if st.reverse { -1.0 } else { 1.0 };
    // No key asks the tank on and no lever holds it: the Driver's foot brings it to rest.
    let drives = (requested && !opposing) || low.is_some();
    let stopping = staffed && !drives && !st.park && !st.steer.holds_mean();
    // It gives back what pushes the tank on, so a slope slows it as the level does. The share is of
    // what the whole pedal brakes under this order: a turn lets one belt off.
    let along = input.speeds.map(|speed| dir * speed);
    let given_back = input.sensed.filter(|_| stopping).map_or(0.0, |sensed| {
        let whole = order.foot(1.0, along).iter().sum::<f32>();
        sensed.pushes_on(dir) / (whole * tp.brake_capacity_n)
    });
    // Released while landing, the Driver brakes to rest: a lever holds, a foot stops, so park
    // waits for that rest.
    let settling = landing && stopping && !travels && !steer_only;
    // A lever pulled against the motion asks for its own share of travel, beside the slope's.
    let asked = if brake || settling {
        1.0
    } else if opposing {
        command.abs().min(1.0)
    } else {
        0.0
    };
    st.brake_pedal = foot(st.brake_pedal, (asked + given_back).min(1.0));
    let braking = st.brake_pedal > 0.0;
    // No pull works against the Driver's own foot.
    // A pending mean-stop handover serves none against its own stop: the exact-rest transfer
    // above admits the replacement lever's static capacity before the pedal can drive.
    let propulsive = if braking || st.steer.holds_mean() {
        0.0
    } else {
        low.unwrap_or(input.throttle * dir).clamp(0.0, 1.0)
    };
    st.steer.follow(input.steer, &order, along);
    let mut judged = false;
    if work && let Some(sensed) = input.sensed {
        judged = super::driver::choose(
            st,
            tp,
            fp,
            &input,
            &order,
            // A backward crank cannot combust; a paid cut cannot buy that unavailable source.
            if braking || st.omega_e < 0.0 {
                0.0
            } else {
                command.abs().min(1.0)
            },
            sensed,
        );
    }
    let shifting = advance_shift_window(st);
    // A pull waits with the clutch open for the gear the Driver is about to choose: no ledger yet is
    // a real state. A tank without Drive work has no choice coming, so it stays in the gear it stands
    // in, held back by the engine's drag and the crank's ceiling.
    let clutch_open =
        shifting || (work && st.launch == LaunchState::Unchosen && propulsive >= dead());
    Controls {
        input,
        dir,
        propulsive,
        hold_back: asked > 0.0 || (travels && !shifting),
        ceiling: staffed,
        shifting,
        turns_alone,
        drags_belt: order.pulled().is_some() && !matches!(travel, Travel::Onward { .. }),
        judged,
        order,
        clutch_open,
        ratio: tp.ratio(st.reverse, st.gear),
    }
}

/// The crank's free impulse over one interval of `dt` (N m s): `fuel` torque whole, construction
/// `drag` stopped at rest. The stop is stated in speed: drag takes `drag·dt/J` off the crank,
/// clamped to ±|ω|. Motoring drag is odd in ω ([`engine_drag`]), so the one clamp serves a crank
/// turning either way and leaves nothing at ω = 0: drag alone never carries a free crank across
/// rest, while clutch work may still back-drive it. `J·ω` of two f32 values is exact in f64 (48
/// significant bits), so with no fuel a stopped crank's free speed `ω − (J·ω)/J` is exactly zero.
/// The solver keeps ω as its interval-start speed (`block::Speed::value`) for its stick/slide
/// test; the stop reaches it only through this impulse.
fn free_crank_impulse(tp: &TransmissionParams, omega: f32, fuel: f32, drag: f32, dt: f32) -> f64 {
    let (omega, inertia, dt) = (
        f64::from(omega),
        f64::from(tp.engine_inertia),
        f64::from(dt),
    );
    assert!(
        omega.is_finite(),
        "crank speed is finite: construction bounds its energy (`check_derived`)"
    );
    let decrement = (f64::from(drag) * dt / inertia).clamp(-omega.abs(), omega.abs());
    f64::from(fuel) * dt - inertia * decrement
}

/// Engine force law at the starting crank speed: the crank's free impulse (N m s) over an
/// interval of `h` s, the combustion power available (W) and the [`burn_share`]. Pedal, steering and
/// shift matching request one fuel rack; idle catch and construction drag retain their own
/// data-owned laws.
#[expect(
    clippy::too_many_arguments,
    reason = "the free-impulse law's inputs: params, supply, the turn's crank speed, engagement, throttle, belt speed, ratio, crank speed and the interval"
)]
fn crank_free(
    tp: &TransmissionParams,
    supply: DriveSupply,
    turning: Option<f32>,
    engaged: bool,
    shifting: bool,
    propulsive: f32,
    m: f32,
    k: f32,
    omega_e: f32,
    h: f32,
    #[cfg(feature = "bitprobe")] probe: &mut TransmissionProbe,
) -> (f64, f32, f32) {
    let matching = shifting.then(|| (m * k).max(tp.launch_omega(propulsive)));
    let asked = matching.into_iter().chain(turning).reduce(f32::max);
    let steer_fuel = asked.map_or(0.0, |omega| {
        ((omega - omega_e) / (engine_control().rev_match_band_rpm.value * RPM_TO_RAD))
            .clamp(0.0, 1.0)
    });
    let u_fuel = if engaged {
        propulsive.max(steer_fuel)
    } else {
        steer_fuel
    };

    let rpm = omega_e / RPM_TO_RAD;
    let torques = engine_torques(tp, supply, omega_e, u_fuel);
    let [tau_ind, tau_idle, tau_drag] = torques;
    let impulse = free_crank_impulse(tp, omega_e, tau_ind + tau_idle, tau_drag, h);

    let p_avail = if supply.engine_in_action {
        tp.torque_at(rpm) * omega_e.max(0.0)
    } else {
        0.0
    };
    #[cfg(feature = "bitprobe")]
    {
        probe.u_fuel = u_fuel * supply.served_task_rate();
        probe.rpm = rpm;
        probe.tau_idle = tau_idle;
        probe.tau_induced = tau_ind;
        probe.tau_drag = tau_drag;
        probe.tau_free = (impulse / f64::from(h)) as f32;
        probe.power_available = p_avail;
    }
    (impulse, p_avail, burn_share(tp, omega_e, torques))
}

/// The saturated catch protects only a nonnegative live crank. A cut's free crank cannot cross
/// zero under drag, so a backward vehicle landing does not revoke this admission in pricing.
/// The test reads the catch the law gives at the guard point, released, so a catch the served rack
/// caps below drag there guards nothing.
fn idle_floor(tp: &TransmissionParams, supply: DriveSupply, omega_e: f32) -> Option<f32> {
    let point = (tp.engine.idle_rpm - engine_control().idle_guard_band_rpm.value) * RPM_TO_RAD;
    let [_, catch, drag] = engine_torques(tp, supply, point, 0.0);
    (omega_e >= 0.0 && catch > drag).then_some(point)
}

/// The input half of the optional drivetrain trace over an interval of `h` s, kept out of the
/// physical solve.
#[cfg(feature = "bitprobe")]
fn input_probe(
    st: &TransmissionState,
    inp: &TransmissionInput,
    m: f32,
    d: f32,
    h: f32,
) -> TransmissionProbe {
    TransmissionProbe {
        throttle: inp.throttle,
        steer: inp.steer,
        side_commands: inp.side_commands,
        speeds: inp.speeds,
        reactions: inp.reactions,
        dt: h,
        mean_speed: m,
        difference_speed: d,
        sensed: inp.sensed.is_some(),
        sensed_speed: inp.sensed.map_or(0.0, |s| s.speed),
        sensed_resistance_n: inp.sensed.map_or(0.0, |s| s.resistance),
        sensed_push_difference_n: inp.sensed.map_or(0.0, |s| s.push_difference),
        omega_pre: st.omega_e,
        ..Default::default()
    }
}

/// The output half of the optional force trace. The operating point is signed shaft speed,
/// reduction and delivered mean-axis force; recording it cannot mutate the physical solve.
#[cfg(feature = "bitprobe")]
fn force_probe(
    tp: &TransmissionParams,
    inp: &TransmissionInput,
    (shaft, reduction, delivered, command): (f32, f32, f32, f32),
    clutch: ClutchState,
    probe: &mut TransmissionProbe,
) {
    probe.priced_force_n = price_driver_force(tp, inp.supply, shaft, reduction, command, clutch);
    probe.delivered_force_n = delivered;
}

/// Consume one tick of the paid drive interruption.
fn advance_shift_window(st: &mut TransmissionState) -> bool {
    let shifting = st.shift_ticks > 0;
    st.shift_ticks = st.shift_ticks.saturating_sub(1);
    shifting
}

/// One interval's free momentum and bounded rows, shared by live contacts and resting trials.
#[derive(Clone, Debug)]
pub(crate) struct PreparedDrive {
    pub(crate) mechanical: MechanicalRows,
    controls: Controls,
    power: f32,
    burn: f32,
    #[cfg(feature = "bitprobe")]
    omega_pre: f32,
    #[cfg(feature = "bitprobe")]
    ratio: f32,
    #[cfg(feature = "bitprobe")]
    probe: TransmissionProbe,
}

pub(crate) fn prepare_advance(
    fp: &DriveConstruction,
    tp: &TransmissionParams,
    state: &DriveState,
    orders: &Orders,
    h: f32,
) -> PreparedDrive {
    assert!(
        h.is_finite() && h > 0.0,
        "a mechanical substep has a positive finite duration"
    );
    let mut controls = orders.controls;
    let reference = controls.input;
    controls.input.speeds = state.speeds;
    // R(v) = R(v_ref) + slope * (v - v_ref); the sampled law stays fixed for this tick.
    controls.input.reactions = [0, 1].map(|i| {
        reference.reactions[i]
            + reference.reaction_slopes[i] * (state.speeds[i] - reference.speeds[i])
    });
    let inp = &controls.input;
    let st = &state.transmission;
    let shaft = (controls.order).shaft_speed(controls.dir, inp.speeds);
    #[cfg(feature = "bitprobe")]
    let mut probe = input_probe(
        st,
        inp,
        (inp.speeds[0] + inp.speeds[1]) * 0.5,
        (inp.speeds[0] - inp.speeds[1]) * 0.5,
        h,
    );
    let ratio = tp.ratio(st.reverse, st.gear);
    let k = ratio / tp.sprocket_radius;
    #[cfg(feature = "bitprobe")]
    let omega_pre = st.omega_e;
    let (impulse, power, burn) = crank_free(
        tp,
        inp.supply,
        match controls.order.power {
            TurnPower::Crank(omega) => Some(omega),
            TurnPower::None | TurnPower::LowGear(_) => None,
        },
        !controls.clutch_open,
        controls.shifting,
        controls.propulsive,
        shaft,
        k,
        st.omega_e,
        h,
        #[cfg(feature = "bitprobe")]
        &mut probe,
    );
    let mechanical = prepare_rows(fp, tp, st, &controls, impulse, h);
    PreparedDrive {
        mechanical,
        controls,
        power,
        burn,
        #[cfg(feature = "bitprobe")]
        omega_pre,
        #[cfg(feature = "bitprobe")]
        ratio,
        #[cfg(feature = "bitprobe")]
        probe,
    }
}

pub(crate) fn finish_advance(
    tp: &TransmissionParams,
    state: &mut DriveState,
    prepared: &PreparedDrive,
    solved: &super::block::Solution,
    h: f32,
) -> TransmissionReport {
    let PreparedDrive {
        ref mechanical,
        controls,
        power,
        burn,
        #[cfg(feature = "bitprobe")]
        mut probe,
        ..
    } = *prepared;
    let inp = &controls.input;
    let st = &mut state.transmission;
    let (mut report, clutch_torque, steer_force) =
        finish_rows(st, &controls, mechanical, solved, h);
    report.power_available = power;
    report.burn = burn;
    #[cfg(feature = "bitprobe")]
    {
        let PreparedDrive {
            omega_pre, ratio, ..
        } = *prepared;
        let mean = (inp.speeds[0] + inp.speeds[1]) * 0.5;
        force_probe(
            tp,
            inp,
            (
                controls.dir * mean,
                ratio,
                controls.dir * (report.forces[0] + report.forces[1]),
                controls.propulsive,
            ),
            st.clutch,
            &mut probe,
        );
        probe.assignments_tried = report.assignments_tried;
        probe.mechanical_assignments = report.assignments_tried;
        probe.mechanical_rows = report.rows;
        probe.mechanical_advances = 1;
        probe.max_substep_assignments = report.assignments_tried;
        probe.max_substep_rows = report.rows;
        probe.direction = controls.dir;
        probe.shaft_speed = controls.dir * mean;
        probe.gear_reduction = ratio;
        probe.k = ratio / tp.sprocket_radius;
        probe.omega_idle = tp.engine.idle_rpm * RPM_TO_RAD;
        probe.omega_floor = if st.launch != LaunchState::Locked && controls.propulsive >= dead() {
            tp.launch_omega(controls.propulsive)
        } else {
            idle_floor(tp, inp.supply, omega_pre).unwrap_or(0.0)
        };
        probe.locked = report.locked;
        probe.shifting = controls.shifting;
        probe.engaged = st.clutch != ClutchState::Out;
        probe.tau_c = clutch_torque;
        probe.clutch_force_n = controls.dir * probe.k * clutch_torque;
        probe.steering_force_n = steer_force;
        probe.lambda = steer_force;
        probe.j = [0.5, -0.5];
        probe.omega_integrated = st.omega_e;
        probe.omega_end = st.omega_e;
        probe.forces = report.forces;
        probe.next_speeds = report.next_speeds;
        let powers =
            [0, 1].map(|i| report.forces[i] * (inp.speeds[i] + report.next_speeds[i]) * 0.5);
        probe.power_left = powers[0];
        probe.power_right = powers[1];
        probe.power_positive = powers.iter().map(|p| p.max(0.0)).sum();
        probe.power_negative = powers.iter().map(|p| (-p).max(0.0)).sum();
        probe.power_net = powers.iter().sum();
        report.bitprobe = probe;
    }
    #[cfg(not(feature = "bitprobe"))]
    let _ = (tp, inp, clutch_torque, steer_force);
    for (phase, speed) in state.phases.iter_mut().zip(state.speeds) {
        *phase += f64::from(speed * h);
    }
    state.speeds = report.next_speeds;
    report
}

pub(crate) fn advance(
    fp: &DriveConstruction,
    tp: &TransmissionParams,
    state: &mut DriveState,
    orders: &Orders,
    contacts: [f64; 2],
    warm: &mut WarmStart,
    h: f32,
) -> TransmissionReport {
    let prepared = prepare_advance(fp, tp, state, orders, h);
    let solved = prepared.mechanical.solve(contacts, warm);
    finish_advance(tp, state, &prepared, &solved, h)
}

#[cfg(test)]
#[path = "transmission/tests.rs"]
mod tests;
