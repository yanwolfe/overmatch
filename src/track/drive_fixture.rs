//! Inline driving fixtures shared by the transmission's and the Driver's arithmetic tests and by
//! spec/contact composition tests.

use std::num::NonZeroU32;

use bevy::math::{Quat, Vec3};

use super::contact::forces;
use super::contact::stop_contacts::HardReaction;
use super::drive::{DriveAxes, DriveIntent};
use super::driver::{Contacts, DriverSense, FeltHull, Sensed};
use super::transmission::{
    ClutchState, DriveConstruction, DriveMount, DriveSupply, LaunchState, SteeringSpec,
    TransmissionInput, TransmissionParams, TransmissionReport, TransmissionState,
    drag_throttle_release, motoring_drag_base_share, price_driver_force,
};
use crate::provenance::{Provenance, Sourced};
use crate::spec::{
    BrakeRating, BrakesSpec, EngineSpec, ExhaustSpec, Fuel, GearboxSpec, Sings, TransmissionSpec,
};

/// Fixture: a lighter three-speed construction on the fixture kind's model and running gear, its
/// boxes kept and its density lowered. Its engine has a tail past the governor, lower power/weight
/// and a distinct gear ladder.
pub(crate) fn compact_spec() -> crate::spec::TankSpec {
    let mut spec = super::rig_geom::fixture_sheet();
    let mass = 18_000.0;
    // The turret keeps its share of the mass, so what it leaves at rest is still a hull
    // (`HullBody::new`).
    spec.turret.mass.0 *= mass / spec.mass;
    spec.mass = mass;
    let tr = &mut spec.track.powertrain.transmission;
    tr.engine = EngineSpec {
        idle_rpm: Sourced(700.0),
        governed_rpm: Sourced(2200.0),
        crank_limit_rpm: Sourced(2600.0),
        rated_rpm: Sourced(2200.0),
        torque_curve: Sourced(vec![
            (700.0, 600.0),
            (1400.0, 800.0),
            (2200.0, 500.0),
            (2600.0, 400.0),
        ]),
        drag_fraction: Sourced(0.3),
        inertia_kgm2: Sourced(2.0),
        clutch_capacity_nm: Sourced(1100.0),
        ..tr.engine.clone()
    };
    tr.gearbox = GearboxSpec {
        forward_speeds_kmh: Sourced(vec![5.0, 12.0, 25.0]),
        reverse_speeds_kmh: Sourced(vec![10.0]),
        launch_gears: Sourced(2),
        max_step: Sourced(1),
        shift_secs: Sourced(0.2),
    };
    tr.steering = SteeringSpec::Geared {
        radii: Sourced(vec![(3.0, 8.0), (7.2, 19.2), (15.0, 40.0)]),
        reverse_radii: Sourced(vec![(6.0, 16.0)]),
        capacity: Sourced(80_000.0),
        radius_rounding_share: Sourced(0.01),
        neutral_hold: Some(Provenance::StandIn(
            "compact gearbox-brake torque and reduction missing".into(),
        )),
    };
    tr.brakes = BrakesSpec {
        rating: BrakeRating::RatedSlope(Sourced(30.0)),
        static_factor: Sourced(1.4),
    };
    spec
}

/// Fixture: a firmer loaded surface with a friction coefficient distinct from the lab's.
pub(crate) fn ground() -> crate::ground_field::ContactGround {
    crate::ground_field::ContactGround {
        grip: 0.65,
        rolling_resistance: 0.04,
        elastic_length_m: 0.010,
    }
}

/// Fixture: what a drivetrain's contacts grip with and its belts' reflected inertia (kg).
#[derive(Clone)]
pub(crate) struct FixtureConstruction {
    pub(crate) grip: forces::GripParams,
    pub(crate) ground_grip: f32,
    pub(crate) inertia: f32,
}

/// Fixture: contact grip and reflected belt inertia for the arithmetic drivetrain.
pub(crate) fn lab_fp() -> FixtureConstruction {
    FixtureConstruction {
        inertia: 8_000.0,
        ground_grip: 0.9, // Fixture terrain coefficient, independent of track material.
        grip: forces::GripParams {
            track: crate::substances::contact_friction(0.9),
            nominal_pressure_kpa: forces::rolling_reference_kpa(),
            side_weight: 26_500.0 * 9.81 / 2.0,
            belt_weight: 1_000.0 * 9.81,
            hull_coupling: 1.0, // Fixture point-mass hull.
        },
    }
}

/// Fixture adapter: arithmetic contact fixtures always carry a driven material pair.
pub(crate) fn construction(params: &FixtureConstruction) -> DriveConstruction {
    DriveConstruction::new(params.grip, params.inertia)
}

/// One Driver decision, then the drivetrain's intervals as play advances them: the owner's
/// substep count and solver interval.
pub(crate) fn step(
    fp: &FixtureConstruction,
    tp: &TransmissionParams,
    state: &mut TransmissionState,
    input: &TransmissionInput,
) -> TransmissionReport {
    step_each(fp, tp, state, input, |_, _, _, _| {})
}

/// [`step`], handing `each` interval's start and end states, its own report and its length (s)
/// to a witness of a per-interval invariant.
pub(crate) fn step_each(
    fp: &FixtureConstruction,
    tp: &TransmissionParams,
    state: &mut TransmissionState,
    input: &TransmissionInput,
    mut each: impl FnMut(
        &super::transmission::DriveState,
        &super::transmission::DriveState,
        &TransmissionReport,
        f32,
    ),
) -> TransmissionReport {
    let fp = construction(fp);
    let mut tick = super::transmission::DriveTick::new(
        &fp,
        tp,
        super::transmission::DriveState {
            transmission: *state,
            speeds: input.speeds,
            phases: [0.0; 2],
        },
        input,
    );
    let count = crate::sim_tick::SIM_STEP.substeps.get();
    let h = crate::sim_tick::SIM_STEP.solver_dt();
    for _ in 0..count {
        let start = tick.state;
        tick.advance(&fp, tp, [0.0; 2], h);
        each(&start, &tick.state, tick.last(), h);
    }
    *state = tick.state.transmission;
    tick.report(count)
}

/// Fixture: a sheet's block on its mount, for a validator test to change one field and re-admit.
#[derive(Clone)]
pub(crate) struct FixtureDrivetrain {
    pub(crate) spec: TransmissionSpec,
    pub(crate) mount: DriveMount,
}

impl FixtureDrivetrain {
    pub(crate) fn admit(&self) -> Result<TransmissionParams, bevy::ecs::error::BevyError> {
        TransmissionParams::admit(&self.spec, self.mount)
    }

    /// The `(tight, wide)` radii (m) of a drivetrain that steers by gears, forward then reverse.
    pub(crate) fn radii(&mut self) -> [&mut Vec<(f32, f32)>; 2] {
        let SteeringSpec::Geared {
            radii,
            reverse_radii,
            ..
        } = &mut self.spec.steering
        else {
            panic!("the fixture steers by gears")
        };
        [&mut radii.0, &mut reverse_radii.0]
    }
}

/// Fixture: a second torque curve and ladder, independent of the shipped vehicle.
pub(crate) fn lab_tp() -> TransmissionParams {
    lab_drivetrain()
        .admit()
        .expect("the lab drivetrain must be valid")
}

pub(crate) fn lab_drivetrain() -> FixtureDrivetrain {
    let spec = TransmissionSpec {
        engine: EngineSpec {
            idle_rpm: Sourced(600.0),
            governed_rpm: Sourced(1800.0),
            crank_limit_rpm: Sourced(1900.0), // Fixture: completed fuel cut.
            cylinders: Sourced(12),
            fuel: Sourced(Fuel::Petrol),
            exhaust: ExhaustSpec {
                notes_hz: Sourced([40.0, 80.0, 160.0]),
                silenced: Sourced(false),
                nodes: vec!["Exhaust".to_owned()],
            },
            fans: vec!["Fan".to_owned()],
            rated_rpm: Sourced(1800.0),
            torque_curve: Sourced(vec![
                (600.0, 1650.0),
                (1100.0, 2200.0),
                (1700.0, 1950.0),
                (1800.0, 0.0),
            ]),
            drag_fraction: Sourced(0.25),
            // Fixture: six kg m² resolves this curve's idle catch (DERIVED minimum about 0.83).
            // Clutch capacity is about 1.3 times the fixture peak torque.
            inertia_kgm2: Sourced(6.0),
            clutch_capacity_nm: Sourced(2860.0),
        },
        gearbox: GearboxSpec {
            forward_speeds_kmh: Sourced(vec![8.0, 12.7, 20.4, 32.6, 52.2]),
            reverse_speeds_kmh: Sourced(vec![8.0]),
            launch_gears: Sourced(4),
            max_step: Sourced(3),
            shift_secs: Sourced(0.31),
        },
        sings: Sourced(Sings::WithCrank(NonZeroU32::MIN)),
        steering: SteeringSpec::Geared {
            radii: Sourced(vec![
                (3.0, 8.9),
                (4.8, 14.2),
                (7.7, 22.8),
                (12.3, 36.4),
                (19.7, 58.3),
            ]),
            reverse_radii: Sourced(vec![(3.0, 8.9)]),
            capacity: Sourced(240_000.0),
            radius_rounding_share: Sourced(0.01),
            neutral_hold: None,
        },
        brakes: BrakesSpec {
            rating: BrakeRating::Capacity(Sourced(120_000.0)),
            static_factor: Sourced(1.6),
        },
    };
    let fp = lab_fp();
    FixtureDrivetrain {
        spec,
        mount: DriveMount {
            sprocket_radius_m: 0.34,
            half_tread_m: 1.25,
            belt_inertia: fp.inertia,
            mass_kg: 2.0 * fp.grip.side_weight / super::derive::G,
        },
    }
}

/// FIXTURE DATA: per-side belt inertia (kg) at the scale the shipped sheet's construction sum
/// derives (DERIVED 4,749.86 kg, `reflected-track-inertia.md`), rounded. The arithmetic tests
/// assert gear choices at this coupling; none is a pass condition on the shipped vehicle.
pub(crate) const TIGER_BELT_INERTIA: f32 = 4_750.0;

/// FIXTURE DATA: the sheet the arithmetic fixtures below take their curve, ladder and mass from. It
/// is named, not dealt: [`TIGER_BELT_INERTIA`] and the mount are at its scale.
fn tiger_spec() -> crate::spec::TankSpec {
    crate::kind::shipped()
        .named("tiger_1/1942")
        .unwrap_or_else(|unknown| panic!("the drive fixtures: {unknown}"))
        .sheet()
        .clone()
}

/// Fixture: the shipped sheet's drivetrain on geometry at the sheet's scale, not its measured or
/// derived one, so arithmetic tests exercise an authored curve and ladder without the ECS.
pub(crate) fn tiger_drivetrain() -> FixtureDrivetrain {
    let spec = tiger_spec();
    FixtureDrivetrain {
        mount: DriveMount {
            sprocket_radius_m: 19.0 * 0.130 / std::f32::consts::TAU,
            half_tread_m: 1.4904,
            belt_inertia: TIGER_BELT_INERTIA,
            mass_kg: spec.mass,
        },
        spec: spec.track.powertrain.transmission,
    }
}

pub(crate) fn tiger_tp() -> TransmissionParams {
    tiger_drivetrain()
        .admit()
        .expect("the shipped drivetrain must be valid")
}

/// Fixture: a lighter three-speed drivetrain with its own curve, ratios and capacities.
pub(crate) fn compact_drivetrain() -> (FixtureConstruction, TransmissionParams) {
    let (fp, drivetrain) = compact_sheet();
    let tp = drivetrain
        .admit()
        .expect("the compact drivetrain must be valid");
    (fp, tp)
}

/// Fixture: [`compact_drivetrain`] before admission, on its own mount.
pub(crate) fn compact_sheet() -> (FixtureConstruction, FixtureDrivetrain) {
    let spec = compact_spec();
    let ground = ground();
    let mut fp = lab_fp();
    fp.inertia = 3000.0; // Fixture belt inertia, independent of the contact composition's geometry.
    fp.ground_grip = ground.grip;
    fp.grip = forces::GripParams {
        track: spec.track.friction(),

        nominal_pressure_kpa: forces::rolling_reference_kpa(),
        side_weight: spec.mass * super::derive::G / 2.0,
        belt_weight: spec.track.belt_mass() as f32 * super::derive::G,
        hull_coupling: 1.0, // Fixture point-mass hull.
    };
    let mount = DriveMount {
        sprocket_radius_m: 0.3,
        half_tread_m: 1.0,
        belt_inertia: fp.inertia,
        mass_kg: spec.mass,
    };
    (
        fp,
        FixtureDrivetrain {
            spec: spec.track.powertrain.transmission,
            mount,
        },
    )
}

/// Fixture: the lab's engine and gearbox under side clutches. In first gear one of them passes less
/// than the main clutch does and both together more (DERIVED 160 and 320 kN against 243 kN).
pub(crate) fn side_clutch_drivetrain() -> (FixtureConstruction, TransmissionParams) {
    (lab_fp(), side_clutched_lab(160_000.0))
}

/// Fixture: the lab under side clutches passing `clutch_n` of belt force each; a side brake is worth
/// about a quarter of the lab's weight.
pub(crate) fn side_clutched_lab(clutch_n: f32) -> TransmissionParams {
    let mut drivetrain = lab_drivetrain();
    drivetrain.spec.steering = SteeringSpec::ClutchBrake {
        clutch_capacity: Sourced(clutch_n),
    };
    drivetrain.spec.brakes.rating = BrakeRating::Capacity(Sourced(61_000.0));
    drivetrain
        .admit()
        .expect("the side-clutch drivetrain must be admitted")
}

/// Fixture: a tick with no sampled ground load, which the contact solve alone loads, and no
/// operator, task service or engine, its axes neutral; `condition` is the transmission's.
pub(crate) fn unpowered_contact_tick(
    fp: &DriveConstruction,
    tp: &TransmissionParams,
    transmission: TransmissionState,
    speeds: [f32; 2],
    condition: f32,
) -> super::transmission::DriveTick {
    super::transmission::DriveTick::new(
        fp,
        tp,
        super::transmission::DriveState {
            transmission,
            speeds,
            phases: [0.0; 2],
        },
        &TransmissionInput {
            supply: DriveSupply {
                control_authority: false,
                task_rate: 0.0,
                engine_in_action: false,
                transmission_condition: condition,
            },
            ..input(0.0, 0.0, speeds, [0.0; 2])
        },
    )
}

pub(crate) fn class_drivetrains() -> [(FixtureConstruction, TransmissionParams); 4] {
    [
        (lab_fp(), lab_tp()),
        (grade_fixture_fp(), tiger_tp()),
        compact_drivetrain(),
        side_clutch_drivetrain(),
    ]
}

pub(crate) fn input(
    throttle: f32,
    steer: f32,
    speeds: [f32; 2],
    reactions: [f32; 2],
) -> TransmissionInput {
    TransmissionInput {
        supply: DriveSupply::WHOLE,
        intent: DriveIntent::Axes(DriveAxes { throttle, steer }),
        throttle,
        steer,
        speeds,
        reactions,
        // Fixture: reactions that do not move with belt speed.
        reaction_slopes: [0.0; 2],
        rolling: [0.0; 2],
        // Fixture: the Driver has felt nothing, so it neither chooses a gear nor engages one from
        // rest; a launch reads `felt_at_rest`, Driver policy `driver_input`.
        sensed: None,
    }
}

/// Fixture: a hull that its belts carry, for a test whose belts must move the tank and answer to it. It
/// is on the level and rolls freely unless the test gives it a slope or a rolling resistance. The Driver
/// reads it through its own ledger, to that ledger's rounding ([`PEDAL_ROUNDING`]). Each belt
/// grips in proportion to its slip up to half the grip; the hull turns about its centre with its mass a
/// half-tread out, against a seventh of the grip.
pub(crate) struct RidingHull {
    /// Its centre's speed (m/s), and what its turning adds at the left belt and takes at the right.
    pub(crate) speed: f32,
    pub(crate) turning: f32,
    mass_kg: f32,
    pub(crate) grip_n: f32,
    /// What a slope takes along its heading, against forward travel (N).
    pub(crate) slope_n: f32,
    /// The ground's rolling resistance, the hull's and the belts' share of it together (N).
    pub(crate) rolling_n: f32,
    pub(crate) belts: [f32; 2],
    pub(crate) supply: DriveSupply,
    /// What its belts pushed over the last tick (N).
    pushed: [f32; 2],
    /// The Driver's ledger, which finds the hull as it began, held so for a window.
    sense: Option<DriverSense>,
}

/// Resolution: the pedal a foot gives back to the f32 rounding of a ledger's reading, at most: some
/// newtons of the hull's own acceleration against the hundreds of kilonewtons its brakes take.
pub(crate) const PEDAL_ROUNDING: f32 = 1e-4;

impl RidingHull {
    pub(crate) fn new(fp: &FixtureConstruction, speed: f32) -> Self {
        let weight = 2.0 * fp.grip.side_weight;
        Self {
            speed,
            turning: 0.0,
            mass_kg: weight / super::derive::G,
            grip_n: fp.ground_grip * weight,
            slope_n: 0.0,
            rolling_n: 0.0,
            belts: [speed; 2],
            supply: DriveSupply::WHOLE,
            pushed: [0.0; 2],
            sense: None,
        }
    }

    /// The Driver's reading of this tick, the ground's rolling taking `rolled` (N) off the hull.
    fn feel(&mut self, tp: &TransmissionParams, rolled: f32) -> Option<Sensed> {
        let ahead = Vec3::NEG_Z;
        let hull = FeltHull::of(
            Quat::IDENTITY,
            ahead * self.speed,
            Vec3::NEG_Y * self.turning,
            self.mass_kg,
            [-1.0, 1.0], // A metre either side, so the turning's rate is the speed it adds.
        );
        let (belts, grip) = (0.5 * (self.belts[0] + self.belts[1]), 0.5 * self.grip_n);
        let rolling = self.rolling_n;
        let tick = |sense: &mut DriverSense, pushed: [f32; 2]| {
            let contacts = Contacts {
                soft: [Vec3::ZERO; 2],
                grip: [0.0; 2],
                rolling: -ahead * rolled,
                rolling_budget: -ahead * rolling,
                hard: pushed.map(|push| {
                    Some(HardReaction {
                        friction: ahead * push,
                        grip,
                    })
                }),
            };
            sense.tick(hull, belts, contacts, crate::sim_tick::SIM_STEP.dt())
        };
        let sense = self.sense.get_or_insert_with(|| {
            self.pushed = [0.5 * (self.slope_n + rolled); 2];
            let mut sense = DriverSense::for_cut(tp.shift_ticks);
            for _ in 0..=tp.shift_ticks.get() {
                tick(&mut sense, self.pushed);
                sense.drove(&TransmissionReport::default());
            }
            sense
        });
        tick(sense, self.pushed)
    }

    /// One tick of the Driver and the drivetrain under `throttle` and `steer`, and of the hull.
    pub(crate) fn drive(
        &mut self,
        fp: &FixtureConstruction,
        tp: &TransmissionParams,
        state: &mut TransmissionState,
        throttle: f32,
        steer: f32,
    ) -> TransmissionReport {
        let dt = crate::sim_tick::SIM_STEP.dt();
        // Half of what would carry the whole hull to a belt's speed within the tick.
        let slope = 0.5 * self.mass_kg / dt;
        let slip = [
            self.belts[0] - self.speed - self.turning,
            self.belts[1] - self.speed + self.turning,
        ];
        let most = 0.5 * self.grip_n;
        let reactions = slip.map(|slip| (slope * slip).clamp(-most, most));
        let mut inp = input(throttle, steer, self.belts, reactions);
        inp.supply = self.supply;
        inp.reaction_slopes = reactions.map(|force| if force.abs() < most { slope } else { 0.0 });
        let rolled = forces::rolling_resistance(self.rolling_n, self.speed);
        inp.rolling = [0.5 * (self.rolling_n - rolled.abs()); 2];
        inp.sensed = self.feel(tp, rolled);
        let report = step(fp, tp, state, &inp);
        (self.sense.as_mut().expect("felt this tick")).drove(&report);
        let push = [0, 1].map(|i| {
            reactions[i] + inp.reaction_slopes[i] * (report.next_speeds[i] - self.belts[i])
        });
        self.pushed = push;
        self.belts = report.next_speeds;
        self.speed += (push[0] + push[1] - self.slope_n - rolled) / self.mass_kg * dt;
        let turned = self.turning + (push[0] - push[1]) / self.mass_kg * dt;
        let resisted = self.grip_n / 7.0 / self.mass_kg * dt;
        self.turning = turned.signum() * (turned.abs() - resisted).max(0.0);
        report
    }
}

pub(crate) fn fresh(tp: &TransmissionParams) -> TransmissionState {
    TransmissionState {
        park: false,
        ..TransmissionState::from_spec(tp)
    }
}

/// Fixture: `gear` launched and driven through its held clutch, the crank at `omega_e` (rad/s).
pub(crate) fn locked_in(tp: &TransmissionParams, gear: u8, omega_e: f32) -> TransmissionState {
    TransmissionState {
        gear,
        clutch: ClutchState::In,
        launch: LaunchState::Locked,
        omega_e,
        ..fresh(tp)
    }
}

/// Fixture: nominal 57-tonne construction and its derived 4,750 kg reflected belt.
pub(crate) fn grade_fixture_fp() -> FixtureConstruction {
    let mut fp = lab_fp();
    fp.inertia = TIGER_BELT_INERTIA;
    fp.grip.side_weight = tiger_spec().mass * super::derive::G / 2.0;
    fp
}

/// Fixture Driver reading for Driver-policy tests: a hull riding its belts at `speed` and
/// meeting `load` along its heading (forward positive), independent of dynamic belt reactions,
/// so acceleration cannot manufacture a gear change, on ground that grips beyond any gear's pull.
pub(crate) fn driver_input(speed: f32, load: f32, command: f32) -> TransmissionInput {
    let mut inp = input(command, 0.0, [speed; 2], [0.0; 2]);
    inp.sensed = Some(Sensed::steady(speed, load, f32::INFINITY));
    inp
}

/// Fixture: a pedal whose own fuel nets nothing at any crank speed on [`DriveSupply::WHOLE`],
/// derived from the engine's parameters, so an engine retune moves it and keeps it braking. At
/// command `p` the crank nets `p·T + s·c·D − D` (`transmission::engine_torques`): the curve `T` at
/// most its peak `P`, the governor's cut `c` at most one, the release `s` the smoothstep of `p`
/// over `drag_throttle_release` `r`, and the motoring drag `D` at least its Coulomb base `b·f·P`
/// (`motoring_drag_base_share` `b`, `drag_fraction` `f`). Half the lesser of `b·f` and `r` keeps
/// `s` at most `s(½) = ½`, so the net is at most `P·(p − b·f/2) ≤ 0` (DERIVED).
pub(crate) fn braking_pedal(tp: &TransmissionParams) -> f32 {
    0.5 * (motoring_drag_base_share() * tp.drag_fraction).min(drag_throttle_release())
}

/// The fixture reading a Driver-policy input carries.
pub(crate) fn felt(inp: &TransmissionInput) -> Sensed {
    inp.sensed
        .expect("a Driver-policy fixture carries a reading")
}

/// Fixture oracle: enumerate the declared straight-launch domain using the separately pinned
/// crank/cap force price, viable at or above the felt resistance. This never consults the selector.
pub(crate) fn affordable_launch(
    tp: &TransmissionParams,
    inp: &TransmissionInput,
    command: f32,
) -> Option<u8> {
    (1..=tp.launch_gears.min(tp.gears_fwd.len() as u8))
        .rev()
        .find(|&gear| {
            price_driver_force(
                tp,
                inp.supply,
                0.0,
                tp.gears_fwd[usize::from(gear - 1)],
                command,
                ClutchState::Slip,
            ) >= felt(inp).resistance
        })
}
