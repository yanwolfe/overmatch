//! What the simulation drives a tank kind with, derived once from its sheet and its measured
//! geometry: the [`RunningGear`] the belts' contact pass reads and the [`Drivetrain`] the drive
//! step reads. Both are immutable; a tank's moving state is its own.

use bevy::log::info;
use bevy::math::{Vec2, Vec3};

use super::contact::envelope::{self, EnvelopeSide};
use super::contact::forces::{
    CONTACT_RESOLUTION, ForceParams, GripParams, LateralColumns, PROBE_REACH, SideInput,
    TravelField,
};
use super::contact::rubble::footprint_radius;
use super::rig_geom::{Ride, RigGeom, com_rest_height_m, tank_ground_pressure_kpa};
use super::route::build_route;
use super::side::{PerSide, Side};
use super::transmission::{DriveConstruction, TransmissionParams, coupled_mass};
use super::wheels::WheelParams;
use crate::bake::TankBlueprint;
use crate::spec::ReflectedBeltInertia;

/// A kind's belts and the support law they ride on.
#[cfg_attr(test, derive(Clone))]
pub(crate) struct RunningGear {
    /// The measured geometry everything here is derived from.
    pub(super) geometry: RigGeom,
    ride: Ride,
    /// Each side's road wheels, by station.
    wheels: PerSide<Vec<WheelParams>>,
    wheel_probes_m: f32,
    /// Each side's closed rest pin line, in `(z, y)`.
    pub(super) loop_pts: [Vec<Vec2>; 2],
    /// Force stations per side.
    pub(super) count: usize,
    /// Each side's reach profile, `(z, travel)` knots: 0 at the unsprung sprocket and idler, full
    /// droop at the road wheels ([`super::contact::forces::TravelField`]).
    pub(super) travel_knots: [Vec<(f32, f32)>; 2],
    /// Each side's lateral quadrature across the measured shoe, which need not be centred on its
    /// pins ([`RigGeom::grip_column_offsets`]).
    pub(super) columns: [LateralColumns; 2],
    pub(super) params: ForceParams,
    /// DERIVED bound over both sides' complete support slabs, in body-local metres.
    pub(super) rubble_radius: f32,
}

/// A kind's transmission, admitted on the measured wrap radii, and what it drives.
#[cfg_attr(test, derive(Clone))]
pub(crate) struct Drivetrain {
    pub(super) trans: TransmissionParams,
    pub(super) construction: DriveConstruction,
}

impl RunningGear {
    /// The gear measured as `geometry`, with the drivetrain that turns it. The support law is
    /// calibrated on the loop for its suspension `ride`, so the authored rest pose is the
    /// flat-ground equilibrium ([`envelope`]).
    pub(crate) fn with_drivetrain(
        blueprint: &TankBlueprint,
        geometry: RigGeom,
        ride: Ride,
        trans: TransmissionParams,
        inertia: ReflectedBeltInertia,
    ) -> (Self, Drivetrain) {
        let (file, spec) = (&blueprint.file, &blueprint.spec);
        let face_offset = geometry.model.pin_to_outer;
        let belt_len = geometry.belt_len();
        let loop_pts = Side::ALL.map(|side| {
            let mut points = build_route(geometry.rest.get(side), belt_len).pts;
            let first = *points
                .first()
                .expect("a certified running gear has a closed route");
            if points.last() != Some(&first) {
                points.push(first);
            }
            points
        });
        let columns =
            Side::ALL.map(|side| LateralColumns::from(geometry.grip_column_offsets(side)));
        let travel_knots = Side::ALL.map(|side| {
            envelope::wheel_travel_knots(geometry.rest.get(side), ride.travel(side).droop())
        });
        let wheels = PerSide(Side::ALL.map(|side| -> Vec<WheelParams> {
            let (rest, travel) = (geometry.rest.get(side), ride.travel(side));
            (geometry.stations.get(side).iter().enumerate())
                .map(|(station, wheel)| {
                    WheelParams::new(rest.arm(station), travel, &wheel.tread, geometry.thickness)
                })
                .collect()
        }));
        let wheel_probes_m = (wheels.values().flatten())
            .map(WheelParams::probes_within)
            .fold(0.0, f32::max);
        let (droop, sus) = (ride.droop(), ride.params());
        let law = envelope::calibrate(
            &Side::ALL.map(|side| EnvelopeSide {
                loop_pts: &loop_pts[side.index()],
                plane_x: geometry.side_plane_x(side),
                knots: &travel_knots[side.index()],
                columns: columns[side.index()],
            }),
            CONTACT_RESOLUTION.stations,
            face_offset,
            spec.track.suspension.engage,
            PROBE_REACH,
            spec.mass * super::derive::G,
            droop.effective,
            sus.ride_frequency,
            sus.damping_ratio,
        );
        info!(
            "{file}: envelope law: travel {:.1} mm ({}), k {:.0} kN/m per m, c {:.2} kN·s/m per m \
             (ride {:.2} Hz, ζ {:.2})",
            law.free_travel * 1e3,
            if droop.chain_limited() {
                "CHAIN-limited"
            } else {
                "spring-limited"
            },
            law.stiffness_per_m / 1e3,
            law.damping_per_m / 1e3,
            sus.ride_frequency,
            sus.damping_ratio,
        );

        let grip = GripParams::of(
            spec,
            tank_ground_pressure_kpa(&geometry),
            com_rest_height_m(&blueprint.geometry, &geometry),
        );
        report_grip(file, &grip);

        let pin_radius = Side::ALL
            .into_iter()
            .flat_map(|side| {
                let x = geometry.side_plane_x(side);
                loop_pts[side.index()]
                    .iter()
                    .map(move |point| Vec3::new(x, point.y, point.x).length())
            })
            .fold(0.0, f32::max);
        let column = columns
            .iter()
            .map(|columns| {
                let (lo, hi) = columns.bounds();
                lo.abs().max(hi.abs())
            })
            .fold(0.0, f32::max);
        let travel = travel_knots
            .iter()
            .flatten()
            .map(|&(_, travel)| travel)
            .fold(0.0, f32::max);
        let running = Self {
            rubble_radius: footprint_radius(pin_radius, column, face_offset, travel, PROBE_REACH),
            geometry,
            ride,
            wheels,
            wheel_probes_m,
            loop_pts,
            count: CONTACT_RESOLUTION.stations,
            travel_knots,
            columns,
            params: ForceParams {
                face_offset,
                free_travel: law.free_travel,
                support_stiffness_per_m: law.stiffness_per_m,
                support_damping_per_m: law.damping_per_m,
                engage_depth: spec.track.suspension.engage,
                probe_reach: PROBE_REACH,
                grip: Some(grip),
            },
        };
        let drivetrain = Drivetrain {
            trans,
            construction: DriveConstruction::new(grip, inertia.0),
        };
        (running, drivetrain)
    }

    /// The measured geometry the gear is built on.
    pub(crate) fn geometry(&self) -> &RigGeom {
        &self.geometry
    }

    /// The suspension the gear rides on, with how far each side's road wheels travel. The drawn
    /// wheels span that travel, so a wheel at full droop keeps a belt it can wear.
    pub(crate) fn ride(&self) -> &Ride {
        &self.ride
    }

    /// The road wheel of `station` on `side`, as the views place it.
    pub(crate) fn wheel(&self, side: Side, station: usize) -> &WheelParams {
        &self.wheels.get(side)[station]
    }

    /// How far past the running gear's shapes the views' wheel probes read (m).
    pub(crate) fn wheel_probes_m(&self) -> f32 {
        self.wheel_probes_m
    }

    /// One side's force stations, as the contact pass reads them.
    pub(crate) fn side_input(&self, side: Side) -> SideInput<'_> {
        let si = side.index();
        SideInput {
            loop_pts: &self.loop_pts[si],
            count: self.count,
            plane_x: self.geometry.side_plane_x(side),
            columns: self.columns[si],
            travel: TravelField {
                knots: &self.travel_knots[si],
            },
        }
    }

    /// The contact law's parameters.
    pub(crate) fn params(&self) -> &ForceParams {
        &self.params
    }

    /// The contact law's parameters, for a fixture that edits them.
    #[cfg(test)]
    pub(crate) fn params_mut(&mut self) -> &mut ForceParams {
        &mut self.params
    }

    /// The radius (m) the pass gathers solids within.
    pub(crate) fn rubble_radius(&self) -> f32 {
        self.rubble_radius
    }

    /// The measured ground face offset (m): pin line → the shoe's sole (`pin_to_outer`), no mid-plate
    /// assumption.
    pub(crate) fn face_offset(&self) -> f32 {
        self.params.face_offset
    }

    #[cfg(feature = "bitprobe")]
    pub(crate) fn bitprobe_startup(&self, out: &mut crate::bitprobe::StartupBuilder) {
        out.u32("track_gear.count", self.count as u32);
        for side in Side::ALL {
            let si = side.index();
            out.f32(
                &format!("track_gear.{side:?}.plane_x"),
                self.geometry.side_plane_x(side),
            );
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
    }
}

impl Drivetrain {
    /// The declared transmission on the measured wrap radii.
    pub(crate) fn trans(&self) -> &TransmissionParams {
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
        coupled_mass(&self.construction)
    }

    /// The construction the Driver prices candidates against.
    #[cfg(any(feature = "dev_ui", all(test, feature = "bitprobe")))]
    pub(crate) fn construction(&self) -> DriveConstruction {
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
        let weight = 2.0 * self.construction.grip().side_weight;
        let available =
            (2.0 * self.trans.brake_capacity_n).min(contact_capacity_n) + rolling_braking_n;
        (available + direction * weight * grade_sine) / coupled_mass(&self.construction)
    }

    #[cfg(feature = "bitprobe")]
    pub(crate) fn bitprobe_startup(&self, out: &mut crate::bitprobe::StartupBuilder) {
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
        tp.steering_startup(out);
        out.f32("transmission.brake_capacity_n", tp.brake_capacity_n);
        out.f32("transmission.brake_static_factor", tp.brake_static_factor);
        out.f32("transmission.drag_fraction", tp.drag_fraction);
        out.f32("transmission.engine_inertia", tp.engine_inertia);
        out.f32("transmission.clutch_capacity", tp.clutch_capacity);
        out.u32("transmission.shift_ticks", u32::from(tp.shift_ticks.get()));
        out.f32("transmission.peak_torque_rpm", tp.peak_torque_rpm);
        out.f32("transmission.peak_torque_nm", tp.peak_torque_nm);
    }
}

/// Log the grip law of the kind in `file`, with the grounds whose own elastic length the fixed step's
/// floor replaces.
fn report_grip(file: &str, grip: &GripParams) {
    let floor_per_grip = grip.step_shear_per_grip_m(crate::sim_tick::SIM_STEP.dt());
    let floored: Vec<String> = crate::ground_types::GroundTypes::load_shipped()
        .types
        .iter()
        .filter(|(_, ground)| ground.grip.value * floor_per_grip > ground.elastic_length_m.value)
        .map(|(name, ground)| {
            format!(
                "{name} {:.1} mm over its {:.1} mm",
                ground.grip.value * floor_per_grip * 1e3,
                ground.elastic_length_m.value * 1e3,
            )
        })
        .collect();
    info!(
        "{file}: grip law: hull coupling {:.3}, shortest elastic length {:.2} mm per unit grip at the \
         fixed step; it governs on [{}]",
        grip.hull_coupling,
        floor_per_grip * 1e3,
        floored.join(", "),
    );
}
