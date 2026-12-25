//! The locomotion sim (phase B): the track model's belt forces ARE how tanks drive. The
//! drivetrain's adapter over the belts' pass ([`super::contact`], which sets every contact force
//! inside the physics step): this module owns the drivetrain's step, opened on the pass's
//! [`Traction`] and committed with its [`BeltHold`], capability gating, the running gear's
//! construction ([`TrackGear`]) and the netcode-visible [`TrackDrive`] state; belt dynamics live
//! behind `transmission::advance`.
//!
//! Sim discipline (hard rules, each bought with a measured MP failure in the raycast sim this
//! replaces):
//! - Pose from step-truth `Position`/`Rotation`, never `GlobalTransform` (render lag differs
//!   per machine).
//! - Runs every physics step unconditionally (this is sim state). The drivetrain opens after the
//!   pass settles, so it reads the hull's velocity after every `FixedUpdate` and
//!   `FixedPostUpdate` writer, the weapon's impulse included.
//! - The game's damage model ([`drive_target`]): axes actuate only while someone serves the
//!   authored control stations. Task throughput is resolved once over complete paths;
//!   local source conditions remain separate ([`DriveSupply`]). Driver intent, service brakes, engine
//!   drag and contact grip keep their construction-defined meaning. A supply change takes effect
//!   on the tick it happens. A locked clutch passes a torque step on that tick; inertia only
//!   limits changes of crank speed, not changes of supply or transmitted capacity.

use avian3d::dynamics::rigid_body::forces::ForcesItem;
use avian3d::dynamics::solver::schedule::SubstepSolverSystems;
use avian3d::dynamics::solver::solver_body::SolverBodyIndex;
use avian3d::prelude::{
    ComputedMass, LinearVelocity, PhysicsSchedule, PhysicsStepSystems, RigidBody, Rotation,
    Sleeping, SolverSystems, SubstepSchedule, Substeps, WriteRigidBodyForces,
};
use bevy::ecs::query::QueryData;
use bevy::math::Vec2;
use bevy::prelude::*;
use bevy::utils::Parallel;
use serde::{Deserialize, Serialize};

use crate::bake::TankBlueprint;
use crate::command::ParsedTankCommand;
use crate::damage::{
    Capability, TankCapabilities, TankVolumes, VolumeFacets, evaluate, live_quality, part_facts,
};
use crate::state::{GameplaySet, SimPhase};
use crate::tank::Tank;

#[cfg(feature = "bitprobe")]
use crate::bitprobe::BitprobeCapture;

use super::contact::forces::{
    BeltContact, ForceParams, GripElements, GripParams, LinkRise, PROBE_REACH, SideInput,
};
use super::contact::rubble::footprint_radius;
use super::contact::{BeltHold, BeltLoad, BeltStep, Rest, Step, Traction};
use super::drive::{DriveAxes, DriveIntent, DriveTarget, shape_drive};
use super::route::build_route;
use super::side::Side;
use super::transmission::{
    self, DriveState, DriveSupply, DriveTick, TransmissionInput, TransmissionParams,
    TransmissionState,
};

/// Per-tank belt state: server-authoritative, replicated to every client for the track view
/// (quantised, `net::wire_quant`). Hashed into the determinism trace (`hblt`).
#[derive(Component, Clone, Copy, PartialEq, Debug, Default)]
#[require(TrackRise)]
pub struct TrackDrive {
    /// Per-side belt state, `[left, right]`.
    pub sides: [TrackDriveSide; 2],
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct TrackDriveSide {
    /// Belt surface speed (m/s).
    pub speed: f32,
    /// Belt travel (m) — advects the force stations; the view's exact scroll phase. Unbounded
    /// where the tank simulates; on a replica, known only modulo [`BELT_PHASE_WRAP_M`].
    pub phase: f64,
}

/// Resolution: replicated travel span (m). The wire carries belt phase wrapped into
/// `[0, BELT_PHASE_WRAP_M)`, so a replica's phase jumps by this length where the authority's
/// crosses a multiple of it. Every reader of a phase takes differences through
/// [`wrapped_phase_delta`], so none needs it to divide a link pitch — and no generic length could.
/// A power of two, so the wire's power-of-two step tiles it exactly.
pub const BELT_PHASE_WRAP_M: f64 = 1024.0;

/// `to − from` as the shortest travel modulo [`BELT_PHASE_WRAP_M`]: exact for unbounded phases
/// whose true difference is under half the wrap (512 m of belt — 25 s at 20 m/s), and equally
/// right for wrapped ones.
pub fn wrapped_phase_delta(from: f64, to: f64) -> f64 {
    let delta = to - from;
    delta - BELT_PHASE_WRAP_M * (delta / BELT_PHASE_WRAP_M).round()
}

/// The shaped drive signal in [−1, 1]: `TankCommand` targets slewed through
/// [`super::drive::shape_drive`]. Sim state (not command) so every tank responds with the same
/// feel. Server-authoritative and replicated to the tank's OWNER only (its drive HUD); no other
/// client reads it.
#[derive(Component, Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct DriveSignal {
    pub throttle: f32,
    pub steer: f32,
}

/// The joint transmission's path-dependent state (gear/window/detent/direction/crank plus the
/// clutch regime, park lever, brake pedal and reversal pause). Server-authoritative, advanced only
/// where the body is dynamic through [`collect_surface_speeds`], and
/// replicated as one atomic snapshot to the tank's OWNER only; every other listener reads the
/// crank through [`EngineRpm`]. The determinism trace hashes every field of the exhaustive
/// projection (`transmission::transmission_state_projection`) in stable order, floats as raw bits.
#[derive(Component, Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct TankTransmission(pub TransmissionState);

impl TankTransmission {
    pub fn from_spec(tp: &TransmissionParams) -> Self {
        Self(TransmissionState::from_spec(tp))
    }
}

/// The public crank rotation magnitude, in whole rpm: the one transmission fact a listener other than the
/// tank's owner needs (its engine sound). Written from [`TankTransmission`] by
/// [`publish_engine_rpm`] wherever the body simulates, constructed beside it at spawn, and
/// replicated to every client.
///
/// Error against the crank magnitude: ≤ 0.5 rpm (round to nearest) over 0–65 535 rpm; a crank
/// outside that band saturates to its bound. Nonfinite sim state is a bug. Postcard writes the `u16` as a varint:
/// 2 bytes from 128 to 16 383 rpm.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct EngineRpm(pub u16);

impl EngineRpm {
    pub fn of(transmission: &TankTransmission) -> Self {
        let omega = transmission.0.omega_e;
        assert!(
            omega.is_finite(),
            "public RPM requires a finite simulated crank"
        );
        Self((omega.abs() / transmission::RPM_TO_RAD).round() as u16)
    }

    pub fn rpm(self) -> f32 {
        f32::from(self.0)
    }
}

/// Per-side summed element grip force (N), `[left, right] × [longitudinal, lateral]`.
/// Derived telemetry over [`TrackGripElements`], hashed into the determinism trace (`hblt`).
/// These are generalized forces, not world anchors or replicated state.
#[derive(Component, Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct TrackGrip {
    pub sides: [[f32; 2]; 2],
}

/// Local per-tick hull/belt effect of ground contact. Hull force and torque include grip,
/// element damping and rolling drag; belt reaction carries grip alone.
#[derive(Component, Clone, Copy, PartialEq, Debug, Default)]
pub struct TrackGripEffect {
    /// Total world-space grip and rolling force on the hull (N).
    pub tangential_force: Vec3,
    /// Contact capacity (N), before mobilization, for prospective stopping: this pass's sampled
    /// contacts' `mu × load`, plus the grip limit of the solver's belt-face contacts over the
    /// physics step that just ran (`HardReaction::grip`). The two are separate forces on the
    /// hull, so the sum counts no load twice: a free loose piece loads a belt through the solver
    /// alone (the sampled support sets it aside, `contact::pin`), while terrain, standing cells
    /// and pinned pieces may load both, the sampled spring and a bump stop at full travel, each
    /// with its own normal force.
    pub traction_capacity_n: f32,
    /// Delivered world-space rolling force on the hull (N), for prospective stopping.
    pub rolling_force: Vec3,
    /// Total world-space grip and rolling torque about the hull center of mass (N*m).
    pub tangential_torque: Vec3,
    /// Longitudinal ground reaction on `[left, right]` belts (N).
    pub belt_reaction: [f32; 2],
    /// Coarse, quantized digest of the complete element field. Diagnostic evidence only.
    #[cfg(any(test, feature = "bitprobe"))]
    pub field_digest: u32,
    /// Per-source trace, so multi-tank headless probes read their own solve. Never replicated.
    #[cfg(feature = "bitprobe")]
    pub(crate) transmission_probe: crate::bitprobe::TransmissionProbe,
}

/// Apply an explicit hull impulse at a world point (retaining its torque arm). Forces-based, so
/// avian wakes a sleeping body on application.
pub(crate) fn apply_explicit_impulse(mut forces: ForcesItem<'_, '_>, impulse: Vec3, point: Vec3) {
    forces.apply_linear_impulse_at_point(impulse, point);
}

/// The last pass's contact telemetry per side — viz/diagnostics (debug force arrows, the grounded
/// count, traces). Rewritten at every pass's Settle ([`super::contact`]); a resting tank, which
/// runs no pass, keeps its last pass's, the support it rests on. Never hashed, never rolled
/// back.
#[derive(Component, Default)]
pub struct TrackContacts(pub [Vec<BeltContact>; 2]);

/// The last read's links per side, with the rise under each shoe edge ([`LinkRise`]): the
/// contact hook drops a side slice's contact in the band its belt has risen out of
/// (`stop_contacts::BeltFace::stands_at`). Written by each read ([`super::contact`]): Read, before
/// the narrow phase, for every awake tank, so the hook reads the band of its own step. A resting
/// tank keeps its last read's, as it keeps its hull pose, belt phase and contacts. Empty before a
/// read and where none runs: nothing has risen. While a tank rests no solver step runs its pairs,
/// and a moving body's candidate contact with one of its faces wakes it
/// (`stop_contacts::WorldContacts`). So the one step whose hook reads a stale band is the one the
/// narrow phase wakes its tank in: it is read late, at Settle, after the hook ran on the band its
/// last read left. Never hashed, never rolled back.
#[derive(Component, Clone, Debug, Default)]
pub(crate) struct TrackRise(pub(crate) [Vec<LinkRise>; 2]);

/// Server-local step orders and mechanical scratch, present from spawn. Replicas remain idle.
/// A resting trial is retained until its physics step commits it; every other step opens on that
/// step's load ([`open_drivetrains`]). Every path publishes at the post-substep commit.
#[derive(Component, Default)]
pub(crate) struct DrivetrainStep {
    pending: Option<PendingDrive>,
    warm: super::block::WarmStart,
}

pub(crate) struct PendingDrive {
    pub(crate) tick: DriveTick,
    pub(crate) kind: DriveKind,
}

pub(crate) enum DriveKind {
    Awake,
    Resting(DriveSignal),
}

/// Simulation per-element shear and loss dwell, one field per side, built at spawn
/// ([`GripElements::for_stations`]). Clients render the server stream.
#[derive(Component, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[require(
    TrackGripEffect,
    DrivetrainStep,
    super::contact::Pass,
    Traction,
    BeltHold
)]
pub struct TrackGripElements {
    pub sides: [GripElements; 2],
}

impl TrackGripElements {
    /// Both sides at `count` advected force cells × `lateral_points`, independent of drawn links.
    pub fn for_links(count: usize, lateral_points: usize) -> Self {
        Self {
            sides: [
                GripElements::for_stations(count, lateral_points),
                GripElements::for_stations(count, lateral_points),
            ],
        }
    }
}

/// Coarse diagnostic field digest used by [`TrackGripEffect`]. Strain axes are
/// projected to signed logarithmic bins before FNV-1a. Four bins per octave at a
/// 0.5 mm Resolution distinguish recoverable shear without coupling to solver compliance.
/// Determinism traces retain raw-bit state.
#[cfg(any(test, feature = "bitprobe"))]
pub(crate) fn coarse_grip_digest(elements: &TrackGripElements) -> u32 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut write = |byte: u8| {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    };
    for (side_index, side) in elements.sides.iter().enumerate() {
        write(side_index as u8);
        for (element, (&strain, &dwell)) in side.strain.iter().zip(&side.dwell).enumerate() {
            for byte in (element as u16).to_le_bytes() {
                write(byte);
            }
            for axis in strain.to_array() {
                // Resolution: diagnostic quantization, independent of constitutive stiffness.
                const DIGEST_STEP_M: f32 = 0.0005;
                const BINS_PER_OCTAVE: f32 = 4.0;
                let bin = (axis.signum() * (axis.abs() / DIGEST_STEP_M).ln_1p()
                    / std::f32::consts::LN_2
                    * BINS_PER_OCTAVE)
                    .round()
                    .clamp(-127.0, 127.0) as i8;
                write(bin.to_le_bytes()[0]);
            }
            write(dwell);
        }
    }
    (hash ^ (hash >> 32)) as u32
}

/// The blueprint's running gear as force-station geometry, built once (single blueprint
/// today; per-variant when a second vehicle lands): the closed rest pin-line loop, the
/// station count, the side planes, and the assembled [`ForceParams`].
#[derive(Resource)]
pub struct TrackGear {
    loop_pts: [Vec<Vec2>; 2],
    count: usize,
    plane_x: [f32; 2],
    /// The contact envelope's per-position reach profile ((z, travel) knots — 0 at the
    /// unsprung sprocket/idler, full droop at the road wheels), ridden via
    /// [`super::contact::forces::TravelField`] every tick.
    travel_knots: [Vec<(f32, f32)>; 2],
    /// Per-side collocation columns ([`SideInput::columns`], indexed by `Side::index()`):
    /// quadrature across the MEASURED shoe bounds from
    /// [`RigGeom::grip_column_offsets`](super::rig_geom::RigGeom::grip_column_offsets).
    /// Offsets are signed per side; the shoe need not be centred on its pins.
    columns: [super::contact::forces::LateralColumns; 2],
    params: ForceParams,
    construction: transmission::DriveConstruction,
    /// DERIVED bound over both sides' complete support slabs, in body-local metres.
    rubble_radius: f32,
    /// The declared joint transmission tables, derived against the measured geometry.
    trans: TransmissionParams,
}

impl TrackGear {
    /// The declared joint transmission params. Read-only accessor for the shared drive HUD; the
    /// field stays private so only the drive step and HUD consume it.
    pub fn trans(&self) -> &TransmissionParams {
        &self.trans
    }

    /// The grip law's spawn construction.
    #[cfg(test)]
    pub(crate) fn grip(&self) -> GripParams {
        self.construction.grip()
    }

    /// One side's belt translation and reflected wheel inertia (kg).
    #[cfg(test)]
    pub(crate) fn belt_inertia(&self) -> f32 {
        self.construction.belt_inertia
    }

    /// Coupled translation mass for a torque-cut landing: hull plus both belt inertias (kg).
    #[cfg(all(test, feature = "bitprobe"))]
    pub(crate) fn landing_mass(&self) -> f32 {
        transmission::coupled_mass(&self.construction)
    }

    /// The construction the Driver prices candidates against.
    #[cfg(all(test, feature = "bitprobe"))]
    pub(crate) fn construction(&self) -> transmission::DriveConstruction {
        self.construction
    }

    /// DERIVED full service-brake deceleration along the direction of motion (m/s^2).
    /// Grip is limited by brakes and observed capacity; delivered rolling acts alongside it.
    /// `rolling_braking_n` is the contact law's rolling force projected opposite travel, so
    /// its support-relative speed and fade are read once at delivery. Hull mass plus both
    /// reflected belt inertias must be arrested. Nonpositive means the stop is unaffordable.
    pub(crate) fn braking_deceleration(
        &self,
        grade_sine: f32,
        direction: f32,
        contact_capacity_n: f32,
        rolling_braking_n: f32,
    ) -> f32 {
        let grip = self.construction.grip();
        let weight = 2.0 * grip.side_weight;
        let available =
            (2.0 * self.trans.brake_capacity_n).min(contact_capacity_n) + rolling_braking_n;
        (available + direction * weight * grade_sine)
            / transmission::coupled_mass(&self.construction)
    }

    /// The chain-clamped droop (m): the maximum wheel-travel knot — how far below its rest line a
    /// road wheel may drop. `0.0` when the profile is empty. The track view spans its cosmetic
    /// wheels this far below rest so a fully-drooped wheel's drawn belt wrap stays feasible at the
    /// chain-limited link count (the knots' peak IS `RigGeom::droop_travel(..).effective`, floored).
    pub(crate) fn max_droop(&self, side: Side) -> f32 {
        self.travel_knots[side.index()]
            .iter()
            .map(|&(_, travel)| travel)
            .fold(0.0_f32, f32::max)
    }

    /// The measured ground face offset (m): pin line → the shoe's sole (`pin_to_outer`). The view's
    /// wheel-probe reach adds it to the pin-line wheel radius — no mid-plate assumption.
    pub(crate) fn face_offset(&self) -> f32 {
        self.params.face_offset
    }

    #[cfg(feature = "bitprobe")]
    pub(crate) fn bitprobe_startup(&self, out: &mut crate::bitprobe::StartupBuilder) {
        out.u32("track_gear.count", self.count as u32);
        for side in Side::ALL {
            let si = side.index();
            out.f32(&format!("track_gear.{side:?}.plane_x"), self.plane_x[si]);
            for (index, point) in self.loop_pts[si].iter().enumerate() {
                out.vec2(&format!("track_gear.{side:?}.route[{index}]"), *point);
            }
        }
        let p = &self.params;
        out.f32("force.face_offset", p.face_offset);
        out.f32("force.free_travel", p.free_travel);
        for side in Side::ALL {
            for (index, (z, travel)) in self.travel_knots[side.index()].iter().copied().enumerate()
            {
                out.f32(&format!("force.{side:?}.travel_knots[{index}].z"), z);
                out.f32(
                    &format!("force.{side:?}.travel_knots[{index}].travel"),
                    travel,
                );
            }
        }
        for (si, side) in ["left", "right"].into_iter().enumerate() {
            for (index, (offset, weight)) in self.columns[si].samples().iter().copied().enumerate()
            {
                out.f32(&format!("force.columns.{side}[{index}].offset"), offset);
                out.f32(&format!("force.columns.{side}[{index}].weight"), weight);
            }
        }
        out.f32("force.support_stiffness_per_m", p.support_stiffness_per_m);
        out.f32("force.support_damping_per_m", p.support_damping_per_m);
        out.f32("force.engage_depth", p.engage_depth);
        out.f32("force.probe_reach", p.probe_reach);
        out.f32("force.inertia", self.construction.belt_inertia);
        let grip = self.construction.grip();
        out.f32("force.grip.track", grip.track.dynamic_coefficient);
        out.f32("force.grip.nominal_pressure_kpa", grip.nominal_pressure_kpa);
        out.f32("force.grip.side_weight", grip.side_weight);
        out.f32("force.grip.hull_coupling", grip.hull_coupling);

        let tp = &self.trans;
        out.f32("transmission.engine.idle_rpm", tp.engine.idle_rpm);
        out.f32("transmission.engine.governed_rpm", tp.engine.governed_rpm);
        out.f32(
            "transmission.engine.crank_limit_rpm",
            tp.engine.crank_limit_rpm,
        );
        for (index, (rpm, torque)) in tp.engine.torque_nm.iter().copied().enumerate() {
            out.f32(&format!("transmission.engine.torque[{index}].rpm"), rpm);
            out.f32(
                &format!("transmission.engine.torque[{index}].torque_nm"),
                torque,
            );
        }
        for (index, value) in tp.gears_fwd.iter().copied().enumerate() {
            out.f32(&format!("transmission.gears_fwd[{index}]"), value);
        }
        for (index, value) in tp.gears_rev.iter().copied().enumerate() {
            out.f32(&format!("transmission.gears_rev[{index}]"), value);
        }
        out.f32("transmission.sprocket_radius", tp.sprocket_radius);
        out.u32("transmission.launch_gears", u32::from(tp.launch_gears));
        out.u32("transmission.max_step", u32::from(tp.max_step));
        for (index, (tight, wide)) in tp.steer_kappa.iter().copied().enumerate() {
            out.f32(&format!("transmission.steer_kappa[{index}].tight"), tight);
            out.f32(&format!("transmission.steer_kappa[{index}].wide"), wide);
        }
        for (index, (tight, wide)) in tp.steer_radii_m.iter().copied().enumerate() {
            out.f32(&format!("transmission.steer_radii[{index}].tight"), tight);
            out.f32(&format!("transmission.steer_radii[{index}].wide"), wide);
        }
        for (index, (tight, wide)) in tp.reverse_steer_kappa.iter().copied().enumerate() {
            out.f32(
                &format!("transmission.reverse_steer_kappa[{index}].tight"),
                tight,
            );
            out.f32(
                &format!("transmission.reverse_steer_kappa[{index}].wide"),
                wide,
            );
        }
        for (index, (tight, wide)) in tp.reverse_steer_radii_m.iter().copied().enumerate() {
            out.f32(
                &format!("transmission.reverse_steer_radii[{index}].tight"),
                tight,
            );
            out.f32(
                &format!("transmission.reverse_steer_radii[{index}].wide"),
                wide,
            );
        }
        out.f32("transmission.steer_capacity_n", tp.steer_capacity_n);
        out.f32(
            "transmission.tight_speed_at_governor",
            tp.steering_speed_at_governor(),
        );
        out.f32(
            "transmission.steer_crank_ratio.tight",
            tp.steer_crank_ratio.0,
        );
        out.f32(
            "transmission.steer_crank_ratio.wide",
            tp.steer_crank_ratio.1,
        );
        for (i, coupling) in tp.couplings.iter().enumerate() {
            use super::transmission::{Coupling, Output};
            let tag = match coupling {
                Coupling::Clutch(Output::Mean) => 0,
                Coupling::Clutch(Output::Left) => 1,
                Coupling::Clutch(Output::Right) => 2,
                Coupling::Steering => 3,
                Coupling::Stop(Output::Left) => 4,
                Coupling::Stop(Output::Right) => 5,
                Coupling::Stop(Output::Mean) => 6,
            };
            out.u32(&format!("transmission.couplings[{i}]"), tag);
        }
        out.f32("transmission.brake_capacity_n", tp.brake_capacity_n);
        if let Some(rating) = tp.mean_hold_capacity_n {
            out.f32("transmission.mean_hold_capacity_n", rating);
        }
        out.f32("transmission.brake_static_factor", tp.brake_static_factor);
        out.f32("transmission.drag_fraction", tp.drag_fraction);
        out.f32("transmission.engine_inertia", tp.engine_inertia);
        out.f32("transmission.clutch_capacity", tp.clutch_capacity);
        out.u32("transmission.shift_ticks", u32::from(tp.shift_ticks.get()));
        out.f32("transmission.peak_torque_rpm", tp.peak_torque_rpm);
        out.f32("transmission.peak_torque_nm", tp.peak_torque_nm);
    }

    /// One side's force stations, as the contact pass reads them.
    pub(crate) fn side_input(&self, side: Side) -> SideInput<'_> {
        let si = side.index();
        SideInput {
            loop_pts: &self.loop_pts[si],
            count: self.count,
            plane_x: self.plane_x[si],
            columns: self.columns[si],
            travel: super::contact::forces::TravelField {
                knots: &self.travel_knots[si],
            },
        }
    }

    /// The contact law's parameters.
    pub(crate) fn params(&self) -> &ForceParams {
        &self.params
    }

    /// The radius (m) the pass gathers solids within.
    pub(crate) fn rubble_radius(&self) -> f32 {
        self.rubble_radius
    }

    /// Test-only construction variation for contact-law fixtures.
    #[cfg(test)]
    pub(crate) fn params_mut(&mut self) -> &mut ForceParams {
        &mut self.params
    }

    /// The longest patch a force station holds on `side` ([`super::contact::forces::station_pitch`]).
    #[cfg(test)]
    pub(crate) fn station_pitch(&self, side: Side) -> f32 {
        super::contact::forces::station_pitch(&self.loop_pts[side.index()], self.count)
    }
}

/// The drivetrain and the running gear's construction. The belts' pass ([`super::contact::plugin`])
/// is mounted beside it wherever physics steps.
pub fn sim_plugin(app: &mut App) {
    super::contact::mount_rest(app);
    app.insert_resource(super::transmission::DriverResolution::load());
    // Lazy one-shot: the blueprint lands at Startup (bake); the gear builds on the first
    // frame after and never again.
    app.add_systems(
        PreUpdate,
        init_track_gear
            .run_if(resource_exists::<TankBlueprint>.and_then(not(resource_exists::<TrackGear>))),
    );
    app.add_systems(
        FixedUpdate,
        wake_driven_tanks
            .in_set(SimPhase::DrivingForces)
            .in_set(GameplaySet),
    );
    drivetrain_physics_plugin(app);
}

/// Opening, preparation, finish and commit read only owner-local state. Avian's contact passes
/// lie between them; tanks within the step are independent and run on the compute pool.
fn drivetrain_physics_plugin(app: &mut App) {
    app.add_systems(
        PhysicsSchedule,
        open_drivetrains
            .in_set(PhysicsStepSystems::Solver)
            .after(BeltStep)
            .before(SolverSystems::PreSubstep),
    )
    .add_systems(
        SubstepSchedule,
        prepare_surface_speeds
            .after(avian3d::dynamics::integrator::IntegrationSystems::Velocity)
            .before(SubstepSolverSystems::WarmStart),
    )
    .add_systems(
        PhysicsSchedule,
        (commit_drivetrains, publish_engine_rpm)
            .chain()
            .in_set(SolverSystems::PostSubstep),
    );
    app.add_systems(
        SubstepSchedule,
        // Each owner's bounded mechanical rows and contacts share one interval and impulse budget.
        collect_surface_speeds
            .after(SubstepSolverSystems::Relax)
            .before(avian3d::dynamics::solver::xpbd::XpbdSolverSystems::SolveConstraints),
    );
}

/// Mirror each simulated crank onto its public [`EngineRpm`]. The same dynamic-body gate as
/// [`open_drivetrains`]: a replica's `EngineRpm` arrives from its authority and is never
/// rewritten locally. `set_if_neq`, so an unchanged whole rpm costs no change tick and no resend.
fn publish_engine_rpm(
    mut tanks: Query<(&RigidBody, &TankTransmission, &mut EngineRpm), With<Tank>>,
) {
    tanks
        .par_iter_mut()
        .for_each(|(body, transmission, mut rpm)| {
            if matches!(*body, RigidBody::Dynamic) {
                rpm.set_if_neq(EngineRpm::of(transmission));
            }
        });
}

/// Build [`TrackGear`] from the baked blueprint: the marker-derived running gear
/// ([`RigGeom`](super::rig_geom::RigGeom) — the SAME derivation the track sandbox proved),
/// closed via `build_route` with the material length, and the contact-envelope support law
/// calibrated on that loop so the authored rest pose is the flat-ground equilibrium
/// ([`super::contact::envelope`]). Pin pitch and axle positions come from the sim artifact; the sheet's
/// contact radii and teeth complete the circles and the reflected-inertia derivation.
fn init_track_gear(blueprint: Res<TankBlueprint>, mut commands: Commands) {
    let spec = &blueprint.spec.track;
    let sus = spec.suspension.params();
    let (geom, trans, inertia) = super::rig_geom::RigGeom::build(
        &blueprint,
        // The SIM artifact — the same file the ballistic walk is extracted from, so the running
        // gear and the armour are measured off one set of accessor bytes (ADR-0035).
        &crate::assets::asset_root().join(crate::tank::TANK_SIM_GLB_PATH),
        spec.sprocket.teeth,
        spec.link_count,
        &sus,
    );
    let gear = TrackGear::from_construction(&blueprint, &geom, &sus, trans, inertia);
    commands.insert_resource(gear);
    // Keep the marker-derived running gear alive as the game's single geometry source: the track
    // VIEW (`track::view`) reads its rest circles / pitch / plate / plane directly, and the bit
    // probe echoes the measured scalars. Built once here alongside `TrackGear`, never re-derived.
    commands.insert_resource(geom);
}

impl TrackGear {
    /// The running gear of `blueprint` measured as `geom`, its support law calibrated for the
    /// suspension `sus` (the spec's own in the game, the live knobs in the track sandbox).
    pub(crate) fn from_construction(
        blueprint: &TankBlueprint,
        geom: &super::rig_geom::RigGeom,
        sus: &super::derive::SuspensionParams,
        trans: TransmissionParams,
        inertia: crate::spec::ReflectedBeltInertia,
    ) -> Self {
        let resolution = super::contact::forces::CONTACT_RESOLUTION;
        let spec = &blueprint.spec.track;
        let belt_len = geom.belt_len();
        let loop_pts = Side::ALL.map(|side| {
            let mut points = build_route(geom.rest.get(side), belt_len).pts;
            let first = *points
                .first()
                .expect("a certified running gear has a closed route");
            if points.last() != Some(&first) {
                points.push(first);
            }
            points
        });
        let droop = geom.droop_travel(sus);
        let columns = Side::ALL.map(|side| {
            super::contact::forces::LateralColumns::from(geom.grip_column_offsets(side))
        });
        let travel_knots = Side::ALL.map(|side| {
            super::contact::envelope::wheel_travel_knots(
                geom.rest.get(side),
                geom.side_droop_travel(side, sus).effective,
            )
        });
        let cal = super::contact::envelope::calibrate(
            &[Side::Left, Side::Right].map(|s| super::contact::envelope::EnvelopeSide {
                loop_pts: &loop_pts[s.index()],
                plane_x: geom.side_plane_x(s),
                knots: &travel_knots[s.index()],
                columns: columns[s.index()],
            }),
            resolution.stations,
            geom.model.pin_to_outer,
            spec.suspension.engage,
            PROBE_REACH,
            blueprint.spec.mass * super::derive::G,
            droop.effective,
            sus.ride_frequency,
            sus.damping_ratio,
        );
        info!(
            "envelope law: travel {:.1} mm ({}), k {:.0} kN/m per m, c {:.2} kN·s/m per m \
         (ride {:.2} Hz, ζ {:.2})",
            cal.free_travel * 1e3,
            if droop.chain_limited() {
                "CHAIN-limited"
            } else {
                "spring-limited"
            },
            cal.stiffness_per_m / 1e3,
            cal.damping_per_m / 1e3,
            sus.ride_frequency,
            sus.damping_ratio,
        );

        let gearbox = &spec.powertrain.transmission.gearbox;
        info!(
            "declared transmission: {}F/{}R",
            gearbox.forward_speeds_kmh.len(),
            gearbox.reverse_speeds_kmh.len()
        );
        let mut pin_radius = 0.0_f32;
        for side in Side::ALL {
            for point in &loop_pts[side.index()] {
                pin_radius =
                    pin_radius.max(Vec3::new(geom.side_plane_x(side), point.y, point.x).length());
            }
        }
        let column = columns
            .iter()
            .map(|columns| {
                let (lo, hi) = columns.bounds();
                lo.abs().max(hi.abs())
            })
            .fold(0.0_f32, f32::max);
        let travel = travel_knots
            .iter()
            .flatten()
            .map(|(_, t)| *t)
            .fold(0.0_f32, f32::max);
        let rubble_radius = footprint_radius(
            pin_radius,
            column,
            geom.model.pin_to_outer,
            travel,
            PROBE_REACH,
        );
        let grip = GripParams::of(
            &blueprint.spec,
            crate::track::rig_geom::tank_ground_pressure_kpa(geom),
            crate::track::rig_geom::com_rest_height_m(&blueprint.geometry, geom),
        );
        let floor_per_grip = grip.step_shear_per_grip_m(crate::sim_tick::SIM_STEP.dt());
        // The grounds whose own shear length the step's floor replaces on the field.
        let floored: Vec<String> = crate::ground_types::GroundTypes::load_shipped()
            .types
            .iter()
            .filter(|(_, ground)| ground.grip.value * floor_per_grip > ground.shear_length_m.value)
            .map(|(name, ground)| {
                format!(
                    "{name} {:.1} mm over its {:.1} mm",
                    ground.grip.value * floor_per_grip * 1e3,
                    ground.shear_length_m.value * 1e3,
                )
            })
            .collect();
        info!(
            "grip law: hull coupling {:.3}, shortest shear length {:.2} mm per unit grip at the fixed step; \
             it governs on [{}]",
            grip.hull_coupling,
            floor_per_grip * 1e3,
            floored.join(", "),
        );
        let construction = transmission::DriveConstruction::new(grip, inertia.0);
        Self {
            loop_pts,
            count: resolution.stations,
            plane_x: Side::ALL.map(|side| geom.side_plane_x(side)),
            travel_knots,
            columns,
            trans,
            rubble_radius,
            construction,
            params: ForceParams {
                // The contact-envelope suspension: measured face datum, free length at the
                // droop envelope, spring/damper calibrated above — the authored rest pose is
                // the flat-ground equilibrium by construction (nothing about the support law
                // is authored except the ride model in the RON's `suspension:` block).
                face_offset: geom.model.pin_to_outer,
                free_travel: cal.free_travel,
                support_stiffness_per_m: cal.stiffness_per_m,
                support_damping_per_m: cal.damping_per_m,
                engage_depth: spec.suspension.engage,
                probe_reach: PROBE_REACH,

                grip: Some(grip),
            },
        }
    }
}

/// The Driver feels the step ([`super::driver`]) on its load: the sampled contacts as pushes and
/// the solver's faces as history for the ledger. `velocity` is the hull's (m/s, world),
/// `forward` its unit forward axis and `mass` its mass (kg).
pub(crate) fn feel_tick(
    sense: &mut super::driver::DriverSense,
    load: &BeltLoad,
    velocity: Vec3,
    forward: Vec3,
    mass: f32,
    dt: f32,
) -> Option<super::driver::Sensed> {
    sense.tick(
        velocity,
        forward,
        (load.speed[0] + load.speed[1]) * 0.5,
        mass,
        load.contacts,
        dt,
    )
}

/// Shape intent and prepare the step's constant orders on `load`, with the Driver's reading
/// `sensed`; no mechanical speed lands before the substeps.
#[expect(
    clippy::too_many_arguments,
    reason = "one drivetrain step: running gear, target, signal, belt and transmission state, and \
              the step's load as felt"
)]
fn drivetrain_tick(
    gear: &TrackGear,
    target: DriveTarget,
    signal: &mut DriveSignal,
    drive: &TrackDrive,
    state: TransmissionState,
    load: &BeltLoad,
    sensed: Option<super::driver::Sensed>,
    dt: f32,
) -> DriveTick {
    let DriveTarget { intent, supply } = target;
    let axes = match intent {
        DriveIntent::Axes(axes) if supply.control_authority => axes,
        DriveIntent::Axes(_) => {
            *signal = DriveSignal::default();
            DriveAxes::default()
        }
        DriveIntent::Brake => DriveAxes::default(),
    };
    let shaped = shape_drive(
        DriveAxes {
            throttle: signal.throttle,
            steer: signal.steer,
        },
        axes,
        dt,
    );
    signal.throttle = shaped.throttle;
    signal.steer = shaped.steer;
    let speeds = drive.sides.map(|side| side.speed);
    DriveTick::new(
        &gear.construction,
        &gear.trans,
        DriveState {
            transmission: state,
            speeds,
            phases: drive.sides.map(|side| side.phase),
        },
        &TransmissionInput {
            intent,
            throttle: signal.throttle,
            steer: signal.steer,
            side_commands: shaped.side_commands(),
            speeds,
            reactions: load.reaction_at(speeds),
            reaction_slopes: load.slope,
            sensed,
            supply,
        },
    )
}

/// The game's damage model: a phase hold imposes service brakes independently of staffing.
/// Repair holds brakes only with staffed controls; the Driver masks unstaffed axis requests.
// Holds and staffing mask actuation, never the player's local lever. Releasing a hold or
// restoring staffing resumes the latest notch, including taps made while controls were absent.
pub(crate) fn drive_target(
    command: &ParsedTankCommand,
    tank: Option<&TankVolumes>,
    caps: Option<&TankCapabilities>,
    volumes: &Query<VolumeFacets>,
) -> DriveTarget {
    let supply = drive_supply(tank, caps, volumes);
    let repairing = supply.control_authority
        && tank.is_some_and(|tank| crate::damage::repair::underway(tank, volumes));
    let intent = if command.held() || repairing {
        DriveIntent::Brake
    } else {
        DriveIntent::Axes(DriveAxes {
            throttle: command.throttle,
            steer: command.steer,
        })
    };
    DriveTarget { intent, supply }
}

/// The game's damage model: an unbound tank has no controls, task throughput or sources.
fn drive_supply(
    tank: Option<&TankVolumes>,
    caps: Option<&TankCapabilities>,
    volumes: &Query<VolumeFacets>,
) -> DriveSupply {
    let (Some(tank), Some(caps)) = (tank, caps) else {
        return DriveSupply {
            control_authority: false,
            task_rate: 0.0,
            engine_in_action: false,
            transmission_condition: 0.0,
        };
    };
    let facts = part_facts(tank, volumes);
    supply_from_parts(caps, &facts.quality, &facts.staffed)
}

fn supply_from_parts(
    caps: &TankCapabilities,
    quality: &std::collections::HashMap<crate::damage::Part, f32>,
    staffed: &std::collections::HashSet<crate::damage::CrewStation>,
) -> DriveSupply {
    DriveSupply {
        control_authority: caps.drive_controls.permits(staffed),
        task_rate: evaluate(caps.requirement(Capability::Drive), quality),
        engine_in_action: live_quality(quality, crate::damage::Part::Engine) > 0.0,
        transmission_condition: live_quality(quality, crate::damage::Part::Transmission),
    }
}

/// The Driver asks the drive for something, a pedal or a steer off zero, or a belt still coasts at
/// the transmission's own parked speed or more. Driven belts answer through their contacts, which
/// a resting tank's last pass no longer reads: under a pedal the lever holds a belt only against
/// rollback, so whether it holds turns on the sign of a reaction that jitters about zero at rest.
/// MEASURED once from rest under full throttle, with the trial stepping on the last pass's loads
/// (a probe on `track_scorecard`'s ground and pieces-on-ground carriers, not kept): an awake
/// twin's belts crept from the first tick and launched 9 ticks before the trial released them.
fn demand(axes: DriveAxes, drive: &TrackDrive) -> bool {
    axes.throttle != 0.0
        || axes.steer != 0.0
        || drive
            .sides
            .iter()
            .any(|side| side.speed.abs() >= super::transmission::park_engage_speed())
}

/// The drivetrain's verdict on a step ([`BeltHold`]) under `axes`, its belts at `drive` before
/// the step, from the step's `report`: no drive demand, both belts held, no brake sliding.
pub(crate) fn held(
    axes: DriveAxes,
    drive: &TrackDrive,
    report: &transmission::TransmissionReport,
) -> bool {
    !demand(axes, drive) && report.held == [true; 2] && !report.brakes_slide
}

/// The command's pedal and steer, which [`demand`] reads.
fn axes(command: &ParsedTankCommand) -> DriveAxes {
    DriveAxes {
        throttle: command.throttle,
        steer: command.steer,
    }
}

/// Drive demand ([`demand`]) wakes a resting tank before this fixed update's physics step
/// ([`Rest::demand`]). Without it, the resting tank's drivetrain steps while its hull rests: the
/// transmission steps on the load its last pass found it at rest under ([`Traction::at_rest`])
/// with the belts at rest, as Avian holds them. A step that holds both belts and slides no brake
/// leaves them at rest, and so every contact, and is staged as that step's whole drivetrain
/// ([`DrivetrainStep`]): a repaired engine spools up under a resting hull. Any other step is
/// discarded and the tank wakes. The Driver's ledger reads the hull, which gives it nothing while
/// it rests; the trial steps on its last reading.
///
/// The trial stands for this fixed update's physics step, which commits it
/// ([`commit_drivetrains`]). The offline pause enters `AppState::Paused`, which stops
/// `GameplaySet` and the physics clock together, and no composition pauses that clock while this
/// set runs.
#[expect(
    clippy::type_complexity,
    reason = "one resting tank's command, belt and drivetrain state, and its last load"
)]
fn wake_driven_tanks(
    time: Res<Time>,
    gear: Option<Res<TrackGear>>,
    mut tanks: Query<
        (
            Entity,
            &RigidBody,
            &ParsedTankCommand,
            &TrackDrive,
            (&DriveSignal, &TankTransmission, &mut DrivetrainStep),
            (&Traction, &super::driver::DriverSense),
            (Option<&TankVolumes>, Option<&TankCapabilities>),
        ),
        (With<Tank>, With<Sleeping>),
    >,
    volumes: Query<VolumeFacets>,
    rest: Rest,
    commands: ParallelCommands,
) {
    let dt = time.delta_secs();
    tanks.par_iter_mut().for_each(
        |(
            entity,
            body,
            command,
            drive,
            (signal, transmission, mut step),
            (traction, sense),
            (tank, caps),
        )| {
            if *body != RigidBody::Dynamic {
                return; // A replica: its authority wakes it.
            }
            if !demand(axes(command), drive) {
                let gear = gear
                    .as_deref()
                    .expect("a dynamic tank is admitted only after startup constructs TrackGear");
                let mut signal = *signal;
                let mut tick = drivetrain_tick(
                    gear,
                    drive_target(command, tank, caps, &volumes),
                    &mut signal,
                    drive,
                    transmission.0,
                    traction.at_rest(),
                    sense.reading,
                    dt,
                );
                tick.warm = std::mem::take(&mut step.warm);
                // The intervals the upcoming physics step runs: the composition's step is the
                // owner's (`net::physics::certify_step`), and FixedUpdate precedes the substep
                // clock's advance, so that clock's own delta is stale.
                let owner = crate::sim_tick::SIM_STEP;
                for _ in 0..owner.substeps.get() {
                    tick.advance(&gear.construction, &gear.trans, owner.solver_dt());
                }
                let report = tick.report(owner.substeps.get());
                if held(axes(command), drive, &report) {
                    step.pending = Some(PendingDrive {
                        tick,
                        kind: DriveKind::Resting(signal),
                    });
                    return;
                }
                step.warm = tick.warm;
            }
            commands.command_scope(|mut commands| rest.demand(entity, &mut commands));
        },
    );
}

/// One tank as its drivetrain opens the step.
#[derive(QueryData)]
#[query_data(mutable)]
struct OpenTank {
    entity: Entity,
    body: &'static RigidBody,
    rotation: &'static Rotation,
    velocity: &'static LinearVelocity,
    mass: &'static ComputedMass,
    command: &'static ParsedTankCommand,
    drive: &'static TrackDrive,
    signal: &'static mut DriveSignal,
    transmission: &'static TankTransmission,
    step: &'static mut DrivetrainStep,
    sense: &'static mut super::driver::DriverSense,
    traction: &'static Traction,
    volumes: Option<&'static TankVolumes>,
    capabilities: Option<&'static TankCapabilities>,
}

/// Each tank in the solver opens its drivetrain's step on the step's load ([`Traction::of`]),
/// in parallel by tank: the Driver feels the step, and the orders are shaped and prepared. A
/// resting trial that a wake inside the step carried into the solver keeps its accepted orders.
fn open_drivetrains(
    time: Res<Time>,
    step: Res<Step>,
    gear: Option<Res<TrackGear>>,
    volumes: Query<VolumeFacets>,
    mut tanks: Query<OpenTank, (With<Tank>, With<SolverBodyIndex>)>,
    #[cfg(feature = "bitprobe")] mut capture: Option<ResMut<BitprobeCapture>>,
) {
    let (dt, step) = (time.delta_secs(), *step);
    #[cfg(feature = "bitprobe")]
    let selected = capture.as_ref().and_then(|capture| capture.tank);
    #[cfg(feature = "bitprobe")]
    let command = std::sync::OnceLock::new();
    tanks.par_iter_mut().for_each(|mut tank| {
        if !tank.body.is_dynamic() {
            return; // A replica consumes the server stream.
        }
        if let Some(pending) = &tank.step.pending {
            assert!(
                matches!(pending.kind, DriveKind::Resting(_)),
                "every drivetrain step commits in the physics step that opened it"
            );
            return; // A resting trial a wake carried into the solver.
        }
        let gear = gear
            .as_deref()
            .expect("a dynamic tank is admitted only after startup constructs TrackGear");
        let load = tank.traction.of(step);
        let sensed = feel_tick(
            &mut tank.sense,
            load,
            tank.velocity.0,
            tank.rotation.0 * Vec3::NEG_Z,
            tank.mass.value(),
            dt,
        );
        let target = drive_target(tank.command, tank.volumes, tank.capabilities, &volumes);
        let mut tick = drivetrain_tick(
            gear,
            target,
            &mut tank.signal,
            tank.drive,
            tank.transmission.0,
            load,
            sensed,
            dt,
        );
        tick.warm = std::mem::take(&mut tank.step.warm);
        tank.step.pending = Some(PendingDrive {
            tick,
            kind: DriveKind::Awake,
        });
        #[cfg(feature = "bitprobe")]
        if selected == Some(tank.entity) {
            command
                .set([tank.command.throttle, tank.command.steer])
                .expect("a parallel query visits its selected capture tank exactly once");
        }
    });
    #[cfg(feature = "bitprobe")]
    if let Some(capture) = capture.as_deref_mut()
        && let Some(command) = command.into_inner()
    {
        capture.command = command;
    } // Otherwise no tank was read this step, or the one read kept a resting trial.
}

/// Only active tank owners prepare scratch; every BeltFace owner carries TrackDrive from spawn.
/// Evaluation is parallel by owner. Scratch commits before any warm-start contact can read it.
fn prepare_surface_speeds(
    mut tanks: Query<
        (
            &avian3d::dynamics::solver::solver_body::SolverBodyIndex,
            &RigidBody,
            Option<&mut DrivetrainStep>,
            &TrackDrive,
        ),
        With<Tank>,
    >,
    gear: Option<Res<TrackGear>>,
    time: Res<Time<Substeps>>,
    mut bodies: ResMut<avian3d::dynamics::solver::solver_body::SolverBodies>,
    mut prepared: Local<Parallel<StagedSurfaces>>,
    mut ready: Local<StagedSurfaces>,
) {
    if tanks.is_empty() {
        return;
    } // No active tank: no dispatch, allocation or world-body scan.
    let h = time.delta_secs();
    tanks.par_iter_mut().for_each(|(index, body, step, drive)| {
        let coordinates = if body.is_dynamic() {
            let mut step = step.expect("a dynamic belt owner carries its spawn-built drivetrain");
            let gear = gear
                .as_deref()
                .expect("an admitted dynamic tank has running gear");
            let pending = step.pending.as_mut().expect(
                "a dynamic tank in the solver opened its drivetrain after its pass settled",
            );
            let resting = matches!(pending.kind, DriveKind::Resting(_));
            pending
                .tick
                .prepare_contact(&gear.construction, &gear.trans, h, resting)
        } else {
            // A replica consumes streamed belt speeds, with no local mechanical integration.
            crate::track::surface_motion::Coordinates::Prescribed(
                crate::track::surface_motion::Prescribed::new(drive.sides.map(|s| s.speed)),
            )
        };
        prepared.scope(|values| values.push((*index, coordinates)));
    });
    prepared.drain_into(&mut ready);
    for (index, coordinates) in ready.drain(..) {
        coordinates.install(
            bodies
                .get_mut(index)
                .expect("an active tank's solver index survives its substep"),
        );
    }
}

type StagedSurfaces = Vec<(
    avian3d::dynamics::solver::solver_body::SolverBodyIndex,
    crate::track::surface_motion::Coordinates,
)>;

/// Readback and mechanical publication are one owner-local pass after contact relaxation.
fn collect_surface_speeds(
    bodies: Res<avian3d::dynamics::solver::solver_body::SolverBodies>,
    gear: Option<Res<TrackGear>>,
    time: Res<Time<Substeps>>,
    mut tanks: Query<
        (
            &RigidBody,
            &avian3d::dynamics::solver::solver_body::SolverBodyIndex,
            &mut DrivetrainStep,
        ),
        With<Tank>,
    >,
) {
    if tanks.is_empty() {
        return;
    } // No active tank has mechanical work to finish.
    tanks.par_iter_mut().for_each(|(body, index, mut step)| {
        if !body.is_dynamic() {
            return;
        } // Replicas consume streamed belt state.
        let tick = &mut step
            .pending
            .as_mut()
            .expect("surface preparation creates this interval's mechanical state")
            .tick;
        tick.finish_contact(
            &gear
                .as_deref()
                .expect("a dynamic tank has running gear")
                .trans,
            crate::track::surface_motion::surface(
                bodies
                    .get(*index)
                    .expect("an active tank's solver index addresses its state"),
            ),
            time.delta_secs(),
        );
    });
}

/// Avian 0.8.0's PostSubstep is after the whole substep loop, before island sleeping.
/// Mechanical state becomes public atomically here, and the step's verdict goes to the pass's
/// Close ([`BeltHold`]): no drive demand, both belts held, no brake sliding.
#[expect(
    clippy::type_complexity,
    reason = "one tank's drivetrain step and every state it publishes"
)]
fn commit_drivetrains(
    #[cfg(feature = "bitprobe")] mut capture: Option<ResMut<BitprobeCapture>>,
    step: Res<Step>,
    mut tanks: Query<
        (
            (Entity, &RigidBody, &ParsedTankCommand),
            &mut DrivetrainStep,
            &mut TrackDrive,
            &mut TankTransmission,
            &mut DriveSignal,
            &mut super::driver::DriverSense,
            &mut TrackGripEffect,
            &mut BeltHold,
        ),
        With<Tank>,
    >,
) {
    #[cfg(feature = "bitprobe")]
    let selected = capture.as_ref().and_then(|capture| capture.tank);
    #[cfg(feature = "bitprobe")]
    let captured = std::sync::OnceLock::new();
    let step = *step;
    tanks.par_iter_mut().for_each(
        |(
            (entity, body, command),
            mut pending,
            mut drive,
            mut transmission,
            mut signal,
            mut sense,
            mut effect,
            mut hold,
        )| {
            let prepared = pending.pending.take();
            if *body != RigidBody::Dynamic {
                return; // Replicas consume the server stream; any prepared tick is discarded.
            }
            let Some(prepared) = prepared else {
                return; // No substep ran for this tank, and no sleeping trial was prepared.
            };
            let sampled = matches!(prepared.kind, DriveKind::Awake);
            if let DriveKind::Resting(staged) = prepared.kind {
                // A late island wake retains its accepted orders; only sampling opens a ledger.
                signal.set_if_neq(staged);
            }
            let tick = prepared.tick;
            let report = tick.report(crate::sim_tick::SIM_STEP.substeps.get());
            if sampled {
                sense.drove(&report);
            }
            hold.write(step, held(axes(command), &drive, &report));
            drive.set_if_neq(TrackDrive {
                sides: [0, 1].map(|i| TrackDriveSide {
                    speed: tick.state.speeds[i],
                    phase: tick.state.phases[i],
                }),
            });
            pending.warm = tick.warm;
            transmission.set_if_neq(TankTransmission(tick.state.transmission));
            #[cfg(feature = "bitprobe")]
            {
                effect.transmission_probe = report.bitprobe;
                if selected == Some(entity) {
                    captured
                        .set(report.bitprobe)
                        .expect("the selected drivetrain commits once");
                }
            }
            #[cfg(not(feature = "bitprobe"))]
            let _ = (entity, &mut effect);
        },
    );
    #[cfg(feature = "bitprobe")]
    if let Some(capture) = capture.as_deref_mut()
        && let Some(probe) = captured.into_inner()
    {
        capture.transmission = probe;
    } // Otherwise no tank was read this step.
}

#[cfg(test)]
#[cfg(feature = "bitprobe")]
#[path = "sim/cost_probe.rs"]
pub(crate) mod cost_probe;

#[cfg(test)]
mod tests {
    const DT: f32 = crate::sim_tick::SIM_STEP.dt();

    use super::super::contact::{self as pass, Ask, FixedMatter, Kept};
    use super::super::terrain::TrackField;
    use super::*;
    use avian3d::prelude::{CollisionLayers, Position};

    // The held-pose fixture has no contact loop; it advances the same mechanical law.
    fn advance_drivetrains(
        time: Res<Time<Substeps>>,
        gear: Option<Res<TrackGear>>,
        mut tanks: Query<(&RigidBody, &mut DrivetrainStep), With<Tank>>,
    ) {
        tanks.par_iter_mut().for_each(|(body, mut step)| {
            if *body == RigidBody::Dynamic
                && let Some(PendingDrive {
                    tick,
                    kind: DriveKind::Awake,
                }) = &mut step.pending
            {
                let gear = gear
                    .as_deref()
                    .expect("a prepared drivetrain has admitted running gear");
                tick.advance(&gear.construction, &gear.trans, time.delta_secs());
            }
        });
    }

    #[derive(bevy::ecs::schedule::ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
    struct DriveTest;
    #[derive(bevy::ecs::schedule::ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
    struct DriveSubstepTest;
    #[derive(bevy::ecs::schedule::ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
    struct DriveCommitTest;
    #[derive(bevy::ecs::schedule::ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
    struct DriveCloseTest;
    use crate::damage::Part;

    /// Fixture capabilities whose drive control the Driver alone grants.
    fn driver_staffed(
        requirements: std::collections::HashMap<
            crate::damage::Capability,
            crate::damage::Requirement,
        >,
    ) -> TankCapabilities {
        TankCapabilities {
            requirements,
            drive_controls: crate::damage::ControlStaffing::Any(vec![vec![
                crate::damage::CrewStation::Driver,
            ]]),
        }
    }

    /// The shipped belts' pass and drivetrain on real data-derived running gear, over a flat field
    /// (top face y = 0), with no gravity and one owner timestep per update: every update steps
    /// them. The held-pose fixture ([`run_adapter`]) runs the same systems outside the step, with
    /// no contact solve. Returns the fixture hull height at which a belt face presses y = 0.25 by
    /// 1 cm.
    fn adapter_app() -> (App, f32) {
        adapter_app_with::<()>(|_| {})
    }

    /// [`adapter_app`] on standing matter `M`, whose resources `matter` inserts.
    fn adapter_app_with<M: bevy::ecs::system::SystemParam + 'static>(
        matter: impl FnOnce(&mut App),
    ) -> (App, f32)
    where
        for<'w, 's> bevy::ecs::system::SystemParamItem<'w, 's, M>: FixedMatter,
    {
        use avian3d::prelude::*;
        use bevy::time::TimeUpdateStrategy;
        use std::time::Duration;
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::transform::TransformPlugin,
            AssetPlugin::default(),
            crate::offline_physics(),
            crate::bake::plugin,
            pass::plugin::<M>,
            drivetrain_physics_plugin,
        ))
        .init_asset::<Mesh>()
        .add_systems(
            DriveTest,
            (
                wake_driven_tanks,
                pass::read,
                pass::settle::<M>,
                open_drivetrains,
            )
                .chain(),
        )
        .add_systems(DriveSubstepTest, advance_drivetrains)
        .add_systems(DriveCommitTest, commit_drivetrains)
        .add_systems(DriveCloseTest, pass::close)
        .init_resource::<crate::contact_transfer::ContactTransfers>()
        .insert_resource(Gravity::ZERO)
        .insert_resource(TimeUpdateStrategy::ManualDuration(
            crate::sim_tick::SIM_STEP.timestep,
        ))
        .insert_resource(TrackField {
            revision: None,
            field: Some(super::super::oracle::BlockField::new(vec![
                super::super::oracle::TerrainBlock::new(
                    Vec3::new(0.0, -0.5, 0.0),
                    Quat::IDENTITY,
                    Vec3::new(200.0, 1.0, 200.0),
                ),
            ])),
        })
        .add_systems(
            PreUpdate,
            init_track_gear.run_if(not(resource_exists::<TrackGear>)),
        );
        while app.plugins_state() == bevy::app::PluginsState::Adding {
            std::thread::sleep(Duration::from_millis(1));
        }
        app.finish();
        app.cleanup();
        #[cfg(feature = "bitprobe")]
        app.init_resource::<BitprobeCapture>();
        matter(&mut app);
        app.update();
        let gear = app.world().resource::<TrackGear>();
        let low = gear
            .loop_pts
            .iter()
            .flatten()
            .map(|p| p.y)
            .fold(f32::INFINITY, f32::min);
        let upper_y = 0.25 - low + gear.params.face_offset - 0.01;
        (app, upper_y)
    }

    /// A fixture tank root: a 30 t box hull with the gear's carried driving state.
    fn fixture_tank(app: &mut App, at: Vec3) -> Entity {
        use avian3d::prelude::*;
        let gear = app.world().resource::<TrackGear>();
        let trans = TankTransmission::from_spec(gear.trans());
        let sense = super::super::driver::DriverSense::for_cut(gear.trans().shift_ticks);
        let count = gear.count;
        let lateral_points = gear.columns[0].samples().len();
        app.world_mut()
            .spawn((
                Tank,
                Position(at),
                Rotation::default(),
                RigidBody::Dynamic,
                Collider::cuboid(12.0, 0.5, 12.0),
                Mass(30_000.0),
                AngularInertia::new(Vec3::splat(30_000.0)),
                NoAutoMass,
                NoAutoAngularInertia,
                NoAutoCenterOfMass,
                CenterOfMass(Vec3::ZERO),
                TrackGripElements::for_links(count, lateral_points),
                DriveSignal::default(),
                trans,
                sense,
            ))
            .id()
    }

    /// Fixture: how far above its stance a fixture tank settles, so every belt is clear of the
    /// field and of every other hull and the pass the settling updates run moves nothing (m).
    const CLEAR: f32 = 10.0;

    /// Fixture: a slab's layers, met by the fixture hull's collider (`Layer::Default`) alone, so
    /// the belts meet such a slab through their face in the solver alone: the sampled support
    /// bears on none of it, as its owner's admission says.
    fn solver_slab_layers() -> CollisionLayers {
        let layers = CollisionLayers::new([crate::Layer::Default], [crate::Layer::Default]);
        assert!(
            !super::super::contact::world_contact::solid(&layers, false),
            "the sampled support admits no solver slab"
        );
        layers
    }

    /// Stand `root` at `at`, its body and render poses agreeing.
    fn place(app: &mut App, root: Entity, at: Vec3) {
        app.world_mut().entity_mut(root).insert((
            avian3d::prelude::Position(at),
            Transform::from_translation(at),
        ));
    }

    /// [`adapter_app`] running a class drivetrain's construction and transmission.
    fn adapter_app_for(
        fp: &super::super::drive_fixture::FixtureConstruction,
        tp: &TransmissionParams,
    ) -> App {
        let (mut app, _) = adapter_app();
        let mut gear = app.world_mut().resource_mut::<TrackGear>();
        gear.construction = super::super::drive_fixture::construction(fp);
        gear.trans = tp.clone();
        app
    }

    /// Fixture: `side`'s belt face on a 2 m square outline, bearing whole.
    fn square_face(side: Side) -> super::super::contact::stop_contacts::BeltFace {
        super::super::contact::stop_contacts::BeltFace::new(
            side,
            vec![
                Vec2::new(-1.0, -1.0),
                Vec2::new(1.0, -1.0),
                Vec2::new(1.0, 1.0),
                Vec2::new(-1.0, 1.0),
            ],
            super::super::contact::stop_contacts::Bearing::Whole,
        )
    }

    /// Fixture: the reading of one physics step of `step` s in which each `(face, impulse, mu)` is
    /// one solver point under `body`'s belt-face collider `face`: `impulse` (N s) is what the body
    /// below took, `mu` the row's friction.
    fn face_transfers(app: &mut App, body: Entity, points: &[(Entity, Vec3, f32)], step: f32) {
        use crate::contact_transfer::{ContactTransfer, ContactTransfers};
        let other = app.world_mut().spawn_empty().id();
        let groups = points
            .iter()
            .map(|&(face, impulse, friction)| {
                vec![ContactTransfer {
                    reference: body,
                    reference_collider: face,
                    other,
                    other_collider: other,
                    point: Vec3::Y * 99.0,
                    normal: Vec3::NEG_Y,
                    impulse,
                    effective_mass: 1.0,
                    gap: 0.0,
                    closing_speed: 0.0,
                    friction,
                }]
            })
            .collect();
        app.insert_resource(ContactTransfers::fixture(groups, step));
    }

    /// Avian's step-start velocity state on each body, then the pass and the drivetrain once on the
    /// held poses, with no contact solve.
    fn run_adapter(app: &mut App, bodies: &[(Entity, Vec3)]) {
        use avian3d::prelude::*;
        for &(body, velocity) in bodies {
            app.world_mut().entity_mut(body).insert((
                LinearVelocity(velocity),
                AngularVelocity::ZERO,
                avian3d::dynamics::integrator::VelocityIntegrationData::default(),
            ));
        }
        app.world_mut().run_schedule(DriveTest);
        finish_adapter(app);
    }

    #[derive(Resource)]
    struct SubstepObservation {
        root: Entity,
        before: DriveState,
        steps: Vec<DriveState>,
        impulses: Vec<[f64; 2]>,
        contact_moved: bool,
    }
    fn observe_substep(
        observed: Res<SubstepObservation>,
        tanks: Query<(&TrackDrive, &TankTransmission, &DrivetrainStep, &Rotation)>,
        constraints: Res<avian3d::dynamics::solver::constraint_graph::ConstraintGraph>,
        contacts: Res<avian3d::prelude::ContactGraph>,
        bodies: Res<avian3d::dynamics::solver::solver_body::SolverBodies>,
        indices: Query<&avian3d::dynamics::solver::solver_body::SolverBodyIndex>,
    ) {
        let (drive, transmission, pending, rotation) = tanks.get(observed.root).unwrap();
        assert_eq!(
            transmission.0, observed.before.transmission,
            "crank and Driver outcomes publish at PostSubstep"
        );
        assert_eq!(drive.sides.map(|side| side.speed), observed.before.speeds);
        assert_eq!(drive.sides.map(|side| side.phase), observed.before.phases);
        let Some(PendingDrive {
            tick,
            kind: DriveKind::Awake,
        }) = &pending.pending
        else {
            panic!("each substep retains its owner's prepared tick")
        };
        let prepared = bodies.get(*indices.get(observed.root).unwrap()).unwrap();
        assert_eq!(
            crate::track::surface_motion::surface(prepared).initial_speeds(),
            tick.state.speeds
        );
        let mut belt_contacts = 0;
        for constraint in constraints
            .colors
            .iter()
            .flat_map(|c| &c.contact_constraints)
        {
            let (_, pair) = contacts.get_by_id(constraint.contact_id).unwrap();
            let sign = if pair.collider1 == observed.root {
                -1.0
            } else if pair.collider2 == observed.root {
                1.0
            } else {
                continue;
            };
            let coordinate = constraint.surface_coordinates[usize::from(sign > 0.0)]
                .expect("the face binds its body's surface coordinate");
            assert_eq!(coordinate.index, Side::Left.index());
            // Fixture: the box's lower face against a broad horizontal slab.
            let outward = rotation.0.inverse() * (-sign * constraint.normal);
            let expected =
                sign * (rotation.0 * outward.cross(Vec3::X).normalize()) * tick.state.speeds[0];
            // Resolution, DERIVED: repeated world/local rotations and f32 products each round.
            let allowance = 8.0 * f32::EPSILON * expected.length().max(1.0);
            assert!(
                (coordinate.direction * tick.state.speeds[0] - expected).length() <= allowance,
                "the finite surface must bind its own substep's belt coordinate"
            );
            belt_contacts += 1;
        }
        assert!(
            belt_contacts > 0,
            "the schedule witness must exercise an active belt contact"
        );
    }

    fn observe_surface_exchange(
        mut observed: ResMut<SubstepObservation>,
        tanks: Query<(
            &DrivetrainStep,
            &avian3d::dynamics::solver::solver_body::SolverBodyIndex,
        )>,
        bodies: Res<avian3d::dynamics::solver::solver_body::SolverBodies>,
    ) {
        let (pending, index) = tanks.get(observed.root).unwrap();
        let tick = &pending
            .pending
            .as_ref()
            .expect("contact readback retains its prepared tick")
            .tick;
        let coordinates = crate::track::surface_motion::surface(bodies.get(*index).unwrap());
        assert_eq!(
            tick.state.speeds.map(f32::to_bits),
            coordinates.speeds().map(f32::to_bits),
            "the next drivetrain interval must receive the solver's speeds, with side order intact"
        );
        let free = coordinates
            .prepared()
            .mechanical
            .solve([0.0; 2], &mut super::super::block::WarmStart::default());
        observed.contact_moved |=
            tick.state.speeds[0].to_bits() != (free.speeds[1] as f32).to_bits();
        observed.steps.push(tick.state);
        observed.impulses.push(coordinates.contact_impulses());
    }

    // Inspect the shipped graph before observers can add paths between its systems.
    fn assert_substep_dependencies(schedule: &Schedule) {
        use bevy::ecs::{
            schedule::{SystemKey, SystemSet, SystemSetKey},
            system::IntoSystem,
        };
        let graph = schedule.graph();
        let key = |id| {
            schedule
                .systems()
                .unwrap()
                .find(|(_, system)| system.system_type() == id)
                .unwrap()
                .0
        };
        let prepare = key(prepare_surface_speeds.system_type_id());
        let collect = key(collect_surface_speeds.system_type_id());
        let groups = graph
            .hierarchy()
            .clone()
            .group_by_key::<SystemSetKey, SystemKey>(graph.system_sets.len())
            .unwrap();
        let mut flat = groups.flatten(graph.dependency().clone(), |_, _, _, _| {});
        let analysis = flat.analyze().unwrap();
        let ordered = |a, b| analysis.transitive_closure().contains_edge(a, b);
        let check_set = |set: bevy::ecs::intern::Interned<dyn SystemSet>,
                         predicate: &dyn Fn(SystemKey) -> bool| {
            let members = graph
                .systems_in_set(set)
                .expect("the pinned upstream solver set exists");
            assert!(
                !members.is_empty(),
                "the pinned Avian solver set must retain its systems"
            );
            for &member in members {
                assert!(
                    predicate(member),
                    "surface preparation and readback bracket the upstream contact solve"
                );
            }
        };
        check_set(SubstepSolverSystems::WarmStart.intern(), &|m| {
            ordered(prepare, m)
        });
        check_set(SubstepSolverSystems::Relax.intern(), &|m| {
            ordered(m, collect)
        });
        check_set(
            avian3d::dynamics::solver::xpbd::XpbdSolverSystems::SolveConstraints.intern(),
            &|m| ordered(collect, m),
        );
    }

    /// The authority and resting trial rely on one call sequence, with no tick-rate speed
    /// landing. A skipped/extra advance, re-decided shift, changed duration or early publication
    /// fails this exact-state witness on every construction. Fixture: asymmetric affine loads,
    /// moving belts, phase offsets, and a paid cut of two ticks. Contact-solved speeds are inputs
    /// to the next motor call.
    #[test]
    fn scheduled_substeps_replay_contact_prepare_finish_and_publish_only_after_the_loop() {
        use super::super::drive_fixture::{class_drivetrains, construction, input};
        let bits = |state: DriveState| {
            (
                state.transmission.omega_e.to_bits(),
                state.speeds.map(f32::to_bits),
                state.phases.map(f64::to_bits),
            )
        };
        let mut contact_moved = false;
        for (fp, tp) in class_drivetrains() {
            let n = crate::sim_tick::SIM_STEP.substeps.get();
            let mut app = adapter_app_for(&fp, &tp);
            let root = fixture_tank(&mut app, Vec3::Y * 100.0);
            app.update();
            app.update();
            let mut inp = input(1.0, 1.0, [0.7, -0.2], [1200.0, -900.0]);
            inp.reaction_slopes = [3000.0, 7000.0];
            let before = DriveState {
                transmission: TransmissionState {
                    shift_ticks: 2,
                    park: false,
                    ..TransmissionState::from_spec(&tp)
                },
                speeds: inp.speeds,
                phases: [0.3, -0.9],
            };
            let mut expected = DriveTick::new(&construction(&fp), &tp, before, &inp);
            app.insert_resource(SubstepObservation {
                root,
                before,
                steps: Vec::new(),
                impulses: Vec::new(),
                contact_moved: false,
            });
            assert_substep_dependencies(app.get_schedule(SubstepSchedule).unwrap());
            app.add_systems(
                SubstepSchedule,
                (
                    observe_substep
                        .after(prepare_surface_speeds)
                        .before(crate::avian_ext::reaction_bound::deal)
                        .before(SubstepSolverSystems::WarmStart),
                    observe_surface_exchange
                        .after(collect_surface_speeds)
                        .before(
                            avian3d::dynamics::solver::xpbd::XpbdSolverSystems::SolveConstraints,
                        ),
                ),
            );
            app.world_mut().entity_mut(root).insert((
                TrackDrive {
                    sides: [0, 1].map(|i| TrackDriveSide {
                        speed: before.speeds[i],
                        phase: before.phases[i],
                    }),
                },
                TankTransmission(before.transmission),
                square_face(Side::Left),
            ));
            // The fixture's orders replace those the drivetrain opened the step with, before the
            // substeps; the Driver's ledger opened on the step's own load.
            let (fixture_fp, fixture_tp) = (fp.clone(), tp.clone());
            app.add_systems(
                PhysicsSchedule,
                (move |mut steps: Query<&mut DrivetrainStep>| {
                    let mut step = steps.get_mut(root).unwrap();
                    assert!(step.pending.is_some(), "the drivetrain opened this step");
                    step.pending = Some(PendingDrive {
                        tick: DriveTick::new(&construction(&fixture_fp), &fixture_tp, before, &inp),
                        kind: DriveKind::Awake,
                    });
                })
                .in_set(PhysicsStepSystems::Solver)
                .after(open_drivetrains)
                .before(SolverSystems::PreSubstep),
            );
            let y = app.world().get::<Position>(root).unwrap().0.y;
            app.world_mut().spawn((
                RigidBody::Static,
                Position(Vec3::Y * (y - 0.74)),
                Rotation::default(),
                avian3d::prelude::Collider::cuboid(20.0, 1.0, 20.0),
                solver_slab_layers(),
            ));
            let dt = crate::sim_tick::SIM_STEP.timestep;
            app.world_mut()
                .resource_mut::<Time<avian3d::prelude::Physics>>()
                .advance_by(dt);
            app.world_mut().run_schedule(PhysicsSchedule);
            let h = crate::sim_tick::SIM_STEP.solver_dt();
            let observed = app.world().resource::<SubstepObservation>();
            assert_eq!(observed.steps.len(), n as usize);
            assert_eq!(observed.impulses.len(), n as usize);
            contact_moved |= observed.contact_moved;
            for (actual, impulses) in observed.steps.iter().zip(&observed.impulses) {
                let mut coordinates = expected.prepare_contact(&construction(&fp), &tp, h, false);
                coordinates.add_impulses(*impulses);
                expected.finish_contact(&tp, &coordinates, h);
                assert_eq!(*actual, expected.state);
                assert_eq!(
                    bits(*actual),
                    bits(expected.state),
                    "the motor call sequence retains every bit after contact exchange"
                );
            }
            let expected = expected.state;
            assert_eq!(
                app.world().get::<TankTransmission>(root).unwrap().0,
                expected.transmission
            );
            let drive = app.world().get::<TrackDrive>(root).unwrap();
            assert_eq!(
                drive.sides.map(|side| side.speed.to_bits()),
                expected.speeds.map(f32::to_bits)
            );
            assert_eq!(
                drive.sides.map(|side| side.phase.to_bits()),
                expected.phases.map(f64::to_bits)
            );
            assert_eq!(
                app.world()
                    .get::<TankTransmission>(root)
                    .unwrap()
                    .0
                    .omega_e
                    .to_bits(),
                expected.transmission.omega_e.to_bits()
            );
            assert_eq!(
                expected.transmission.shift_ticks, 1,
                "a paid window consumes one tick, once per tick and not per interval"
            );
        }
        assert!(
            contact_moved,
            "the schedule witness must move a left belt through contact"
        );
    }

    /// The held-pose fixture's substeps and drivetrain commit, as the step runs them with no
    /// contact solve.
    fn commit_adapter(app: &mut App) {
        let n = crate::sim_tick::SIM_STEP.substeps.get();
        let delta = crate::sim_tick::SIM_STEP.solver_interval();
        app.world_mut()
            .resource_mut::<Time<Substeps>>()
            .advance_by(delta);
        for _ in 0..n {
            app.world_mut().run_schedule(DriveSubstepTest);
        }
        app.world_mut().run_schedule(DriveCommitTest);
    }

    /// [`commit_adapter`], then the pass's Close.
    fn finish_adapter(app: &mut App) {
        commit_adapter(app);
        app.world_mut().run_schedule(DriveCloseTest);
    }

    /// A holding brake constrains the hull through rigid solver contacts. With cached friction,
    /// as in play, a brake below its static rating never slides, and over the hold the hull moves
    /// less than one step's free slide down the slab (DERIVED, `g sin θ dt² / 2`). With the
    /// friction cleared each substep, a contact fresh in every substep, the brake slips in bursts,
    /// and the hull moves less than it would sliding free from rest through each substep of the
    /// hold (DERIVED, `g sin θ h² / 2` a substep `h`). At 15° that bound allows about two bursts,
    /// against the 8.9 mm one moves, and starts nudged 0.5 mm either way travel 0.0005 to 11.6 mm
    /// by the bursts their trajectories meet (MEASURED, `.agents/scratch/pinning-slice-1-2026-12-11.md`).
    /// It holds at the apex's contact and is no general law: a box on four points travels up to
    /// 52 mm (`.agents/docs/design/track-model/track-contact.md`). Twice the brakes' rating moves the
    /// hull further than a link pitch (`RigGeom::pitch`), either way. The hull meets the slab at
    /// its apex, its rotation locked, which isolates translation; the slab meets its belt face in
    /// the solver alone. Masses derive from each construction's brake rating. Mutant: the face's
    /// friction solved in the relax pass alone, as Avian's own; with friction cleared and no brake
    /// sliding the hull then slides each substep's whole integrated free slide, `g sin θ h²`,
    /// twice the bound, and with cached friction a brake slides.
    #[test]
    fn a_holding_brake_holds_on_a_solver_slab() {
        use avian3d::prelude::*;
        fn clear_friction_cache(
            mut graph: ResMut<avian3d::dynamics::solver::constraint_graph::ConstraintGraph>,
        ) {
            for row in graph
                .colors
                .iter_mut()
                .flat_map(|c| &mut c.contact_constraints)
            {
                for point in &mut row.points {
                    if let Some(tangent) = &mut point.tangent_part {
                        tangent.impulse = Vec2::ZERO;
                    }
                }
            }
        }
        for (fp, tp) in super::super::drive_fixture::class_drivetrains() {
            for warm in [false, true] {
                for overload in [false, true] {
                    for degrees in [15.0_f32, 30.0] {
                        let mut app = adapter_app_for(&fp, &tp);
                        let rotation = Quat::from_rotation_x(degrees.to_radians());
                        let downhill = rotation * Vec3::Z;
                        let top = Vec3::Y * 10.0; // Fixture slab datum, m.
                        let root = fixture_tank(&mut app, Vec3::ZERO);
                        let radius = app
                            .world()
                            .get::<Collider>(root)
                            .unwrap()
                            .shape()
                            .as_cuboid()
                            .expect("the fixture hull is a box")
                            .half_extents
                            .y;
                        let gear = app.world().resource::<TrackGear>();
                        // DERIVED fixture: downhill demand is half or twice this side stop's static rating.
                        let demand = if overload { 2.0 } else { 0.5 };
                        let mass =
                            demand * gear.trans.brake_capacity_n * gear.trans.brake_static_factor
                                / (super::super::derive::G * degrees.to_radians().sin());
                        let link = app
                            .world()
                            .resource::<super::super::rig_geom::RigGeom>()
                            .pitch;
                        let at = top + rotation * Vec3::Y * radius;
                        app.world_mut().entity_mut(root).insert((
                            // Fixture: a tetrahedron standing on its apex, `radius` below the
                            // hull's centre. Admission refuses a sphere, the one shape that meets
                            // a face at a single point; the apex's manifold holds two points
                            // (MEASURED).
                            Collider::convex_hull(&[
                                Vec3::NEG_Y * radius,
                                Vec3::new(radius, radius, radius),
                                Vec3::new(-radius, radius, radius),
                                Vec3::new(0.0, radius, -radius),
                            ])
                            .expect("four affinely independent points span a tetrahedron"),
                            Mass(mass),
                            Position(at),
                            Rotation(rotation),
                            Transform::from_translation(at).with_rotation(rotation),
                            SleepingDisabled,
                            LockedAxes::ROTATION_LOCKED,
                            Friction::new(1.0), // Fixture grip exceeds tan(30 degrees).
                            square_face(Side::Left),
                        ));
                        let size = Vec3::new(20.0, 1.0, 20.0); // Fixture slab dimensions, m.
                        let centre = top - rotation * Vec3::Y * size.y * 0.5;
                        app.world_mut().spawn((
                            RigidBody::Static,
                            Position(centre),
                            Rotation(rotation),
                            Transform::from_translation(centre).with_rotation(rotation),
                            Collider::cuboid(size.x, size.y, size.z),
                            Friction::new(1.0),
                            solver_slab_layers(),
                        ));
                        // Fixture: no cached friction can hold the hull before integration. Retain
                        // Avian's normal warm start so this witness isolates tangential constraint.
                        if !warm {
                            app.add_systems(
                                SubstepSchedule,
                                clear_friction_cache
                                    .after(prepare_surface_speeds)
                                    .before(crate::avian_ext::reaction_bound::deal)
                                    .before(SubstepSolverSystems::WarmStart),
                            );
                        }

                        app.update();
                        app.update();
                        app.insert_resource(Gravity(Vec3::NEG_Y * super::super::derive::G));
                        let dt = crate::sim_tick::SIM_STEP.timestep;
                        let free_slide = 0.5
                            * super::super::derive::G
                            * degrees.to_radians().sin()
                            * dt.as_secs_f32().powi(2);
                        // Each of the hold's substeps slides `free_slide / substeps²`.
                        let held = crate::sim_tick::seconds(4) - crate::sim_tick::seconds(1);
                        let substep_slide = free_slide * held as f32
                            / app.world().resource::<SubstepCount>().0 as f32;
                        let mut start = Vec3::ZERO;
                        let mut peak = 0.0_f32;
                        let mut slid = false;
                        for tick in 0..crate::sim_tick::seconds(4) {
                            // Fixture: one second to settle, three seconds held awake.
                            if tick == crate::sim_tick::seconds(1) {
                                start = app.world().get::<Position>(root).unwrap().0;
                            }
                            app.world_mut()
                                .resource_mut::<Time<avian3d::prelude::Physics>>()
                                .advance_by(dt);
                            app.world_mut().run_schedule(PhysicsSchedule);
                            slid |= app
                                .world()
                                .get::<TrackGripEffect>(root)
                                .unwrap()
                                .transmission_probe
                                .brakes_slide;
                            if tick >= crate::sim_tick::seconds(1) {
                                peak = peak.max(
                                    app.world()
                                        .get::<LinearVelocity>(root)
                                        .unwrap()
                                        .0
                                        .dot(downhill)
                                        .abs(),
                                );
                                if warm && !overload {
                                    assert_eq!(
                                        app.world()
                                            .get::<TrackDrive>(root)
                                            .unwrap()
                                            .sides
                                            .map(|s| s.speed),
                                        [0.0; 2],
                                        "the brake must remain held"
                                    );
                                }
                            }
                        }
                        let end = app.world().get::<Position>(root).unwrap().0;
                        let travel = (end - start).dot(downhill);
                        println!(
                            "MEASURED rigid brake hold {degrees} deg warm={warm} overload={overload}: peak speed {peak} m/s, travel {travel} m, sliding {slid}"
                        );
                        if overload {
                            assert!(
                                slid && travel > link,
                                "over-capacity demand must release the brake and move downhill: travel={travel}, sliding={slid}"
                            );
                        } else if warm {
                            assert!(
                                travel.abs() < free_slide && !slid,
                                "a held brake leaks less than one step's free slide, {free_slide} m: travel={travel}, sliding={slid}"
                            );
                        } else {
                            assert!(
                                travel.abs() < substep_slide,
                                "a held brake leaks less than its substeps' free slide, {substep_slide} m: travel={travel}, sliding={slid}"
                            );
                        }
                    }
                }
            }
        }
    }

    /// An accepted resting sequence already owns this tick's mechanical work. A late island
    /// wake must neither repeat it nor discard it; the authority still publishes its crank once.
    /// Fixture: awake at commit (the late-wake state), parked belts and a stopped crank.
    #[test]
    fn a_resting_trial_survives_a_late_wake_without_advancing_twice() {
        use super::super::drive_fixture::{class_drivetrains, construction, input};
        for (fp, tp) in class_drivetrains() {
            let mut app = adapter_app_for(&fp, &tp);
            let root = fixture_tank(&mut app, Vec3::Y * 100.0);
            app.update();
            app.update();
            let initial = TransmissionState {
                omega_e: 0.0,
                ..TransmissionState::from_spec(&tp)
            };
            let inp = input(0.0, 0.0, [0.0; 2], [0.0; 2]);
            let mut tick = DriveTick::new(
                &construction(&fp),
                &tp,
                DriveState {
                    transmission: initial,
                    speeds: [0.0; 2],
                    phases: [0.0; 2],
                },
                &inp,
            );
            let n = crate::sim_tick::SIM_STEP.substeps.get();
            let h = crate::sim_tick::SIM_STEP.solver_dt();
            for _ in 0..n {
                tick.advance(&construction(&fp), &tp, h);
            }
            assert_eq!(tick.report(n).held, [true; 2]);
            let expected = tick.state;
            assert!(
                expected.transmission.omega_e > initial.omega_e,
                "the fixture must exercise crank work under a resting hull"
            );
            app.world_mut().entity_mut(root).insert((
                TankTransmission(initial),
                DrivetrainStep {
                    pending: Some(PendingDrive {
                        tick,
                        kind: DriveKind::Resting(DriveSignal::default()),
                    }),
                    ..default()
                },
            ));
            app.world_mut()
                .resource_mut::<Time<avian3d::prelude::Physics>>()
                .advance_by(crate::sim_tick::SIM_STEP.timestep);
            app.world_mut().run_schedule(PhysicsSchedule);
            assert_eq!(
                app.world().get::<TankTransmission>(root).unwrap().0,
                expected.transmission
            );
            assert_eq!(
                app.world()
                    .get::<TrackDrive>(root)
                    .unwrap()
                    .sides
                    .map(|side| side.speed),
                expected.speeds
            );
        }
    }

    /// A resting trial advances the intervals of the step it stands for: the substep clock's, as
    /// Avian's runner sets it, once per substep. The awake drivetrain of the same step advances
    /// over that clock, so a sleeping tank's crank relies on it. A trial stepped over the fixed
    /// tick, or over a substep clock other than the one the step runs, fails here. Fixture: the
    /// shipped gear asleep at rest, parked on no load, with no demand.
    #[test]
    fn a_resting_trial_advances_its_steps_substep_intervals() {
        #[derive(Resource, Default)]
        struct Intervals(Vec<f32>);
        fn record(time: Res<Time<Substeps>>, mut intervals: ResMut<Intervals>) {
            intervals.0.push(time.delta_secs());
        }
        let (mut app, _) = adapter_app();
        app.init_resource::<Intervals>()
            .add_systems(SubstepSchedule, record);
        let root = fixture_tank(&mut app, Vec3::Y * 100.0);
        // The pass settles the tank on no load; then it rests.
        app.update();
        app.world_mut().entity_mut(root).insert(Sleeping);
        app.world_mut().run_schedule(DriveTest);
        let Some(PendingDrive {
            tick,
            kind: DriveKind::Resting(_),
        }) = &app.world().get::<DrivetrainStep>(root).unwrap().pending
        else {
            panic!("a tank at rest under no demand, its belts held, stages its trial")
        };
        let (elapsed, steps) = tick.advanced();
        app.world_mut().resource_mut::<Intervals>().0.clear();
        app.update(); // One fixed update: Avian's runner steps it.
        let intervals = &app.world().resource::<Intervals>().0;
        assert_eq!(steps as usize, intervals.len());
        assert_eq!(
            elapsed,
            intervals.iter().map(|&h| f64::from(h)).sum::<f64>(),
            "the trial advanced {steps} intervals over {elapsed} s, the step {intervals:?}"
        );
    }

    /// Replication volume relies on a resting tank publishing no changed TrackDrive.
    /// Fixture: an accepted sleeping sequence with both belts exactly held and nonzero phases.
    #[test]
    fn resting_belts_do_not_mark_the_replicated_drive_changed() {
        use super::super::drive_fixture::{class_drivetrains, construction, input};
        for (fp, tp) in class_drivetrains() {
            let (mut app, _) = adapter_app();
            let root = fixture_tank(&mut app, Vec3::Y * 100.0);
            app.update();
            let drive = TrackDrive {
                sides: [0, 1].map(|i| TrackDriveSide {
                    speed: 0.0,
                    phase: i as f64,
                }),
            };
            let mut tick = DriveTick::new(
                &construction(&fp),
                &tp,
                DriveState {
                    transmission: TransmissionState::from_spec(&tp),
                    speeds: [0.0; 2],
                    phases: drive.sides.map(|s| s.phase),
                },
                &input(0.0, 0.0, [0.0; 2], [0.0; 2]),
            );
            let n = crate::sim_tick::SIM_STEP.substeps.get();
            let h = crate::sim_tick::SIM_STEP.solver_dt();
            for _ in 0..n {
                tick.advance(&construction(&fp), &tp, h);
            }
            assert_eq!(tick.report(n).held, [true; 2]);
            app.world_mut().entity_mut(root).insert((
                drive,
                Sleeping,
                DrivetrainStep {
                    pending: Some(PendingDrive {
                        tick,
                        kind: DriveKind::Resting(DriveSignal::default()),
                    }),
                    ..default()
                },
            ));
            app.world_mut().clear_trackers();
            commit_adapter(&mut app);
            let entity = app.world().entity(root);
            assert!(
                !entity.get_ref::<TrackDrive>().unwrap().is_changed(),
                "unchanged resting belts must not trigger replication"
            );
            // Fixture: an awake interval starts with belts moving at its construction's governed speed.
            let speed = tp.governed_speed(false);
            let tick = DriveTick::new(
                &construction(&fp),
                &tp,
                DriveState {
                    transmission: TransmissionState::from_spec(&tp),
                    speeds: [speed; 2],
                    phases: drive.sides.map(|s| s.phase),
                },
                &input(0.0, 0.0, [speed; 2], [0.0; 2]),
            );
            app.world_mut()
                .get_mut::<DrivetrainStep>(root)
                .unwrap()
                .pending = Some(PendingDrive {
                tick,
                kind: DriveKind::Awake,
            });
            app.world_mut().entity_mut(root).remove::<Sleeping>();
            app.world_mut()
                .get_mut::<super::super::driver::DriverSense>(root)
                .unwrap()
                .tick(
                    Vec3::NEG_Z * speed,
                    Vec3::NEG_Z,
                    speed,
                    2.0 * fp.grip.side_weight / super::super::derive::G,
                    super::super::driver::Contacts {
                        soft: [Vec3::ZERO; 2],
                        grip: 0.0,
                        rolling: Vec3::ZERO,
                        rolling_budget: Vec3::ZERO,
                        hard: [None; 2],
                    },
                    h * n as f32,
                );
            app.world_mut().clear_trackers();
            commit_adapter(&mut app);
            let changed = app.world().entity(root).get_ref::<TrackDrive>().unwrap();
            assert_ne!(changed.sides.map(|s| s.speed), [0.0; 2]);
            assert!(
                changed.is_changed(),
                "a changed accepted speed must trigger replication"
            );
        }
    }

    /// Delivered solver impulses are history, never a new belt load. The contact solve owns
    /// their same-step exchange; billing them again can reverse an airborne belt.
    #[test]
    fn solver_contact_history_does_not_charge_a_belt_again() {
        let step = DT; // Fixture transfer interval, s.
        let run = |impulse: f32| {
            let mu = 0.712; // Fixture contact friction.
            let (mut app, _) = adapter_app();
            let root = fixture_tank(&mut app, Vec3::Y * 100.0); // Fixture: no spring support.
            let mut drive = TrackDrive::default();
            drive.sides.iter_mut().for_each(|side| side.speed = 2.0);
            app.world_mut().entity_mut(root).insert((
                square_face(Side::Left),
                drive,
                ParsedTankCommand::try_from(crate::command::TankCommand {
                    throttle: 1.0,
                    ..default()
                })
                .unwrap(),
                DriveSignal {
                    throttle: 1.0,
                    steer: 0.0,
                },
            ));
            app.update();
            app.update();
            let moved = Vec3::Z * impulse - Vec3::Y * (impulse / mu);
            face_transfers(&mut app, root, &[(root, moved, mu)], step);
            // The second adapter step closes the first's ledger sample with the transfer read.
            run_adapter(&mut app, &[(root, Vec3::ZERO)]);
            run_adapter(&mut app, &[(root, Vec3::ZERO)]);
            assert!(
                app.world()
                    .get::<TrackContacts>(root)
                    .unwrap()
                    .0
                    .iter()
                    .all(Vec::is_empty)
            );
            let world = app.world();
            let push = world
                .get::<super::super::driver::DriverSense>(root)
                .unwrap()
                .closed_push()
                .expect("the second adapter step closes the first's sample");
            let reaction = world.get::<TrackGripEffect>(root).unwrap().belt_reaction;
            let speed = world.get::<TrackDrive>(root).unwrap().sides[0].speed;
            ((speed, reaction), push)
        };
        // Fixture: a large already-delivered solver exchange, N s.
        let impulse = 1_000_000.0;
        let ((free, _), (loaded, push)) = (run(0.0), run(impulse));
        assert_eq!(
            loaded, free,
            "a delivered impulse cannot be integrated into a belt again"
        );
        // The ledger reads the same transfer as history: its traction over the step, forward on
        // the hull (the face's reference side takes `-moved`).
        let traction = impulse / step;
        assert_eq!(push[1], 0.0);
        assert!(
            (push[0] - traction).abs() <= traction * 1e-6,
            "the Driver reads the delivered traction, {push:?}"
        );
    }

    /// A hull whose weight rests wholly on solver belt-face rows (a run face or a bump stop on
    /// loose pieces) reports the sum of both sides' grip limits as its capacity. A stopping
    /// forecast relies on it (`TrackGear::braking_deceleration`): a sum over sampled contacts
    /// alone reads zero here and plans a stop with no grip; one side alone, or the greater side,
    /// reads short.
    #[test]
    fn capacity_counts_the_grip_of_solver_belt_contacts() {
        let step = DT; // Fixture transfer interval, s.
        let mu = 0.712; // Fixture contact friction.
        let (mut app, _) = adapter_app();
        let root = fixture_tank(&mut app, Vec3::Y * 100.0); // Fixture: no spring support.
        app.world_mut()
            .entity_mut(root)
            .insert(square_face(Side::Left));
        let right = app
            .world_mut()
            .spawn((
                square_face(Side::Right),
                avian3d::prelude::Collider::cuboid(0.2, 0.2, 0.2), // Fixture: a collider to own the face.
                ChildOf(root),
            ))
            .id();
        app.update();
        app.update();
        let weight = app.world().resource::<TrackGear>().construction.weight_n();
        // Fixture: the weight's shares on the left and right faces.
        let press = |share: f32| Vec3::NEG_Y * share * weight * step;
        face_transfers(
            &mut app,
            root,
            &[(root, press(0.75), mu), (right, press(0.25), mu)],
            step,
        );
        run_adapter(&mut app, &[(root, Vec3::ZERO)]);
        let world = app.world();
        assert!(
            (world.get::<TrackContacts>(root).unwrap().0)
                .iter()
                .all(Vec::is_empty),
            "the fixture loads no sampled contact"
        );
        let capacity = world
            .get::<TrackGripEffect>(root)
            .unwrap()
            .traction_capacity_n;
        // Resolution: each impulse's product and quotient by the step round in f32.
        assert!(
            (capacity - mu * weight).abs() <= mu * weight * 1e-6,
            "{capacity} N of {} N",
            mu * weight
        );
    }

    /// Fixture bodies through one physics step of the shipped pass, with real data-derived running
    /// gear. The box hulls, mass and inertias are fixture data; no vehicle-specific geometry is a
    /// pass condition. A stacked pair stands clear of the field, so the lower hull's own belts bear
    /// on nothing, and the upper approaches the lower at `upper_closing` (m/s); a lone hull's
    /// belts press the field by 1 cm.
    fn support_fixture(
        reverse: bool,
        stacked: bool,
        sensor: bool,
        upper_closing: f32,
    ) -> (App, Vec<Entity>) {
        use avian3d::prelude::*;
        let (mut app, upper_y) = adapter_app();
        // Fixture: the lower hull's height (m).
        let base = if stacked { 100.0 } else { upper_y - 0.25 };
        let mut order = if stacked { vec![0, 1] } else { vec![0] };
        if reverse {
            order.reverse();
        }
        let mut roots = vec![Entity::PLACEHOLDER; order.len()];
        for index in order {
            let upper = stacked && index == 1;
            let root = fixture_tank(
                &mut app,
                Vec3::Y * (base + if upper { upper_y } else { 0.0 }),
            );
            if upper || (!stacked && sensor) {
                app.world_mut().entity_mut(root).insert(Sensor);
            }
            let closing = if upper { upper_closing } else { 0.0 };
            app.world_mut()
                .entity_mut(root)
                .insert(LinearVelocity(Vec3::NEG_Y * closing));
            roots[index] = root;
        }
        app.update();
        (app, roots)
    }

    /// The carried driving state, reaction telemetry and physics increments are compared by
    /// their bits; entity identities and contact telemetry's collider labels are excluded.
    fn support_bits(app: &App, roots: &[Entity]) -> Vec<u64> {
        use avian3d::prelude::{AngularVelocity, LinearVelocity};
        let mut bits = Vec::new();
        for &root in roots {
            let world = app.world();
            let increments = world
                .get::<avian3d::dynamics::integrator::VelocityIntegrationData>(root)
                .unwrap();
            for v in [
                world.get::<LinearVelocity>(root).unwrap().0,
                world.get::<AngularVelocity>(root).unwrap().0,
                increments.linear_increment,
                increments.angular_increment,
            ] {
                bits.extend(v.to_array().map(|x| u64::from(x.to_bits())));
            }
            for side in world.get::<TrackDrive>(root).unwrap().sides {
                bits.push(u64::from(side.speed.to_bits()));
                bits.push(side.phase.to_bits());
            }
            let carried = postcard::to_allocvec(&(
                world.get::<DriveSignal>(root).unwrap(),
                world.get::<TrackGrip>(root).unwrap(),
                world.get::<TrackGripElements>(root).unwrap(),
                world.get::<TankTransmission>(root).unwrap(),
            ))
            .unwrap();
            bits.extend(carried.into_iter().map(u64::from));
            let effect = world.get::<TrackGripEffect>(root).unwrap();
            for v in [effect.tangential_force, effect.tangential_torque] {
                bits.extend(v.to_array().map(|x| u64::from(x.to_bits())));
            }
            bits.extend(effect.belt_reaction.map(|x| u64::from(x.to_bits())));
            bits.push(u64::from(effect.field_digest));
        }
        bits
    }

    /// A tank is a solid support by its construction. The shipped pass must carry an upper belt on
    /// a lower hull and set the opposite force on that hull in the same step; excluding all Tank
    /// recipients or forgetting that force fails here.
    #[test]
    fn another_tank_carries_the_belt_and_receives_its_reaction() {
        use avian3d::prelude::LinearVelocity;
        let (app, roots) = support_fixture(false, true, false, 0.1);
        let lower_contacts = app.world().get::<TrackContacts>(roots[0]).unwrap();
        assert!(
            lower_contacts
                .0
                .iter()
                .flatten()
                .all(|c| c.collider != Some(roots[0])),
            "a hull reached by another tank must still exclude itself"
        );
        let contacts = app.world().get::<TrackContacts>(roots[1]).unwrap();
        let carried: f32 = contacts
            .0
            .iter()
            .flatten()
            .filter(|c| c.collider == Some(roots[0]))
            .map(|c| c.load)
            .sum();
        let reaction = app.world().get::<LinearVelocity>(roots[0]).unwrap().0.y;
        println!(
            "MEASURED upper belt load {carried:.3} N; lower hull reaction velocity {reaction:.6} m/s"
        );
        assert!(
            contacts
                .0
                .iter()
                .flatten()
                .any(|c| c.collider == Some(roots[0]) && c.load > 0.0),
            "the upper belt must bear on the lower hull"
        );
        assert!(
            app.world().get::<LinearVelocity>(roots[0]).unwrap().0.y < 0.0,
            "the lower hull must receive the belt's reaction"
        );
    }

    /// A hull is held by its own belt law, which responds to force, so a load resting on it
    /// reaches that law whole: the lower hull of a parked stack takes the exact opposite of every
    /// force the upper belt applied through it, though nothing closes. Stacked hulls rely on the
    /// lower carrying the upper's load; a loose piece's closing-speed clamp gives a resting
    /// lower hull nothing and fails here.
    #[test]
    fn a_load_resting_on_a_hull_reaches_it_whole() {
        use avian3d::prelude::LinearVelocity;
        let (app, roots) = support_fixture(false, true, false, 0.0);
        let applied: Vec3 = app
            .world()
            .get::<TrackContacts>(roots[1])
            .unwrap()
            .0
            .iter()
            .flatten()
            .filter(|c| c.collider == Some(roots[0]))
            .map(|c| c.normal * c.load + c.tangential_force())
            .sum();
        assert!(applied.y > 0.0, "the upper belt bears on the lower hull");
        let impulse = applied * app.world().resource::<Time>().delta_secs();
        // FIXTURE DATA: the lower hull's 30 t.
        let momentum = app.world().get::<LinearVelocity>(roots[0]).unwrap().0 * 30_000.0;
        println!("MEASURED resting reaction {impulse} N s; lower hull momentum {momentum} N s");
        assert!(
            (momentum + impulse).length() <= 1e-4 * impulse.length(),
            "the lower hull's momentum {momentum} must be the opposite of {impulse}"
        );
    }

    /// One reaction law for every recipient: a body under a belt takes its side by its mass and
    /// inertia at the patches and the belt's springs there, never by what it is. A parked upper
    /// hull resting on a driving tank, and on a body with the same collider, mass and inertia but
    /// no running gear, gives each the same momentum, the exact opposite of what the upper belt
    /// applied, over one physics step. Stacked hulls and heavy fallen construction rely on it; a
    /// rule keyed on the body's kind (a list of tanks) fails here. FIXTURE DATA: [`fixture_tank`]'s
    /// 30 t box hulls, clear of the field.
    #[test]
    fn identical_receivers_take_the_same_reaction_whatever_they_are() {
        use avian3d::prelude::*;
        let run = |driving: bool| {
            let (mut app, upper_y) = adapter_app();
            let base = Vec3::Y * 100.0; // Fixture: clear of the field.
            let lower = if driving {
                fixture_tank(&mut app, base)
            } else {
                app.world_mut()
                    .spawn((
                        Position(base),
                        Rotation::default(),
                        RigidBody::Dynamic,
                        Collider::cuboid(12.0, 0.5, 12.0),
                        Mass(30_000.0),
                        AngularInertia::new(Vec3::splat(30_000.0)),
                        NoAutoMass,
                        NoAutoAngularInertia,
                        NoAutoCenterOfMass,
                        CenterOfMass(Vec3::ZERO),
                    ))
                    .id()
            };
            let upper = fixture_tank(&mut app, base + Vec3::Y * upper_y);
            app.world_mut().entity_mut(upper).insert(Sensor);
            app.update();
            let dt = app.world().resource::<Time>().delta_secs();
            let on_lower: Vec<_> = app
                .world()
                .get::<TrackContacts>(upper)
                .unwrap()
                .0
                .iter()
                .flatten()
                .filter(|c| c.collider == Some(lower))
                .map(|c| (c.normal * c.load + c.tangential_force(), c.point, c.normal))
                .collect();
            let impulse = on_lower.iter().map(|c| c.0).sum::<Vec3>() * dt;
            assert!(impulse.y > 0.0, "the upper belt bears on the lower body");
            let momentum = app.world().get::<LinearVelocity>(lower).unwrap().0 * 30_000.0;
            println!("MEASURED driving {driving}: reaction {impulse} N s, momentum {momentum} N s");
            (impulse, momentum)
        };
        let (tank_impulse, tank_momentum) = run(true);
        let (body_impulse, body_momentum) = run(false);
        assert!(
            (tank_impulse - body_impulse).length() <= 1e-6 * tank_impulse.length(),
            "the identical lower surfaces carry the same belt: {tank_impulse} and {body_impulse}"
        );
        for (impulse, momentum) in [(tank_impulse, tank_momentum), (body_impulse, body_momentum)] {
            assert!(
                (momentum + impulse).length() <= 1e-4 * impulse.length(),
                "the lower body's momentum {momentum} must be the opposite of {impulse}"
            );
        }
    }

    /// Every tank's pass reads one snapshot of the step: exchanging entity order cannot change any
    /// body's driving or reaction bits. Each hull relies on the reactions other tanks set on it.
    #[test]
    fn exchanging_tank_entity_order_preserves_every_driving_and_reaction_bit() {
        let (first, a) = support_fixture(false, true, false, 0.1);
        let (second, b) = support_fixture(true, true, false, 0.1);
        assert_eq!(support_bits(&first, &a), support_bits(&second, &b));
    }

    /// On open ground, a lone hull is never its own support. A sensor reference removes the
    /// hull from spatial admission entirely; making it solid must retain every driving bit.
    #[test]
    fn a_lone_tank_on_open_ground_retains_every_field_only_bit() {
        let (reference, a) = support_fixture(false, false, true, 0.0);
        let (solid, b) = support_fixture(false, false, false, 0.0);
        assert_eq!(support_bits(&reference, &a), support_bits(&solid, &b));
    }

    /// The game's damage model: the selector preserves authored control authority, the
    /// requirement's task rate and each source's own condition; a reduced engine supplies whole
    /// and a knocked-out one leaves no task. Fixture: ten-point pools, native and foreign
    /// operators, normalized input axes.
    #[test]
    fn drive_reads_staffing_task_rate_and_each_sources_condition() {
        use crate::ballistics::ComponentHealth;
        use crate::command::TankCommand;
        use crate::damage::{CrewStation, Crewman, Dead, FunctionRole, Group, VolumeOf};
        use bevy::ecs::system::RunSystemOnce;
        let foreign = crate::damage::competence(CrewStation::Loader, CrewStation::Driver);
        let axes = DriveIntent::Axes(DriveAxes {
            throttle: 0.8,
            steer: -0.4,
        });
        for (home, out, engine, gearbox, intent, competence) in [
            (CrewStation::Driver, false, 1.0, 1.0, axes, 1.0),
            (CrewStation::Loader, false, 1.0, 1.0, axes, foreign),
            (CrewStation::Driver, false, 0.5, 1.0, axes, 1.0),
            (CrewStation::Driver, false, 1.0, 0.5, axes, 1.0),
            (CrewStation::Driver, false, 0.0, 1.0, axes, 1.0),
            (CrewStation::Driver, true, 1.0, 1.0, axes, 0.0),
        ] {
            let mut world = World::new();
            let tank = world
                .spawn(driver_staffed(std::collections::HashMap::from([(
                    Capability::Drive,
                    vec![
                        Group::Single(Part::Driver),
                        Group::Single(Part::Engine),
                        Group::Single(Part::Transmission),
                    ],
                )])))
                .id();
            let driver = world
                .spawn((CrewStation::Driver, Crewman { home }, VolumeOf(tank)))
                .id();
            if out {
                world.entity_mut(driver).insert(Dead);
            }
            for (role, supply, share) in [
                (
                    FunctionRole::Engine,
                    crate::damage::ModuleSupply::Whole,
                    engine,
                ),
                (
                    FunctionRole::Transmission,
                    crate::damage::ModuleSupply::Held,
                    gearbox,
                ),
            ] {
                let mut health = ComponentHealth::full(10);
                health.set_held((health.capacity() as f32 * share) as u32);
                world.spawn((role, supply, health, VolumeOf(tank)));
            }
            let engine_in_action = engine > 0.0;
            let supply = DriveSupply {
                control_authority: !out,
                task_rate: if engine_in_action {
                    competence.min(gearbox)
                } else {
                    0.0
                },
                engine_in_action,
                transmission_condition: gearbox,
            };
            let command = ParsedTankCommand::try_from(TankCommand {
                throttle: 0.8,
                steer: -0.4,
                ..default()
            })
            .unwrap();
            world
                .run_system_once(
                    move |tanks: Query<(&TankVolumes, &TankCapabilities)>,
                          facets: Query<VolumeFacets>| {
                        let (volumes, caps) = tanks.get(tank).unwrap();
                        assert_eq!(
                            drive_target(&command, Some(volumes), Some(caps), &facets),
                            DriveTarget { intent, supply }
                        );
                        assert_eq!(
                            drive_target(
                                &ParsedTankCommand::hold(),
                                Some(volumes),
                                Some(caps),
                                &facets
                            ),
                            DriveTarget {
                                intent: DriveIntent::Brake,
                                supply
                            },
                            "a phase hold changes intent, never the available supply"
                        );
                    },
                )
                .unwrap();
        }
    }

    /// The game's damage model: an unavailable upstream station cannot restore an emptied
    /// engine or change the transmission's own held share. The idle and clutch consumers rely on it.
    #[test]
    fn unavailable_upstream_retains_each_modules_own_condition() {
        use crate::damage::{GradedGroup, Group, Part};
        // Fixture: an unavailable complete path with a reduced downstream module.
        let caps = driver_staffed(
            [(
                Capability::Drive,
                vec![Group::Graded(GradedGroup::Backup(vec![(
                    0.6,
                    vec![Part::Driver, Part::Engine, Part::Transmission],
                )]))],
            )]
            .into(),
        );
        let supply = supply_from_parts(&caps, &[(Part::Transmission, 0.25)].into(), &[].into());
        assert_eq!(
            supply,
            DriveSupply {
                control_authority: false,
                task_rate: 0.0,
                engine_in_action: false,
                transmission_condition: 0.25,
            }
        );
    }

    /// The game's damage model: the task rate used by Drive cannot be reconstructed from
    /// source conditions. Fixture: simultaneous reductions in one complete Backup path.
    #[test]
    fn drive_readout_matches_complete_path_rate() {
        use crate::damage::{CrewStation, GradedGroup, Group, Part};
        let req = vec![Group::Graded(GradedGroup::Backup(vec![(
            1.0,
            vec![Part::Driver, Part::Engine, Part::Transmission],
        )]))];
        let quality = [
            (Part::Driver, 0.6),
            (Part::Engine, 1.0),
            (Part::Transmission, 0.5),
        ]
        .into();
        let expected = crate::damage::evaluate(&req, &quality);
        let caps = driver_staffed([(Capability::Drive, req)].into());
        let supply = supply_from_parts(&caps, &quality, &[CrewStation::Driver].into());
        assert_eq!(supply.task_rate, expected);
        assert_eq!(supply.task_rate, 0.3);
        assert!(supply.control_authority);
    }

    /// The game's damage model: simultaneous reductions across required groups take one
    /// bottleneck; complete cooperative and alternative paths pay their coefficients once.
    /// Drive and the rendered HUD must read that same task rate, independently of source condition.
    #[test]
    fn required_groups_coefficients_and_readout_share_one_rate() {
        use crate::damage::{CrewStation, GradedGroup, Group, Part};
        // Fixture: a reduced operator and a reduced transmission, plus an alternative operator.
        let quality = [
            (Part::Driver, 0.6),
            (Part::Commander, 1.0),
            (Part::Engine, 1.0),
            (Part::Transmission, 0.5),
        ]
        .into();
        let members = vec![
            (0.4, vec![Part::Driver, Part::Engine]),
            (0.4, vec![Part::Commander, Part::Transmission]),
        ];
        for (req, expected) in [
            (
                vec![
                    Group::Single(Part::Driver),
                    Group::Single(Part::Engine),
                    Group::Single(Part::Transmission),
                ],
                0.5,
            ),
            (
                vec![
                    Group::Graded(GradedGroup::Pool(members.clone())),
                    Group::Single(Part::Engine),
                ],
                0.44,
            ),
            (
                vec![
                    Group::Graded(GradedGroup::Backup(members)),
                    Group::Single(Part::Engine),
                ],
                0.24,
            ),
        ] {
            let caps = driver_staffed([(Capability::Drive, req)].into());
            let supply = supply_from_parts(&caps, &quality, &[CrewStation::Driver].into());
            assert!((supply.task_rate - expected).abs() < 1e-6);
            assert!(supply.engine_in_action);
            assert_eq!(supply.transmission_condition, 0.5);
            assert!(supply.control_authority);
        }
    }

    /// The game's damage model: production alternatives cannot grant control authority.
    /// Fixture: an available alternative task path with its declared control station unavailable.
    #[test]
    fn an_available_task_path_cannot_grant_unstaffed_controls() {
        use crate::damage::{CrewStation, GradedGroup, Group, Part};
        let caps = driver_staffed(
            [(
                Capability::Drive,
                vec![Group::Graded(GradedGroup::Backup(vec![
                    (1.0, vec![Part::Driver, Part::Engine]),
                    (0.6, vec![Part::Commander, Part::Transmission]),
                ]))],
            )]
            .into(),
        );
        use crate::ballistics::ComponentHealth;
        use crate::damage::{Crewman, Dead, FunctionRole, VolumeOf};
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        let tank = world.spawn(caps).id();
        world.spawn((
            CrewStation::Driver,
            Crewman {
                home: CrewStation::Driver,
            },
            Dead,
            VolumeOf(tank),
        ));
        world.spawn((
            CrewStation::Commander,
            Crewman {
                home: CrewStation::Commander,
            },
            VolumeOf(tank),
        ));
        for (function, supply, held) in [
            (FunctionRole::Engine, crate::damage::ModuleSupply::Whole, 5),
            (
                FunctionRole::Transmission,
                crate::damage::ModuleSupply::Held,
                10,
            ),
        ] {
            let mut health = ComponentHealth::full(10);
            health.set_held(held * crate::ballistics::POOL_UNITS_PER_HP);
            world.spawn((function, supply, health, VolumeOf(tank)));
        }
        let command = ParsedTankCommand::try_from(crate::command::TankCommand {
            throttle: 1.0,
            ..default()
        })
        .unwrap();
        world
            .run_system_once(
                move |tanks: Query<(&TankVolumes, &TankCapabilities)>,
                      facets: Query<VolumeFacets>| {
                    let (volumes, caps) = tanks.get(tank).unwrap();
                    let target = drive_target(&command, Some(volumes), Some(caps), &facets);
                    assert_eq!(
                        target.intent,
                        DriveIntent::Axes(DriveAxes {
                            throttle: command.throttle,
                            steer: command.steer
                        })
                    );
                    assert_eq!(target.supply.served_task_rate(), 0.0);
                    assert_eq!(target.supply.task_rate, 0.6);
                    assert!(!target.supply.control_authority);
                    assert!(target.supply.engine_in_action);
                },
            )
            .unwrap();
    }

    /// Infinite angular inertia, for a test that integrates the hull's speed alone: the held pose
    /// keeps the hull at its attitude, so the pass predicts no turn the test never makes.
    const HELD_ATTITUDE: avian3d::prelude::ComputedAngularInertia =
        avian3d::prelude::ComputedAngularInertia::INFINITY;

    /// The game's damage model: a fixture hull driven through the production adapter, with
    /// its longitudinal speed integrated from the adapter's own traction at the vehicle mass the
    /// grip law carries (DERIVED: twice its side weight over g). The adapter lands each belt
    /// against its own prediction of the body's motion, so the body is that hull: it carries
    /// that mass, stands at the rig's rest height where the belts carry its weight, and feels
    /// the grade through the world's gravity. Drive requires `[Driver, Engine, Transmission]`;
    /// the 336 HP pools and the along-track `grade` force are fixture data, never an asset pass
    /// condition.
    struct DrivenHull {
        app: App,
        root: Entity,
        driver: Entity,
        engine: Entity,
        mass: f32,
        speed: f32,
        distance: f32,
    }

    impl DrivenHull {
        const POOL: u32 = 336;

        fn new() -> Self {
            Self::on(Quat::IDENTITY, |_| {})
        }

        /// [`Self::new`] at `attitude`, on the field and running gear `setup` leaves in the
        /// adapter ([`respec`]).
        fn on(attitude: Quat, setup: impl FnOnce(&mut App)) -> Self {
            use crate::ballistics::ComponentHealth;
            use crate::damage::{CrewStation, Crewman, FunctionRole, Group, Part, VolumeOf};
            use avian3d::prelude::{Gravity, Mass, Rotation, Sensor};
            let (mut app, _) = adapter_app();
            setup(&mut app);
            let grip = app
                .world()
                .resource::<TrackGear>()
                .params
                .grip
                .expect("the shipped running gear carries a grip law");
            let mass = 2.0 * grip.side_weight / super::super::derive::G;
            let rest = app
                .world()
                .resource::<super::super::rig_geom::RigGeom>()
                .hull_rest_y;
            let root = fixture_tank(&mut app, Vec3::Y * (rest + CLEAR));
            app.world_mut()
                .entity_mut(root)
                .insert((Sensor, Mass(mass)));
            // Let Avian publish body state, clear of the field, then stand the hull.
            app.update();
            app.update();
            place(&mut app, root, attitude * Vec3::Y * rest);
            app.world_mut().entity_mut(root).insert((
                Rotation(attitude),
                Transform::from_translation(attitude * Vec3::Y * rest).with_rotation(attitude),
            ));
            // Only the adapter runs from here, so the weight never moves the held body.
            app.insert_resource(Gravity(Vec3::NEG_Y * super::super::derive::G));
            run_adapter(&mut app, &[(root, Vec3::ZERO)]);
            app.world_mut().entity_mut(root).insert(driver_staffed(
                [(
                    Capability::Drive,
                    vec![
                        Group::Single(Part::Driver),
                        Group::Single(Part::Engine),
                        Group::Single(Part::Transmission),
                    ],
                )]
                .into(),
            ));
            let driver = app
                .world_mut()
                .spawn((
                    CrewStation::Driver,
                    Crewman {
                        home: CrewStation::Driver,
                    },
                    VolumeOf(root),
                ))
                .id();
            let engine = app
                .world_mut()
                .spawn((
                    FunctionRole::Engine,
                    crate::damage::ModuleSupply::Whole,
                    ComponentHealth::full(Self::POOL),
                    VolumeOf(root),
                ))
                .id();
            app.world_mut().spawn((
                FunctionRole::Transmission,
                crate::damage::ModuleSupply::Held,
                ComponentHealth::full(Self::POOL),
                VolumeOf(root),
            ));
            Self {
                app,
                root,
                driver,
                engine,
                mass,
                speed: 0.0,
                distance: 0.0,
            }
        }

        fn engine_held(&mut self, hp: u32) {
            use crate::ballistics::{ComponentHealth, POOL_UNITS_PER_HP};
            self.app
                .world_mut()
                .entity_mut(self.engine)
                .insert(ComponentHealth::holding(Self::POOL, hp * POOL_UNITS_PER_HP));
        }

        fn rpm(&self) -> f32 {
            self.app
                .world()
                .get::<TankTransmission>(self.root)
                .unwrap()
                .0
                .omega_e
                / super::super::transmission::RPM_TO_RAD
        }

        /// One adapter tick under `throttle`, plus a forward along-track `grade` force (N), the
        /// weight's along-track share.
        fn tick(&mut self, throttle: f32, grade: f32) {
            use crate::command::TankCommand;
            self.app
                .world_mut()
                .resource_mut::<avian3d::prelude::Gravity>()
                .0
                .z = -grade / self.mass;
            self.app.world_mut().entity_mut(self.root).insert(
                ParsedTankCommand::try_from(TankCommand {
                    throttle,
                    ..default()
                })
                .unwrap(),
            );
            run_adapter(&mut self.app, &[(self.root, Vec3::NEG_Z * self.speed)]);
            let traction = self
                .app
                .world()
                .get::<TrackGripEffect>(self.root)
                .unwrap()
                .tangential_force
                .z;
            self.speed += (-traction + grade) / self.mass * DT;
            self.distance += self.speed * DT;
        }

        fn drive_to(&mut self, speed: f32) {
            for _ in 0..crate::sim_tick::seconds(60) {
                if self.speed >= speed {
                    return;
                }
                self.tick(1.0, 0.0);
            }
            panic!("the fixture never reached {speed} m/s: {}", self.speed);
        }
    }

    /// The game's damage model: with the Driver station's crew member out of action and no
    /// backfill, no command exists, so a held S neither brakes nor swaps the ladder. The tank
    /// coasts exactly as it does with the controls released. Keeping intent alive (full service
    /// brakes on a held S) fails the bit comparison.
    #[test]
    fn a_driver_out_of_action_leaves_no_command_to_brake_with() {
        let mut runs = [-1.0, 0.0].map(|throttle| {
            let mut hull = DrivenHull::new();
            hull.drive_to(5.0);
            hull.app
                .world_mut()
                .entity_mut(hull.driver)
                .insert(crate::damage::Dead);
            hull.distance = 0.0;
            let start = hull.speed;
            let mut stopped = None;
            for tick in 0..crate::sim_tick::seconds(20) {
                hull.tick(throttle, 0.0);
                if stopped.is_none() && hull.speed <= 0.01 {
                    stopped = Some((tick, hull.distance));
                }
            }
            (hull, start, stopped)
        });
        let [(held, start, stopped), (released, ..)] = &mut runs;
        println!(
            "MEASURED driver out at {start} m/s, S held: stopped {stopped:?} (tick, m); after 20 s \
             speed {} m/s, distance {} m",
            held.speed, held.distance
        );
        assert_eq!(
            (held.speed.to_bits(), held.distance.to_bits()),
            (released.speed.to_bits(), released.distance.to_bits())
        );
        let mut served = DrivenHull::new();
        served.drive_to(5.0);
        served.distance = 0.0;
        for _ in 0..crate::sim_tick::seconds(20) {
            served.tick(-1.0, 0.0);
            if served.speed <= 0.01 {
                break;
            }
        }
        assert!(
            held.distance > served.distance,
            "an unmanned coast must travel farther than a serving driver's full brake: {} vs {}",
            held.distance,
            served.distance
        );
        assert!(
            !held
                .app
                .world()
                .get::<TankTransmission>(held.root)
                .unwrap()
                .0
                .reverse,
            "no ladder swap without a driver"
        );
    }

    /// The game's damage model: an engine delivers whole power while its HP pool holds anything
    /// (provisional, playtest fork F20), so a reduced engine drives bit for bit as a whole one,
    /// pulling away under full pedal and engine braking down a released descent. Scaling
    /// combustion or drag with the pool fails. Fixture: one HP held of the 336 HP pool, and a
    /// 10 degree along-track gravity share.
    #[test]
    fn a_reduced_engine_drives_exactly_as_a_whole_one() {
        let runs = [DrivenHull::POOL, 1].map(|held| {
            let mut hull = DrivenHull::new();
            hull.engine_held(held);
            let mut trace = Vec::new();
            for _ in 0..crate::sim_tick::seconds(5) {
                hull.tick(1.0, 0.0);
                trace.push((hull.speed.to_bits(), hull.rpm().to_bits()));
            }
            let grade = hull.mass * super::super::derive::G * 10.0_f32.to_radians().sin();
            for _ in 0..crate::sim_tick::seconds(10) {
                hull.tick(0.0, grade);
                trace.push((hull.speed.to_bits(), hull.rpm().to_bits()));
            }
            trace
        });
        assert!(runs[0] == runs[1], "a reduced engine drives differently");
    }

    /// The game's damage model: an emptied engine supplies no fuel or catch, and its free
    /// torque dissipates crank motion. The authority relies on source condition surviving the
    /// adapter. Pedal intent also changes clutch bounds, so coast distances are observations.
    #[test]
    #[cfg(feature = "bitprobe")]
    fn an_emptied_engine_has_no_combustion_or_motoring_relief_under_either_pedal() {
        let runs = [1.0, 0.0].map(|pedal| {
            let mut hull = DrivenHull::new();
            hull.drive_to(5.0); // Fixture rolling initial condition.
            hull.engine_held(0);
            hull.distance = 0.0;
            for _ in 0..crate::sim_tick::seconds(3) {
                hull.tick(pedal, 0.0);
                let probe = hull
                    .app
                    .world()
                    .get::<TrackGripEffect>(hull.root)
                    .unwrap()
                    .transmission_probe;
                assert_eq!(
                    [probe.tau_induced, probe.tau_idle],
                    [0.0; 2],
                    "an emptied source supplies neither pedal fuel nor idle catch"
                );
                assert!(
                    probe.tau_free * probe.omega_pre <= 0.0,
                    "motoring torque opposes the current crank motion"
                );
                assert!(
                    probe.tau_drag * probe.omega_pre >= 0.0,
                    "construction drag retains its dissipative sign under either pedal"
                );
            }
            (hull.distance, hull.speed)
        });
        println!("MEASURED empty-engine free coast over 3 s: held/released {runs:?}");
    }

    /// The game's damage model: an engine whose HP pool empties while driving stops producing
    /// combustion torque, but its crank keeps turning under stored inertia and the clutch. A
    /// construction drag remains under a held pedal, so the public speed follows the coasting
    /// belt rather than holding its last pitch; clutch re-anchors need not be monotonic. On recovery
    /// the clutch engages against that tracked crank and the tank pulls away again.
    #[test]
    fn an_emptied_engine_runs_down_with_the_belt_and_recovers_from_there() {
        let mut hull = DrivenHull::new();
        let engine = &hull.app.world().resource::<TrackGear>().trans.engine;
        // Fixture: reach the upper operating band on the sheet's own rpm scale.
        let target_rpm = engine.idle_rpm + 0.95 * (engine.governed_rpm - engine.idle_rpm);
        for _ in 0..crate::sim_tick::seconds(60) {
            hull.tick(1.0, 0.0);
            if hull.rpm() >= target_rpm {
                break;
            }
        }
        let at = hull.rpm();
        assert!(at >= target_rpm, "the fixture reached only {at} rpm");
        hull.engine_held(0);
        let mut trace = Vec::new();
        for tick in 0..crate::sim_tick::seconds(1) {
            hull.tick(1.0, 0.0);
            if tick % 16 == 15 {
                trace.push(hull.rpm());
            }
        }
        println!(
            "MEASURED engine emptied at {at} rpm, W held: rpm every 0.25 s {trace:?}; speed {} m/s",
            hull.speed
        );
        assert!(
            trace.iter().any(|rpm| rpm.to_bits() != at.to_bits()) && hull.rpm() < at,
            "the crank follows the coasting belt, never freezes: {at} then {trace:?}"
        );
        let (run_down, slowest) = (hull.rpm(), hull.speed);
        hull.engine_held(DrivenHull::POOL);
        let tp = &hull.app.world().resource::<TrackGear>().trans;
        let drag_base = transmission::motoring_drag_base_share();
        let mid_rpm = (tp.engine.idle_rpm + tp.engine.governed_rpm) * 0.5;
        let drag = tp.peak_torque_nm
            * tp.drag_fraction
            * (drag_base + (1.0 - drag_base) * run_down.abs() / mid_rpm);
        // DERIVED: gross fuel/idle torque <= curve peak + drag, loss <= drag and clutch
        // torque <= capacity. With no steering work, J*|delta omega| <= sum(|torque|)*dt.
        let max_rpm_step = (tp.peak_torque_nm + 2.0 * drag + tp.clutch_capacity)
            * hull.app.world().resource::<Time>().delta_secs()
            / tp.engine_inertia
            / transmission::RPM_TO_RAD;
        hull.tick(1.0, 0.0);
        let first = hull.rpm();
        for _ in 0..crate::sim_tick::seconds(1) {
            hull.tick(1.0, 0.0);
        }
        println!(
            "MEASURED recovery: {run_down} rpm, first tick {first} rpm, after 1 s {} rpm and {} m/s",
            hull.rpm(),
            hull.speed
        );
        println!("DERIVED recovery angular-impulse bound {max_rpm_step} rpm per tick");
        assert!(
            (first - run_down).abs() <= max_rpm_step,
            "recovery exceeds available angular impulse: {run_down} -> {first}, bound {max_rpm_step} rpm"
        );
        assert!(hull.speed > slowest, "a recovered engine pulls away again");
    }

    /// The game's damage model: with no one at the Driver station, a free hull coasting up a
    /// grade turns and rolls back, and nobody can set the park lever at its turning point.
    #[test]
    fn an_unmanned_hull_rolls_back_off_a_grade_without_the_park_lever() {
        let mut grade = DrivenHull::new();
        grade.drive_to(5.0);
        grade
            .app
            .world_mut()
            .entity_mut(grade.driver)
            .insert(crate::damage::Dead);
        let uphill = -grade.mass * 9.81 * 10.0_f32.to_radians().sin(); // Fixture 10 degree grade.
        let mut turned = false;
        for _ in 0..crate::sim_tick::seconds(20) {
            grade.tick(0.0, uphill);
            turned |= grade.speed < -0.1;
        }
        let parked = grade
            .app
            .world()
            .get::<TankTransmission>(grade.root)
            .unwrap()
            .0
            .park;
        println!(
            "MEASURED unmanned 10 degree uphill: rolls back {turned}, park {parked}, final {} m/s",
            grade.speed
        );
        assert!(!parked, "nobody at the station can set the park lever");
        assert!(turned, "the free hull must roll back after coasting uphill");
    }

    /// The game's damage model: zero combustion and zero stored crank energy cannot power
    /// a pivot. Integrate the adapter's traction torque into a free hull's yaw velocity.
    #[test]
    fn stopped_engine_cannot_pivot_a_free_hull() {
        use avian3d::prelude::*;
        let mut hull = DrivenHull::new();
        hull.engine_held(0);
        hull.app
            .world_mut()
            .get_mut::<TankTransmission>(hull.root)
            .unwrap()
            .0
            .omega_e = 0.0;
        let mut yaw = 0.0;
        let mut angle = 0.0;
        let mut position = hull.app.world().get::<Position>(hull.root).unwrap().0;
        let mut velocity = Vec3::ZERO;
        for _ in 0..crate::sim_tick::seconds(1) {
            hull.app.world_mut().entity_mut(hull.root).insert((
                ParsedTankCommand::try_from(crate::command::TankCommand {
                    steer: 1.0,
                    ..default()
                })
                .unwrap(),
                Position(position),
                Rotation(Quat::from_rotation_y(angle)),
                LinearVelocity(velocity),
                AngularVelocity(Vec3::Y * yaw),
                avian3d::dynamics::integrator::VelocityIntegrationData::default(),
            ));
            hull.app.world_mut().run_schedule(DriveTest);
            finish_adapter(&mut hull.app);
            let effect = hull.app.world().get::<TrackGripEffect>(hull.root).unwrap();
            // Fixture yaw inertia is the 30,000 kg m² authored by fixture_tank. Translation
            // uses the same data-derived mass as the free longitudinal hull fixture.
            yaw += effect.tangential_torque.y / 30_000.0 * DT;
            velocity += effect.tangential_force / hull.mass * DT;
            angle += yaw * DT;
            position += velocity * DT;
        }
        println!("MEASURED empty stopped engine full steer after 1 s: {yaw} rad/s");
        assert_eq!(yaw, 0.0, "a stopped crank has no energy to give the belts");
    }

    /// The game's damage model: Backup means one complete crew-and-parts path. The adapter
    /// cannot borrow the engine from an unavailable Driver path and the crew from another.
    #[test]
    fn backup_paths_are_evaluated_together() {
        assert_paths_are_evaluated_together(crate::damage::GradedGroup::Backup);
    }

    /// The game's damage model: a free hull cannot move on spliced Pool contributors.
    #[test]
    fn pool_paths_are_evaluated_together() {
        assert_paths_are_evaluated_together(crate::damage::GradedGroup::Pool);
    }

    fn assert_paths_are_evaluated_together(
        group: fn(Vec<crate::damage::Member>) -> crate::damage::GradedGroup,
    ) {
        use crate::damage::{CrewStation, Crewman, Dead, FunctionRole, Group, Part, VolumeOf};
        use bevy::ecs::system::RunSystemOnce;
        let mut hull = DrivenHull::new();
        hull.app.world_mut().entity_mut(hull.driver).insert(Dead);
        hull.app
            .world_mut()
            .entity_mut(hull.root)
            .insert(driver_staffed(
                [(
                    Capability::Drive,
                    vec![Group::Graded(group(vec![
                        (1.0, vec![Part::Driver, Part::Engine]),
                        (1.0, vec![Part::Commander, Part::Transmission]),
                    ]))],
                )]
                .into(),
            ));
        hull.app.world_mut().spawn((
            CrewStation::Commander,
            Crewman {
                home: CrewStation::Commander,
            },
            VolumeOf(hull.root),
        ));
        let root = hull.root;
        hull.app
            .world_mut()
            .run_system_once(
                move |mut modules: Query<(
                    &FunctionRole,
                    &mut crate::ballistics::ComponentHealth,
                )>| {
                    for (role, mut hp) in &mut modules {
                        if *role == FunctionRole::Transmission {
                            hp.set_held(0);
                        }
                    }
                },
            )
            .unwrap();
        hull.app
            .world_mut()
            .run_system_once(
                move |tanks: Query<(&TankVolumes, &TankCapabilities)>,
                      facets: Query<VolumeFacets>| {
                    let (volumes, caps) = tanks.get(root).unwrap();
                    let supply = drive_supply(Some(volumes), Some(caps), &facets);
                    assert_eq!(supply.task_rate, 0.0, "no complete Backup path: {supply:?}");
                },
            )
            .unwrap();
        for _ in 0..crate::sim_tick::seconds(1) {
            hull.tick(1.0, 0.0);
        }
        assert_eq!(hull.speed, 0.0);
        // An engine out of action cannot remove an available occupant's brake intent.
        hull.app
            .world_mut()
            .entity_mut(hull.driver)
            .remove::<Dead>();
        hull.engine_held(0);
        hull.app.world_mut().entity_mut(root).insert(driver_staffed(
            [(
                Capability::Drive,
                vec![Group::Graded(group(vec![(
                    1.0,
                    vec![Part::Driver, Part::Engine],
                )]))],
            )]
            .into(),
        ));
        hull.app
            .world_mut()
            .run_system_once(
                move |tanks: Query<(&TankVolumes, &TankCapabilities)>,
                      facets: Query<VolumeFacets>| {
                    let (volumes, caps) = tanks.get(root).unwrap();
                    let supply = drive_supply(Some(volumes), Some(caps), &facets);
                    assert!(supply.control_authority);
                    assert!(!supply.engine_in_action);
                    assert_eq!(supply.task_rate, 0.0);
                },
            )
            .unwrap();
    }

    /// The game's damage model: repair is work, not a remote service-brake control. With
    /// nobody at the Driver station, toggling the repair timer must leave a free hull's coast
    /// bit-identical; a phase hold remains an operator-imposed brake.
    #[test]
    fn unmanned_repair_does_not_brake() {
        let speeds = [false, true].map(|repairing| {
            let mut hull = DrivenHull::new();
            hull.drive_to(5.0);
            hull.engine_held(168); // Fixture reduced pool, admissible repair work.
            hull.app
                .world_mut()
                .entity_mut(hull.driver)
                .insert(crate::damage::Dead);
            hull.app.world_mut().entity_mut(hull.engine).insert(
                crate::damage::repair::ModuleRepair {
                    elapsed: repairing.then_some(0.0),
                },
            );
            for _ in 0..crate::sim_tick::seconds(1) {
                hull.tick(0.0, 0.0);
            }
            hull.speed
        });
        assert_eq!(
            speeds[0].to_bits(),
            speeds[1].to_bits(),
            "repair changed the unmanned coast: {speeds:?}"
        );
    }

    /// The game's damage model: repair brakes mask the player's notch while work is active;
    /// completing repair resumes propulsion from that same request, without another key edge.
    #[test]
    fn repair_brakes_release_onto_the_retained_notch() {
        let mut hull = DrivenHull::new();
        hull.drive_to(5.0);
        hull.engine_held(168); // Fixture: a reduced, repairable module HP pool.
        hull.app
            .world_mut()
            .entity_mut(hull.engine)
            .insert(crate::damage::repair::ModuleRepair { elapsed: Some(0.0) });
        for _ in 0..crate::sim_tick::seconds(5) {
            hull.tick(0.5, 0.0);
        }
        let signal = hull.app.world().get::<DriveSignal>(hull.root).unwrap();
        assert_eq!(
            signal.throttle, 0.0,
            "repair must mask the retained request"
        );
        assert!(hull.speed.abs() < super::transmission::park_engage_speed());
        hull.app
            .world_mut()
            .get_mut::<crate::damage::repair::ModuleRepair>(hull.engine)
            .unwrap()
            .elapsed = None;
        hull.engine_held(DrivenHull::POOL);
        for _ in 0..crate::sim_tick::seconds(5) {
            hull.tick(0.5, 0.0);
        }
        assert!(
            hull.app
                .world()
                .get::<DriveSignal>(hull.root)
                .unwrap()
                .throttle
                > 0.0
        );
        assert!(
            hull.speed > super::transmission::park_engage_speed(),
            "ending repair must resume the player's notch"
        );
    }

    /// The game's damage model: staffing masks a retained player request; restoring the station
    /// resumes propulsion without another input edge. Clearing that request or retaining control
    /// authority while the Driver is out of action breaks this adapter contract.
    #[test]
    fn staffing_resumes_the_retained_notch() {
        let mut hull = DrivenHull::new();
        hull.app
            .world_mut()
            .entity_mut(hull.driver)
            .insert(crate::damage::Dead);
        let notch = super::super::drive::drive_feel().notch_step();
        for _ in 0..crate::sim_tick::seconds(1) {
            hull.tick(notch, 0.0);
        }
        assert_eq!(
            hull.app
                .world()
                .get::<DriveSignal>(hull.root)
                .unwrap()
                .throttle,
            0.0
        );
        hull.app
            .world_mut()
            .entity_mut(hull.driver)
            .remove::<crate::damage::Dead>();
        for _ in 0..crate::sim_tick::seconds(5) {
            hull.tick(notch, 0.0);
        }
        assert_eq!(
            hull.app
                .world()
                .get::<DriveSignal>(hull.root)
                .unwrap()
                .throttle,
            notch
        );
        assert!(hull.speed > super::transmission::park_engage_speed());
    }

    /// The controller's deceleration estimate must scale with the whole vehicle rather than
    /// retaining a force or mass from its fixture. A brake-only or mass-only scale mutant fails.
    #[test]
    fn braking_capability_is_invariant_under_uniform_vehicle_scaling() {
        let mut app = App::new();
        app.add_plugins((crate::bake::plugin, sim_plugin));
        app.world_mut().run_schedule(Startup);
        app.world_mut().run_schedule(PreUpdate);
        let mut gear = app.world_mut().resource_mut::<TrackGear>();
        let before = gear.braking_deceleration(0.1, -1.0, gear.construction.weight_n(), 0.0);
        let scale = 3.0; // Fixture scale, dimensionless.
        gear.construction.belt_inertia *= scale;
        gear.params.grip.as_mut().unwrap().side_weight *= scale;
        gear.construction = transmission::DriveConstruction::new(
            gear.params.grip.unwrap(),
            gear.construction.belt_inertia,
        );
        gear.trans.brake_capacity_n *= scale;
        assert!(
            (gear.braking_deceleration(0.1, -1.0, gear.construction.weight_n(), 0.0) - before)
                .abs()
                < 1e-5
        );
        assert!(
            gear.braking_deceleration(0.1, 1.0, gear.construction.weight_n(), 0.0)
                > gear.braking_deceleration(0.1, -1.0, gear.construction.weight_n(), 0.0)
        );
    }

    /// The drive controller relies on construction reaching the actual brake predictor.
    /// FIXTURE DATA: the declared vehicle and doubled complete-link mass at fixed total mass.
    /// A mutant retaining a fixed inertia, omitting a side, or dropping hull mass fails.
    #[test]
    fn doubled_link_mass_brakes_slower_by_its_derived_inertia() {
        let measure = |scale: f32| {
            let mut app = App::new();
            app.add_plugins((crate::bake::plugin, sim_plugin));
            app.world_mut().run_schedule(Startup);
            let mut spec = super::super::rig_geom::tiger_spec();
            let link_inertia = spec.track.link_count as f32 * spec.track.link_mass.0;
            spec.track.link_mass.0 *= scale;
            app.world_mut().resource_mut::<TankBlueprint>().spec = std::sync::Arc::new(spec);
            app.world_mut().run_schedule(PreUpdate);
            let gear = app.world().resource::<TrackGear>();
            let mass = gear.params.grip.unwrap().side_weight * 2.0 / super::super::derive::G;
            let inertia = gear.construction.belt_inertia;
            let decel = gear.braking_deceleration(0.0, 1.0, gear.construction.weight_n(), 0.0);
            // DERIVED full-throttle, no-slip flat acceleration at the peak-torque operating
            // point in the highest gear: crank inertia is reflected separately through k^2.
            let k = gear.trans.gears_fwd.last().unwrap() / gear.trans.sprocket_radius;
            let crank_mass = gear.trans.engine_inertia * k * k;
            let drive_force = gear.trans.torque_at(gear.trans.peak_torque_rpm) * k;
            println!(
                "DERIVED construction: scale={scale}, links={link_inertia} kg/side, inertia={inertia} kg/side, mass={mass} kg, brake={decel} m/s^2, flat peak-torque top-gear acceleration={} m/s^2, drive_force={drive_force} N, reflected_crank={crank_mass} kg",
                drive_force / (mass + 2.0 * inertia + crank_mass)
            );
            (inertia, decel, mass, link_inertia)
        };
        let (before, decel, mass, link_inertia) = measure(1.0);
        let (after, slower, _, _) = measure(2.0);
        assert!((after - before - link_inertia).abs() < 1e-3);
        let expected = decel * (mass + 2.0 * before) / (mass + 2.0 * after);
        assert!(slower < decel);
        assert!((slower - expected).abs() < 1e-5);
    }

    /// Both force routes must retain their authored side's geometry. A mutant that copies the
    /// right loop, placement or travel profile would make the asymmetric fixture indistinguishable.
    #[test]
    fn asymmetric_construction_reaches_both_force_routes() {
        let mut app = App::new();
        app.add_plugins((crate::bake::plugin, sim_plugin));
        app.world_mut().run_schedule(Startup);
        {
            let mut blueprint = app.world_mut().resource_mut::<TankBlueprint>();
            let mut spec = super::super::rig_geom::tiger_spec();
            spec.track.pin_plane_x.left -= 0.2;
            // FIXTURE: preserve the idler's reflected inertia while changing its contact geometry:
            // the moment scales with the square of the pin-line radius the belt turns it at.
            let pin_to_inner = super::super::rig_geom::tiger_rig().model.pin_to_inner;
            let radius = spec.track.idler.radius.left;
            let pin_ratio = (0.9 * radius + pin_to_inner) / (radius + pin_to_inner);
            spec.track.idler.radius.left *= 0.9;
            spec.track.idler.spin_inertia_kgm2.0.left *= pin_ratio * pin_ratio;
            blueprint.spec = std::sync::Arc::new(spec);
        }
        app.world_mut().run_schedule(PreUpdate);
        let gear = app.world().resource::<TrackGear>();
        let geom = app.world().resource::<super::super::rig_geom::RigGeom>();
        assert_eq!(gear.plane_x[0], geom.side_plane_x(Side::Left));
        assert_eq!(gear.plane_x[1], geom.side_plane_x(Side::Right));
        assert_ne!(gear.plane_x[0], -gear.plane_x[1]);
        assert_ne!(gear.loop_pts[0], gear.loop_pts[1]);
        assert_ne!(gear.travel_knots[0], gear.travel_knots[1]);
    }
    /// The running gear the match builds (`TrackGear::from_construction`) carries its spec's
    /// weight at the rig's rest height over flat ground: its support law is calibrated on the loop
    /// it rides, at the datum a hull spawns at (`RigGeom::hull_rest_y`), so a hull placed there
    /// starts in equilibrium, whichever end drives. Mutants: the law calibrated for nine tenths of
    /// the spec's weight; a loop wound inside out when the sprocket is at the rear.
    /// Fixture: a flat field with its top at y = 0, the belts and hull still, the shipped sheet as
    /// it is and with its end wheels exchanged.
    #[test]
    fn a_constructed_gear_carries_its_weight_at_rest_height() {
        use super::super::contact::{forces, rubble::RubbleBodies};
        use super::super::oracle::{BlockField, TerrainBlock};
        use super::super::rig_geom::{RigGeom, rear_drive_spec, tiger_spec};
        let field = BlockField::new(vec![TerrainBlock::new(
            Vec3::NEG_Y * 0.5,
            Quat::IDENTITY,
            Vec3::new(200.0, 1.0, 200.0),
        )]);
        for (drive, spec) in [("shipped", tiger_spec()), ("exchanged", rear_drive_spec())] {
            let mut app = App::new();
            app.add_plugins((crate::bake::plugin, sim_plugin));
            app.world_mut().run_schedule(Startup);
            app.world_mut().resource_mut::<TankBlueprint>().spec = std::sync::Arc::new(spec);
            app.world_mut().run_schedule(PreUpdate);
            let world = app.world();
            let gear = world.resource::<TrackGear>();
            let rest = world.resource::<RigGeom>().hull_rest_y;
            let weight = world.resource::<TankBlueprint>().spec.mass * super::super::derive::G;
            let mut elements =
                TrackGripElements::for_links(gear.count, gear.columns[0].samples().len());
            let support: f32 = (Side::ALL.into_iter())
                .map(|side| {
                    forces::read(
                        &gear.side_input(side),
                        forces::SideState::default(),
                        bevy::math::Affine3A::from_translation(Vec3::Y * rest),
                        gear.params(),
                        &field,
                        &RubbleBodies::default(),
                    )
                    .settle(DT, |_| Vec3::ZERO, &mut elements.sides[side.index()])
                    .apps
                    .iter()
                    .map(|app| app.force.y)
                    .sum::<f32>()
                })
                .sum();
            // Resolution: f32 sums over every station's support.
            assert!(
                (support - weight).abs() <= 1e-4 * weight,
                "{drive} end wheels: the gear carries {support} N of its {weight} N weight at rest \
                 height {rest} m"
            );
        }
    }

    /// The adapter's running gear rebuilt for `spec`, as the match builds its own
    /// (`init_track_gear`), on `field`.
    fn respec(app: &mut App, spec: crate::spec::TankSpec, field: super::super::oracle::BlockField) {
        spec.validate().unwrap();
        app.world_mut().resource_mut::<TankBlueprint>().spec = std::sync::Arc::new(spec);
        app.world_mut().remove_resource::<TrackGear>();
        app.world_mut().run_schedule(PreUpdate);
        app.insert_resource(TrackField {
            revision: None,
            field: Some(field),
        });
    }

    /// The step's load as the pass settled it ([`pass::Traction`]).
    fn settled_load(app: &App, root: Entity) -> BeltLoad {
        let step = *app.world().resource::<Step>();
        *app.world().get::<Traction>(root).unwrap().of(step)
    }

    /// Spec construction, terrain observation and contact must carry a second drivetrain's own
    /// mass, curve and launch domain through the shipped pass and drivetrain. Fixture: fixed
    /// attitude and ride height on a loaded incline; only the hull's travel along it is
    /// integrated, from the adapter's own traction.
    #[test]
    fn second_spec_drives_against_the_observed_contact_load() {
        use super::super::drive_fixture::{compact_spec, ground};
        use super::super::oracle::{BlockField, TerrainBlock};
        let spec = compact_spec();
        let mass = spec.mass;
        let launch_limit = spec.track.powertrain.transmission.gearbox.launch_gears.0;
        let angle = 10.0_f32.to_radians(); // Fixture: supported, loaded travel.
        let rotation = Quat::from_rotation_x(angle);
        let forward = rotation * Vec3::NEG_Z;
        let field = BlockField::new(vec![TerrainBlock::new(
            rotation * Vec3::NEG_Y * 0.5,
            rotation,
            Vec3::new(10_000.0, 1.0, 10_000.0),
        )])
        .with_ground(Some(crate::ground_field::GroundField::uniform(ground())));
        let mut hull = DrivenHull::on(rotation, |app| respec(app, spec, field));
        let gear = hull.app.world().resource::<TrackGear>();
        assert_eq!(gear.trans.launch_gears, launch_limit);
        assert_eq!(
            gear.params.grip.unwrap().side_weight * 2.0,
            mass * super::super::derive::G
        );
        assert!(gear.trans.engine.crank_limit_rpm > gear.trans.engine.governed_rpm);
        let weight = mass * super::super::derive::G;
        hull.app.world_mut().entity_mut(hull.root).insert((
            HELD_ATTITUDE,
            ParsedTankCommand::try_from(crate::command::TankCommand {
                throttle: 1.0,
                ..default()
            })
            .unwrap(),
        ));
        let mut final_lo = f32::INFINITY;
        let mut final_hi = f32::NEG_INFINITY;
        let (mut resisted, mut contact_load) = (Vec::new(), Vec::new());
        for tick in 0..crate::sim_tick::seconds(60) {
            run_adapter(&mut hull.app, &[(hull.root, forward * hull.speed)]);
            let world = hull.app.world();
            let contacts = || {
                world
                    .get::<TrackContacts>(hull.root)
                    .unwrap()
                    .0
                    .iter()
                    .flatten()
            };
            assert!(contacts().next().is_some());
            let expected_mu = ground().grip;
            assert!(contacts().all(|c| c.mu == expected_mu));
            if tick == 0 {
                assert!(
                    world.get::<TankTransmission>(hull.root).unwrap().0.gear <= launch_limit,
                    "the spec's start domain reaches the Driver"
                );
            }
            let force = (world.get::<TrackGripEffect>(hull.root).unwrap())
                .tangential_force
                .dot(forward);
            hull.speed += (force - weight * angle.sin()) / mass * DT;
            if tick >= crate::sim_tick::seconds(59) {
                final_lo = final_lo.min(hull.speed);
                final_hi = final_hi.max(hull.speed);
                let sense = world.get::<super::super::driver::DriverSense>(hull.root);
                if let Some(sensed) = sense.unwrap().reading {
                    resisted.push(sensed.resistance);
                }
                // What the ground resists with: the grade and the contacts' own rolling.
                let rolling: f32 = contacts().map(|c| -c.rolling_force.dot(forward)).sum();
                contact_load.push(weight * angle.sin() + rolling);
            }
        }
        let mean = |values: &[f32]| values.iter().sum::<f32>() / values.len() as f32;
        let (resistance, expected) = (mean(&resisted), mean(&contact_load));
        assert!(
            expected > weight * angle.sin(),
            "the contact field must supply a real rolling load"
        );
        // Resolution: the stations' passing ripple on the belt push over one window.
        assert!(
            (resistance - expected).abs() < weight * 1e-3,
            "the ledger must feel the grade and rolling it climbs: {resistance} vs {expected}"
        );
        assert!(final_lo > super::super::transmission::park_engage_speed());
        println!(
            "MEASURED second-spec resistance_n={resistance} contact_load_n={expected} speed_range=[{final_lo},{final_hi}] mass_kg={mass}"
        );
    }

    /// A strong engine cannot drive through drag above grip. Inside the numerical fade,
    /// crawl follows the smaller of engine pull and grip; an affordable launch leaves it.
    /// Fixture: compact drivetrain and fixed footprint, varied pressure and ground grip, through
    /// the shipped pass and drivetrain.
    #[test]
    fn a_pressure_heavy_construction_stalls_in_the_rolling_fade() {
        use super::super::contact::forces::ROLLING_FADE_SPEED;
        use super::super::oracle::{BlockField, TerrainBlock};
        let baseline_pressure = {
            let mut app = App::new();
            app.add_plugins((crate::bake::plugin, sim_plugin));
            app.world_mut().run_schedule(Startup);
            app.world_mut().resource_mut::<TankBlueprint>().spec =
                std::sync::Arc::new(super::super::drive_fixture::compact_spec());
            app.world_mut().run_schedule(PreUpdate);
            let gear = app.world().resource::<TrackGear>();
            gear.params.grip.unwrap().nominal_pressure_kpa
        };
        // Fixture: grip-limited, engine-limited and affordable full-drag travel, respectively.
        for (case, pressure, mu) in [
            ("grip", 40.0, 0.3),
            ("engine", 60.0, 0.9),
            ("launch", 15.0, 0.3),
        ] {
            let ground = crate::ground_field::ContactGround {
                grip: mu,
                rolling_resistance: 1.0,
                shear_length_m: 0.010,
            };
            let mut spec = super::super::drive_fixture::compact_spec();
            if case == "engine" {
                // Fixture: a flat net curve makes available pull independent of crank RPM.
                let curve = &mut spec.track.powertrain.transmission.engine.torque_curve;
                let torque = curve[0].1;
                for point in curve {
                    point.1 = torque;
                }
            }
            // Fixture: vary density at fixed geometry, preserving hull/assembly mass shares.
            let mass_scale = pressure / baseline_pressure;
            spec.mass *= mass_scale;
            spec.turret.mass.0 *= mass_scale;
            let mass = spec.mass;
            let field = BlockField::new(vec![TerrainBlock::new(
                Vec3::NEG_Y * 0.5,
                Quat::IDENTITY,
                Vec3::new(10_000.0, 1.0, 10_000.0),
            )])
            .with_ground(Some(crate::ground_field::GroundField::uniform(ground)));
            let mut hull = DrivenHull::on(Quat::IDENTITY, |app| respec(app, spec, field));
            let pressure = (hull.app.world().resource::<TrackGear>().params.grip)
                .unwrap()
                .nominal_pressure_kpa;
            hull.speed = ROLLING_FADE_SPEED;
            hull.app.world_mut().entity_mut(hull.root).insert((
                HELD_ATTITUDE,
                TrackDrive {
                    sides: [TrackDriveSide {
                        speed: hull.speed,
                        phase: 0.0,
                    }; 2],
                },
                ParsedTankCommand::try_from(crate::command::TankCommand {
                    throttle: 1.0,
                    ..default()
                })
                .unwrap(),
            ));
            // The flat fixture's full potential drag and grip at its own pressure.
            let weight = mass * super::super::derive::G;
            let (rolling_n, grip_n) = (ground.rolling_at(pressure) * weight, mu * weight);
            let mut late_min = f32::INFINITY;
            let mut late_max = f32::NEG_INFINITY;
            let mut late_force = 0.0;
            let mut late_drag = 0.0;
            let mut late_grip = 0.0;
            let mut full_drag_force = 0.0;
            for tick in 0..crate::sim_tick::seconds(60) {
                run_adapter(&mut hull.app, &[(hull.root, Vec3::NEG_Z * hull.speed)]);
                let world = hull.app.world();
                let force = -(world.get::<TrackGripEffect>(hull.root).unwrap())
                    .tangential_force
                    .z;
                if tick >= crate::sim_tick::seconds(59) {
                    late_min = late_min.min(hull.speed);
                    late_max = late_max.max(hull.speed);
                    late_force += force * DT;
                    // DERIVED remove actual faded drag and apply the full potential at this
                    // same force state: a refused launch cannot deliver sustained surplus.
                    let rolling: f32 = (world.get::<TrackContacts>(hull.root).unwrap().0.iter())
                        .flatten()
                        .map(|c| c.rolling_force.z)
                        .sum();
                    late_drag += rolling * DT;
                    late_grip += settled_load(&hull.app, hull.root).contacts.grip * DT;
                    full_drag_force += (force + rolling - rolling_n) * DT;
                }
                hull.speed += force / mass * DT;
            }
            let gear = hull.app.world().resource::<TrackGear>();
            let engine_pull = gear.trans.peak_torque_nm.min(gear.trans.clutch_capacity)
                * gear.trans.gears_fwd.iter().copied().fold(0.0_f32, f32::max)
                / gear.trans.sprocket_radius;
            println!(
                "MEASURED pressure case={case} mass_kg={mass:.3} pressure_kpa={pressure:.6} drag_n={:.3} grip_n={:.3} engine_pull_n={engine_pull:.3} late_speed=[{late_min:.8},{late_max:.8}] late_force_n={late_force:.4} late_drag_n={late_drag:.4} late_grip_n={late_grip:.4} full_drag_force_n={full_drag_force:.4}",
                rolling_n, grip_n
            );
            // Resolution: f32 support quadrature/force accumulation, 0.1% of the limiting force.
            let force_precision = engine_pull.min(grip_n) * 1e-3;
            match case {
                "grip" | "engine" => {
                    if case == "grip" {
                        assert!(engine_pull > rolling_n && rolling_n > grip_n);
                    } else {
                        assert!(grip_n > rolling_n && rolling_n > engine_pull);
                    }
                    assert!(
                        full_drag_force < -force_precision,
                        "a refused launch must have no full-drag surplus"
                    );
                    // The crawl sits where the faded drag meets the limiting force, the grip its
                    // contacts carry or the engine's pull; the stations' passing ripple about that
                    // speed is an observation.
                    let limit = engine_pull.min(late_grip);
                    assert!(
                        (late_drag - limit).abs() < force_precision,
                        "{case}: the crawl's drag {late_drag} N must meet the limiting force {limit} N"
                    );
                    assert!(
                        late_force.abs() < force_precision,
                        "the crawl must stop gaining speed"
                    );
                }
                "launch" => {
                    assert!(
                        late_min > ROLLING_FADE_SPEED,
                        "an affordable launch must deliver through full drag"
                    );
                }
                _ => unreachable!("all fixture cases are declared inline"),
            }
        }
    }

    /// Bot stopping consumes published grip capacity and delivered rolling. The forecast's
    /// delivered braking cannot exceed its forecast capacity. The gap is an observation of
    /// capacity the contact and drivetrain did not use, never a required saturation target.
    /// Fixture: the production adapter on flat mud, 4 m/s entry; travel is an observation.
    #[test]
    fn service_stop_reads_contact_capacity_and_records_rollback() {
        let mut hull = DrivenHull::new();
        hull.drive_to(4.0);
        let ground = crate::ground_types::GroundTypes::load_shipped()
            .get("mud")
            .contact();
        {
            let mut field = hull.app.world_mut().resource_mut::<TrackField>();
            let oracle = field.field.take().unwrap();
            field.field =
                Some(oracle.with_ground(Some(crate::ground_field::GroundField::uniform(ground))));
        }
        hull.distance = 0.0;
        // Premise: the adapter runs no contact solve, so capacity is the sampled sum alone.
        assert!(
            (hull.app.world())
                .resource::<crate::contact_transfer::ContactTransfers>()
                .solver_groups()
                .next()
                .is_none()
        );
        let mut peak = 0.0_f32;
        let mut reverse = 0.0_f32;
        let mut capacity = 0.0_f32;
        let mut peak_gap = 0.0_f32;
        for _ in 0..crate::sim_tick::seconds(20) {
            hull.app
                .world_mut()
                .entity_mut(hull.root)
                .insert(ParsedTankCommand::hold());
            run_adapter(&mut hull.app, &[(hull.root, Vec3::NEG_Z * hull.speed)]);
            let effect = *hull.app.world().get::<TrackGripEffect>(hull.root).unwrap();
            let contacts = hull.app.world().get::<TrackContacts>(hull.root).unwrap();
            let expected: f32 = contacts
                .0
                .iter()
                .flatten()
                .map(|c| c.mu * c.load_elastic)
                .sum();
            // Resolution: contact quadrature and f32 force accumulation, 1 N.
            assert!((effect.traction_capacity_n - expected).abs() < 1.0);
            capacity = expected;
            let gear = hull.app.world().resource::<TrackGear>();
            assert!(
                2.0 * gear.trans.brake_capacity_n > expected,
                "fixture brakes exceed ground capacity, so the contact budget limits the forecast"
            );
            let decel = gear.braking_deceleration(
                0.0,
                1.0,
                effect.traction_capacity_n,
                effect.rolling_force.z,
            );
            let grip_force: f32 = contacts.0.iter().flatten().map(|c| c.traction.z).sum();
            let rolling: f32 = contacts.0.iter().flatten().map(|c| c.rolling_force.z).sum();
            assert!((effect.rolling_force.z - rolling).abs() < 1.0);
            let forecast = decel * transmission::coupled_mass(&gear.construction);
            let delivered = grip_force + rolling;
            // Resolution: independently accumulated f32 contact sums, 2 N.
            assert!(
                delivered <= forecast + 2.0,
                "delivered braking exceeds the bots' forecast"
            );
            peak_gap = peak_gap.max(forecast - delivered);
            hull.speed -= effect.tangential_force.z / hull.mass * DT;
            hull.distance += hull.speed * DT;
            peak = peak.max(hull.distance);
            reverse = reverse.min(hull.speed);
        }
        println!(
            "MEASURED mud service stop: capacity={capacity:.3} N peak_forecast_gap={peak_gap:.3} N peak={peak:.6} m rollback={:.6} m reverse={reverse:.6} m/s",
            peak - hull.distance
        );
    }

    /// Diagnostics distinguish recoverable shear states within one ground's shear length.
    #[test]
    fn diagnostic_digest_distinguishes_recoverable_shear() {
        let shear = super::super::drive_fixture::ground().shear_length_m;
        let mut elements = TrackGripElements::for_links(1, 3);
        elements.sides[0].strain[0] = Vec3::X * shear * 0.2; // FIXTURE capacity shares.
        let first = coarse_grip_digest(&elements);
        elements.sides[0].strain[0] = Vec3::X * shear * 0.4;
        assert_ne!(first, coarse_grip_digest(&elements));
    }

    /// A tank owns its drive result: adding unrelated tanks or moving it to another query batch
    /// cannot change its forces or carried state. The server relies on that ownership when workers
    /// receive different batches. Fixture: sensor hulls on a uniform field, varied belt/point speeds.
    #[test]
    fn one_tanks_drive_is_independent_of_population_and_query_order() {
        use avian3d::prelude::*;
        let mut reference = None;
        for (count, reverse) in [(1, false), (8, false), (8, true)] {
            let (mut app, upper_y) = adapter_app();
            let mut order: Vec<_> = (0..count).collect();
            if reverse {
                order.reverse();
            }
            let mut roots = vec![Entity::PLACEHOLDER; count];
            for index in order {
                let root = fixture_tank(
                    &mut app,
                    Vec3::new(index as f32 * 10.0, upper_y - 0.25 + CLEAR, 0.0),
                );
                app.world_mut().entity_mut(root).insert((
                    Sensor,
                    TrackDrive {
                        sides: [
                            TrackDriveSide {
                                speed: 2.0,
                                phase: 0.01,
                            },
                            TrackDriveSide {
                                speed: -1.0,
                                phase: 0.02,
                            },
                        ],
                    },
                ));
                roots[index] = root;
            }
            app.update();
            app.update();
            for (index, &root) in roots.iter().enumerate() {
                place(
                    &mut app,
                    root,
                    Vec3::new(index as f32 * 10.0, upper_y - 0.25, 0.0),
                );
            }
            let velocities: Vec<_> = roots
                .iter()
                .enumerate()
                .map(|(index, &root)| (root, Vec3::NEG_Z * (1.0 + index as f32 * 0.25)))
                .collect();
            let mut observed = Vec::new();
            for _ in 0..4 {
                run_adapter(&mut app, &velocities);
                observed.extend(support_bits(&app, &roots[..1]));
                let effect = app.world().get::<TrackGripEffect>(roots[0]).unwrap();
                observed.extend(
                    effect
                        .rolling_force
                        .to_array()
                        .map(|v| u64::from(v.to_bits())),
                );
                assert!(
                    effect.traction_capacity_n > 0.0,
                    "the comparison must exercise supported driving"
                );
                observed.push(u64::from(effect.traction_capacity_n.to_bits()));
                #[cfg(feature = "bitprobe")]
                {
                    let selected = *roots.iter().max().unwrap();
                    let capture = app.world().resource::<BitprobeCapture>();
                    assert_eq!(capture.tanks_seen as usize, count);
                    assert_eq!(
                        capture.transmission,
                        app.world()
                            .get::<TrackGripEffect>(selected)
                            .unwrap()
                            .transmission_probe,
                        "capture commits the selected source, regardless of its worker's completion order"
                    );
                }
            }
            if let Some(reference) = &reference {
                assert_eq!(
                    &observed, reference,
                    "population {count}, reversed {reverse}"
                );
            } else {
                reference = Some(observed);
            }
        }
    }

    /// Fixture standing matter: returns `keep` of every ask, and records the asks in the order it
    /// is given them and how often it is asked.
    #[derive(Resource)]
    struct Matter {
        keep: f32,
        asked: Vec<Ask>,
        calls: usize,
    }

    impl FixedMatter for ResMut<'_, Matter> {
        fn yield_to(&mut self, asks: &[Ask]) -> Vec<Kept> {
            self.asked.extend_from_slice(asks);
            self.calls += 1;
            vec![Kept::new(self.keep); asks.len()]
        }
    }

    /// [`adapter_app_with`] on [`Matter`] returning `keep`, a fixed structural slab with its top
    /// at y = 0.25, and sensor hulls at `xs` with their belts pressing it by 1 cm, held there.
    /// Returns the slab and the hulls, in spawn order.
    fn matter_fixture(keep: f32, xs: &[f32]) -> (App, Entity, Vec<Entity>) {
        use avian3d::prelude::*;
        let (mut app, upper_y) = adapter_app_with::<ResMut<'static, Matter>>(|app| {
            app.insert_resource(Matter {
                keep,
                asked: Vec::new(),
                calls: 0,
            });
        });
        let slab = app
            .world_mut()
            .spawn((
                Position(Vec3::ZERO),
                Rotation::default(),
                RigidBody::Static,
                Collider::cuboid(200.0, 0.5, 200.0),
                crate::contact_transfer::StructureBody,
            ))
            .id();
        let roots: Vec<Entity> = (xs.iter())
            .map(|&x| {
                let root = fixture_tank(&mut app, Vec3::new(x, upper_y + CLEAR, 0.0));
                app.world_mut().entity_mut(root).insert(Sensor);
                root
            })
            .collect();
        app.update();
        app.update();
        for (&root, &x) in roots.iter().zip(xs) {
            place(&mut app, root, Vec3::new(x, upper_y, 0.0));
        }
        let mut matter = app.world_mut().resource_mut::<Matter>();
        matter.asked.clear();
        matter.calls = 0;
        (app, slab, roots)
    }

    /// The force (N, world) applied to `body` since its increment was zeroed: `Forces::apply_force`
    /// adds force over mass to the linear increment.
    fn applied_force(world: &World, body: Entity) -> Vec3 {
        let increment = (world.get::<avian3d::dynamics::integrator::VelocityIntegrationData>(body))
            .unwrap()
            .linear_increment;
        increment * (world.get::<avian3d::prelude::ComputedMass>(body).unwrap()).value()
    }

    /// Standing matter is asked once a step, after every tank has settled, in source, side and
    /// contact order: `construction::breakage::bounded` prices each structure's cells from the
    /// asks in that order. An append in worker-completion order, or an ask per tank, breaks this.
    /// Fixture: sensor hulls bearing on one fixed structural slab; entity order differs from
    /// their spatial order.
    #[test]
    fn standing_matter_is_asked_by_source_then_side_and_contact() {
        let (mut app, slab, mut roots) = matter_fixture(1.0, &[20.0, 0.0, -20.0]);
        let velocities: Vec<_> = roots
            .iter()
            .map(|&root| (root, Vec3::NEG_Y * 0.1))
            .collect();
        run_adapter(&mut app, &velocities);
        roots.sort_unstable();
        let mut expected = Vec::new();
        for root in roots {
            let contacts = app.world().get::<TrackContacts>(root).unwrap();
            let before = expected.len();
            expected.extend(
                contacts
                    .0
                    .iter()
                    .flatten()
                    .filter(|contact| contact.collider == Some(slab))
                    .map(|contact| (root, contact.point)),
            );
            assert!(
                expected.len() > before,
                "every source must bear on the shared slab"
            );
        }
        let matter = app.world().resource::<Matter>();
        assert_eq!(matter.calls, 1, "one step asks standing matter once");
        let asked: Vec<_> = (matter.asked.iter())
            .map(|ask| (ask.body, ask.point))
            .collect();
        assert_eq!(asked, expected);
    }

    /// A belt keeps on standing matter what the matter returns: the asks' forces times [`Kept`]
    /// equal, with opposite sign, what the hull takes on that matter. `bounded` relies on it for
    /// the work its cells take. Matter that returns less holds nothing at rest, so Close restarts
    /// the tank's sleep timer; Avian's rest test, which reads motion alone, relies on it. Mutants:
    /// no force given back (the hull takes the whole force whatever the matter returns); the
    /// give-back's sign flipped; the pass left at rest where the matter gave (`Pass::gave_way`
    /// not called). Fixture: one sensor hull held on a fixed structural slab, its sleep timer
    /// running, under matter that returns all of each ask and a quarter of it.
    #[test]
    fn a_belt_keeps_what_standing_matter_returns() {
        use avian3d::prelude::SleepTimer;
        let running = SleepTimer(1.0); // Fixture: a running timer, s.
        let run = |keep: f32| {
            let (mut app, slab, roots) = matter_fixture(keep, &[0.0]);
            app.world_mut().entity_mut(roots[0]).insert(running);
            run_adapter(&mut app, &[(roots[0], Vec3::ZERO)]);
            let world = app.world();
            assert!(
                (world.get::<TrackContacts>(roots[0]).unwrap().0.iter())
                    .flatten()
                    .all(|contact| contact.collider == Some(slab)),
                "the hull bears on the slab alone"
            );
            let asked: Vec3 = (world.resource::<Matter>().asked.iter())
                .map(|ask| ask.force)
                .sum();
            let timer = world.get::<SleepTimer>(roots[0]).unwrap().0;
            (applied_force(world, roots[0]), asked, timer)
        };
        let (whole, asked, whole_timer) = run(1.0);
        let (quarter, _, quarter_timer) = run(0.25);
        assert!(asked.length() > 0.0, "the hull presses the slab");
        assert_eq!(
            whole_timer, running.0,
            "matter that returns all it is asked leaves the tank at rest"
        );
        assert_eq!(
            quarter_timer, 0.0,
            "matter that gives restarts the tank's sleep timer"
        );
        // The hull takes `-keep` of the asks; the matter that returns a quarter leaves it three
        // quarters of the asks' forces fewer.
        let (given, expected) = (quarter - whole, asked * 0.75);
        // Resolution: each increment is an f32 sum over every contact's forces.
        assert!(
            (given - expected).length() <= 1e-4 * expected.length(),
            "{given} N given back against {expected} N"
        );
    }

    /// A PINNED CHAIN'S ENDS TAKE WHAT ITS RESTS RETURN, AT SETTLE: standing matter is asked the
    /// chain's asks after the belts' own; each ask's stations take back the share the matter does
    /// not return (`Back`), as a belt's own do; each push is set on its dynamic body. The pin only
    /// names them (`pin::Pins`), so a piece it holds on matter that gives, or on a body, is held on
    /// nothing without this. Mutants: the pin's asks left out of the matter's; their stations not
    /// given back; the pushes not set. Fixture: the sensor hull held on the fixed structural slab
    /// under matter that returns a quarter of each ask, with and without one chain ending in an ask
    /// of the slab, whose one station is the hull's, and in a push on a free 100 kg body.
    #[test]
    fn a_pinned_chains_ends_take_what_its_rests_return() {
        use avian3d::dynamics::integrator::VelocityIntegrationData;
        use avian3d::prelude::*;
        let station = (Vec3::new(1.0, 0.0, 2.0), Vec3::NEG_Y * 1.0e4); // Fixture: point, N.
        let shove = Vec3::new(500.0, -2.0e3, 0.0); // Fixture: the push, N.
        let run = |chain: bool| {
            let (mut app, slab, roots) = matter_fixture(0.25, &[0.0]);
            let (hull, piece) = (roots[0], app.world_mut().spawn_empty().id());
            let body = (app.world_mut())
                .spawn((
                    RigidBody::Dynamic,
                    Position(Vec3::new(30.0, 5.0, 0.0)),
                    Rotation::default(),
                    Mass(100.0),
                    AngularInertia::new(Vec3::splat(10.0)),
                    CenterOfMass(Vec3::ZERO),
                    NoAutoMass,
                    NoAutoAngularInertia,
                    NoAutoCenterOfMass,
                    VelocityIntegrationData::default(),
                ))
                .id();
            let ask = Ask {
                structure: slab,
                collider: slab,
                body: piece,
                motion: pass::HullMotion::still(Vec3::ZERO),
                point: station.0,
                force: station.1,
            };
            let back = pass::Back {
                tank: hull,
                point: station.0,
                force: station.1,
            };
            let push = pass::rubble::Push {
                body,
                force: shove,
                point: Vec3::new(30.0, 5.0, 0.0),
            };
            if chain {
                app.insert_resource(pass::pin::Pins::ends_fixture(
                    vec![(ask, vec![back])],
                    vec![push],
                ));
            }
            run_adapter(&mut app, &[(hull, Vec3::ZERO)]);
            let world = app.world();
            let last = world.resource::<Matter>().asked.last().copied();
            let pushed = applied_force(world, body);
            (applied_force(world, hull), pushed, last == Some(ask))
        };
        let (alone, unpushed, _) = run(false);
        let (held, pushed, asked) = run(true);
        assert!(asked, "the chain's ask follows the belts' own");
        // The station keeps a quarter of its force on the matter and takes the rest back.
        let (given, expected) = (held - alone, station.1 * 0.75);
        // Resolution: each increment is an f32 sum over every contact's forces.
        assert!(
            (given - expected).length() <= 1e-4 * expected.length(),
            "{given} N given back against {expected} N"
        );
        assert_eq!(unpushed, Vec3::ZERO, "no chain, no push");
        // Resolution: one force over the body's mass and back.
        assert!(
            (pushed - shove).length() <= 1e-4 * shove.length(),
            "{pushed} N pushed against {shove} N"
        );
    }

    /// A tank woken inside a physics step is in that step's solver, so its pass is read there,
    /// late, and settled and closed in that step; its drivetrain opens on that step's load
    /// (`Traction::of` panics otherwise). Fixture: a stacked pair clear of the field, the lower at
    /// rest; the upper's belt bears on it, so Read wakes it as a support. A woken tank left unread
    /// runs the solver without its belts' forces, and fails here.
    #[test]
    fn a_tank_woken_inside_a_step_has_its_pass_in_that_step() {
        use avian3d::prelude::Sensor;
        let (mut app, upper_y) = adapter_app();
        let base = Vec3::Y * 100.0; // Fixture: clear of the field.
        let lower = fixture_tank(&mut app, base);
        let upper = fixture_tank(&mut app, base + Vec3::Y * (upper_y + CLEAR));
        app.world_mut().entity_mut(upper).insert(Sensor);
        app.update();
        app.world_mut()
            .entity_mut(lower)
            .insert((Sleeping, TrackRise::default()));
        place(&mut app, upper, base + Vec3::Y * upper_y);
        app.update();
        let world = app.world();
        assert!(
            (world.get::<TrackContacts>(upper).unwrap().0.iter())
                .flatten()
                .any(|contact| contact.collider == Some(lower) && contact.load > 0.0),
            "the upper belt bears on the resting lower hull"
        );
        assert!(
            !world.entity(lower).contains::<Sleeping>(),
            "a support a belt bears on wakes in that step"
        );
        assert!(
            (world.get::<TrackRise>(lower).unwrap().0.iter()).all(|links| !links.is_empty()),
            "the woken tank's pass read it in the step it woke"
        );
    }

    /// A dynamic hull missing a driving component is a bug, never a skipped tank: Read refuses it.
    #[test]
    #[should_panic(expected = "a dynamic belt carrier carries its spawn-built belt state and pose")]
    fn an_incomplete_dynamic_drive_bundle_is_a_bug_instead_of_a_skipped_tank() {
        use bevy::ecs::system::RunSystemOnce;
        let (mut app, roots) = support_fixture(false, false, true, 0.0);
        app.world_mut().entity_mut(roots[0]).remove::<Position>();
        app.world_mut()
            .run_system_once(pass::read)
            .expect("fixture: Read's resources stand");
    }
}
