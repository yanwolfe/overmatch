const DT: f32 = crate::sim_tick::SIM_STEP.dt();

/// The crank inertia (kg m²) that resolves a unit torque slope (N m per rpm) over the solver
/// interval the load gate certifies: `h / RPM_TO_RAD`, restated from the gate's inequality
/// `h·|dT/dω| ≤ J`.
fn inertia_per_slope() -> f32 {
    crate::sim_tick::SIM_STEP.solver_dt() / RPM_TO_RAD
}

use super::super::contact::forces;
use super::super::drive::DriveAxes;
use super::super::drive_fixture::{step, *};
use super::super::driver::Sensed;
use super::*;

/// Crank plus belt kinetic energy, J.
fn kinetic_energy(tp: &TransmissionParams, fp: &FixtureConstruction, state: &DriveState) -> f64 {
    0.5 * f64::from(tp.engine_inertia) * f64::from(state.transmission.omega_e).powi(2)
        + state
            .speeds
            .into_iter()
            .map(|v| 0.5 * f64::from(fp.inertia) * f64::from(v).powi(2))
            .sum::<f64>()
}

/// The steering gear of a fixture that has one.
fn gear_of(tp: &TransmissionParams) -> &steering::Geared {
    let Steering::Geared(gear) = &tp.steering else {
        panic!("the fixture steers by gears")
    };
    gear
}

/// The gearbox brake's latch on the belts' mean, set.
const HELD: SteerState = SteerState::Geared {
    detent: None,
    neutral_hold: true,
};

/// Fixture: the Driver has felt a hull at rest meeting nothing, on ground that grips beyond any
/// gear's pull. From an open clutch it launches in its highest launch gear; once engaged, no gear
/// launches with more than the one it holds, so no gear changes.
fn felt_at_rest(mut inp: TransmissionInput) -> TransmissionInput {
    inp.sensed = Some(Sensed::steady(0.0, 0.0, f32::INFINITY));
    inp
}

/// Fixture: `felt_at_rest` with belts that meet no ground, which gives them no grip to carry a
/// pull, so no gear offers more than the gear engaged.
fn felt_free_at_rest(mut inp: TransmissionInput) -> TransmissionInput {
    inp.sensed = Some(Sensed::steady(0.0, 0.0, 0.0));
    inp
}

/// The HUD readout reports the CRANK STATE ω_e directly — the state IS the
/// display. Freshly constructed, it reads idle; driving in reverse it reads the
/// crank's geared speed with the R label; back-driven forward while in R, the crank cannot
/// follow the negative shaft — the stall guard keeps ω_e
/// idle-ish, and the readout shows exactly that state, never a fake forward rpm. Until the Driver
/// chooses a gear it names none, not the one the state still holds, nor that gear's radius beside an
/// engaged detent.
#[test]
fn readout_reports_crank_state() {
    let (fp, tp) = (lab_fp(), lab_tp());
    // Spawn-constructed, never stepped: idle.
    let st = TransmissionState {
        reverse: true,
        launch: LaunchState::Locked,
        ..fresh(&tp)
    };
    let r = readout(&st, &tp);
    assert_eq!(r.gear_label.as_deref(), Some("R1"));
    assert_eq!(
        r.rpm, tp.engine.idle_rpm,
        "fresh spec state must read authored idle"
    );
    let unchosen = TransmissionState {
        steer: SteerState::Geared {
            detent: Some(Detent::Tight),
            neutral_hold: false,
        },
        ..fresh(&tp)
    };
    assert_eq!(readout(&unchosen, &tp).gear_label, None);
    let turn = Turn::Ungeared {
        detent: Detent::Tight,
    };
    assert_eq!(tp.turn(&unchosen), turn);
    // Fixture: reverse crank rotation, independent of the selected ladder.
    let backward = TransmissionState {
        omega_e: -tp.engine.idle_rpm * RPM_TO_RAD,
        ..st
    };
    assert_eq!(readout(&backward, &tp).rpm, -tp.engine.idle_rpm);
    // Driving in reverse at a steady R1 speed: the lock puts the crank AT the geared
    // speed of the belt the transmission itself integrated (`k·s·m_next` — with this
    // harness holding the INPUT speeds externally, the belt it computes each tick sits
    // `k·τ_free·dt/I_m` above the held value, and the crank rides THAT belt exactly).
    let mut st = TransmissionState {
        reverse: true,
        launch: LaunchState::Locked,
        ..fresh(&tp)
    };
    let mut rep = TransmissionReport::default();
    for _ in 0..crate::sim_tick::seconds(1) {
        rep = step(
            &fp,
            &tp,
            &mut st,
            &input(-1.0, 0.0, [-2.0, -2.0], [0.0, 0.0]),
        );
    }
    let r = readout(&st, &tp);
    assert_eq!(r.gear_label.as_deref(), Some("R1"));
    let m_next = (rep.next_speeds[0] + rep.next_speeds[1]) / 2.0;
    let geared = -m_next * tp.gears_rev[0] / tp.sprocket_radius / RPM_TO_RAD;
    assert!(
        geared > tp.engine.idle_rpm && (r.rpm - geared).abs() < 25.0,
        "driving in reverse, the crank readout must sit at the geared rpm of the \
             integrated belt ({geared:.0}), got {:.0}",
        r.rpm
    );
    // Back-driven while in R (rolling forward, shaft < 0): the crank never follows —
    // the stall guard bounds it at idle − engine_control().idle_guard_band_rpm.value, and the readout shows
    // the honest idle-ish crank, not a fake geared rpm.
    let mut st = TransmissionState {
        reverse: true,
        launch: LaunchState::Locked,
        ..fresh(&tp)
    };
    for _ in 0..crate::sim_tick::seconds(1) {
        step(
            &fp,
            &tp,
            &mut st,
            &input(-1.0, 0.0, [2.0, 2.0], [-40_000.0, -40_000.0]),
        );
    }
    let r = readout(&st, &tp);
    assert_eq!(r.gear_label.as_deref(), Some("R1"));
    assert!(
        r.rpm >= tp.engine.idle_rpm - engine_control().idle_guard_band_rpm.value - 1.0
            && r.rpm <= tp.engine.governed_rpm,
        "a back-driven R shaft must read the idle-ish crank (≥ idle − band), got {:.0}",
        r.rpm
    );
}

/// The brake hold: a rolling tank brakes to a stop and stays parked, never through zero into
/// reverse, on a FIXTURE downhill pull well inside both brake capacities. The repair and the
/// Battle's command hold rely on it (`track::sim::open_drivetrains`); the same input with the brakes
/// released keeps rolling, so a hold that only zeroes the command fails.
#[test]
fn brake_hold_stops_a_rolling_tank_and_parks_it() {
    let (fp, tp) = (lab_fp(), lab_tp());
    // FIXTURE: 6 m/s in gear 4, a 5 kN-per-side downhill pull.
    let initial_speed = 6.0;
    let load = 5_000.0;
    let fixture = input(0.0, 0.0, [initial_speed; 2], [-load; 2]);
    // DERIVED: the foot's full travel, whose net impulse only brakes, then per-side momentum
    // divided by net whole-brake impulse per tick, each rounded up; one further tick lets the
    // Driver latch park after the belt lands at rest.
    let stop_deadline = (brake_apply_s() / DT).ceil() as usize
        + (fp.inertia * initial_speed / ((tp.brake_capacity_n - load) * DT)).ceil() as usize
        + 1;
    // DERIVED: one stopping window followed by an equally long parked window.
    let trace_budget = 2 * stop_deadline;
    let run = |brake: bool| {
        let mut st = TransmissionState {
            gear: 4,
            ..fresh(&tp)
        };
        let mut speeds = fixture.speeds;
        let mut trace = Vec::new();
        for _ in 0..trace_budget {
            let inp = TransmissionInput {
                supply: DriveSupply::WHOLE,
                intent: if brake {
                    DriveIntent::Brake
                } else {
                    DriveIntent::Axes(DriveAxes::default())
                },
                speeds,
                ..fixture
            };
            speeds = step(&fp, &tp, &mut st, &inp).next_speeds;
            trace.push((speeds, st.park));
        }
        trace
    };
    let held = run(true);
    let stopped = held
        .iter()
        .position(|(speeds, park)| *park && speeds.iter().all(|v| v.abs() < park_engage_speed()))
        .expect("the brake hold must bring the tank to a parked rest");
    assert!(
        stopped < stop_deadline,
        "the brake hold took {stopped} ticks to park; derived deadline {stop_deadline}"
    );
    for (tick, (speeds, park)) in held.iter().enumerate().skip(stopped) {
        assert!(
            *park && speeds.iter().all(|v| v.abs() < park_engage_speed()),
            "tick {tick}: a held tank stays parked, got {speeds:?}"
        );
    }
    assert!(
        held.iter()
            .all(|(speeds, _)| speeds.iter().all(|v| *v > -park_engage_speed())),
        "the brake hold never drives the belt through zero"
    );
    let coasting = run(false);
    let (speeds, _) = coasting[stopped];
    assert!(
        speeds.iter().all(|v| *v > 1.0),
        "a released command coasts: the hold must be the brakes, got {speeds:?}"
    );
}

/// Releasing steer centers the steering row at zero belt difference. With no
/// ground reactions the row alone must arrest the pivot, so the driver's released stick
/// cannot leave the vehicle turning indefinitely.
#[test]
fn steer_release_arrests_pivot() {
    let (fp, tp) = (lab_fp(), lab_tp());
    let mut st = fresh(&tp);
    let mut speeds = [0.0f32; 2];
    // Spin up a standstill pivot (zero reactions — the worst case: nothing external
    // ever damps the belts).
    for _ in 0..crate::sim_tick::seconds(1) {
        let rep = step(&fp, &tp, &mut st, &input(0.0, 1.0, speeds, [0.0, 0.0]));
        speeds = rep.next_speeds;
    }
    let d0 = (speeds[0] - speeds[1]) / 2.0;
    assert!(d0 > 0.0, "the fixture must actually pivot (d = {d0})");
    // The difference row applies half its impulse to each belt: stopping impulse is 2 I d.
    let stop_ticks = (2.0 * fp.inertia * d0 / (gear_of(&tp).capacity_n * DT)).ceil() as usize + 1;
    let mut previous = d0;
    for _ in 0..stop_ticks {
        let rep = step(&fp, &tp, &mut st, &input(0.0, 0.0, speeds, [0.0, 0.0]));
        speeds = rep.next_speeds;
        let difference = (speeds[0] - speeds[1]) / 2.0;
        assert!(
            difference >= 0.0 && difference <= previous,
            "released pivot must decay without reversal"
        );
        if difference == 0.0 {
            return;
        }
        previous = difference;
    }
    panic!("released pivot must reach rest");
}

/// A parked stop on unequal ground shares load through the neutral differential. The total
/// fits both brakes but exceeds one side's static capacity; independent stops must fail here.
#[test]
fn two_parked_brakes_share_a_neutral_stop_from_exact_rest() {
    let (fp, tp) = (lab_fp(), lab_tp());
    let static_cap = tp.brake_capacity_n * tp.brake_static_factor;
    // Fixture: uneven ground pulls, with their mean inside the pair's capacity.
    let mut inp = input(0.0, 0.0, [0.0; 2], [1.15 * static_cap, 0.65 * static_cap]);
    inp.reaction_slopes = [0.05, 0.8].map(|share| share * fp.inertia / DT);
    let mut state = fresh(&tp);
    let report = step(&fp, &tp, &mut state, &inp);
    assert_eq!(
        report.next_speeds, [0.0; 2],
        "the differential must share the parked load"
    );
    assert_eq!(
        report.held, [true; 2],
        "both parked surfaces must report rest"
    );
    // Fixture: the same construction with insufficient steering transfer cannot share the load.
    let mut limited = tp;
    let Steering::Geared(gear) = &mut limited.steering else {
        panic!("the lab steers by gears")
    };
    gear.capacity_n = 0.01 * static_cap;
    let report = step(&fp, &limited, &mut fresh(&limited), &inp);
    assert!(
        report.next_speeds.iter().any(|v| *v != 0.0),
        "sharing must respect steering capacity"
    );
}

/// The L600 constraint converges to the geared ratio: under sustained throttle + tight
/// steer with no ground reaction, d/|m| lands on κ_tight of the active gear.
#[test]
fn l600_constraint_holds_geared_ratio() {
    let (fp, tp) = (lab_fp(), lab_tp());
    let mut st = fresh(&tp);
    let mut speeds = [0.0f32; 2];
    let mut last = TransmissionReport::default();
    // Fixture: six seconds of sustained drive.
    for _ in 0..crate::sim_tick::seconds(6) {
        let inp = felt_at_rest(input(0.5, 1.0, speeds, [0.0, 0.0]));
        last = step(&fp, &tp, &mut st, &inp);
        speeds = last.next_speeds;
    }
    assert!(
        matches!(
            tp.turn(&st),
            Turn::Radius {
                detent: Detent::Tight,
                ..
            }
        ),
        "|steer| = 1 must engage the tight detent"
    );
    let m = (speeds[0] + speeds[1]) / 2.0;
    let d = (speeds[0] - speeds[1]) / 2.0;
    assert!(m > 0.5, "the tank must be driving (m = {m})");
    let kappa = gear_of(&tp).crank_ratio.0 * tp.ratio(false, last.gear) / tp.sprocket_radius;
    let ratio = d / m.abs();
    assert!(
        (ratio - kappa).abs() < 0.01 * kappa.max(0.05),
        "d/m = {ratio} must hold κ_tight = {kappa} (gear {})",
        last.gear
    );
}

/// External load can drive belts past the engine's governed speed. The contact law and
/// mechanical over-rev guard rely on receiving that motion instead of a clipped speed;
/// a speed-clamp mutant would discard the impulse this fixture applies during a shift.
#[test]
fn an_external_load_can_drive_belts_past_governed_speed() {
    let (fp, tp) = (lab_fp(), lab_tp());
    for reverse in [false, true] {
        let direction = if reverse { -1.0 } else { 1.0 };
        let speed = direction * 2.0 * tp.governed_speed(reverse);
        let mut state = TransmissionState {
            reverse,
            shift_ticks: 2,
            ..fresh(&tp)
        };
        // FIXTURE DATA: equal downhill reactions increase the signed speed while declutched.
        let reaction = -direction * 10_000.0;
        let report = step(
            &fp,
            &tp,
            &mut state,
            &input(0.0, 0.0, [speed; 2], [reaction; 2]),
        );
        assert!(
            report
                .next_speeds
                .iter()
                .all(|next| direction * next > direction * speed)
        );
    }
}

/// A wide steering detent adds a differential to the mean speed at top-gear cruise.
/// The outer belt must keep that differential, even beyond the ladder's governed mean speed;
/// contact traction relies on the transmission preserving both axes.

#[test]
fn top_gear_wide_steer_preserves_the_outer_belt_differential() {
    let tp = lab_tp();
    let fp = lab_fp();

    let top = tp.gears_fwd.len() - 1;
    let cruise_m = 0.999 * tp.governed_speed(false);
    let omega_e = cruise_m * tp.gears_fwd[top] / tp.sprocket_radius;
    let mut st = locked_in(&tp, (top + 1) as u8, omega_e);
    let wide = detents().wide_travel();
    let rep = step(
        &fp,
        &tp,
        &mut st,
        &input(1.0, wide, [cruise_m, cruise_m], [0.0, 0.0]),
    );

    assert!(
        matches!(
            tp.turn(&st),
            Turn::Radius {
                detent: Detent::Wide,
                ..
            }
        ),
        "a steer between the thresholds engages the WIDE detent"
    );
    let m = (rep.next_speeds[0] + rep.next_speeds[1]) / 2.0;
    let d = (rep.next_speeds[0] - rep.next_speeds[1]) / 2.0;
    // The tie couples the differential to the crank, not to the belts' mean. The radius that ratio
    // makes is the table's, refused at load past its rounding share.
    let expected_d = gear_of(&tp).crank_ratio.1 * st.omega_e;
    assert!(
        rep.next_speeds[0] > tp.governed_speed(false),
        "top-gear WIDE outer belt must exceed the {limit} m/s mean-axis limit by its kinematic \
             differential (belts {:?}, m {m}, d {d})",
        rep.next_speeds,
        limit = tp.governed_speed(false),
    );
    let outer_excess = rep.next_speeds[0] - m;
    // Resolution: f32 rounding of the end speeds.
    assert!(
        (d - expected_d).abs() <= 1e-4 * expected_d
            && (outer_excess - expected_d).abs() <= 1e-4 * expected_d,
        "top-gear WIDE must preserve outer = m + d with d coupled to the crank \
             (d {d}, outer excess {outer_excess}, expected {expected_d})"
    );
}

/// The player must not get reversed steering when equal ground reactions take the mean
/// through rest. Fixture: a paid interruption and sufficient reaction to force rollback.
#[test]
fn steering_does_not_reverse_when_the_mean_crosses_rest() {
    let (fp, tp) = (lab_fp(), lab_tp()); // The paid cut and released park isolate steering.
    let mut st = TransmissionState {
        shift_ticks: 5,
        ..fresh(&tp)
    };
    let (m0, d0) = (0.100f32, 0.043);
    let inp = input(0.5, 1.0, [m0 + d0, m0 - d0], [250_000.0, 250_000.0]);
    let rep = step(&fp, &tp, &mut st, &inp);
    let m_next = (rep.next_speeds[0] + rep.next_speeds[1]) / 2.0;
    let d_next = (rep.next_speeds[0] - rep.next_speeds[1]) / 2.0;
    assert!(
        m_next < 0.0,
        "the scenario must actually cross zero (m {m0} -> {m_next})"
    );
    assert!(
        d_next > -1e-4,
        "positive steer must not produce a flipped (negative) belt difference across \
             the crossing (d {d0} -> {d_next})"
    );
}

/// Static breakaway and dynamic dissipation are separate capacities. A parked belt inside the
/// multiplied static capacity holds EXACTLY (v̇ = 0, bit-zero); demand past it back-drives.
#[test]
fn brake_capacity_breach_backdrives() {
    let (fp, tp) = (lab_fp(), lab_tp());
    let mut st = fresh(&tp);
    // Fixture demand between the moving and static capacities, at zero command and speed.
    let r_in = (1.0 + tp.brake_static_factor) / 2.0 * tp.brake_capacity_n;
    let rep = step(
        &fp,
        &tp,
        &mut st,
        &input(0.0, 0.0, [0.0, 0.0], [r_in, r_in]),
    );
    assert_eq!(
        rep.next_speeds,
        [0.0, 0.0],
        "inside static capacity the parked brake holds exactly"
    );
    assert_eq!(
        rep.held, [true; 2],
        "rigid contact consumers need an exact hold verdict"
    );
    let r_out = (tp.brake_static_factor + 1.0) * tp.brake_capacity_n;
    let rep = step(
        &fp,
        &tp,
        &mut st,
        &input(0.0, 0.0, [0.0, 0.0], [r_out, r_out]),
    );
    assert_eq!(
        rep.held, [false; 2],
        "a brake beyond capacity cannot hold a rigid face"
    );
    assert!(
        rep.next_speeds[0] < 0.0 && rep.next_speeds[1] < 0.0,
        "slope demand past static capacity must back-drive the belt (got {:?})",
        rep.next_speeds
    );
}

/// The parking brake settles creep instead of freezing it. Using `B = clamp(R − Q, ±cap)`
/// at a small positive belt speed with `R > Q` would set
/// `v̇ = 0` exactly — positive brake work cancelling grip and drag, preserving creep
/// forever. The stop-force law lands the belt at zero.
#[test]
fn parking_brake_settles_creep() {
    let (fp, tp) = (lab_fp(), lab_tp());
    let mut st = TransmissionState {
        park: true,
        ..fresh(&tp)
    };
    // Fixture: input speeds in m/s and ground reactions in N.
    let rep = step(
        &fp,
        &tp,
        &mut st,
        &input(0.0, 0.0, [0.03, 0.03], [20_000.0, 20_000.0]),
    );
    for v in rep.next_speeds {
        assert_eq!(
            v, 0.0,
            "a stuck brake supplies an exactly stationary surface"
        );
    }
}

/// A capacity breach retains the lever and its dynamic resistance at every slide speed.
/// Static breakaway capacity applies only when a belt starts exactly at rest.
#[test]
fn parking_brake_stays_saturated_past_breach() {
    let (fp, tp) = (lab_fp(), lab_tp());
    let mut st = fresh(&tp);
    // Fixture: exceed static capacity by a positive tenth of the dynamic rating.
    let breach_margin = 0.1 * tp.brake_capacity_n;
    let r_breach = tp.brake_static_factor * tp.brake_capacity_n + breach_margin;
    let mut speeds = [0.0f32; 2];
    let mut last = TransmissionReport::default();
    // Fixture: half a second of slide.
    for _ in 0..crate::sim_tick::ticks(std::time::Duration::from_millis(500)) {
        let inp = input(0.0, 0.0, speeds, [r_breach, r_breach]);
        last = step(&fp, &tp, &mut st, &inp);
        assert!(!last.driving, "released clutch cannot supply drive");
        speeds = last.next_speeds;
    }
    assert!(
        st.park,
        "the latch must not release without a drive command"
    );
    assert!(
        speeds[0] < -park_engage_speed(),
        "the breach must back-drive the belt well past the at-rest static regime \
             (speed = {})",
        speeds[0]
    );
    for side in last.forces {
        assert!(
            side >= tp.brake_capacity_n,
            "sliding past the breach, the sprocket force must still carry the full \
                 saturated brake opposing the slide (got {side}, brake capacity {})",
            tp.brake_capacity_n
        );
    }

    // Once moving, the result is bit-identical to a factor-1.0 fixture: the latch persists, but
    // its static multiplier is gone rather than becoming 192 kN/side dynamic braking.
    let moving = input(0.0, 0.0, [-(park_engage_speed() * 2.0); 2], [r_breach; 2]);
    let mut dynamic_tp = tp.clone();
    dynamic_tp.brake_static_factor = 1.0;
    let mut static_state = TransmissionState {
        park: true,
        ..fresh(&tp)
    };
    let mut dynamic_state = static_state;
    let static_report = step(&fp, &tp, &mut static_state, &moving);
    let dynamic_report = step(&fp, &dynamic_tp, &mut dynamic_state, &moving);
    assert_eq!(
        static_report.forces, dynamic_report.forces,
        "a moving latched slide must drop to dynamic brake capacity"
    );
    assert_eq!(
        static_report.next_speeds, dynamic_report.next_speeds,
        "the post-breach slide must be bit-identical to factor-1.0 dynamic braking"
    );
}

/// Coast intent: zero throttle at speed applies the DECLARED
/// compression-braking drag at the CRANK — the rising motoring curve
/// `engine_drag(ω)`, anchored at `drag_fraction × peak` mid-band — and it reaches the
/// belt only through the engaged coupling. With the belt speed HELD constant (this
/// harness feeds fixed speeds), the crank must be steady too, so the clutch transmits
/// the FULL drag torque AT the converged crank speed: the converged per-side force is
/// exactly `engine_drag(ω_converged) × G/r_s / 2` (the steady state is
/// coupling-law-invariant; only the transient shares drag with the crank's inertia).
/// Convergence takes a few ticks: the coupling's per-interval contraction factor is
/// `k²J/(I_m + k²J)` ≈ 0.22 in lab gear 3, plus the first ticks resolve the idle-speed
/// crank against the geared shaft at clutch capacity.
#[test]
fn coast_drag_reaches_belt_through_coupling() {
    let (fp, tp) = (lab_fp(), lab_tp());
    let mut st = TransmissionState {
        gear: 3,
        ..fresh(&tp)
    };
    // Mid-band speed for gear 3 (no shift decision interferes).
    let g3 = tp.gears_fwd[2];
    let v = 1_300.0 * RPM_TO_RAD * tp.sprocket_radius / g3;
    let mut rep = TransmissionReport::default();
    for _ in 0..crate::sim_tick::ticks(std::time::Duration::from_millis(500)) {
        rep = step(&fp, &tp, &mut st, &input(0.0, 0.0, [v, v], [0.0, 0.0]));
    }
    assert_eq!(st.gear, 3, "mid-band coast must not shift");
    let expect = -(engine_drag(&tp, st.omega_e) * g3 / tp.sprocket_radius) / 2.0;
    for side in rep.forces {
        assert!(
            (side - expect).abs() < 100.0,
            "converged coasting side force {side} N must be the declared drag share \
                 {expect} N through the coupling"
        );
    }
    // And the crank sits AT the geared speed (locked coast — the readout truth).
    let geared_rpm = v * g3 / tp.sprocket_radius / RPM_TO_RAD;
    let rpm = st.omega_e / RPM_TO_RAD;
    assert!(
        (rpm - geared_rpm).abs() < 25.0,
        "locked coast must carry the crank at the geared rpm ({geared_rpm:.0}), got {rpm:.0}"
    );
}

/// Motoring drag reads its construction-owned mid-band anchor and grows
/// with speed. The descent law relies on the slope; a flat or incorrectly anchored curve fails.
#[test]
fn motoring_drag_matches_its_anchor_and_grows_with_speed() {
    let tp = tiger_tp();
    let mid = (tp.engine.idle_rpm + tp.engine.governed_rpm) * 0.5;
    let d = |rpm: f32| engine_drag(&tp, rpm * RPM_TO_RAD);
    assert!((d(mid) - tp.peak_torque_nm * tp.drag_fraction).abs() < 0.001);
    assert!(d(tp.engine.idle_rpm) < d(mid));
    assert!(d(mid) < d(tp.engine.governed_rpm));
}

/// Rev-match across an upshift: the crank is continuous through the window, no solver interval
/// moving it further than its free torque and the clutch's capacity can, `(|τ_free| + τ_cap)·h/J`
/// (DERIVED from `J dω/dt = τ_free − τ_c` with `|τ_c| ≤ τ_cap`), and once the window closes the
/// held clutch keeps the crank on the geared speed of the belts. Fixture: belts that meet no
/// ground, carried from tick to tick, so nothing but the drivetrain moves them.
#[test]
fn rev_match_across_upshift_is_continuous() {
    let (fp, tp) = (lab_fp(), lab_tp());
    let g1 = tp.gears_fwd[0];
    let g2 = tp.gears_fwd[1];
    let v_warm = 1_600.0 * RPM_TO_RAD * tp.sprocket_radius / g1;
    let v_up = 1_780.0 * RPM_TO_RAD * tp.sprocket_radius / g1;
    let mut st = TransmissionState {
        launch: LaunchState::Locked,
        ..fresh(&tp)
    };
    // Warm to the geared point below the up band.
    for _ in 0..crate::sim_tick::ticks(std::time::Duration::from_millis(500)) {
        step(
            &fp,
            &tp,
            &mut st,
            &input(1.0, 0.0, [v_warm, v_warm], [0.0, 0.0]),
        );
    }
    st.gear = 2;
    st.shift_ticks = tp.shift_ticks.get();
    let mut speeds = [v_up; 2];
    let mut rep = TransmissionReport::default();
    // Fixture: the paid window, then one second of the closed clutch.
    for tick in 0..u32::from(tp.shift_ticks.get()) + crate::sim_tick::seconds(1) {
        let inp = input(1.0, 0.0, speeds, [0.0, 0.0]);
        rep = step_each(&fp, &tp, &mut st, &inp, |start, end, _, h| {
            let before = start.transmission.omega_e;
            // Fuel at full pedal bounds the free torque's drive, and drag its loss.
            let [fuel, catch, drag] = engine_torques(&tp, inp.supply, before, 1.0);
            let slew = f64::from(fuel + catch + drag + tp.clutch_capacity) * f64::from(h)
                / f64::from(tp.engine_inertia);
            // Resolution, DERIVED: the solve is f64 and only the end speed is published to
            // f32, within half an epsilon of its magnitude.
            let rounding = 0.5 * f64::from(f32::EPSILON * end.transmission.omega_e.abs());
            assert!(
                (f64::from(end.transmission.omega_e) - f64::from(before)).abs() <= slew + rounding,
                "tick {tick}: the crank moved {before} -> {} rad/s, past {slew} rad/s",
                end.transmission.omega_e
            );
        });
        speeds = rep.next_speeds;
    }
    assert_eq!(st.gear, 2, "the upshift must have committed");
    assert!(
        !rep.shifting && rep.locked,
        "the engaged clutch holds the crank"
    );
    let locked = g2 / tp.sprocket_radius * (speeds[0] + speeds[1]) / 2.0;
    // Resolution: the lock's product rounds once.
    assert!(
        (st.omega_e - locked).abs() <= f32::EPSILON * locked,
        "the held crank turns at {} rad/s against the belt's geared {locked} rad/s",
        st.omega_e
    );
}

/// Service braking cannot snap the crank beyond clutch capacity. Feasibility uses the final
/// belt state: a pre-brake `exact` decision could admit a snap that stop forces make infeasible.
/// DERIVED Fixture counterexample: 120 kN / 8 t / 32 Hz drops the belt by about 0.47 m/s per
/// tick; snapping the crank by about 40 rad/s would imply
/// `τ_free − Δω·J/dt ≈ −550 − 40·4·32 ≈ −5.7 kN·m` through a 2.86 kN·m clutch.
/// Each tick must instead obey `|Δω|·J/dt ≤ capacity + |τ_free|`; `engine_drag` supplies the
/// warmed crank's motoring torque.
#[test]
fn braking_never_teleports_crank_past_clutch_capacity() {
    let (fp, tp) = (lab_fp(), lab_tp());
    let dt = DT;
    let mut st = fresh(&tp);
    // Warm to a locked coast in gear 1 at m = 1.0 (held speeds).
    for _ in 0..crate::sim_tick::ticks(std::time::Duration::from_millis(500)) {
        step(&fp, &tp, &mut st, &input(0.0, 0.0, [1.0, 1.0], [0.0, 0.0]));
    }
    assert!(
        st.omega_e / RPM_TO_RAD > tp.engine.idle_rpm,
        "the warm-up must have locked the crank above idle"
    );
    // Full opposing throttle, CLOSED loop: the brake-driven belt drop must not drag
    // the crank faster than the clutch can physically pull it. The drag bound is the
    // rising motoring curve AT the warmed crank speed — the crank only falls from here
    // and the curve rises with ω, so this is the run's maximum |τ_free|.
    let drag_max = engine_drag(&tp, st.omega_e);
    let slew_bound = (tp.clutch_capacity + drag_max) * dt / tp.engine_inertia + 0.1;
    let mut speeds = [1.0f32, 1.0];
    for tick in 0..crate::sim_tick::seconds(1) {
        let m_pre = (speeds[0] + speeds[1]) / 2.0;
        if m_pre < 0.5 {
            break; // swap/declutch territory — the teleport window is over.
        }
        let omega_pre = st.omega_e;
        let rep = step(&fp, &tp, &mut st, &input(-1.0, 0.0, speeds, [0.0, 0.0]));
        let delta = st.omega_e - omega_pre;
        assert!(
            delta >= -slew_bound,
            "tick {tick}: braking dragged the crank {delta:.1} rad/s in one tick — \
                 an implied clutch torque past capacity (bound {slew_bound:.1} rad/s); \
                 the infeasible snap is back"
        );
        speeds = rep.next_speeds;
    }
    let floor = (tp.engine.idle_rpm - engine_control().idle_guard_band_rpm.value) * RPM_TO_RAD;
    assert!(
        st.omega_e >= floor,
        "the crank must end above the hard floor"
    );
}

/// Why the load gate refuses `drivetrain`.
fn refusal(drivetrain: &FixtureDrivetrain) -> String {
    drivetrain
        .admit()
        .expect_err("the load gate must refuse this drivetrain")
        .to_string()
}

/// An individually finite sheet cannot publish unusable derived ratios. The live coupling
/// and Driver rely on this load gate instead of encountering infinities during play.
#[test]
fn derived_parameter_overflow_is_refused_at_construction() {
    let mut drivetrain = tiger_drivetrain();
    drivetrain.mount.sprocket_radius_m = f32::MAX;
    assert!(refusal(&drivetrain).contains("derived"));
    let mut drivetrain = tiger_drivetrain();
    drivetrain.mount.half_tread_m = f32::MIN_POSITIVE;
    let [forward, _] = drivetrain.radii();
    forward.fill((f32::MAX, f32::MAX));
    assert!(refusal(&drivetrain).contains("derived steering curvature"));
}

/// The game's damage model: under a full command the clutch latches at any positive task rate
/// (intent thresholds read the command, never the rate), and a half rate pulls away more weakly
/// than a whole one. A pedal at full travel brakes at full service capacity through `step`
/// whatever the rate: brakes are construction. A step that scales the service brakes, or a
/// command threshold that turns a small rate into no drive, fails here. Fixture rates are
/// 30/336, 0.5 and 1; the belts run free of ground reactions.
#[test]
fn reduced_supply_pulls_away_and_retains_full_service_brakes() {
    let fp = lab_fp();
    let tp = lab_tp();
    let reduced = DriveSupply {
        task_rate: 30.0 / 336.0,
        ..DriveSupply::WHOLE
    };
    let speeds = [1.0, 0.5, reduced.task_rate].map(|rate| {
        let mut state = fresh(&tp);
        let mut speeds = [0.0; 2];
        for _ in 0..crate::sim_tick::seconds(1) {
            let mut full = felt_at_rest(input(1.0, 0.0, speeds, [0.0; 2]));
            full.supply.task_rate = rate;
            let report = step(&fp, &tp, &mut state, &full);
            speeds = report.next_speeds;
            assert!(
                state.clutch != ClutchState::Out || report.shifting,
                "rate {rate}: the clutch transmits outside shift windows"
            );
        }
        speeds[0]
    });
    assert!(
        0.0 < speeds[1] && speeds[1] < speeds[0],
        "a half rate pulls away weakly: {speeds:?}"
    );

    let rolling = TransmissionState {
        brake_pedal: 1.0,
        ..fresh(&tp)
    };
    let mut reverse = input(-1.0, 0.0, [10.0; 2], [0.0; 2]);
    let (mut whole_state, mut braked_state) = (rolling, rolling);
    let whole = step(&fp, &tp, &mut whole_state, &reverse);
    reverse.supply = reduced;
    let braked = step(&fp, &tp, &mut braked_state, &reverse);
    assert_eq!(
        braked.forces, whole.forces,
        "at idle with no fueling, a reduced task rate changes nothing the brakes or drag do"
    );
    assert!(
        braked
            .forces
            .iter()
            .all(|force| *force <= -tp.brake_capacity_n),
        "full service brakes plus engine braking: {:?}",
        braked.forces
    );

    let mut no_transmission = input(1.0, 1.0, [0.0; 2], [0.0; 2]);
    no_transmission.supply = DriveSupply {
        transmission_condition: 0.0,
        ..DriveSupply::WHOLE
    };
    let mut state = fresh(&tp);
    let report = step(&fp, &tp, &mut state, &no_transmission);
    assert_eq!(
        report.forces, [0.0; 2],
        "a transmission out of action transmits nothing"
    );
    assert_eq!(report.next_speeds, [0.0; 2]);
    assert!(state.omega_e.is_finite());
}

/// The game's damage model: the exact at-rest input must not create belt kinetic energy.
#[test]
fn no_combustion_no_stored_energy_no_pivot_work() {
    let (fp, tp) = (lab_fp(), lab_tp());
    let mut st = fresh(&tp);
    st.omega_e = 0.0;
    let mut inp = input(0.0, 1.0, [0.0; 2], [0.0; 2]);
    inp.supply.engine_in_action = false;
    inp.supply.task_rate = 0.0;
    let rep = step(&fp, &tp, &mut st, &inp);
    assert_eq!(rep.next_speeds, [0.0; 2]);
}

/// The game's damage model: the crank and Driver price the same full-pedal torque at a reduced
/// task rate, including construction drag that does not scale with the rate.
#[test]
fn drag_release_and_driver_read_the_command() {
    let (fp, tp) = (lab_fp(), lab_tp());
    let mut st = TransmissionState {
        launch: LaunchState::Locked,
        ..fresh(&tp)
    };
    st.park = false;
    st.omega_e = 1550.0 * RPM_TO_RAD; // Fixture crank operating point above idle.
    let ratio = tp.gears_fwd[0];
    let speed = st.omega_e * tp.sprocket_radius / ratio;
    let mut inp = input(1.0, 0.0, [speed; 2], [0.0; 2]);
    inp.supply.task_rate = 0.25;
    let omega = st.omega_e;
    let mut burned = None;
    let rep = step_each(&fp, &tp, &mut st, &inp, |_, _, report, _| {
        burned.get_or_insert(report.burn);
    });
    let modeled = price_driver_force(&tp, inp.supply, speed, ratio, 1.0, ClutchState::In);
    let torques = engine_torques(&tp, inp.supply, omega, 1.0);
    let [induced, idle, drag] = torques;
    let actual =
        (induced + idle - drag).min(tp.clutch_capacity * inp.supply.transmission_condition) * ratio
            / tp.sprocket_radius;
    assert!(
        (modeled - actual).abs() < 0.01,
        "Driver price {modeled}, crank {actual}"
    );
    assert!(rep.forces[0].is_finite());
    assert_eq!(
        drag,
        engine_drag(&tp, omega),
        "the rate leaves the drag whole"
    );
    // Only the first interval starts at the fixture's crank speed.
    assert_eq!(
        burned,
        Some(burn_share(&tp, omega, torques)),
        "the crank burns on the pedal and the task rate the tick was given"
    );
}

/// Players tell a tank that climbs from one that coasts by how hard its engine is heard to work: all
/// it can under a full pedal, nothing while the tank drags it along or its governor holds it, and at
/// rest what a tank spawns with. Mutants: a share of the governed curve, the idle catch left out, the
/// drag counted as work.
#[test]
fn an_engine_burns_by_its_rack() {
    let (fp, tp) = (lab_fp(), lab_tp());
    let parked = input(0.0, 0.0, [0.0; 2], [0.0; 2]);
    let burns = |rpm: f32, command| {
        let omega = rpm * RPM_TO_RAD;
        burn_share(
            &tp,
            omega,
            engine_torques(&tp, parked.supply, omega, command),
        )
    };
    let (idle, governed) = (tp.engine.idle_rpm, tp.engine.governed_rpm);
    for rpm in [idle, 0.5 * (idle + governed), governed] {
        assert!(
            (burns(rpm, 1.0) - 1.0).abs() < 1e-3,
            "{rpm} rpm: {}",
            burns(rpm, 1.0)
        );
    }
    assert_eq!(burns(governed, 0.0), 0.0);
    let cut = governed + engine_control().governor_cut_rpm.value;
    assert!(burns(cut, 1.0) < 1e-3, "{}", burns(cut, 1.0));

    let mut st = fresh(&tp);
    let mut at_rest = 0.0;
    for _ in 0..crate::sim_tick::seconds(4) {
        at_rest = step(&fp, &tp, &mut st, &parked).burn;
    }
    let spawned = idling_burn(&tp);
    let step = f32::from(crate::track::sim::EngineRun::BURN_STEP) / 255.0;
    assert!(
        spawned > 0.0 && (at_rest - spawned).abs() < step,
        "{at_rest} at rest, {spawned} at its spawn"
    );
}

/// The game's damage model: a zero-capacity fixture clutch isolates service brakes from
/// engine braking, so each supply dimension gets an independent mutant check.
fn assert_full_service_brakes(supply: DriveSupply) {
    let fp = lab_fp();
    let mut tp = lab_tp();
    tp.clutch_capacity = 0.0; // Fixture isolation: no main-clutch torque.
    let mut st = TransmissionState {
        brake_pedal: 1.0,
        ..fresh(&tp)
    };
    let mut inp = input(-1.0, 0.0, [10.0; 2], [0.0; 2]); // Fixture rolling state.
    inp.supply = supply;
    assert_eq!(
        step(&fp, &tp, &mut st, &inp).forces,
        [-tp.brake_capacity_n; 2]
    );
}

#[test]
fn full_service_brakes_ignore_competence() {
    assert_full_service_brakes(DriveSupply {
        task_rate: 0.6,
        ..DriveSupply::WHOLE
    });
}

#[test]
fn full_service_brakes_ignore_combustion() {
    assert_full_service_brakes(DriveSupply {
        engine_in_action: false,
        task_rate: 0.0,
        ..DriveSupply::WHOLE
    });
}

#[test]
fn full_service_brakes_ignore_transmitted_capacity() {
    assert_full_service_brakes(DriveSupply {
        transmission_condition: 0.0,
        ..DriveSupply::WHOLE
    });
}

/// The game's damage model: without an occupant, rest cannot set the park lever; a lever already set
/// keeps holding. This must hold at the transmission seam. Fixture: a load on each belt midway between
/// what the engine's friction holds and what a brake does.
#[test]
fn an_unmanned_station_preserves_the_park_lever() {
    let (fp, tp) = (lab_fp(), lab_tp());
    for parked in [false, true] {
        let mut st = fresh(&tp);
        st.park = parked;
        st.omega_e = 0.0; // Fixture: no stored crank energy obscures the brake decision.
        let engine = 0.5 * engine_drag(&tp, 0.0) * tp.ratio(false, st.gear) / tp.sprocket_radius;
        assert!(engine < tp.brake_capacity_n);
        let load = 0.5 * (engine + tp.brake_capacity_n);
        let mut inp = input(0.0, 0.0, [0.0; 2], [load; 2]);
        inp.supply.control_authority = false;
        inp.supply.task_rate = 0.0;
        let rep = step(&fp, &tp, &mut st, &inp);
        assert_eq!(st.park, parked);
        if parked {
            assert_eq!(rep.next_speeds, [0.0; 2]);
        } else {
            assert!(rep.next_speeds.iter().all(|speed| *speed < 0.0));
        }
    }
}

/// The game's driving model: above the Driver's rev target a running engine's pivot has no
/// combustion. Steering must spend stored crank energy once: over every solver interval that
/// starts at or above the target the fuel and catch are exactly zero and total belt-plus-crank
/// energy cannot grow. The first interval that starts below the target is fuelled, and ends the
/// witness. Fixture: one seed starts at the target, where the first interval's drag carries the
/// crank below it mid-tick; a fuel decision made once per tick leaves that interval unfuelled
/// and fails there, and a pivot that double counts crank energy fails an earlier interval.
#[test]
fn a_pivot_without_combustion_spends_only_stored_crank_energy() {
    let (fp, tp) = (lab_fp(), lab_tp());
    // The steering rev target at full steer (`crank_free`). Premise of the seed at the target:
    // the law's `idle + (peak - idle)` is exactly this value, which holds while peak is at most
    // twice idle (the f32 difference is then exact); otherwise that seed's first interval is
    // fuelled and fails its zero-fuel assert.
    let target = tp.peak_torque_rpm * RPM_TO_RAD;
    for rpm in [
        0.0,
        tp.peak_torque_rpm,
        tp.engine.governed_rpm,
        tp.engine.crank_limit_rpm,
    ] {
        // Fixture initial energy states.
        let mut st = fresh(&tp);
        st.omega_e = rpm * RPM_TO_RAD;
        let mut speeds = [0.0; 2];
        let mut pivoted = false;
        let mut below_target = false;
        let mut crossed_mid_tick = false;
        for _ in 0..crate::sim_tick::seconds(5) {
            if below_target {
                break;
            }
            let mut inp = input(0.0, 1.0, speeds, [0.0; 2]);
            if rpm == 0.0 {
                inp.supply.task_rate = 0.0; // A stopped, unworked control is the zero-energy corner.
            }
            let mut tick_began_above = None;
            let rep = step_each(&fp, &tp, &mut st, &inp, |start, end, report, _| {
                if below_target {
                    return;
                }
                let above = rpm == 0.0 || start.transmission.omega_e >= target;
                let began_above = *tick_began_above.get_or_insert(above);
                if !above {
                    below_target = true;
                    crossed_mid_tick = began_above;
                    assert!(
                        report.burn > 0.0,
                        "the first interval below the rev target is fuelled"
                    );
                    return;
                }
                assert_eq!(report.burn, 0.0);
                assert!(!report.driving);
                let (before, after) = (
                    kinetic_energy(&tp, &fp, start),
                    kinetic_energy(&tp, &fp, end),
                );
                // Resolution, DERIVED: with no source the f64 solve does not raise the energy
                // (premise: its own 2^-53 rounding is below the pivot's losses); only the end
                // state is then published to f32, each speed within half an epsilon, so each
                // squared term within (1 + eps/2)^2. The zero-energy corner is exact.
                let publication = (1.0 + 0.5 * f64::from(f32::EPSILON)).powi(2);
                assert!(
                    after <= before * publication,
                    "no source: energy rose from {before} to {after} J"
                );
                pivoted |=
                    end.speeds[0] > park_engage_speed() && end.speeds[1] < -park_engage_speed();
            });
            speeds = rep.next_speeds;
            if pivoted {
                assert!(!st.park);
            }
        }
        assert_eq!(
            pivoted,
            rpm > 0.0,
            "every stored-energy seed must pivot inside its unfuelled intervals"
        );
        if rpm == tp.peak_torque_rpm {
            assert!(
                crossed_mid_tick,
                "the seed at the target must cross it inside a tick that began above it"
            );
        }
    }
}

/// The game's damage model: turning and propulsion cannot spend an empty engine's initial
/// kinetic energy twice, including an already-rolling asymmetric pair of belts.
#[test]
fn all_drive_modes_without_combustion_conserve_total_kinetic_energy() {
    let (fp, tp) = (lab_fp(), lab_tp());
    for (throttle, steer) in [(1.0, 0.0), (0.7, 0.8), (0.0, 1.0)] {
        for seed in [[0.0; 2], [0.5, 0.25], [5.0, -3.0]] {
            // Fixture initial velocities.
            let mut st = fresh(&tp);
            let mut speeds = seed;
            let energy = |omega: f32, speeds: [f32; 2]| {
                0.5 * tp.engine_inertia * omega.powi(2)
                    + 0.5 * fp.inertia * (speeds[0].powi(2) + speeds[1].powi(2))
            };
            let mut previous = energy(st.omega_e, speeds);
            for _ in 0..crate::sim_tick::seconds(1) {
                let mut inp = input(throttle, steer, speeds, [0.0; 2]);
                inp.supply.engine_in_action = false;
                inp.supply.task_rate = 0.0;
                speeds = step(&fp, &tp, &mut st, &inp).next_speeds;
                let next = energy(st.omega_e, speeds);
                // Resolution: relative f32 roundoff, not an energy source.
                assert!(
                    next <= previous * (1.0 + 1e-5) + 1e-5,
                    "mode {throttle}/{steer}, seed {seed:?}: {previous} -> {next} J"
                );
                previous = next;
            }
        }
    }
}

/// The game's damage model: an emptied declutched engine stops through its authored
/// construction drag and inertia, rather than an idle-guard-shaped exponential tail.
#[test]
fn emptied_declutched_engine_runs_down_under_construction_drag() {
    let (fp, tp) = (lab_fp(), lab_tp());
    let mut st = fresh(&tp);
    st.omega_e = 500.0 * RPM_TO_RAD; // Fixture start below healthy idle.
    let mut inp = input(0.0, 0.0, [0.0; 2], [0.0; 2]);
    inp.supply.engine_in_action = false;
    inp.supply.task_rate = 0.0;
    inp.supply.transmission_condition = 0.0; // Fixture: no external crank work.
    let start = st.omega_e;
    let base_drag =
        tp.peak_torque_nm * tp.drag_fraction * engine_control().motoring_drag_base_share.value;
    let bound = tp.engine_inertia * start / base_drag;
    let mut ticks = 0;
    while st.omega_e > 0.0 && ticks < 64 * 10 {
        step(&fp, &tp, &mut st, &inp);
        ticks += 1;
    }
    let elapsed = ticks as f32 * DT;
    println!("MEASURED empty declutched crank: {elapsed} s; DERIVED Coulomb upper bound {bound} s");
    assert_eq!(st.omega_e, 0.0);
    assert!(elapsed <= bound + DT);
}

/// The game's damage model: the full-load net curve already includes construction losses.
/// Losing combustion cannot release those losses through a held pedal.
#[test]
fn absent_combustion_keeps_drag_at_full_pedal() {
    let tp = lab_tp();
    let supply = DriveSupply {
        engine_in_action: false,
        task_rate: 0.0,
        ..DriveSupply::WHOLE
    };
    let omega = 1550.0 * RPM_TO_RAD; // Fixture operating point.
    let held = engine_torques(&tp, supply, omega, 1.0);
    let released = engine_torques(&tp, supply, omega, 0.0);
    assert!(held[2] > 0.0);
    assert_eq!(held, released);
}

/// The full-load curve remains attainable at full pedal; releasing fuel above idle retains
/// construction drag. A zero-torque replacement could pass the upper-bound test but fails here.
#[test]
fn full_pedal_reaches_the_curve_and_release_retains_drag() {
    let tp = lab_tp();
    for rpm in [
        tp.engine.idle_rpm,
        tp.peak_torque_rpm,
        tp.engine.governed_rpm,
    ] {
        let [fuel, catch, drag] = engine_torques(&tp, DriveSupply::WHOLE, rpm * RPM_TO_RAD, 1.0);
        assert!((fuel + catch - drag - tp.torque_at(rpm)).abs() < 1e-3);
    }
    let [fuel, catch, drag] = engine_torques(
        &tp,
        DriveSupply::WHOLE,
        tp.peak_torque_rpm * RPM_TO_RAD,
        0.0,
    );
    assert_eq!(fuel + catch, 0.0);
    assert!(drag > 0.0);
}

/// The game's driving model: an engaged gear with its clutch held holds the most its pedal nets at
/// any crank speed down to the idle guard, since the hull slows into it; one slipping below its
/// launch speed holds its slip pull. The engaged gear's verdict relies on both. Mutant: pricing
/// only where the gear runs misses the torque peak below it. Fixture: each class drivetrain's top
/// gear at a third of the pedal, running at its governed speed and slipping at half its launch
/// speed.
#[test]
fn an_engaged_gear_holds_the_most_its_pedal_nets_at_or_below_where_it_runs() {
    let command = 0.3; // Fixture: part pedal.
    for (_, tp) in class_drivetrains() {
        let ratio = *tp.gears_fwd.last().expect("a ladder");
        let at = |omega: f32| omega * tp.sprocket_radius / ratio;
        let pedal = |rpm: f32| {
            let [fuel, _, drag] =
                engine_torques(&tp, DriveSupply::WHOLE, rpm * RPM_TO_RAD, command);
            (fuel - drag) * ratio / tp.sprocket_radius
        };
        let governed = tp.engine.governed_rpm;
        let held = viable_pull(
            &tp,
            DriveSupply::WHOLE,
            at(governed * RPM_TO_RAD),
            ratio,
            command,
            ClutchState::In,
        );
        assert!(
            held >= pedal(tp.peak_torque_rpm) && pedal(tp.peak_torque_rpm) > pedal(governed),
            "running at {governed} rpm the gear holds its peak below: {held} N"
        );
        let slipping = viable_pull(
            &tp,
            DriveSupply::WHOLE,
            at(0.5 * tp.launch_omega(command)),
            ratio,
            command,
            ClutchState::Slip,
        );
        let slip = price_driver_force(
            &tp,
            DriveSupply::WHOLE,
            0.0,
            ratio,
            command,
            ClutchState::Slip,
        );
        assert!(
            (slipping - slip).abs() <= 1e-5 * slip.abs(),
            "below its launch speed the gear holds its slip pull: {slipping} N against {slip} N"
        );
    }
}

/// The game's driving and damage model: a gear whose clutch closes from out pulls what its pedal
/// nets at the crank speed it lands on, or slips at the launch rpm below its launch speed, the
/// clutch's capacity capping the torque either way, and no gear is priced whose crank would land
/// past the engine's crank limit, so the Driver opens no cut toward one forecast to land there.
/// Every Driver clause admits a gear by this price. Mutants: dropping the bound prices a gear
/// landing past the limit; bounding at governed speed or completed fuel cut refuses one landing
/// inside it; crediting the most the pedal nets at a slower crank prices a landing past the torque
/// peak at that peak; capping only the pedal's positive torque prices drag a reduced clutch cannot
/// carry. Fixture: every forward gear of each class drivetrain at full pedal, landing a whole rpm
/// inside the limit, where each pedal nets drag, a whole rpm past it and at half its launch
/// speed, with the transmission whole and with its HP pool emptied.
#[test]
fn a_gear_lands_where_its_clutch_closes_and_never_past_the_crank_limit() {
    let command = 1.0; // Fixture: full pedal.
    let emptied = DriveSupply {
        transmission_condition: 0.0,
        ..DriveSupply::WHOLE
    };
    for (_, tp) in class_drivetrains() {
        let limit = tp.engine.crank_limit_rpm;
        for supply in [DriveSupply::WHOLE, emptied] {
            let capacity = supply.transmission_condition * tp.clutch_capacity;
            for &ratio in &tp.gears_fwd {
                let at = |rpm: f32| rpm * RPM_TO_RAD * tp.sprocket_radius / ratio;
                let lands = |rpm: f32| landing_pull(&tp, supply, at(rpm), ratio, command);
                let inside = limit - 1.0;
                // The crank speed read back from the belt's: on the governor's ramp its rounding
                // moves the torque by more than the bound below.
                let crank = at(inside) * ratio / tp.sprocket_radius;
                let [fuel, _, drag] = engine_torques(&tp, supply, crank, command);
                let nets = (fuel - drag).clamp(-capacity, capacity) * ratio / tp.sprocket_radius;
                let landed = lands(inside).expect("a gear landing inside the crank limit engages");
                assert!(
                    (landed - nets).abs() <= 1e-5 * nets.abs(),
                    "landing at {inside} rpm the gear pulls what its pedal nets there, capped: \
                     {landed} N against {nets} N"
                );
                assert_eq!(lands(limit + 1.0), None, "landing past {limit} rpm");
                let launch = tp.launch_omega(command) / RPM_TO_RAD;
                let slip = price_driver_force(&tp, supply, 0.0, ratio, command, ClutchState::Slip);
                let slipping = lands(0.5 * launch).expect("a slipping clutch holds the launch rpm");
                assert!(
                    (slipping - slip).abs() <= 1e-5 * slip.abs(),
                    "below its launch speed the gear slips at its launch pull: {slipping} N against \
                     {slip} N"
                );
            }
        }
    }
}

/// The game's damage model: commanded work consumes one task rate even when
/// local module condition differs. Fixture: a reduced transmission and a further task bottleneck.
#[test]
fn commanded_work_consumes_the_task_rate_once() {
    let tp = lab_tp();
    let supply = DriveSupply {
        task_rate: 0.3,
        transmission_condition: 0.75,
        ..DriveSupply::WHOLE
    };
    let omega = 1550.0 * RPM_TO_RAD;
    let [whole, ..] = engine_torques(&tp, DriveSupply::WHOLE, omega, 1.0);
    let [applied, ..] = engine_torques(&tp, supply, omega, 1.0);
    assert!((applied / whole - supply.task_rate).abs() < 1e-6);
}

/// The game's driving and damage model: one task bottleneck lowers combustion, even when
/// only transmission condition is reduced. Mechanical capacity independently limits coupling.
#[test]
fn transmission_bottleneck_reduces_the_one_drive_task_rate() {
    use crate::damage::{Group, Part};
    let tp = lab_tp();
    // Fixture: independent mandatory sources, whole engine and a half transmission.
    let task_rate = crate::damage::evaluate(
        &vec![
            Group::Single(Part::Engine),
            Group::Single(Part::Transmission),
        ],
        &[(Part::Engine, 1.0), (Part::Transmission, 0.5)].into(),
    );
    let supply = DriveSupply {
        task_rate,
        transmission_condition: 0.5,
        ..DriveSupply::WHOLE
    };
    let omega = tp.peak_torque_rpm * RPM_TO_RAD;
    let [whole, ..] = engine_torques(&tp, DriveSupply::WHOLE, omega, 1.0);
    let [reduced, ..] = engine_torques(&tp, supply, omega, 1.0);
    assert_eq!(reduced, whole * 0.5);
}

/// The game's driving model has one fuel rack: neither the pedal nor the idle catch may
/// raise net crank torque above the governed full-load curve. Both pricing and work rely on it.
#[test]
fn one_fuel_rack_never_exceeds_the_full_load_curve() {
    for tp in [lab_tp(), tiger_tp()] {
        for fraction in 0..=100 {
            let rpm = (tp.engine.crank_limit_rpm + engine_control().governor_cut_rpm.value)
                * fraction as f32
                / 100.0;
            let omega = rpm * RPM_TO_RAD;
            let actual_rpm = omega / RPM_TO_RAD;
            for command in [0.0, 0.25, 0.5, 0.75, 1.0] {
                let [fuel, catch, drag] = engine_torques(&tp, DriveSupply::WHOLE, omega, command);
                assert!(
                    fuel + catch - drag <= tp.torque_at(actual_rpm) + 1e-3,
                    "rpm={rpm} command={command}: net {} exceeds curve {}",
                    fuel + catch - drag,
                    tp.torque_at(actual_rpm)
                );
            }
        }
    }
}

/// A governor-cut engine must transmit construction drag even under a held pedal.
#[test]
fn the_fuel_cut_includes_drag_reconstruction() {
    let tp = lab_tp();
    let omega = (tp.engine.governed_rpm + engine_control().governor_cut_rpm.value) * RPM_TO_RAD;
    for command in [0.0, 0.5, 1.0] {
        let [fuel, catch, drag] = engine_torques(&tp, DriveSupply::WHOLE, omega, command);
        assert_eq!(
            fuel + catch,
            0.0,
            "the governor cuts every combustion source"
        );
        assert!(drag > 0.0);
    }
}

/// The game's driving and damage model: a shift's interruption must expire even after
/// control authority leaves. The moving drivetrain must resume transmitting motoring drag.
#[test]
fn empty_station_shift_window_expires_into_motoring_drag() {
    let (fp, tp) = (lab_fp(), lab_tp());
    // Fixture: descending at 5 m/s on a 10-degree grade, authority lost mid-window.
    let speed = 5.0;
    let k = tp.gears_fwd[3] / tp.sprocket_radius;
    let grade = fp.grip.side_weight * 10.0_f32.to_radians().sin();
    let mut st = TransmissionState {
        gear: 4,
        park: false,
        clutch: ClutchState::In,
        launch: LaunchState::Locked,
        shift_ticks: 3,
        omega_e: speed * k,
        ..fresh(&tp)
    };
    let mut inp = input(0.0, 0.0, [speed; 2], [-grade; 2]);
    let first = step(&fp, &tp, &mut st, &inp);
    assert!(first.shifting);
    inp.supply.control_authority = false;

    inp.supply.task_rate = 0.0;
    while st.shift_ticks > 0 {
        assert!(step(&fp, &tp, &mut st, &inp).shifting);
        assert_eq!(st.clutch, ClutchState::Out);
    }
    let report = step(&fp, &tp, &mut st, &inp);
    assert!(!report.shifting);
    assert_eq!(st.clutch, ClutchState::In);
    assert!(report.forces.into_iter().all(|force| force < 0.0));
}

/// The game's driving and damage model: the idle catch is operator work, subject to the
/// Drive task rate. A whole engine alone cannot supply it to propulsion or a neutral pivot.
#[test]
fn idle_catch_requires_working_controls() {
    for tp in [lab_tp(), tiger_tp()] {
        let omega = (tp.engine.idle_rpm - engine_control().idle_guard_band_rpm.value) * RPM_TO_RAD;
        // Fixture: absent authority, absent task throughput, and their independent corners.
        for (control_authority, task_rate) in [(false, 0.0), (false, 1.0), (true, 0.0)] {
            let supply = DriveSupply {
                control_authority,
                task_rate,
                ..DriveSupply::WHOLE
            };
            let mut inp = input(0.0, 0.0, [0.0; 2], [0.0; 2]);
            inp.supply = supply;

            let controls = driver(&construction(&lab_fp()), &tp, &mut fresh(&tp), &inp);
            let [fuel, catch, drag] = engine_torques(&tp, controls.input.supply, omega, 0.0);
            assert_eq!(
                catch, 0.0,
                "catch requires authority and throughput: {supply:?}"
            );
            assert_eq!(fuel, 0.0);
            assert!(drag > 0.0);
        }
    }
}

/// The game's driving and damage model: losing the Driver must remove the catch from a
/// moving, engaged clutch. A staffed zero-rate pivot may spend crank inertia but cannot refill it.
#[test]
fn zero_rate_catch_cannot_sustain_lug_or_pivot() {
    for tp in [lab_tp(), tiger_tp()] {
        let fp = lab_fp();
        // Fixture: a whole drivetrain, zero task rate; a slow engaged coast or pivot.
        for (authority, throttle, steer, speeds) in
            [(true, 0.0, 1.0, [0.0; 2]), (false, 0.0, 0.0, [0.1; 2])]
        {
            let mut st = TransmissionState {
                clutch: ClutchState::In,
                launch: LaunchState::Locked,
                ..fresh(&tp)
            };
            let mut inp = input(throttle, steer, speeds, [0.0; 2]);
            inp.supply.control_authority = authority;

            inp.supply.task_rate = 0.0;
            let mut last = TransmissionReport::default();
            for _ in 0..crate::sim_tick::seconds(4) {
                last = step(&fp, &tp, &mut st, &inp);
            }
            assert_eq!(last.burn, 0.0);
            assert!(
                !last.driving,
                "zero task rate cannot send clutch propulsion"
            );
        }
    }
}
/// The idle guard relies on a saturated catch at its floor. Invalid control data must be
/// refused before any drivetrain can use the saturation assumption.
#[test]
#[should_panic(expected = "idle_guard_band_rpm")]
fn idle_guard_refuses_a_catch_wider_than_its_band() {
    let mut control: EngineControl = crate::provenance::from_shipped_str(
        ENGINE_CONTROL_PATH,
        include_str!("../../../assets/driving/engine.ron"),
    )
    .unwrap();
    // Fixture: individually positive widths that violate saturation at the guard.
    control.idle_catch_droop_rpm.value = 150.0;
    control.idle_guard_band_rpm.value = 100.0;
    control.validate();
}

/// The pedal blend must retain each requested net-curve share, including its gradual drag
/// compensation. Driver modulation relies on this; a squared-command mutant preserves endpoints.
#[test]
fn part_pedal_preserves_the_net_curve_blend() {
    for tp in [lab_tp(), tiger_tp()] {
        for rpm in [
            tp.peak_torque_rpm,
            (tp.engine.idle_rpm + tp.engine.governed_rpm) * 0.5,
        ] {
            for command in [0.25, 0.5, 0.75] {
                // Fixture part-pedal samples.
                let omega = rpm * RPM_TO_RAD;
                let [fuel, catch, drag] = engine_torques(&tp, DriveSupply::WHOLE, omega, command);
                let expected = command * tp.torque_at(rpm) - {
                    let t =
                        (command / engine_control().drag_throttle_release.value).clamp(0.0, 1.0);
                    1.0 - t * t * (3.0 - 2.0 * t)
                } * engine_drag(&tp, omega);
                assert!(
                    (fuel + catch - drag - expected).abs() < 1e-3,
                    "command {command}, rpm {rpm}: net {} vs {expected}",
                    fuel + catch - drag
                );
            }
        }
    }
}

/// Under a constant affordable load, the Driver must settle in top gear; players must
/// not hunt between gears after the acceleration transient in each class Fixture.
#[test]
fn driver_full_pedal_walks_to_the_top_on_firm_ground() {
    for (fp, tp) in class_drivetrains() {
        let load = 0.02 * fp.grip.side_weight * 2.0; // Fixture: light supported load.
        let mut state = TransmissionState::from_spec(&tp);
        let mut speeds = [0.0; 2];
        let mut changes = 0;
        let mut last = state.gear;
        for tick in 0..crate::sim_tick::seconds(120) {
            // Fixture: include acceleration, then a settled final second.
            let mut inp = driver_input(speeds[0], load, 1.0);
            inp.speeds = speeds;
            inp.reactions = [load * 0.5; 2];
            speeds = step(&fp, &tp, &mut state, &inp).next_speeds;
            if tick >= crate::sim_tick::seconds(119) {
                changes += usize::from(state.gear != last);
            }
            last = state.gear;
        }
        println!(
            "MEASURED class settling gears={} final={} speed={} final_second_changes={changes}",
            tp.gears_fwd.len(),
            state.gear,
            speeds[0]
        );
        assert_eq!(usize::from(state.gear), tp.gears_fwd.len());
        assert_eq!(changes, 0, "steady load must settle without gear hunting");
        assert!(
            speeds
                .into_iter()
                .all(|v| v.is_finite() && v > park_engage_speed())
        );
    }
}

/// Pricing and delivery share the governed net curve, launch rpm and clutch cap. Fixture
/// alterations independently expose a missing cap, launch-speed substitution or governor.
#[test]
fn driver_force_price_uses_the_clutch_outcome_and_capacity() {
    for (_, mut tp) in class_drivetrains() {
        let ratio = tp.gears_fwd[0];
        for command in [0.25, 0.5, 1.0] {
            let omega = (tp.launch_omega(command) / RPM_TO_RAD) * RPM_TO_RAD;
            let [fuel, catch, drag] = engine_torques(&tp, DriveSupply::WHOLE, omega, command);
            for cap in [100.0, 1000.0, 3000.0] {
                tp.clutch_capacity = cap;
                let expected = (fuel + catch - drag).min(cap) * ratio / tp.sprocket_radius;
                let actual = price_driver_force(
                    &tp,
                    DriveSupply::WHOLE,
                    0.0,
                    ratio,
                    command,
                    ClutchState::Slip,
                );
                // Resolution: four f32 rounding steps cover torque-first versus force-first
                // cap conversion; a missing cap or different operating point exceeds this.
                assert!(
                    (actual - expected).abs() <= 4.0 * f32::EPSILON * expected.abs().max(1.0),
                    "price {actual} must match crank/cap force {expected}"
                );
            }
        }
        let speed = (tp.engine.governed_rpm + engine_control().governor_cut_rpm.value)
            * RPM_TO_RAD
            * tp.sprocket_radius
            / ratio;
        assert!(
            price_driver_force(&tp, DriveSupply::WHOLE, speed, ratio, 1.0, ClutchState::In) <= 0.0
        );
        // Fixture: a 1 N m clutch exposes a missing engine-braking cap.
        tp.clutch_capacity = 1.0;
        assert_eq!(
            price_driver_force(&tp, DriveSupply::WHOLE, speed, ratio, 0.0, ClutchState::In),
            -ratio / tp.sprocket_radius
        );
    }
}

/// A Driver that has felt nothing has chosen no gear, so it engages none from rest: the launch's
/// free choice relies on the clutch still being open once the first reading arrives.
#[test]
fn nothing_felt_engages_nothing_from_rest() {
    for (fp, tp) in class_drivetrains() {
        let mut state = fresh(&tp);
        let report = step(&fp, &tp, &mut state, &input(1.0, 0.0, [0.0; 2], [0.0; 2]));
        assert_eq!(
            state.clutch,
            ClutchState::Out,
            "an unfelt pedal engages nothing"
        );
        assert_eq!(report.forces, [0.0; 2]);
        step(
            &fp,
            &tp,
            &mut state,
            &felt_at_rest(input(1.0, 0.0, [0.0; 2], [0.0; 2])),
        );
        assert_eq!(
            state.clutch,
            ClutchState::Slip,
            "the first reading launches"
        );
    }
}

/// Belts spinning free under a hull that does not move change no gear: grip they do not have
/// carries no gear's pull, so none offers more than the gear engaged. Fixture: a hull at rest
/// feeling nothing while its belts meet no ground.
#[test]
fn free_spinning_belts_change_no_gear() {
    for (fp, tp) in class_drivetrains() {
        let launch = tp.launch_gears.min(tp.gears_fwd.len() as u8);
        let mut state = TransmissionState {
            gear: launch,
            clutch: ClutchState::Slip,
            launch: LaunchState::TakingUp,
            ..fresh(&tp)
        };
        let mut speeds = [0.0; 2];
        for _ in 0..crate::sim_tick::seconds(10) {
            let inp = felt_free_at_rest(input(1.0, 0.0, speeds, [0.0; 2]));
            let report = step(&fp, &tp, &mut state, &inp);
            assert!(
                !report.shifting && state.gear == launch,
                "belts at {speeds:?} moved the gear"
            );
            speeds = report.next_speeds;
        }
        assert!(speeds[0] > 1.0, "the fixture belts spin: {speeds:?}");
    }
}

/// The clutch guard bounds the crank independently of the gear policy; a top-gear overrun
/// must retain the construction's motoring drag. Both fixture curves exercise the same law.
#[test]
fn overrun_slip_guard_bounds_crank_at_top_gear() {
    let fp = lab_fp();
    for tp in [lab_tp(), tiger_tp()] {
        let top = tp.gears_rev.len() as u8;
        let ratio = tp.gears_rev[usize::from(top - 1)];
        let guard = tp.overrev_rpm() * RPM_TO_RAD;
        let speed = -2.0 * guard * tp.sprocket_radius / ratio;
        let mut state = fresh(&tp);
        state.gear = top;
        state.reverse = true;
        let mut report = TransmissionReport::default();
        let mut inp = input(0.0, 0.0, [speed; 2], [40_000.0; 2]);
        inp.supply.control_authority = false;

        for _ in 0..crate::sim_tick::seconds(1) {
            report = step(&fp, &tp, &mut state, &inp);
            assert!(state.omega_e <= guard + 0.001);
            assert_eq!(state.gear, top);
        }
        let expected =
            engine_drag(&tp, guard).min(tp.clutch_capacity) * ratio / tp.sprocket_radius / 2.0;
        for force in report.forces {
            assert!((force - expected).abs() < expected * 0.001);
        }
    }
}

/// A paid shift disconnects propulsion for exactly the construction's interruption; no
/// extra confirmation or dwell may lengthen it; the clutch re-engages afterward.
#[test]
fn paid_shift_disconnects_for_exactly_its_declared_window() {
    let (fp, tp) = (lab_fp(), lab_tp());
    let mut state = TransmissionState {
        launch: LaunchState::Locked,
        ..fresh(&tp)
    };
    state.shift_ticks = tp.shift_ticks.get();
    let speed = tp.engine.idle_rpm * RPM_TO_RAD * tp.sprocket_radius / tp.gears_fwd[0];
    for _ in 0..tp.shift_ticks.get() {
        let report = step(&fp, &tp, &mut state, &input(1.0, 0.0, [speed; 2], [0.0; 2]));
        assert!(report.shifting);
        assert_eq!(report.forces, [0.0; 2]);
    }
    let report = step(&fp, &tp, &mut state, &input(1.0, 0.0, [speed; 2], [0.0; 2]));
    assert!(!report.shifting);
    assert_ne!(state.clutch, ClutchState::Out);
}

/// The requested pedal chooses gears while the physical pedal is still travelling.
/// The driver adapter must not replace intent with its shaped actuator value.
#[test]
fn gear_choice_reads_requested_pedal_before_its_ramp() {
    let (fp, tp) = (lab_fp(), lab_tp());
    let gear = (tp.gears_fwd.len() - 1) as u8;
    let speed = tp.engine.governed_rpm * RPM_TO_RAD * tp.sprocket_radius
        / tp.gears_fwd[usize::from(gear - 1)];
    for (requested, shaped, shifts) in [(1.0, 0.0, true), (1.0, 1.0, true), (0.0, 1.0, false)] {
        let mut state = TransmissionState {
            gear,
            clutch: ClutchState::In,
            launch: LaunchState::Locked,
            omega_e: tp.peak_torque_rpm * RPM_TO_RAD,
            ..fresh(&tp)
        };
        let mut inp = driver_input(speed, 1000.0, requested);
        inp.throttle = shaped;
        let report = step(&fp, &tp, &mut state, &inp);
        assert_eq!(report.shifting, shifts);
    }
}

/// A declared capable launch must actually gain speed, for both construction fixtures;
/// pricing alone cannot prove the clutch, brake latch and selector agree.
#[test]
fn capable_launches_gain_speed_against_a_supported_grade() {
    for (fp, tp) in class_drivetrains() {
        let load = 0.1 * fp.grip.side_weight * 2.0; // Fixture incline load, within grip.
        let mut state = TransmissionState {
            park: true,
            ..fresh(&tp)
        };
        let mut speeds = [0.0; 2];
        let initial = driver_input(0.0, load, 1.0);
        assert!(affordable_launch(&tp, &initial, 1.0).is_some());
        for _ in 0..crate::sim_tick::seconds(10) {
            // Fixture: ten simulated seconds to include crank spool.
            let mut inp = driver_input((speeds[0] + speeds[1]) * 0.5, load, 1.0);
            inp.speeds = speeds;
            inp.reactions = [load * 0.5; 2];
            speeds = step(&fp, &tp, &mut state, &inp).next_speeds;
        }
        assert!(
            speeds.into_iter().all(|speed| speed > park_engage_speed()),
            "a capable supported launch must gain speed: {speeds:?}"
        );
    }
}

/// The player's opposite-key hold must brake completely before a direction cut. Releasing
/// during the authored pause leaves the park lever on, with no reverse motion.
#[test]
fn reversal_release_during_hold_parks_without_a_direction_cut() {
    let (fp, tp) = (lab_fp(), lab_tp());
    let mut state = fresh(&tp);
    let mut speeds = [5.0; 2]; // Fixture: forward cruise.
    for _ in 0..crate::sim_tick::seconds(10) {
        let was_rest = speeds.iter().all(|v: &f32| v.abs() < park_engage_speed());
        let report = step(&fp, &tp, &mut state, &input(-1.0, 0.0, speeds, [0.0; 2]));
        assert!(
            !state.reverse,
            "direction cannot change before the rest hold"
        );
        speeds = report.next_speeds;
        if was_rest {
            break;
        }
    }
    assert!(speeds.iter().all(|v| v.abs() < park_engage_speed()));
    for _ in 0..crate::sim_tick::seconds(1) {
        speeds = step(&fp, &tp, &mut state, &input(0.0, 0.0, speeds, [0.0; 2])).next_speeds;
        assert!(!state.reverse);
        assert!(state.park);
        assert!(speeds.iter().all(|v| v.abs() < 1e-5));
    }
}

/// Part-pedal intent must launch and sustain forward travel; a full-pedal launch price cannot
/// select a gear that a partial pedal cannot pull. Fixture: constant level rolling load.
#[test]
fn part_pedal_launches_and_sustains_ordered_speed() {
    for (fp, tp) in class_drivetrains() {
        let mut capable_notches = 0;
        let weight = fp.grip.side_weight * 2.0;
        for degrees in [0.0_f32, 10.0, 20.0] {
            // Fixture: level and supported grades.
            let grade = weight * degrees.to_radians().sin();
            let rolling = 0.015 * weight * degrees.to_radians().cos(); // Fixture: firm ground.
            for command in [0.25, 0.5, 0.75] {
                let mut state = fresh(&tp);
                let mut speed = 0.0;
                let mut lo = f32::INFINITY;
                let mut hi = f32::NEG_INFINITY;
                let initial = driver_input(0.0, grade + rolling, command);
                let capable = (1..=tp.launch_gears.min(tp.gears_fwd.len() as u8)).any(|gear| {
                    price_driver_force(
                        &tp,
                        initial.supply,
                        0.0,
                        tp.gears_fwd[usize::from(gear - 1)],
                        command,
                        ClutchState::Slip,
                    ) - felt(&initial).resistance
                        > force_margin(&tp)
                });
                capable_notches += usize::from(capable);
                for tick in 0..crate::sim_tick::seconds(60) {
                    let mut inp = driver_input(speed, grade + rolling, command);
                    let rolled = forces::rolling_resistance(rolling, speed);
                    inp.reactions = [(grade + rolled) * 0.5; 2];
                    inp.rolling = [(rolling - rolled.abs()) * 0.5; 2];
                    speed = step(&fp, &tp, &mut state, &inp).next_speeds[0];
                    assert!(
                        speed >= -park_engage_speed(),
                        "a supported notch cannot roll backward"
                    );
                    if tick >= crate::sim_tick::seconds(59) {
                        lo = lo.min(speed);
                        hi = hi.max(speed);
                    }
                }
                println!(
                    "MEASURED notch fixture gears={} grade={degrees} command={command} capable={capable} gear={} speed={speed} spread={}",
                    tp.gears_fwd.len(),
                    state.gear,
                    hi - lo
                );
                if capable {
                    assert!(
                        speed > park_engage_speed(),
                        "every capable notch must sustain travel"
                    );
                }
            }
        }
        assert!(
            capable_notches > 0,
            "each class must exercise capable partial-pedal travel"
        );
    }
}

/// The player must receive the complete stopped pause followed by exactly one direction cut.
/// The pause is the Driver's: it counts ticks whose belts start at exact rest and any motion
/// refreshes it (`swap_ladder_direction`), so once the belts have stopped they stay stopped, and
/// the swap arrives on the tick after the whole countdown. A belt still creeping under the
/// brakes has not stopped. Fixture: full-speed entry on each construction, with a full
/// opposite-key hold.
#[test]
fn held_reversal_waits_at_rest_and_pays_exactly_one_cut() {
    for (fp, tp) in class_drivetrains() {
        for (reverse, degrees) in [(false, 0.0_f32), (false, 10.0), (true, -10.0)] {
            let dir = if reverse { -1.0 } else { 1.0 };
            let grade = fp.grip.side_weight * 2.0 * degrees.to_radians().sin();
            let mut state = TransmissionState {
                gear: if reverse {
                    tp.gears_rev.len() as u8
                } else {
                    tp.gears_fwd.len() as u8
                },
                reverse,
                ..fresh(&tp)
            };
            let mut speeds = [tp.governed_speed(reverse) * dir; 2];
            let mut held_ticks = 0;
            let mut cuts = 0;
            let mut cut_ticks = 0;
            let mut was_cut = false;
            let hold = (driver_actuation().reversal_hold_s.value / DT).ceil() as u8;
            for _ in 0..crate::sim_tick::seconds(30) {
                let at_rest = speeds == [0.0; 2];
                if state.reverse == reverse {
                    assert!(
                        at_rest || held_ticks == 0,
                        "held brakes keep stopped belts at rest"
                    );
                    held_ticks += usize::from(at_rest);
                }
                let mut inp = driver_input(speeds[0], grade, -dir);
                inp.speeds = speeds;
                inp.reactions = [grade * 0.5; 2];
                let report = step(&fp, &tp, &mut state, &inp);
                if state.reverse != reverse && !was_cut && report.shifting {
                    assert!(at_rest, "direction cannot change while rolling");
                    assert_eq!(
                        held_ticks,
                        usize::from(hold) + 1,
                        "all stopped hold ticks precede the swap"
                    );
                }
                cuts += usize::from(report.shifting && !was_cut);
                cut_ticks += usize::from(report.shifting);
                was_cut = report.shifting;
                if state.reverse == reverse {
                    assert!(
                        report
                            .next_speeds
                            .iter()
                            .all(|v| *v * dir >= -park_engage_speed())
                    );
                }
                speeds = report.next_speeds;
                if state.reverse != reverse
                    && !report.shifting
                    && speeds.iter().all(|v| *v * dir < -park_engage_speed())
                {
                    break;
                }
            }
            assert!(state.reverse != reverse && speeds[0] * dir < -park_engage_speed());
            assert_eq!(cuts, 1);
            assert_eq!(cut_ticks, usize::from(tp.shift_ticks.get()));
        }
    }
}

/// The one-way lever must carry the launch shortfall without opposing useful motion, and the
/// launch from an open clutch pays no cut. A supported launch on 20 degrees uses construction
/// inertia and never rolls out of the rest band.
#[test]
fn one_way_lever_launches_on_grade_without_rollback_or_a_launch_cut() {
    for (fp, tp) in class_drivetrains() {
        let load = fp.grip.side_weight * 2.0 * 20.0_f32.to_radians().sin();
        let initial = driver_input(0.0, load, 1.0);
        let launch = affordable_launch(&tp, &initial, 1.0).expect("a supported grade");
        let spare = price_driver_force(
            &tp,
            initial.supply,
            0.0,
            tp.gears_fwd[usize::from(launch - 1)],
            1.0,
            ClutchState::Slip,
        ) - load;
        let mut state = fresh(&tp);
        let mut speed = 0.0;
        let mut cuts = 0;
        let mut last_cut = false;
        let mut minimum = 0.0_f32;
        for tick in 0..crate::sim_tick::seconds(20) {
            let mut inp = driver_input(speed, load, 1.0);
            inp.reactions = [load * 0.5; 2];
            let report = step(&fp, &tp, &mut state, &inp);
            if tick == 0 {
                assert_eq!(state.gear, launch, "the launch takes the gear that holds");
            }
            assert!(
                !report.shifting || speed >= park_engage_speed(),
                "a launch from rest pays no cut"
            );
            cuts += usize::from(report.shifting && !last_cut);
            last_cut = report.shifting;
            speed = report.next_speeds[0];
            minimum = minimum.min(speed);
            assert!(
                report
                    .next_speeds
                    .iter()
                    .all(|v| *v >= -park_engage_speed())
            );
        }
        println!(
            "MEASURED S2 gears={} belt_kg={} launch={launch} gear={} spare_n={spare} load_n={load} cuts={cuts} min_speed={minimum} final_speed={speed}",
            tp.gears_fwd.len(),
            fp.inertia,
            state.gear
        );
        assert!(speed > park_engage_speed());
    }
}

/// The reversal pause and cut must hold both directions before launch. Driver control relies
/// on this when gravity pulls in the new request's direction. Fixture: stopped on a 10-degree face.
#[test]
fn reversal_pause_and_cut_hold_a_grade_in_both_directions() {
    for (fp, tp) in [(lab_fp(), lab_tp()), (grade_fixture_fp(), tiger_tp())] {
        for command in [-1.0_f32, 1.0] {
            let load = -command * fp.grip.side_weight * 2.0 * 10.0_f32.to_radians().sin();
            let mut state = TransmissionState {
                reverse: command > 0.0,
                park: true,
                reversal_hold_ticks: (driver_actuation().reversal_hold_s.value * (1.0 / DT)).ceil()
                    as u8,
                ..fresh(&tp)
            };
            let mut speed = 0.0;
            let mut cuts = 0;
            let mut was_cut = false;
            for _ in 0..crate::sim_tick::seconds(2) {
                let mut inp = driver_input(speed, load, command);
                inp.reactions = [load * 0.5; 2];
                let report = step(&fp, &tp, &mut state, &inp);
                cuts += usize::from(report.shifting && !was_cut);
                was_cut = report.shifting;
                speed = report.next_speeds[0];
                if state.reverse != (command < 0.0) || report.shifting {
                    assert!(
                        speed.abs() < 1e-5,
                        "reversal pause/cut drifted at {speed} m/s"
                    );
                } else if speed * command > park_engage_speed() {
                    break;
                }
            }
            assert_eq!(state.reverse, command < 0.0);
            assert_eq!(cuts, 1);
            assert!(speed * command > park_engage_speed());
            assert!(state.gear <= tp.launch_gears);
        }
    }
}

/// A cut with the pedal held opens the clutch, and the park latch holds a hull the cut brings to
/// rest or back: the Driver judges a cut's landing no lower than rest (`driver.rs`, the landing),
/// as the design states (`architecture.md`, "the park latch holds a hull the cut stops"). The latch
/// reads a tick's starting speeds, so a belt passes rest by at most one tick's deceleration `a·dt`,
/// covering at most `a·dt²`, before its latched stop arrests it against the grade at
/// `d = (C − L/2)/J`, over at most `(a·dt)²/(2d)` (DERIVED: `a = L/(2J)`, `L` the grade's load,
/// `C` a side's sliding rating, `J` a side's belt inertia, the fixture's only mass). A mutant
/// leaving the hull unheld through the cut rolls back through the cut's second half. Fixture: a
/// grade loading three quarters of the sliding rating, which holds a shipped tank's rated slope,
/// entered at the speed the cut sheds in half its length.
#[test]
fn a_cut_on_a_grade_loses_no_ground_past_the_latch() {
    for (fp, tp) in class_drivetrains() {
        let load = 0.75 * 2.0 * tp.brake_capacity_n;
        let a = load / (2.0 * fp.inertia);
        let d = (tp.brake_capacity_n - load / 2.0) / fp.inertia;
        let bound = a * DT * DT + (a * DT).powi(2) / (2.0 * d);
        let mut state = TransmissionState {
            launch: LaunchState::Locked,
            ..fresh(&tp)
        };
        state.shift_ticks = tp.shift_ticks.get();
        let mut speed = 0.5 * a * f32::from(tp.shift_ticks.get()) * DT;
        let (mut travel, mut lowest) = (0.0_f32, 0.0_f32);
        for _ in 0..u32::from(tp.shift_ticks.get()) + crate::sim_tick::seconds(1) {
            let mut inp = driver_input(speed, load, 1.0);
            inp.reactions = [load * 0.5; 2];
            speed = step(&fp, &tp, &mut state, &inp).next_speeds[0];
            travel += speed * DT;
            lowest = lowest.min(travel);
        }
        assert!(
            -lowest <= bound,
            "the cut lost {} m against a bound of {bound} m",
            -lowest
        );
    }
}

/// Fixture: a tank coasting near its top gear's governed speed on ground that resists its rolling by a
/// twentieth of the weight, and what it may gain while the foot goes down on a slope that takes
/// `slope_n` (m/s, DERIVED: the slope's pull for the pedal's whole stroke).
fn coasting(
    fp: &FixtureConstruction,
    tp: &TransmissionParams,
    reverse: bool,
    slope_n: f32,
) -> (TransmissionState, RidingHull, f32) {
    let dir = if reverse { -1.0 } else { 1.0 };
    let ladder = if reverse {
        &tp.gears_rev
    } else {
        &tp.gears_fwd
    };
    let gear = ladder.len() as u8;
    let speed = 0.9 * tp.governed_speed(reverse);
    let omega_e = speed * tp.ratio(reverse, gear) / tp.sprocket_radius;
    let state = TransmissionState {
        reverse,
        ..locked_in(tp, gear, omega_e)
    };
    let weight = 2.0 * fp.grip.side_weight;
    let mut hull = RidingHull::new(fp, dir * speed);
    hull.slope_n = slope_n;
    hull.rolling_n = 0.05 * weight;
    let gained = slope_n.abs() / weight * super::super::derive::G * brake_apply_s();
    (state, hull, speed + gained)
}

/// Let go on a slope its brakes hold, a tank parks and stays, whichever way it points and whichever
/// ladder it rolls in; a light lever stops it sooner, and on the level the foot stays off until the
/// landing. A player who lets go or brakes a little on a hill relies on it. Mutants: a foot that leaves
/// the slope to the player, and a lever's share taken in place of the slope's, which the slope outruns.
/// How long it takes is `sim::tests::a_released_tank_stops_down_a_slope_as_on_the_level`'s, on the
/// Driver's own reading. Fixture: a slope pulling half of what both brakes slide at, read exactly, and
/// two minutes.
#[test]
fn a_released_tank_parks_on_a_slope_whichever_way_it_rolls() {
    for (fp, tp) in class_drivetrains() {
        for reverse in [false, true] {
            let dir = if reverse { -1.0 } else { 1.0 };
            let idle_speed =
                tp.engine.idle_rpm * RPM_TO_RAD * tp.sprocket_radius / tp.ratio(reverse, 1);
            for slope in [-tp.brake_capacity_n, 0.0, tp.brake_capacity_n] {
                let stops = |lever: f32| {
                    let (mut state, mut hull, fastest) = coasting(&fp, &tp, reverse, slope);
                    let ticks = (0..crate::sim_tick::seconds(120)).find(|_| {
                        let rolling = dir * hull.belts[0];
                        hull.drive(&fp, &tp, &mut state, -dir * lever, 0.0);
                        assert!(
                            dir * hull.speed <= fastest,
                            "slope {slope} reverse={reverse}: ran on at {} m/s",
                            hull.speed
                        );
                        assert!(
                            slope != 0.0
                                || lever != 0.0
                                || rolling < idle_speed
                                || state.brake_pedal <= PEDAL_ROUNDING,
                            "the foot is down on the level at {rolling} m/s"
                        );
                        state.park
                    });
                    assert!(
                        ticks.is_some(),
                        "slope {slope} reverse={reverse}: never parked"
                    );
                    if lever == 0.0 {
                        for _ in 0..crate::sim_tick::seconds(5) {
                            hull.drive(&fp, &tp, &mut state, 0.0, 0.0);
                        }
                        assert!(state.park && hull.belts == [0.0; 2], "parked, it stays");
                    }
                    ticks
                };
                assert!(
                    stops(super::super::drive::drive_feel().notch_step()) < stops(0.0),
                    "slope {slope} reverse={reverse}: a light lever stops it sooner"
                );
            }
        }
    }
}

/// With only the turn held on a slope, a tank coasts round as on the level: the foot gives back the
/// slope until the turn has the tank in hand, about its middle or in first gear, and from then on lifts
/// and stays off. A player relies on it to come about on a hill without a pedal. Mutants: a foot kept
/// off a turning tank, which runs away, and one kept on, which the engine turns against. Fixture: a
/// slope pulling three quarters of what one brake slides at, read exactly, and two minutes.
#[test]
fn a_turn_held_on_a_slope_gives_back_the_slope_until_it_drives() {
    for (fp, tp) in mean_hold_drivetrains().chain([side_clutch_drivetrain()]) {
        let slope = -0.75 * tp.brake_capacity_n;
        let (mut state, mut hull, fastest) = coasting(&fp, &tp, false, slope);
        let mut in_hand = false;
        for _ in 0..crate::sim_tick::seconds(120) {
            let foot = state.brake_pedal;
            hull.drive(&fp, &tp, &mut state, 0.0, 1.0);
            assert!(hull.speed <= fastest, "ran on at {} m/s", hull.speed);
            assert!(
                !in_hand || state.brake_pedal == 0.0 || state.brake_pedal < foot,
                "the foot brakes the turn at {:?}",
                hull.belts
            );
            in_hand |= state.steer.holds_mean() || (state.gear == 1 && state.shift_ticks == 0);
        }
        assert!(in_hand, "still coasting at {:?} in {state:?}", hull.belts);
        let [outer, inner] = hull.belts;
        assert!(
            inner <= park_engage_speed() && outer > park_engage_speed(),
            "still coasting round at {:?}",
            hull.belts
        );
    }
}

/// Down a slope steeper than one brake holds, a tank coasting round does not run away: at speed its
/// turn holds one belt a little behind the other, so it keeps both brakes but for that little. A player
/// relies on it to come round on a steep hill. Mutant: the belt a turn goes round with let off by the
/// key's travel, which leaves one brake for the tank and carries it on to its top gear's crank ceiling.
/// Fixture: a slope pulling one and a half times what a brake slides at, and two minutes.
#[test]
fn a_turn_down_a_steep_slope_keeps_both_brakes() {
    let (fp, tp) = side_clutch_drivetrain();
    let (mut state, mut hull, _) = coasting(&fp, &tp, false, -1.5 * tp.brake_capacity_n);
    let entry = hull.speed;
    for _ in 0..crate::sim_tick::seconds(120) {
        hull.drive(&fp, &tp, &mut state, 0.0, 1.0);
    }
    assert!(
        hull.speed < entry,
        "ran on at {} m/s from {entry}",
        hull.speed
    );
}

/// Released between solver rest and first-gear idle, the Driver's foot stops the hull and park
/// latches at that rest. Without the construction-derived settling ask this entry coasts on; a
/// lever thrown on the rolling hull is the whole brake at once.
#[test]
fn released_sub_idle_motion_stops_and_parks() {
    for (fp, tp) in class_drivetrains() {
        let idle_speed = tp.engine.idle_rpm * RPM_TO_RAD * tp.sprocket_radius / tp.gears_fwd[0];
        let mut state = fresh(&tp);
        let mut speeds = [(idle_speed + park_engage_speed()) * 0.5; 2];
        // DERIVED: half a full stroke's impulse exceeds every fixture's sub-idle momentum.
        for _ in 0..(brake_apply_s() / DT).ceil() as usize + 1 {
            let start = speeds;
            speeds = step(&fp, &tp, &mut state, &input(0.0, 0.0, speeds, [0.0; 2])).next_speeds;
            assert_eq!(state.park, start == [0.0; 2], "park latches at rest only");
        }
        assert!(state.park);
        assert_eq!(speeds, [0.0; 2]);
    }
}

/// The service brake's force is its pedal's share of the sliding capacity. A player's light
/// lever relies on never getting more than its own share, and a full one on building to the
/// whole. A yes/no brake, a foot that jumps to its ask and a release that keeps braking fail.
#[test]
fn service_force_follows_the_pedal_to_the_levers_share_and_back() {
    let feel = super::super::drive::drive_feel();
    for (fp, mut tp) in class_drivetrains() {
        tp.clutch_capacity = 0.0; // Fixture isolation: no main-clutch torque.
        for reverse in [false, true] {
            let dir = if reverse { -1.0 } else { 1.0 };
            let ladder = if reverse {
                &tp.gears_rev
            } else {
                &tp.gears_fwd
            };
            // Fixture: belts held near the top gear's governed speed, below the crank ceiling.
            let speeds = [0.9 * tp.governed_speed(reverse) * dir; 2];
            for share in [feel.notch_step(), 1.0] {
                let mut state = TransmissionState {
                    gear: ladder.len() as u8,
                    reverse,
                    ..fresh(&tp)
                };
                let mut brake = |command: f32| {
                    let report = step(&fp, &tp, &mut state, &input(command, 0.0, speeds, [0.0; 2]));
                    assert!(
                        report.next_speeds.iter().all(|v| *v * dir > 0.0),
                        "the fixture must slide through the whole tick"
                    );
                    report.forces.map(|force| -force * dir)
                };
                let pressing = (brake_apply_s() / DT).ceil() as usize;
                for tick in 1..=pressing {
                    let travel = (tick as f32 * DT / brake_apply_s()).min(share);
                    // Resolution: one f32 rounding per tick of travel, then the f32 publication.
                    let rounding = (tick + 2) as f32 * f32::EPSILON * tp.brake_capacity_n;
                    for force in brake(-dir * share) {
                        assert!(
                            (force - travel * tp.brake_capacity_n).abs() <= rounding,
                            "tick {tick} of a {share} lever brakes {force} N at travel {travel}"
                        );
                    }
                }
                let mut previous = [share * tp.brake_capacity_n; 2];
                for _ in 0..(share / (feel.rise_per_second.0 * DT)).ceil() as usize {
                    let force = brake(0.0);
                    assert!((0..2).all(|side| force[side] < previous[side]));
                    previous = force;
                }
                assert_eq!(previous, [0.0; 2], "a released pedal leaves no brake on");
            }
        }
    }
}

/// A braked stop up a grade becomes a hold: however light the lever that slowed the hull, the
/// stops refuse motion back over the gear whole, so the player never rolls back between the brake
/// and park. Bounds that scale the hold with the pedal, or open before park latches, roll back.
#[test]
fn any_braked_stop_up_the_rated_grade_ends_held() {
    for (fp, tp) in class_drivetrains() {
        for reverse in [false, true] {
            let dir = if reverse { -1.0 } else { 1.0 };
            // The sliding rating is the rated grade's pull per side.
            let load = dir * tp.brake_capacity_n;
            for share in [super::super::drive::drive_feel().notch_step(), 1.0] {
                let mut state = TransmissionState {
                    reverse,
                    ..fresh(&tp)
                };
                let mut speeds = [dir; 2]; // Fixture: 1 m/s up the grade.
                let mut rested = 0;
                // DERIVED: the grade alone stops the hull within `v I / R`; two ticks more
                // land it and latch park.
                for _ in 0..(fp.inertia / (tp.brake_capacity_n * DT)).ceil() as usize + 2 {
                    let inp = input(-dir * share, 0.0, speeds, [load; 2]);
                    speeds = step(&fp, &tp, &mut state, &inp).next_speeds;
                    assert!(
                        speeds.iter().all(|v| *v * dir >= 0.0),
                        "a {share} lever rolled back to {speeds:?}"
                    );
                    rested += usize::from(speeds == [0.0; 2]);
                }
                assert!(rested > 1 && state.park, "a {share} lever must end parked");
            }
        }
    }
}

/// The game's driving model: a light brake keeps the Driver's crank ceiling, and pedal, ceiling and a
/// turn's hold spend one device once. The engine relies on the first on a descent, the brake's rating
/// on the second: a ceiling dropped under any service brake overspeeds here; a ceiling or a hold with
/// its own whole budget beside the pedal's share overbrakes.
#[test]
fn a_light_brake_and_the_ceiling_share_one_capacity() {
    let notch = super::super::drive::drive_feel().notch_step();
    for (fp, tp) in class_drivetrains() {
        let gear = tp.gears_fwd.len() as u8;
        let ceiling = tp.engine.crank_limit_rpm * RPM_TO_RAD * tp.sprocket_radius
            / tp.gears_fwd[usize::from(gear - 1)];
        // Fixture: descents between the notch's share and the rating, and past the rating.
        for load in [(notch + 1.0) * 0.5, 2.0].map(|share| share * tp.brake_capacity_n) {
            // Fixture: straight, a belt held at half the other's speed, and one held at rest.
            for steer in [0.0, 0.5, 1.0] {
                let mut state = TransmissionState {
                    gear,
                    brake_pedal: notch,
                    ..fresh(&tp)
                };
                let mut inp = input(-notch, steer, [ceiling; 2], [-load; 2]);
                // Fixture, the game's damage model: a knocked-out transmission passes nothing, so
                // the belts feel the brakes alone.
                inp.supply.transmission_condition = 0.0;
                let report = step(&fp, &tp, &mut state, &inp);
                // Resolution: f32 integration and publication at data-derived magnitudes.
                if load < tp.brake_capacity_n {
                    assert!(report.next_speeds.iter().all(|v| *v <= ceiling + 1e-5));
                }
                assert!(
                    report
                        .forces
                        .iter()
                        .all(|force| -force <= tp.brake_capacity_n * (1.0 + 4.0 * f32::EPSILON)),
                    "steering {steer}, the stops brake {:?} N against one {} N device a side",
                    report.forces,
                    tp.brake_capacity_n
                );
            }
        }
    }
}

/// A braking Driver still steers, and the stop still ends with both belts at rest, which park and
/// the reversal wait for. Steering dropped by any opposing lever fails the first tick; steering
/// kept to the end, or a landing band that leaves out the turn's own belt difference, holds the
/// inner belt at rest while the crank drives the outer one, and never parks.
#[test]
fn an_opposing_lever_steers_and_still_lands_both_belts() {
    for (fp, tp) in class_drivetrains() {
        for reverse in [false, true] {
            let (ladder, dir) = if reverse {
                (&tp.gears_rev, -1.0)
            } else {
                (&tp.gears_fwd, 1.0)
            };
            let entry = tp.governed_speed(reverse);
            for share in [super::super::drive::drive_feel().notch_step(), 1.0] {
                let mut state = TransmissionState {
                    gear: ladder.len() as u8,
                    reverse,
                    ..fresh(&tp)
                };
                let mut hull = RidingHull::new(&fp, dir * entry);
                hull.drive(&fp, &tp, &mut state, -dir * share, 1.0);
                assert_ne!(
                    hull.belts[0], hull.belts[1],
                    "a {share} lever turned the steering off"
                );
                // DERIVED: the foot's travel, then the tank's momentum over what one side's brake
                // takes at the lever's share; Fixture watchdog: twice that.
                let mass = 2.0 * (fp.grip.side_weight / super::super::derive::G + fp.inertia);
                let stop_s = brake_apply_s() + mass * entry / (share * tp.brake_capacity_n);
                for _ in 0..(2.0 * stop_s / DT).ceil() as usize {
                    hull.drive(&fp, &tp, &mut state, -dir * share, 1.0);
                    if state.park {
                        break;
                    }
                }
                assert!(
                    state.park && hull.belts == [0.0; 2],
                    "a {share} lever with the steering held left the belts at {:?}",
                    hull.belts
                );
            }
        }
    }
}

/// Throttle pressed while the foot still lifts waits for it: no pull and no gear choice until the
/// brake is off, then both at once. Dropping either gate drives or picks a gear against the brake.
#[test]
fn throttle_waits_for_the_lifting_foot() {
    let lift = 1.0 / super::super::drive::drive_feel().rise_per_second.0;
    for (fp, tp) in class_drivetrains() {
        for dir in [1.0, -1.0] {
            let mut state = TransmissionState {
                reverse: dir < 0.0,
                brake_pedal: 1.0,
                ..fresh(&tp)
            };
            let inp = driver_input(dir, 0.0, dir); // Fixture: rolling at 1 m/s on the level.
            for _ in 0..(lift / DT).ceil() as usize {
                let report = step(&fp, &tp, &mut state, &inp);
                let lifted = state.brake_pedal == 0.0;
                assert_eq!(report.pulling, lifted);
                assert_eq!(state.launch != LaunchState::Unchosen, lifted);
            }
            assert_eq!(state.brake_pedal, 0.0);
        }
    }
}

/// A backward engaged crank cannot fire, and its drag must oppose rotation. Removing the
/// signed loss or admitting combustion would let an empty station freewheel through rollback.
#[test]
fn backward_crank_has_only_opposing_motoring_drag() {
    for tp in [lab_tp(), tiger_tp()] {
        let omega = -tp.engine.governed_rpm * RPM_TO_RAD;
        let [fuel, catch, drag] = engine_torques(&tp, DriveSupply::WHOLE, omega, 1.0);
        assert_eq!([fuel, catch], [0.0; 2]);
        assert!(drag < 0.0);
        assert_eq!(drag, -engine_drag(&tp, -omega));
    }
}

/// The Driver must brake at the curve ceiling without buying a shift; without authority,
/// only the independent clutch guard remains. Fixture: overrun below top gear
/// where the ladder permits it, with a drive request whose fuel nets nothing at any crank
/// ([`braking_pedal`]), so no cut buys drive and the gear holds.
#[test]
fn ceiling_brake_requires_a_driver_and_holds_the_current_gear() {
    for (fp, tp) in class_drivetrains() {
        for reverse in [false, true] {
            let dir = if reverse { -1.0 } else { 1.0 };
            let ladder = if reverse {
                &tp.gears_rev
            } else {
                &tp.gears_fwd
            };
            let gear = ladder.len().saturating_sub(1).max(1) as u8;
            let ratio = ladder[usize::from(gear - 1)];
            let k = ratio / tp.sprocket_radius;
            let ceiling = tp.engine.crank_limit_rpm * RPM_TO_RAD / k;
            let speed = dir * ceiling;
            let pedal = braking_pedal(&tp);
            let mut inp = input(
                dir * pedal,
                0.0,
                [speed; 2],
                [-dir * (engine_drag(&tp, ceiling * k) * k * 0.5 + tp.brake_capacity_n * 0.25); 2],
            );
            inp.sensed = driver_input(speed, inp.reactions.iter().sum(), pedal * dir).sensed;
            let mut state = TransmissionState {
                gear,
                reverse,
                park: false,
                clutch: ClutchState::In,
                launch: LaunchState::Locked,
                omega_e: tp.engine.crank_limit_rpm * RPM_TO_RAD,
                ..fresh(&tp)
            };
            let initial = state;
            let staffed = step(&fp, &tp, &mut state, &inp);
            assert!(!staffed.shifting);
            assert_eq!(state.gear, gear);
            // Resolution: f32 integration at the construction-derived ceiling.
            assert!(staffed.next_speeds[0] * dir <= ceiling + 1e-5);
            inp.supply.control_authority = false;

            let unworked = step(&fp, &tp, &mut { initial }, &inp);
            // Resolution: distinguish braking from f32 integration roundoff.
            assert!(
                unworked.next_speeds[0] * dir > staffed.next_speeds[0] * dir + 1e-5,
                "ceiling brakes require a staffed Driver"
            );
        }
    }
}

/// Open-clutch rest cannot invent rev-match work. The Driver's catch is accounted separately;
/// the window blip requires both authority and an actual paid interruption.
#[test]
fn rev_match_requires_a_window_or_steering_and_authority() {
    let tp = lab_tp();
    for authority in [false, true] {
        for shifting in [false, true] {
            let mut inp = input(1.0, 0.0, [5.0; 2], [0.0; 2]);
            inp.supply.control_authority = authority;

            let controls = driver(&construction(&lab_fp()), &tp, &mut fresh(&tp), &inp);
            let omega = tp.engine.idle_rpm * RPM_TO_RAD;
            let h = crate::sim_tick::SIM_STEP.solver_dt();
            let (blipped, _) = crank_free(
                &tp,
                controls.input.supply,
                None, // The input steers nothing.
                false,
                shifting,
                0.0,
                5.0,
                100.0,
                omega,
                h,
            );
            let [_, catch, drag] = engine_torques(&tp, controls.input.supply, omega, 0.0);
            let released = CrankImpulse::of(catch, drag, h);
            assert_eq!(blipped.fuel > released.fuel, authority && shifting);
        }
    }
}

/// A pending reversal uses brakes, never the old ladder's catch against rollback. The player
/// relies on the same control regime whether rest was sampled or skipped between ticks.
/// Removing the no-pedal direction check couples the latched entry on its second tick;
/// the skipped-rest entry also catches a park-only fix.
#[test]
fn pending_reversal_does_not_power_rollback() {
    for (fp, tp) in class_drivetrains() {
        for reverse in [false, true] {
            let dir = if reverse { -1.0 } else { 1.0 };
            let ladder = if reverse {
                &tp.gears_rev
            } else {
                &tp.gears_fwd
            };
            // Fixture: exceed even maximum clutch pull plus brakes by enough to skip the rest
            // band in one tick. The bound is independent of the solved clutch torque.
            let load = 2.0 * tp.brake_capacity_n * tp.brake_static_factor
                + tp.clutch_capacity * ladder[0] / tp.sprocket_radius * 0.5
                + 4.0 * park_engage_speed() * fp.inertia * (1.0 / DT);
            // Fixture: the same overload from latched and skipped-rest entries, plus the
            // modest overload from a moving reversal that can otherwise cycle through rest.
            for (entry, load) in [
                (0.0, load),
                (2.0 * park_engage_speed(), load),
                (2.0, 1.5 * tp.brake_capacity_n * tp.brake_static_factor),
            ] {
                let mut state = TransmissionState {
                    reverse,
                    reversal_hold_ticks: (driver_actuation().reversal_hold_s.value * (1.0 / DT))
                        .ceil() as u8,
                    ..fresh(&tp)
                };
                let mut speeds = [dir * entry; 2];
                for tick in 0..(1.0 / DT) as usize * 5 {
                    let mut inp = input(-dir, 0.0, speeds, [dir * load; 2]);
                    inp.sensed = driver_input(speeds[0], dir * 2.0 * load, -dir).sensed;
                    let report = step(&fp, &tp, &mut state, &inp);
                    if speeds[0] * dir <= -park_engage_speed() {
                        assert!(
                            !report.driving,
                            "old ladder powered rollback: entry={entry} tick={tick}"
                        );
                        assert!(
                            report.next_speeds.iter().all(|v| v * dir < 0.0),
                            "an over-capacity slide cannot return to rest"
                        );
                    }
                    if tick == 0 && entry == 2.0 * park_engage_speed() {
                        assert!(
                            report
                                .next_speeds
                                .iter()
                                .all(|v| v * dir <= -park_engage_speed()),
                            "fixture must cross zero without sampling the rest band"
                        );
                        assert!(!state.park);
                    }
                    assert_eq!(
                        state.reverse, reverse,
                        "sliding cannot complete a direction cut"
                    );
                    assert!(!report.shifting);
                    speeds = report.next_speeds;
                }
                assert!(speeds.iter().all(|v| v * dir < -park_engage_speed()));
                assert!(state.reversal_hold_ticks > 0);
                println!(
                    "MEASURED pending reversal gears={} reverse={reverse} entry={entry} final={} park={} clutch={:?}",
                    tp.gears_fwd.len(),
                    speeds[0],
                    state.park,
                    state.clutch
                );
            }
        }
    }
}

/// A restaffed Driver retains the gear during rollback, never buying a cut for
/// backward motoring drag.
#[test]
fn restaffed_rollback_retains_gear_and_refuses_backward_overrev() {
    let (fp, tp) = (grade_fixture_fp(), tiger_tp());
    // Fixture: retained upper-middle forward gear, rollback at 2 m/s on ten degrees.
    let gear = (tp.gears_fwd.len() * 3 / 4) as u8;
    let speed = -2.0;
    let load = fp.grip.side_weight * 2.0 * 10.0_f32.to_radians().sin();
    let mut inp = driver_input(speed, load, 1.0);
    inp.reactions = [load * 0.5; 2];
    let initial = TransmissionState {
        gear,
        clutch: ClutchState::In,
        launch: LaunchState::Locked,
        omega_e: speed * tp.gears_fwd[usize::from(gear - 1)] / tp.sprocket_radius,
        ..fresh(&tp)
    };
    let mut state = initial;
    inp.supply.control_authority = false;

    inp.supply.task_rate = 0.0;
    assert!(!step(&fp, &tp, &mut state, &inp).shifting);
    inp.supply = DriveSupply::WHOLE;
    inp.intent = DriveIntent::Axes(DriveAxes {
        throttle: 1.0,
        steer: 0.0,
    });
    let report = step(&fp, &tp, &mut state, &inp);
    assert!(!report.shifting, "restaffing cannot buy a rollback cut");
    assert_eq!(state.gear, gear);
}

/// The game's damage model: with the transmission out of action nothing else holds the crank, and
/// the engine's own friction stops it exactly, from either side of rest, and never turns it about: the
/// player hears no engine that burns nothing start again. A friction that pushes at rest, or one
/// signed one way, fails. Fixture: rest, and half and a third of what one interval of the friction
/// takes off the crank, on both sides of it.
#[test]
fn engine_friction_stops_a_free_crank_and_never_turns_it_about() {
    let h = crate::sim_tick::SIM_STEP.solver_dt();
    for (fp, tp) in class_drivetrains() {
        let fp = construction(&fp);
        let taken = engine_drag(&tp, 0.0) * h / tp.engine_inertia;
        for share in [-0.5, -1.0 / 3.0, 0.0, 1.0 / 3.0, 0.5] {
            let state = TransmissionState {
                omega_e: share * taken,
                ..fresh(&tp)
            };
            let mut tick = unpowered_contact_tick(&fp, &tp, state, [0.0; 2], 0.0);
            tick.advance(&fp, &tp, [0.0; 2], h);
            assert_eq!(
                tick.state.transmission.omega_e, 0.0,
                "from {share} of one interval's friction"
            );
        }
    }
}

/// The friction that resists a belt's motion holds it at rest up to its limit, and past the limit the
/// belt runs. A tank with nobody at its controls relies on it to stay where it stopped, with no brake
/// on. The engine's friction holds both belts through a closed clutch, multiplied by the gear; the
/// ground's rolling holds each, whatever the clutch does. Mutants: engine friction that stops the
/// crank alone; rolling that fades out at rest; either without its limit.
/// Fixture: belts and crank at rest in each gear, loaded alike by a tenth less and a tenth more than
/// what should hold them, either way.
#[test]
fn friction_holds_a_belt_at_rest_up_to_its_limit() {
    let h = crate::sim_tick::SIM_STEP.solver_dt();
    for (fp, tp) in class_drivetrains() {
        let rolling = 0.05 * fp.grip.side_weight; // Fixture: a side's rolling resistance, N.
        let fp = construction(&fp);
        for gear in 1..=tp.gears_fwd.len() as u8 {
            let k = tp.ratio(false, gear) / tp.sprocket_radius;
            let engine = 0.5 * engine_drag(&tp, 0.0) * k; // Each belt's half of the crank's.
            for (condition, rolling, limit) in [
                (1.0, 0.0, engine),
                (0.0, rolling, rolling),
                (1.0, rolling, engine + rolling),
            ] {
                for (share, holds) in [(0.9, true), (1.1, false)] {
                    for sign in [-1.0, 1.0] {
                        let supply = DriveSupply {
                            control_authority: false,
                            task_rate: 0.0,
                            engine_in_action: false,
                            transmission_condition: condition,
                        };
                        let mut tick = DriveTick::new(
                            &fp,
                            &tp,
                            DriveState {
                                transmission: locked_in(&tp, gear, 0.0),
                                speeds: [0.0; 2],
                                phases: [0.0; 2],
                            },
                            &TransmissionInput {
                                supply,
                                rolling: [rolling; 2],
                                ..input(0.0, 0.0, [0.0; 2], [0.0; 2])
                            },
                        );
                        let load = f64::from(sign * share * limit);
                        tick.advance(&fp, &tp, [load; 2], h);
                        let report = tick.report(1);
                        assert_eq!(
                            report.held, [holds; 2],
                            "gear {gear}, transmission {condition}, rolling {rolling} N: {load} N on \
                             each belt moves it at {:?} m/s",
                            report.next_speeds
                        );
                        assert!(
                            holds || report.next_speeds.iter().all(|v| v * sign > 0.0),
                            "a belt past its hold runs with its load"
                        );
                    }
                }
            }
        }
    }
}

/// The game's damage model: a tank with nobody at its controls, still rolling, comes to rest where
/// its engine's friction and the ground's rolling hold it, and past what they hold it goes on. Every
/// tank whose crew is out of action relies on the first to leave the solver, and on the second to end
/// at a slope's foot and not on its face. Mutants: friction that fades out at rest leaves the belts
/// creeping on the gentle slope; a stop for want of a crew holds them on the steep one.
/// Fixture: half the middle gear's governed speed either way, its transmission in action and out of
/// it, on the level and on slopes of half and one and a half times what holds it.
#[test]
fn a_tank_with_nobody_at_its_controls_rolls_to_rest_where_friction_holds_it() {
    for (fp, tp) in class_drivetrains() {
        let weight = 2.0 * fp.grip.side_weight;
        let rolling = 0.05 * weight; // Fixture: the ground's rolling resistance, N.
        let gear = tp.gears_fwd.len().div_ceil(2) as u8;
        let k = tp.ratio(false, gear) / tp.sprocket_radius;
        for condition in [1.0, 0.0] {
            let holds = rolling
                + if condition > 0.0 {
                    engine_drag(&tp, 0.0) * k
                } else {
                    0.0
                };
            for dir in [-1.0, 1.0] {
                for share in [0.0, 0.5, 1.5] {
                    let entry = dir * 0.5 * tp.engine.governed_rpm * RPM_TO_RAD / k;
                    let mut state = locked_in(&tp, gear, entry * k);
                    let mut hull = RidingHull::new(&fp, entry);
                    hull.rolling_n = rolling;
                    hull.slope_n = -dir * share * holds;
                    hull.supply = DriveSupply {
                        control_authority: false,
                        task_rate: 0.0,
                        engine_in_action: false,
                        transmission_condition: condition,
                    };
                    // DERIVED: the hull, its belts and its crank lose their speed to what holds them
                    // less the slope, and the ground alone holds at least the rolling's part of it.
                    let mass = coupled_mass(&construction(&fp)) + tp.engine_inertia * k * k;
                    let stop = mass * entry.abs() / ((1.0 - share).abs() * holds);
                    let ticks = (stop / DT).ceil() as u32 + crate::sim_tick::seconds(1);
                    let mut report = TransmissionReport::default();
                    for _ in 0..ticks {
                        report = hull.drive(&fp, &tp, &mut state, 0.0, 0.0);
                    }
                    assert!(!state.park, "nobody is there to set the lever");
                    let case = format!(
                        "transmission {condition}, {share} of its hold, entry {entry} m/s: belts at \
                         {:?} m/s",
                        report.next_speeds
                    );
                    if share < 1.0 {
                        assert_eq!(report.held, [true; 2], "{case}");
                    } else {
                        assert!(
                            report
                                .next_speeds
                                .iter()
                                .all(|v| v * dir > park_engage_speed()),
                            "{case}"
                        );
                    }
                }
            }
        }
    }
}

/// The game's driving and damage model: a staffed station can retain its park lever when
/// the engine HP pool is emptied. A steering request with no task work must not release it.
#[test]
fn zero_rate_steering_retains_park_on_a_supported_slope() {
    for (fp, tp) in class_drivetrains() {
        // Fixture: ten-degree supported grade; no stored crank energy can turn the belts.
        let grade = fp.grip.side_weight * 10.0_f32.to_radians().sin();
        let mut state = TransmissionState {
            park: true,
            gear: tp.launch_gears,
            omega_e: 0.0,
            ..fresh(&tp)
        };
        let mut speeds = [0.0; 2];
        for tick in 0..crate::sim_tick::seconds(2) {
            let mut inp = input(
                0.0,
                if tick < crate::sim_tick::seconds(1) {
                    1.0
                } else {
                    0.0
                },
                speeds,
                [grade; 2],
            );
            inp.supply.task_rate = 0.0;
            inp.supply.engine_in_action = false;
            let report = step(&fp, &tp, &mut state, &inp);
            assert!(state.park, "unworked steering must retain the park lever");
            // Resolution: f32 stop-force cancellation at the supported rest.
            assert!(report.next_speeds.iter().all(|v| v.abs() < 1e-5));
            speeds = report.next_speeds;
        }
    }
}

/// The game's driving and damage model: service brakes belong to the staffed Driver,
/// independently of engine throughput. An empty station retains only construction drag.
#[test]
fn zero_rate_staffed_descent_keeps_the_crank_ceiling_with_brakes() {
    for (fp, tp) in class_drivetrains() {
        // Fixture: upper-middle gear at the ceiling; descent demand exceeds drag by a
        // construction-scaled share of service capacity, so both staffing cases differ.
        let gear = (tp.gears_fwd.len() * 3 / 4).max(1) as u8;
        let k = tp.gears_fwd[usize::from(gear - 1)] / tp.sprocket_radius;
        let ceiling = tp.engine.crank_limit_rpm * RPM_TO_RAD / k;
        let grade = engine_drag(&tp, tp.engine.crank_limit_rpm * RPM_TO_RAD) * k * 0.5
            + tp.brake_capacity_n * 0.25;
        let state = TransmissionState {
            gear,
            park: false,
            clutch: ClutchState::In,
            launch: LaunchState::Locked,
            omega_e: tp.engine.crank_limit_rpm * RPM_TO_RAD,
            ..fresh(&tp)
        };
        let mut inp = input(0.0, 0.0, [ceiling; 2], [-grade; 2]);
        inp.supply.task_rate = 0.0;
        inp.supply.engine_in_action = false;
        let staffed = step(&fp, &tp, &mut { state }, &inp);
        // Resolution: f32 integration at a data-derived ceiling.
        assert!(staffed.next_speeds[0] <= ceiling + 1e-5);
        inp.supply.control_authority = false;

        let unstaffed = step(&fp, &tp, &mut { state }, &inp);
        assert!(unstaffed.next_speeds[0] > ceiling);
    }
}

/// A phase hold remains a service brake with an empty station, but it cannot work the
/// retained park lever or refill the crank. The phase gate relies on this independent hold.
#[test]
fn explicit_hold_without_a_driver_retains_construction_rest() {
    let (fp, tp) = (lab_fp(), lab_tp());
    let mut inp = input(0.0, 0.0, [0.0; 2], [1000.0; 2]); // Fixture: within service capacity.
    inp.intent = DriveIntent::Brake;
    inp.supply.control_authority = false;
    let mut state = TransmissionState {
        park: false,
        omega_e: 0.0,
        ..fresh(&tp)
    };
    let report = step(&fp, &tp, &mut state, &inp);
    assert!(!state.park);
    assert_eq!(state.clutch, ClutchState::In);
    assert_eq!(report.next_speeds, [0.0; 2]);
    assert_eq!(report.burn, 0.0);
}

/// Admission follows algebraic domains and representability, not a vehicle class's scale.
/// Fixture extremes must retain both representable arithmetic and resolvable conditioning.
#[test]
fn construction_admits_finite_scales_and_refuses_unrepresentable_arithmetic() {
    let mut a = tiger_drivetrain();
    let engine = &mut a.spec.engine;
    engine.idle_rpm.0 = 25000.0;
    engine.governed_rpm.0 = 40000.0;
    engine.crank_limit_rpm.0 = 40100.0; // Fixture: completed fuel cut.
    engine.rated_rpm.0 = 40000.0;
    engine.torque_curve.0 = vec![(25000.0, 200000.0), (40000.0, 150000.0)];
    let resolved_inertia = (200000.0 / engine_control().idle_catch_droop_rpm.value
        + 200000.0 * engine.drag_fraction.0 * (1.0 - motoring_drag_base_share()) / 32500.0)
        * inertia_per_slope()
        * 1.001;
    engine.inertia_kgm2.0 = resolved_inertia;
    engine.clutch_capacity_nm.0 = 100000.0;
    a.spec.brakes.static_factor.0 = 3.0;
    a.mount.belt_inertia = 0.5;
    a.spec.gearbox.shift_secs.0 = 3.5;
    assert!(refusal(&a).contains("conditioning"));
    a.mount.belt_inertia = 8_000.0; // Fixture: separates the independent steering and stop normals.
    assert!(a.admit().is_ok());
    a.spec.engine.inertia_kgm2.0 = 0.01;
    a.spec.engine.clutch_capacity_nm.0 = 50.0;
    assert!(a.admit().is_err());
    a.spec.engine.inertia_kgm2.0 = resolved_inertia;
    a.spec.gearbox.shift_secs.0 = (f32::from(u8::MAX) + 1.0) / (1.0 / DT);
    assert!(a.admit().is_err());
    // A cut that rounds to no tick would change gear with the clutch in, unfelt by the ledger.
    a.spec.gearbox.shift_secs.0 = 0.4 / (1.0 / DT);
    assert!(a.admit().is_err());
    a.spec.gearbox.shift_secs.0 = 3.5;
    a.mount.belt_inertia = f32::MIN_POSITIVE;
    assert!(a.admit().is_err());
}

/// The coast expectation solves the force balance the laws state, on every construction.
#[test]
fn coast_expectation_balances_the_grade_for_every_drivetrain() {
    for (fp, mut tp) in class_drivetrains() {
        let mut roots = 0;
        for fraction in [tp.drag_fraction, 0.7] {
            // Fixture: includes a slow root on the seed.
            tp.drag_fraction = fraction;
            let weight = fp.grip.side_weight * 2.0;
            let angle = 10.0_f32.to_radians(); // Fixture slope.
            let rolling = crate::ground_types::GroundTypes::load_shipped()
                .get(crate::terrain_surface::surface().base.ground.as_str())
                .contact()
                .rolling_at(fp.grip.nominal_pressure_kpa);
            for gear in 1..=tp.gears_fwd.len() as u8 {
                if let Some(speed) =
                    crate::headless_test::coast_equilibrium(&tp, gear, weight, angle, rolling)
                {
                    roots += 1;
                    let k = tp.gears_fwd[usize::from(gear - 1)] / tp.sprocket_radius;
                    let drag = engine_drag(&tp, speed * k) * k;
                    let ground = weight * rolling * angle.cos(); // The hull's share and the belts'.
                    // Resolution: independent inverse and forward f32 arithmetic at vehicle-force scale.
                    assert!((drag + ground - weight * angle.sin()).abs() < force_margin(&tp));
                    println!(
                        "MEASURED coast gears={} gear={gear} drag_fraction={fraction} speed={speed}",
                        tp.gears_fwd.len()
                    );
                }
            }
        }
        assert!(
            roots > 0,
            "each Fixture must exercise an unclamped motoring root"
        );
    }
}

/// A free-crank solver interval must resolve the slope of its authored torque and fuel cut.
/// The constructor protects every admitted drivetrain, including Blender's fixture sheet.
#[test]
fn unresolved_crank_inertia_is_refused() {
    let mut a = tiger_drivetrain();
    let raw_slope = a
        .spec
        .engine
        .torque_curve
        .0
        .windows(2)
        .map(|p| ((p[1].1 - p[0].1) / (p[1].0 - p[0].0)).abs())
        .fold(0.0_f32, f32::max);
    let resolved = a.admit().unwrap();
    let cut_slope = resolved.raw_torque_at(resolved.engine.governed_rpm)
        / engine_control().governor_cut_rpm.value;
    assert!(
        cut_slope > raw_slope,
        "the fixture distinguishes raw slope from fuel cut"
    );
    a.spec.engine.inertia_kgm2.0 = (raw_slope + cut_slope) * 0.5 * inertia_per_slope();
    assert!(a.admit().is_err());
}

/// Finite authored scalars must not publish an overflowing crank-energy budget to the work law.
#[test]
fn overflowing_crank_energy_is_refused_before_play() {
    let mut a = tiger_drivetrain();
    // Fixture: finite inertia and angular speed whose energy overflows f32, with tiny reductions.
    let engine = &mut a.spec.engine;
    engine.idle_rpm.0 = 1e7;
    engine.governed_rpm.0 = 1e8;
    engine.crank_limit_rpm.0 = 2e8; // Fixture: finite crank whose energy overflows.
    engine.rated_rpm.0 = 1e8;
    engine.torque_curve.0 = vec![(1e7, 1.0), (1e8, 1.0)];
    engine.inertia_kgm2.0 = 1e25;
    a.spec.gearbox.forward_speeds_kmh.0 = vec![1e25, 2e25];
    a.spec.gearbox.reverse_speeds_kmh.0 = vec![1e25];
    let [forward, reverse] = a.radii();
    *forward = vec![(3.0, 8.0), (6.0, 16.0)];
    *reverse = vec![(3.0, 8.0)];
    let error = refusal(&a);
    assert!(error.contains("crank energy"), "{error}");
}

/// A cut's landing must use this hull's mass and both belt inertias on every construction.
#[test]
fn coupled_mass_uses_each_constructions_own_weight() {
    for (fp, _) in class_drivetrains() {
        let expected = 2.0 * fp.grip.side_weight / super::super::derive::G + 2.0 * fp.inertia;
        assert_eq!(
            coupled_mass(&construction(&fp)),
            expected,
            "landing mass belongs to this construction"
        );
    }
}

/// Admission refuses a live fuel rack at the do-not-exceed limit before any Driver can brake it.
#[test]
fn the_crank_limit_requires_completed_fuel_cut() {
    let mut a = tiger_drivetrain();
    a.spec.engine.crank_limit_rpm.0 = a.spec.engine.governed_rpm.0;
    let error = refusal(&a);
    assert!(
        error.contains("engine.crank_limit_rpm") && error.contains("fuel cut"),
        "{error}"
    );
    a.spec.engine.crank_limit_rpm.0 += engine_control().governor_cut_rpm.value;
    assert!(a.admit().is_ok());
}

/// Admission follows the torque law's slope, not how many samples the author used.
/// A collinear point must not force a construction fact to change.
#[test]
fn a_collinear_knot_does_not_change_crank_admission() {
    let mut drivetrain = tiger_drivetrain();
    let base = drivetrain.admit().unwrap();
    let curve = &mut drivetrain.spec.engine.torque_curve.0;
    // Fixture: a knot halfway along the curve's first line.
    let ((r0, t0), (r1, t1)) = (curve[0], curve[1]);
    curve.insert(1, (0.5 * (r0 + r1), 0.5 * (t0 + t1)));
    let refined = drivetrain
        .admit()
        .expect("a collinear knot must leave the inertia admission unchanged");
    for share in [0.0, 0.25, 0.5, 0.75, 1.0] {
        let rpm = r0 + share * (r1 - r0);
        // Resolution: f32 interpolation of the curve's torques.
        let rounding = 8.0 * f32::EPSILON * t0.max(t1);
        assert!((base.torque_at(rpm) - refined.torque_at(rpm)).abs() <= rounding);
    }
}

/// A genuinely steep torque branch must still be refused at the solver interval; authors must
/// correct physical inputs or the solver resolution, rather than change curve sampling.
#[test]
fn a_steep_torque_branch_is_refused_by_its_slope() {
    let mut drivetrain = tiger_drivetrain();
    let engine = &mut drivetrain.spec.engine;
    let curve = &mut engine.torque_curve.0;
    // Fixture: one rpm past the first point, a rise of twice the slope this crank resolves.
    let (rpm, torque) = curve[0];
    let rise = 2.0 * engine.inertia_kgm2.0 / inertia_per_slope();
    assert!(
        torque + rise < curve[1].1,
        "the fixture's knot stays under the curve's peak"
    );
    curve.insert(1, (rpm + 1.0, torque + rise));
    let error = refusal(&drivetrain);
    assert!(
        error.contains("torque slope") && error.contains("inertia_kgm2"),
        "{error}"
    );
}

/// The launch target follows the interior maximum of raw torque times fuel cut, not a knot
/// or a clamp to governed rpm. Fixture: x rpm past governed, torque `w + 9x` N m across the fuel
/// ramp of width `w` (the base of `w` keeps the rise at 9 N m/rpm at any width), so the pedal's
/// torque `(w + 9x)(1 − x/w)` peaks inside the ramp.
#[test]
fn launch_peak_can_lie_inside_the_fuel_cut_ramp() {
    let w = engine_control().governor_cut_rpm.value;
    let governed = 1000.0;
    let end = governed + 2.0 * w;
    let mut drivetrain = tiger_drivetrain();
    let engine = &mut drivetrain.spec.engine;
    engine.governed_rpm.0 = governed;
    engine.crank_limit_rpm.0 = end;
    engine.torque_curve.0 = vec![
        (800.0, w),
        (governed, w),
        (governed + w, 10.0 * w),
        (end, 10.0 * w),
    ];
    let tp = drivetrain.admit().unwrap();
    // DERIVED: d/dx (w + 9x)(1 − x/w) = 8 − 18x/w vanishes at x = 4w/9.
    let expected = governed + 4.0 * w / 9.0;
    assert!((tp.peak_torque_rpm - expected).abs() < 0.01); // Resolution: f32 rpm interpolation.
    assert!(tp.torque_at(tp.peak_torque_rpm) > tp.torque_at(governed));
}

/// Admission must include the steep idle catch, independently of the high-rpm fuel ramp.
/// Fixture: a compact sheet at low inertia; operators must get the control widths in its refusal.
#[test]
fn construction_refuses_an_unresolved_idle_catch() {
    let (_, mut params) = compact_drivetrain();
    let control = engine_control();
    let drag_slope =
        params.peak_torque_nm * params.drag_fraction * (1.0 - motoring_drag_base_share())
            / ((params.engine.idle_rpm + params.engine.governed_rpm) * 0.5);
    let idle_slope = params.torque_at(params.engine.idle_rpm) / control.idle_catch_droop_rpm.value;
    // DERIVED for a falling linear net-curve span times linear fuel cut: the largest
    // derivative magnitude is at cut start, T(governed)/width - curve_slope.
    let pair = params
        .engine
        .torque_nm
        .windows(2)
        .find(|pair| {
            pair[0].0 <= params.engine.governed_rpm && pair[1].0 > params.engine.governed_rpm
        })
        .unwrap();
    let curve_slope = (pair[1].1 - pair[0].1) / (pair[1].0 - pair[0].0);
    assert!(curve_slope < 0.0, "fixture isolates a falling cut span");
    let cut_slope =
        params.torque_at(params.engine.governed_rpm) / control.governor_cut_rpm.value - curve_slope;
    let cut_end = params.engine.governed_rpm + control.governor_cut_rpm.value;
    let loss_cut_slope =
        engine_drag(&params, cut_end * RPM_TO_RAD).abs() / control.governor_cut_rpm.value;
    assert!(
        idle_slope > cut_slope + loss_cut_slope,
        "fixture isolates the idle branch"
    );
    let minimum = (idle_slope + drag_slope) * inertia_per_slope();
    println!(
        "DERIVED compact inertia minimum={minimum:.8} without_idle={:.8} without_drag={:.8}",
        (cut_slope + loss_cut_slope + drag_slope) * inertia_per_slope(),
        idle_slope * inertia_per_slope()
    );
    for without in [cut_slope + loss_cut_slope + drag_slope, idle_slope] {
        // Midpoints isolate idle_catch and viscous drag independently of every other term.
        params.engine_inertia = (minimum + without * inertia_per_slope()) * 0.5;
        let error = params.check_derived(3000.0).unwrap_err().to_string();
        assert!(error.contains("idle_catch_droop_rpm") && error.contains("governor_cut_rpm"));
    }
    params.engine_inertia = minimum * 1.001; // Resolution: avoid rounding at the admitted boundary.
    params.check_derived(3000.0).unwrap();

    // Fixture: a constant net curve isolates the loss cut; its falling slope is T/cut_width.
    params.engine.torque_nm = vec![(700.0, 100.0), (1400.0, 800.0), (2600.0, 800.0)];
    let net_slope = 800.0 / control.governor_cut_rpm.value;
    let loss_cut_slope =
        engine_drag(&params, cut_end * RPM_TO_RAD).abs() / control.governor_cut_rpm.value;
    let without = (net_slope + drag_slope) * inertia_per_slope();
    let with = (net_slope + loss_cut_slope + drag_slope) * inertia_per_slope();
    println!("DERIVED fuel-cut fixture inertia minimum={with:.8} without_loss_cut={without:.8}");
    params.engine_inertia = (with + without) * 0.5;
    assert!(
        params.check_derived(3000.0).is_err(),
        "loss cut must participate in admission"
    );
    params.engine_inertia = with * 1.001;
    params.check_derived(3000.0).unwrap();
}

/// Fixture: mean/side-clutch constructions, both ladders, subdynamic/static/overload loads,
/// forward/released/opposing requests, steering, entry windows and motion signs. Players rely on
/// fixed intent never selecting alternating active rows or releasing a passive latch: the
/// orders, the foot a slope asks for among them, change at most once in a phase, twice for a release,
/// which brakes and then parks, and for an opposed turn, which straightens and then parks.
/// The Driver feels the load that pushes the belts, but for a pull along its gear: that pedal's gear
/// selection is isolated by an absent ledger; a chosen gear and its crank still integrate.
#[test]
fn fixed_intent_has_no_order_flips_after_one_transition_across_constructions() {
    let classes = class_drivetrains();
    let expected: Vec<_> = classes
        .iter()
        .map(|(_, tp)| [true, matches!(tp.steering, Steering::Geared(_))])
        .collect();
    let mut covered = vec![[false; 2]; classes.len()];
    for (class, (fp, base)) in classes.into_iter().enumerate() {
        for held_mean in [true, false] {
            let mut tp = base.clone();
            if let Steering::Geared(gear) = &mut tp.steering {
                // Fixture rating.
                gear.neutral_hold_n = held_mean.then_some(2.0 * tp.brake_capacity_n);
            } else if held_mean {
                continue;
            }
            for (launch, staffed, latched, slopes) in [
                (LaunchState::Locked, true, false, [0.0, 0.0]),
                (LaunchState::Unchosen, true, false, [80.0, 24_000.0]),
                (LaunchState::TakingUp, true, true, [1200.0, 800_000.0]),
                (LaunchState::Locked, false, true, [800_000.0, 83.0]),
            ] {
                // Fixture: launch/staff/latch/contact states, not authored construction facts.
                for reverse in [false, true] {
                    let dir = if reverse { -1.0 } else { 1.0 };
                    for load_share in [
                        0.5,
                        (1.0 + tp.brake_static_factor) * 0.5,
                        2.0 * tp.brake_static_factor,
                    ] {
                        for command in [0.0, dir, -dir] {
                            for steer in [0.0, detents().wide_travel(), 1.0] {
                                for window_share in [0.5, 2.0] {
                                    for motion in [dir, -dir] {
                                        covered[class][usize::from(held_mean)] = true;
                                        let mean = motion
                                            * window_share
                                            * driver_actuation().neutral_speed_m_s.value;
                                        let mut speeds = [mean * 1.1, mean * 0.9];
                                        let opposed_turn = command * dir < 0.0 && steer != 0.0;
                                        let mut steering = tp.steering.untouched();
                                        if latched {
                                            tp.steering.latch_mean(&mut steering);
                                        }
                                        // A turn keeps a tank working without a pedal.
                                        let release = command == 0.0 && steer == 0.0;
                                        let allowed = 1 + usize::from(opposed_turn || release);
                                        let mut st = TransmissionState {
                                            reverse,
                                            launch,
                                            steer: steering,
                                            // Fixture: the foot already where the order or the load
                                            // asks it. While it builds, a load can outrun it, out of
                                            // the landing or back into the turn.
                                            brake_pedal: if opposed_turn {
                                                1.0
                                            } else if command == 0.0 && motion == dir {
                                                load_share.min(1.0)
                                            } else {
                                                0.0
                                            },
                                            ..fresh(&tp)
                                        };
                                        let mut previous = None;
                                        let mut changes = 0;
                                        let mut phase = None;
                                        let mut direction_cuts = 0;
                                        for _ in 0..crate::sim_tick::seconds(5) {
                                            // Fixture: five seconds at the fixture clock.
                                            let mut inp = input(
                                                command,
                                                steer,
                                                speeds,
                                                [-motion * load_share * tp.brake_capacity_n; 2],
                                            );
                                            inp.supply.control_authority = staffed;
                                            inp.reaction_slopes = slopes;
                                            // Fixture: asymmetric loads preserve the total demand.
                                            inp.reactions[0] *= 0.6;
                                            inp.reactions[1] *= 1.4;
                                            // A reading would have a pull change gear on this
                                            // synthetic hull.
                                            let along = if st.reverse { -1.0 } else { 1.0 };
                                            inp.sensed = (command * along <= 0.0).then(|| {
                                                Sensed::steady(
                                                    0.5 * (speeds[0] + speeds[1]),
                                                    inp.reactions[0] + inp.reactions[1],
                                                    f32::INFINITY,
                                                )
                                            });
                                            let mut preview = st;
                                            let orders =
                                                driver(&construction(&fp), &tp, &mut preview, &inp);
                                            if st.steer.holds_mean()
                                                && !preview.steer.holds_mean()
                                                && inp.speeds[0] + inp.speeds[1] == 0.0
                                            {
                                                assert_eq!(
                                                    inp.speeds, [0.0; 2],
                                                    "an exit preserving static mean support starts at exact belt rest"
                                                );
                                            }
                                            if staffed
                                                && st.steer.holds_mean()
                                                && inp.speeds[0] + inp.speeds[1] != 0.0
                                            {
                                                if command != 0.0 {
                                                    assert!(
                                                        !preview.steer.holds_mean(),
                                                        "a breached hold cannot suppress either ladder request"
                                                    );
                                                    if command * dir > 0.0 && !orders.shifting {
                                                        assert!(
                                                            orders.propulsive > 0.0,
                                                            "throttle regains propulsion"
                                                        );
                                                    } else if command * dir < 0.0 {
                                                        assert!(
                                                            preview.brake_pedal > 0.0,
                                                            "reverse regains its stopping authority"
                                                        );
                                                    }
                                                } else if steer != 0.0 {
                                                    assert_eq!(
                                                        orders.input.steer, steer,
                                                        "steering retains authority over a sliding mean"
                                                    );
                                                }
                                            }
                                            // Pressed or pressing: a foot let off takes its time.
                                            let foot = preview.brake_pedal > 0.0
                                                && preview.brake_pedal >= st.brake_pedal;
                                            let signature = (
                                                foot,
                                                orders.clutch_open,
                                                preview.park,
                                                preview.steer.holds_mean(),
                                                orders.hold_back,
                                                orders.input.steer != 0.0,
                                            );
                                            let next_phase = (preview.reverse, orders.shifting);
                                            if phase != Some(next_phase) {
                                                changes = 0;
                                                previous = None;
                                                phase = Some(next_phase);
                                            }
                                            if previous.is_some_and(|prior| prior != signature) {
                                                changes += 1;
                                            }
                                            previous = Some(signature);
                                            let prior_reverse = st.reverse;
                                            speeds = step(&fp, &tp, &mut st, &inp).next_speeds;
                                            direction_cuts +=
                                                usize::from(st.reverse != prior_reverse);
                                            assert!(
                                                direction_cuts <= 1,
                                                "fixed intent permits one direction cut"
                                            );
                                            assert!(
                                                changes <= allowed,
                                                "fixed intent chattered: mean_held={held_mean} reverse={reverse} load={load_share} command={command} steer={steer} entry={mean}: {changes}"
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(
        covered, expected,
        "each catalogue construction covers side stops and every constructed mean-hold class"
    );
}

/// Fixture: every construction that steers by gears, each gearbox with a brake of its own worth
/// both side brakes.
fn mean_hold_drivetrains() -> impl Iterator<Item = (FixtureConstruction, TransmissionParams)> {
    class_drivetrains().into_iter().filter_map(|(fp, mut tp)| {
        if let Steering::Geared(gear) = &mut tp.steering {
            gear.neutral_hold_n = Some(2.0 * tp.brake_capacity_n);
            Some((fp, tp))
        } else {
            None
        }
    })
}

/// Fixture load per side inside both devices' static interval, above their sliding rating.
fn handover_load_per_side(tp: &TransmissionParams) -> f32 {
    tp.brake_capacity_n * (1.0 + tp.brake_static_factor) * 0.5
}

/// Releasing a pivot must transfer a supported common-mode load without losing static grip.
/// Players on a slope rely on retaining the held mean until the straight tie has stopped both
/// belts; a speed-band handover or dropping the hold on steer release fails this witness.
#[test]
fn pivot_release_hands_static_load_to_side_stops_from_exact_rest() {
    for (fp, tp) in mean_hold_drivetrains() {
        for reverse in [false, true] {
            for direction in [-1.0, 1.0] {
                let load = direction * handover_load_per_side(&tp);
                for brake in [false, true] {
                    let mut st = TransmissionState {
                        reverse,
                        steer: HELD,
                        ..fresh(&tp)
                    };
                    // Fixture: opposite belt motion at a resting mean, as a pivot's steer ramp ends.
                    let mut speeds = [0.018, -0.018];
                    let mut transferred = false;
                    for _ in 0..crate::sim_tick::ticks(std::time::Duration::from_millis(250)) {
                        let start = speeds;
                        let mut inp = input(0.0, if brake { 1.0 } else { 0.0 }, speeds, [load; 2]);
                        if brake {
                            inp.intent = DriveIntent::Brake;
                        }
                        let report = step(&fp, &tp, &mut st, &inp);
                        speeds = report.next_speeds;
                        assert_eq!(
                            speeds[0] + speeds[1],
                            0.0,
                            "handover cannot drop the supported mean"
                        );
                        if st.park {
                            assert_eq!(
                                start, [0.0; 2],
                                "replacement stops latch only from exact rest"
                            );
                            assert!(!st.steer.holds_mean());
                            assert_eq!(speeds, [0.0; 2]);
                            transferred = true;
                        } else {
                            assert!(st.steer.holds_mean());
                        }
                    }
                    assert!(
                        transferred,
                        "straight steering must arrest the remaining differential motion"
                    );
                }
            }
        }
    }
}

/// A passive drivetrain may transfer belt energy into its crank, but cannot create total
/// kinetic energy. Players rely on steering and the clutch sharing one crank budget.
/// Billing a solved steering impulse to the belts alone would break this energy bound.
#[test]
fn no_fuel_or_external_work_cannot_raise_total_kinetic_energy() {
    for (fp, tp) in class_drivetrains() {
        for steer in [-1.0, 0.0, 1.0] {
            for entry in [[0.0; 2], [2.0; 2], [1.0, -1.0]] {
                // Fixture: rest, drive, and pivot energy.
                let mut st = TransmissionState {
                    omega_e: tp.engine.governed_rpm * RPM_TO_RAD,
                    launch: LaunchState::Locked,
                    ..fresh(&tp)
                };
                let mut speeds = entry;
                for _ in 0..crate::sim_tick::seconds(2) {
                    let energy = |omega: f32, v: [f32; 2]| {
                        0.5 * f64::from(tp.engine_inertia) * f64::from(omega).powi(2)
                            + 0.5
                                * f64::from(fp.inertia)
                                * v.into_iter().map(|x| f64::from(x).powi(2)).sum::<f64>()
                    };
                    let before = energy(st.omega_e, speeds);
                    let mut inp = input(0.0, steer, speeds, [0.0; 2]);
                    // Fixture: the Driver feels ground that holds any turn, so every mechanism turns.
                    inp.sensed = Some(Sensed::steady(0.0, 0.0, f32::INFINITY));
                    // The game's damage model: no served combustion or Driver catch, construction drag remains.
                    inp.supply.task_rate = 1.0;
                    inp.supply.engine_in_action = false;
                    speeds = step(&fp, &tp, &mut st, &inp).next_speeds;
                    let after = energy(st.omega_e, speeds);
                    // Resolution: each of N substeps rounds speeds to f32. Squared speed
                    // contributes at most gamma(2N) relative error, with epsilon used as a
                    // conservative unit roundoff; the zero-energy corner is exact.
                    let substeps = crate::sim_tick::SIM_STEP.substeps.get();
                    let rounding = 2.0 * f64::from(substeps) * f64::from(f32::EPSILON);
                    let allowance = rounding / (1.0 - rounding);
                    assert!(
                        after <= before * (1.0 + allowance),
                        "passive energy grew {before} -> {after}"
                    );
                }
            }
        }
    }
}

/// Locked clutch and steering rows turn at the authored radius, which is the one a display reads,
/// in every gear of both ladders: the HUD and the Driver rely on one crank ratio a detent, and the
/// table is allowed only its declared rounding.
#[test]
fn locked_rows_reproduce_authored_radii_within_the_rounding_bound() {
    let wide_steer = detents().wide_travel();
    for (fp, drivetrain) in [
        (lab_fp(), lab_drivetrain()),
        (grade_fixture_fp(), tiger_drivetrain()),
        // Its reverse gear is none of its forward ones.
        compact_sheet(),
    ] {
        let tp = drivetrain.admit().unwrap();
        let ratios = gear_of(&tp).crank_ratio;
        let SteeringSpec::Geared {
            radii,
            reverse_radii,
            radius_rounding_share,
            ..
        } = &drivetrain.spec.steering
        else {
            panic!("the fixture steers by gears")
        };
        for (reverse, rows) in [(false, &radii.0), (true, &reverse_radii.0)] {
            for (gear, &(tight, wide)) in (1..).zip(rows) {
                for (steer, detent, c, authored) in [
                    (1.0, Detent::Tight, ratios.0, tight),
                    (wide_steer, Detent::Wide, ratios.1, wide),
                ] {
                    let dir = if reverse { -1.0 } else { 1.0 };
                    let omega = tp.engine.governed_rpm * RPM_TO_RAD;
                    let mean = dir * omega / (tp.ratio(reverse, gear) / tp.sprocket_radius);
                    let mut st = TransmissionState {
                        reverse,
                        ..locked_in(&tp, gear, omega)
                    };
                    let inp = input(dir, steer, [mean + c * omega, mean - c * omega], [0.0; 2]);
                    let rep = step(&fp, &tp, &mut st, &inp);
                    assert!(rep.locked, "unloaded synchronous clutch must hold");
                    assert_eq!(
                        tp.turn(&st),
                        Turn::Radius {
                            detent,
                            metres: authored
                        }
                    );
                    let [left, right] = rep.next_speeds;
                    let radius =
                        ((left + right) / (left - right)).abs() * drivetrain.mount.half_tread_m;
                    // Resolution: subtraction of near-equal f32 belt speeds at wide radii.
                    let allowance = authored * (radius_rounding_share.0 + 64.0 * f32::EPSILON);
                    assert!(
                        (radius - authored).abs() <= allowance,
                        "radius {radius} vs table {authored}"
                    );
                }
            }
        }
    }
}

/// The belt force one side clutch of the fixture passes.
fn side_clutch_n(tp: &TransmissionParams) -> f32 {
    let DrivePath::Sided { capacity_n, .. } = tp.steer_order(0.0, false, TurnLimit::Unfelt).path
    else {
        panic!("the fixture steers by side clutches")
    };
    capacity_n
}

/// Fixture: the side-clutch drivetrain in top gear at its peak-torque speed (m/s), on ground gripping
/// with `grip` of the tank's weight, and what its Driver then lets the belts differ by at a full turn
/// (m/s, DERIVED: `w·v ≤ corner_share · grip / mass` with `w` the difference over the gauge).
fn cruising_turn(
    fp: &FixtureConstruction,
    tp: &TransmissionParams,
    grip: f32,
) -> (TransmissionState, f32, Sensed, f32) {
    let gear = tp.gears_fwd.len() as u8;
    let omega_e = tp.peak_torque_rpm * RPM_TO_RAD;
    let cruise = omega_e * tp.sprocket_radius / tp.ratio(false, gear);
    let sensed = Sensed::steady(cruise, 0.0, grip * 2.0 * fp.grip.side_weight);
    let gauge = 2.0 * lab_drivetrain().mount.half_tread_m;
    let widest = corner_share() * grip * super::super::derive::G * gauge / cruise;
    assert!(widest < cruise, "the grip, not the belt's rest, bounds it");
    (locked_in(tp, gear, omega_e), cruise, sensed, widest)
}

/// A moving turn holds the pulled belt its share of the Driver's limit behind the other, whichever
/// way the ground works on it: the brake takes off what pushes it on, the clutch makes up what drags
/// it back. The hull keeps its path on any ground relying on both: without the clutch a dragged belt
/// falls behind and the tank spins, without the brake a pushed one runs on. Fixture: a lifted
/// throttle, the other belt kept at its speed for a second, and on the pulled one half of what its
/// brake takes, or a tenth of what its clutch passes.
#[test]
fn a_turn_holds_its_belt_behind_the_other_against_push_and_drag() {
    let (fp, tp) = side_clutch_drivetrain();
    let (cruising, cruise, sensed, widest) = cruising_turn(&fp, &tp, 0.7);
    for pulled in Side::ALL {
        let (inner, outer) = (pulled.index(), 1 - pulled.index());
        for ground in [-0.5 * tp.brake_capacity_n, 0.1 * side_clutch_n(&tp)] {
            for share in [0.25, 0.5, 1.0] {
                let mut st = cruising;
                let mut speeds = [cruise; 2];
                let mut load = [0.0; 2];
                load[inner] = ground;
                for _ in 0..crate::sim_tick::seconds(1) {
                    speeds[outer] = cruise;
                    let mut inp = input(0.0, pulled.sign() * share, speeds, load);
                    inp.sensed = Some(sensed);
                    speeds = step(&fp, &tp, &mut st, &inp).next_speeds;
                }
                let behind = speeds[outer] - speeds[inner];
                // The hold follows the other belt within the interval that moves it.
                let slack = (speeds[outer] - cruise).abs() + 8.0 * f32::EPSILON * cruise;
                assert!(
                    (behind - share * widest).abs() <= slack,
                    "{share} of a {widest} m/s turn under {ground} N holds {behind} m/s"
                );
                assert!(
                    matches!(tp.turn(&st), Turn::Held { side, .. } if side == pulled),
                    "the readout names the held side: {:?}",
                    tp.turn(&st)
                );
            }
        }
    }
}

/// A hold never pushes: its brake leaves alone a belt the ground stops short of the hold, and its
/// clutch one the ground sends past it. The ground's contacts load a belt inside the interval, after
/// the device is chosen; a row bounded both ways would drive a tank with its brake or engine-brake a
/// belt through an open clutch. Fixture: a belt a tenth of a metre a second to either side of its
/// hold, and an impulse that carries it half a metre a second across.
#[test]
fn a_hold_brakes_or_drives_and_never_the_other_way() {
    let (fp, tp) = side_clutch_drivetrain();
    let (cruising, cruise, sensed, widest) = cruising_turn(&fp, &tp, 0.7);
    let h = crate::sim_tick::SIM_STEP.solver_dt();
    for pulled in Side::ALL {
        for across in [-1.0, 1.0] {
            let mut speeds = [cruise; 2];
            speeds[pulled.index()] = cruise - widest - 0.1 * across;
            let mut inp = input(0.0, pulled.sign(), speeds, [0.0; 2]);
            inp.sensed = Some(sensed);
            let mut state = DriveState {
                transmission: cruising,
                speeds,
                phases: [0.0; 2],
            };
            let construction = construction(&fp);
            let orders = prepare_orders(&construction, &tp, &mut state.transmission, &inp);
            let prepared = prepare_advance(&construction, &tp, &state, &orders, h);
            let mut impulses = [0.0; 2];
            impulses[pulled.index()] = f64::from(0.5 * across * fp.inertia);
            let solved = prepared
                .mechanical
                .solve(impulses, &mut WarmStart::default());
            let free = f64::from(speeds[pulled.index()] + 0.5 * across);
            let end = solved.speeds[pulled.index() + 1];
            // Resolution: the fixture's f32 sums.
            assert!(
                (end - free).abs() <= f64::from(4.0 * f32::EPSILON * cruise),
                "a belt the ground takes to {free} m/s ends at {end}"
            );
        }
    }
}

/// Where the foot slows a turn's held belt faster than the turn asks, the clutch carries the belt at
/// its hold, interval after interval, and the lever leaves the brake to the foot. A held turn down a
/// slope relies on it to keep one device, since every change of device drops the solve's start. Mutant: a
/// hold chosen by the ground alone, which brakes the belt further and then drives it back. Fixture: the
/// cruising turn at its hold, on ground that lets the belts part by a third of their speed and a slope
/// worth a side brake that pushes both alike; a second for the foot to come down, and one more.
#[test]
fn the_foot_and_a_turns_lever_share_a_belt_without_hunting() {
    let (fp, tp) = side_clutch_drivetrain();
    let (grip, slope) = (2.0, tp.brake_capacity_n);
    let (transmission, cruise, _, widest) = cruising_turn(&fp, &tp, grip);
    let sensed = Sensed::steady(cruise, -slope, grip * 2.0 * fp.grip.side_weight);
    let construction = construction(&fp);
    let h = crate::sim_tick::SIM_STEP.solver_dt();
    let down = crate::sim_tick::seconds(1);
    for pulled in Side::ALL {
        let mut speeds = [cruise; 2];
        speeds[pulled.index()] -= widest;
        let mut state = DriveState {
            transmission,
            speeds,
            phases: [0.0; 2],
        };
        for tick in 0..2 * down {
            let mut inp = input(0.0, pulled.sign(), state.speeds, [-0.5 * slope; 2]);
            inp.sensed = Some(sensed);
            let orders = prepare_orders(&construction, &tp, &mut state.transmission, &inp);
            for _ in 0..crate::sim_tick::SIM_STEP.substeps.get() {
                let prepared = prepare_advance(&construction, &tp, &state, &orders, h);
                let clutches = &prepared.mechanical.clutches;
                assert!(
                    tick < down || clutches.iter().any(|&(_, closed)| !closed),
                    "{pulled:?}: the lever took the brake at tick {tick}, {:?}",
                    state.speeds
                );
                let solved = (prepared.mechanical).solve([0.0; 2], &mut WarmStart::default());
                finish_advance(&mut state, &prepared, &solved, h);
            }
        }
    }
}

/// The key against the motion asks for the hardest turn, in either ladder and with the brake key as
/// with the opposite one; every other turn stays inside the grip. A player brakes round a corner
/// relying on the first and keeps the path relying on the second. Fixture: ground slippery enough to
/// bound a turn at both ladders' governed speeds.
#[test]
fn only_the_key_against_the_motion_lifts_the_turns_limit() {
    let (fp, tp) = side_clutch_drivetrain();
    let grip = 0.05 * 2.0 * fp.grip.side_weight;
    for reverse in [false, true] {
        let dir = if reverse { -1.0 } else { 1.0 };
        let speed = tp.governed_speed(reverse);
        let behind = |command: f32, brake: bool| {
            let mut state = TransmissionState {
                reverse,
                gear: if reverse {
                    tp.gears_rev.len() as u8
                } else {
                    tp.gears_fwd.len() as u8
                },
                ..fresh(&tp)
            };
            let mut inp = input(command, 1.0, [dir * speed; 2], [0.0; 2]);
            inp.sensed = Some(Sensed::steady(dir * speed, 0.0, grip));
            if brake {
                inp.intent = DriveIntent::Brake;
            }
            let order = driver(&construction(&fp), &tp, &mut state, &inp).order;
            order
                .pulled()
                .expect("a felt turn holds a belt")
                .behind(speed)
        };
        for (command, brake, hardest) in [
            (dir, false, false),
            (0.0, false, false),
            (-dir, false, true),
            (0.0, true, true),
        ] {
            assert_eq!(
                behind(command, brake) == speed,
                hardest,
                "reverse={reverse} command={command} brake={brake}"
            );
        }
    }
}

/// Under a travel key a turn's brake takes only what the belt it goes round with has left once it
/// carries the load along travel; where that is nothing, the brake stays off and the pulled side's
/// clutch makes up what is missing. A tank turning uphill keeps climbing relying on it, on ground that
/// grips one belt less than the other, on worn clutches, and through a gear change, when neither belt
/// is driven; so does one at a part of the pedal, whose engine pulls less than its belt grips. With no
/// travel key the turn brakes harder, and with an engine that pulls nothing, which a held travel key
/// cannot keep going, so that a coasting tank still steers. Mutants: half of both belts' grip in place of the driven belt's
/// own, and a clutch's rating or the engine's pull left out. Fixture: first gear, belts at one speed so
/// that a turn must slow one, a whole pedal or one notch of it, grips in shares of the weight, a clutch
/// whole or worn to pass half of what its belt grips, and loads in shares of what the driven belt pushes
/// once cornering has its share of the grip.
#[test]
fn a_turn_takes_only_the_push_the_tank_can_spare() {
    let (fp, tp) = side_clutch_drivetrain();
    let omega_e = tp.peak_torque_rpm * RPM_TO_RAD;
    let cruise = omega_e * tp.sprocket_radius / tp.ratio(false, 1);
    let capacity_n = side_clutch_n(&tp);
    let notch = super::super::drive::drive_feel().notch_step();
    let grounds = [(0.25, 0.25), (0.25, 0.05), (0.05, 0.05), (0.05, 0.25)];
    for (driven, held) in grounds.map(|(driven, held)| {
        let weight = 2.0 * fp.grip.side_weight;
        (driven * weight, held * weight)
    }) {
        let along = driven * (1.0 - corner_share() * corner_share()).sqrt();
        let conditions = [1.0, 0.5 * along / capacity_n];
        for (pulled, condition, pedal) in Side::ALL
            .into_iter()
            .flat_map(|side| {
                conditions.map(|condition| [1.0, notch].map(|pedal| (side, condition, pedal)))
            })
            .flatten()
        {
            let supply = DriveSupply {
                transmission_condition: condition,
                ..DriveSupply::WHOLE
            };
            let first = tp.gears_fwd[0];
            let engine = price_driver_force(&tp, supply, 0.0, first, pedal, ClutchState::Slip);
            let push = along.min(capacity_n * condition).min(engine);
            // What the pulled side's clutch gives its belt, and what its brake takes off it (N).
            let works = |supply: DriveSupply, throttle: f32, load: f32, cut: u8| {
                let mut st = TransmissionState {
                    shift_ticks: cut,
                    ..locked_in(&tp, 1, omega_e)
                };
                let mut inp = input(throttle, pulled.sign(), [cruise; 2], [0.5 * load; 2]);
                inp.supply = supply;
                let belt = pulled.index();
                let mut sensed = Sensed::steady(cruise, load, 2.0 * driven);
                sensed.grip[belt] = held;
                inp.sensed = Some(sensed);
                let report = step(&fp, &tp, &mut st, &inp);
                let drive = report.gear_forces[belt];
                (drive, drive - report.forces[belt])
            };
            // Resolution: a few f32 roundings of the fixture's forces.
            let slack = 16.0 * f32::EPSILON * tp.brake_capacity_n;
            for share in [-0.5, 0.25, 0.75] {
                let (_, taken) = works(supply, pedal, share * push, 0);
                let spare = ((1.0 - share) * push).min(tp.brake_capacity_n);
                assert!(
                    taken > 0.0 && taken <= spare + slack,
                    "{pulled:?} at {pedal} pedal: takes {taken} N of {spare} spare"
                );
                let out = DriveSupply {
                    engine_in_action: false,
                    ..supply
                };
                for (supply, throttle) in [(supply, 0.0), (out, pedal)] {
                    let (_, free) = works(supply, throttle, share * push, 0);
                    assert!(
                        free > spare + slack || spare == tp.brake_capacity_n,
                        "{pulled:?} on {supply:?}: takes {free} N, no more than {spare}"
                    );
                }
            }
            let (drive, taken) = works(supply, pedal, 1.25 * push, 0);
            assert!(
                taken.abs() <= slack && drive > 0.0 && drive <= 0.25 * push + slack,
                "{pulled:?}: gives {drive} N and takes {taken} of a push short by {}",
                0.25 * push
            );
            let (_, taken) = works(supply, pedal, 0.25 * push, 2);
            assert!(taken.abs() <= slack, "{pulled:?}: takes {taken} N in a cut");
        }
    }
}

/// On side clutches a tank sets off in a turn up a slope it sets off up straight, forward and in
/// reverse. One belt cannot push it there alone, so a turn that leaves the other undriven, or brakes
/// it, stands still with both keys held. Fixture: a hull at rest on slopes to either side of what one
/// belt's grip carries beside cornering, and twenty seconds.
#[test]
fn a_tank_sets_off_in_a_turn_up_a_slope_it_climbs_straight() {
    let (fp, tp) = side_clutch_drivetrain();
    for dir in [1.0, -1.0] {
        for share in [0.7, 1.05] {
            for steer in [0.0, 1.0, -1.0] {
                let mut state = fresh(&tp);
                let mut hull = RidingHull::new(&fp, 0.0);
                let along = (1.0 - corner_share() * corner_share()).sqrt();
                hull.slope_n = dir * share * 0.5 * hull.grip_n * along;
                for _ in 0..crate::sim_tick::seconds(20) {
                    hull.drive(&fp, &tp, &mut state, dir, steer);
                }
                let speed = dir * hull.speed;
                assert!(
                    speed > park_engage_speed(),
                    "dir={dir} slope={share} of a belt's push, steer={steer}: {speed} m/s"
                );
            }
        }
    }
}

/// On side clutches, where a turn alone drives in first gear, a travel key added to it within a gear
/// change's length ends in the gear both keys together give, and pays no change; one added later still
/// leaves first gear. A player who comes round on the turn key and then asks for speed relies on it; a
/// tank that keeps the turn's own first gear crawls for as long as they turn, and one that pays a cut
/// for two keys a hair apart stands for a second. Which gear a later key ends in is not held: a tight
/// turn may use a lower one than a start does. Mutant: the push a turn alone needs against the belt it
/// holds counted as a load of travel, which keeps a lower gear. Fixture: a hull at rest on the level and
/// on slopes of half and nine tenths of what its top launch gear holds, the turn alone for none, a few or
/// enough ticks to come round, and twenty seconds of both keys.
#[test]
fn a_travel_key_added_to_a_turn_leaves_first_gear() {
    let (fp, tp) = side_clutch_drivetrain();
    let highest = tp.gears_fwd[usize::from(tp.launch_gears - 1)];
    let holds = price_driver_force(
        &tp,
        DriveSupply::WHOLE,
        0.0,
        highest,
        1.0,
        ClutchState::Slip,
    );
    for slope in [0.0, 0.5, 0.9] {
        // The gear it ends in, and whether it paid a cut under both keys.
        let turns = |alone: u32| {
            let mut state = fresh(&tp);
            let mut hull = RidingHull::new(&fp, 0.0);
            hull.slope_n = slope * holds;
            let mut cut = false;
            for tick in 0..alone + crate::sim_tick::seconds(20) {
                let throttle = if tick < alone { 0.0 } else { 1.0 };
                hull.drive(&fp, &tp, &mut state, throttle, 1.0);
                cut |= state.shift_ticks > 0;
            }
            (state.gear, cut)
        };
        let together = turns(0);
        for lead in [1, u32::from(tp.shift_ticks.get())] {
            assert_eq!(turns(lead), together, "slope={slope}, {lead} ticks apart");
        }
        let (gear, _) = turns(crate::sim_tick::seconds(5));
        assert!(gear > 1, "slope={slope}: left in the turn's own gear");
    }
}

/// A first gear the travel key chose for a hill is the tank's own: it stays in while the tank turns on
/// where the hill eases, and letting the travel key go for a tick buys the next choice for a cut, never
/// free. A player's gears then follow the ground and not how the keys are tapped. Mutants: a choice that
/// ends only in a higher gear, and a gear taken for a turn's fresh one each time the travel key lifts.
/// Fixture: a hull at rest on a slope half way between what the first two gears launch, the turn alone
/// for none, a few or enough ticks to try, both keys until first gear carries it, and then the level.
#[test]
fn a_first_gear_chosen_for_a_hill_is_left_for_a_cut() {
    use crate::sim_tick::seconds;
    let (fp, tp) = side_clutch_drivetrain();
    let [first, second] = [tp.gears_fwd[0], tp.gears_fwd[1]].map(|ratio| {
        price_driver_force(&tp, DriveSupply::WHOLE, 0.0, ratio, 1.0, ClutchState::Slip)
    });
    for alone in [0, u32::from(tp.shift_ticks.get()), seconds(5)] {
        let mut state = fresh(&tp);
        let mut hull = RidingHull::new(&fp, 0.0);
        let mut cuts = 0;
        // The gear `ticks` of the turn key and `throttle` up `slope_n` end in, and the changes paid.
        let mut drive = |throttle: f32, slope_n: f32, ticks: u32| {
            hull.slope_n = slope_n;
            for _ in 0..ticks {
                let cutting = state.shift_ticks > 0;
                hull.drive(&fp, &tp, &mut state, throttle, 1.0);
                cuts += u32::from(state.shift_ticks > 0 && !cutting);
            }
            (state.gear, cuts)
        };
        let steep = 0.5 * (first + second);
        drive(0.0, steep, alone);
        let climbs = drive(1.0, steep, seconds(20));
        assert_eq!(climbs, (1, 0), "{alone} ticks of a turn");
        let eased = drive(1.0, 0.0, seconds(10));
        assert_eq!(eased, (1, 0), "{alone} ticks of a turn, eased");
        drive(0.0, 0.0, 1);
        let (gear, cuts) = drive(1.0, 0.0, seconds(10));
        assert!(
            gear > 1 && cuts > 0,
            "{alone} ticks of a turn, tapped: gear {gear}, {cuts} cuts"
        );
    }
}

/// A travel key pressed as a turn from speed gets its first gear pays no second gear change: the cut to
/// that gear is no time the gear has been in. A player who comes round and asks for speed relies on it,
/// or stands for two changes in a row. Mutant: a turn's gear whose age counts the cut to it. Fixture: the
/// top gear near its governed speed on the level, and the key two ticks after the cut.
#[test]
fn a_travel_key_after_a_turns_cut_pays_no_second() {
    let (fp, tp) = side_clutch_drivetrain();
    let omega_e = 0.9 * tp.engine.governed_rpm * RPM_TO_RAD;
    let top = tp.gears_fwd.len() as u8;
    let mut st = locked_in(&tp, top, omega_e);
    let mut hull = RidingHull::new(&fp, omega_e * tp.sprocket_radius / tp.ratio(false, top));
    let mut turn_until = |cutting: bool| {
        (0..crate::sim_tick::seconds(60)).any(|_| {
            hull.drive(&fp, &tp, &mut st, 0.0, 1.0);
            (st.shift_ticks > 0) == cutting
        })
    };
    assert!(
        turn_until(true) && turn_until(false),
        "no cut to first gear"
    );
    hull.drive(&fp, &tp, &mut st, 0.0, 1.0);
    hull.drive(&fp, &tp, &mut st, 1.0, 1.0);
    assert!(
        st.gear > 1 && st.shift_ticks == 0,
        "gear {}, {} ticks of a cut",
        st.gear,
        st.shift_ticks
    );
}

/// Positive steer yaws the hull right, its left belt outrunning its right, whichever way the tank
/// drives and whatever mechanism turns it: one key means one yaw to a player changing tanks. A
/// belt held on its key's side yaws the other way in reverse, and a display naming the key instead of
/// the held belt names the one that is not slowed. Fixture: one tick from a locked cruise in first
/// gear of either ladder, on ground that holds any turn.
#[test]
fn steer_yaws_the_hull_its_own_way_in_both_directions() {
    for (fp, tp) in class_drivetrains() {
        for reverse in [false, true] {
            let dir = if reverse { -1.0 } else { 1.0 };
            let omega = tp.peak_torque_rpm * RPM_TO_RAD;
            let cruise = dir * omega * tp.sprocket_radius / tp.ratio(reverse, 1);
            for steer in [-1.0, 1.0] {
                let mut st = TransmissionState {
                    reverse,
                    omega_e: omega,
                    launch: LaunchState::Locked,
                    clutch: ClutchState::In,
                    ..fresh(&tp)
                };
                let mut inp = input(dir, steer, [cruise; 2], [0.0; 2]);
                inp.sensed = Some(Sensed::steady(cruise, 0.0, f32::INFINITY));
                let speeds = step(&fp, &tp, &mut st, &inp).next_speeds;
                assert!(
                    (speeds[0] + speeds[1]) * dir > 0.0 && (speeds[0] - speeds[1]) * steer > 0.0,
                    "reverse={reverse} steer={steer}: belts at {speeds:?}"
                );
                if let Turn::Held { side, .. } = tp.turn(&st) {
                    let [held, other] = [side.index(), 1 - side.index()].map(|i| speeds[i].abs());
                    assert!(
                        held < other,
                        "the display names the slowed belt, not {side:?}: {speeds:?}"
                    );
                }
            }
        }
    }
}

/// A full turn stops the inner belt of a slow tank and holds it while the engine drives the outer
/// one round it; a service stop then rests both. Players rely on the tightest turn being about a
/// standing track. A clutch that still drives the inner belt, or a brake it overcomes, never stops
/// it.
#[test]
fn a_full_turn_at_low_speed_goes_about_the_inner_belt() {
    let (fp, tp) = side_clutch_drivetrain();
    let mut st = fresh(&tp);
    let mut speeds = [0.0; 2];
    let mut drive = |seconds, throttle, steer, intent| {
        for _ in 0..crate::sim_tick::seconds(seconds) {
            let mut inp = felt_at_rest(input(throttle, steer, speeds, [0.0; 2]));
            inp.intent = intent;
            speeds = step(&fp, &tp, &mut st, &inp).next_speeds;
        }
        (speeds, st.park)
    };
    let axes = |throttle, steer| DriveIntent::Axes(DriveAxes { throttle, steer });
    let ([left, right], _) = drive(2, 1.0, 0.0, axes(1.0, 0.0));
    assert!(left > 0.0 && right > 0.0, "straight: {left}, {right} m/s");
    let ([left, right], _) = drive(1, 1.0, 1.0, axes(1.0, 1.0));
    assert!(left > 0.0 && right == 0.0, "turning: {left}, {right} m/s");
    assert_eq!(drive(3, 0.0, 0.0, DriveIntent::Brake), ([0.0; 2], true));
}

/// The turn key alone turns a parked tank on side clutches the key's way, in first gear of the ladder
/// it stands in: one belt held at rest, the other driven round it, and neither rolling back on a
/// grade. A player aims the hull by it. A Driver who parks or brakes the tank under its turn leaves it
/// standing, and one who takes the launch's gear drives round in a higher one. Fixture: a grade each
/// way within half of a side brake, and five seconds to spool up and take up.
#[test]
fn the_turn_key_alone_turns_a_tank_at_rest_about_one_belt() {
    let (fp, tp) = side_clutch_drivetrain();
    for reverse in [false, true] {
        let dir = if reverse { -1.0 } else { 1.0 };
        for steer in [-1.0, 1.0] {
            for load in [0.0, 0.5 * tp.brake_capacity_n, -0.5 * tp.brake_capacity_n] {
                let mut st = TransmissionState {
                    reverse,
                    park: true,
                    ..fresh(&tp)
                };
                let mut speeds = [0.0; 2];
                for _ in 0..crate::sim_tick::seconds(5) {
                    let mut inp = input(0.0, steer, speeds, [load; 2]);
                    let mean = 0.5 * (speeds[0] + speeds[1]);
                    inp.sensed = Some(Sensed::steady(mean, 2.0 * load, f32::INFINITY));
                    speeds = step(&fp, &tp, &mut st, &inp).next_speeds;
                    assert!(
                        speeds.iter().all(|speed| dir * speed >= 0.0),
                        "reverse={reverse} steer={steer} load={load}: rolled back at {speeds:?}"
                    );
                }
                let held = usize::from((steer > 0.0) != reverse);
                assert!(
                    st.gear == 1
                        && speeds[held] == 0.0
                        && speeds[1 - held].abs() > park_engage_speed()
                        && steer * (speeds[0] - speeds[1]) > 0.0,
                    "reverse={reverse} steer={steer} load={load}: gear {} at {speeds:?}",
                    st.gear
                );
            }
        }
    }
}

/// A turn key held alone from speed is one motion: the tank coasts round, changes down once, and goes
/// on about a belt at rest. A player comes about on it without a pedal. A Driver who settles or parks
/// a tank its turn still drives stops it on the way, and one who judges the gear by each tick's speed
/// changes it again. Fixture: every gear above first near its governed speed, on a hull its belts
/// carry, and a minute to come round.
#[test]
fn a_turn_held_from_speed_comes_round_about_one_belt() {
    let (fp, tp) = side_clutch_drivetrain();
    let omega_e = 0.9 * tp.engine.governed_rpm * RPM_TO_RAD;
    for gear in 2..=tp.gears_fwd.len() as u8 {
        let mut st = locked_in(&tp, gear, omega_e);
        let mut hull = RidingHull::new(&fp, omega_e * tp.sprocket_radius / tp.ratio(false, gear));
        let (mut cuts, mut cutting) = (0, false);
        for _ in 0..crate::sim_tick::seconds(60) {
            let report = hull.drive(&fp, &tp, &mut st, 0.0, 1.0);
            cuts += usize::from(report.shifting && !cutting);
            cutting = report.shifting;
            assert!(
                st.brake_pedal <= PEDAL_ROUNDING && (!st.park || cutting),
                "gear {gear}: the Driver stopped a turning tank at {:?}",
                hull.belts
            );
        }
        assert!(
            cuts == 1
                && st.gear == 1
                && hull.belts[1] == 0.0
                && hull.belts[0] > park_engage_speed(),
            "gear {gear}: {cuts} changes to gear {}, belts at {:?}",
            st.gear,
            hull.belts
        );
    }
}

/// The main clutch sits above both side clutches: with both slipping the crank passes the main
/// clutch's rating and no more, and with one belt held at rest, what the other side's passes. The engine
/// relies on the first in every launch; bounding each side alone would pass their sum. Fixture: a
/// crank at governed speed over belts at rest, so every closed clutch slips through the interval.
#[test]
fn the_main_clutch_bounds_the_sum_of_both_side_clutches() {
    let (fp, tp) = side_clutch_drivetrain();
    let construction = construction(&fp);
    let omega = tp.engine.governed_rpm * RPM_TO_RAD;
    let h = crate::sim_tick::SIM_STEP.solver_dt();
    let passed = |steer: f32| {
        let mut st = TransmissionState {
            omega_e: omega,
            launch: LaunchState::TakingUp,
            clutch: ClutchState::Slip,
            ..fresh(&tp)
        };
        let inp = felt_free_at_rest(input(1.0, steer, [0.0; 2], [0.0; 2]));
        let controls = driver(&construction, &tp, &mut st, &inp);
        let [fuel, catch, drag] = engine_torques(&tp, inp.supply, omega, 1.0);
        let report = advance_rows(
            &construction,
            &tp,
            &mut st,
            &controls,
            CrankImpulse::of(fuel + catch, drag, h),
            &mut WarmStart::default(),
            h,
        );
        let radius = tp.sprocket_radius / tp.gears_fwd[0];
        let torque = report.gear_forces.iter().sum::<f32>() * radius;
        (torque, side_clutch_n(&tp) * radius)
    };
    for (steer, main_rules) in [(0.0, true), (1.0, false), (-1.0, false)] {
        let (torque, side) = passed(steer);
        assert!(side < tp.clutch_capacity && tp.clutch_capacity < 2.0 * side);
        let rating = if main_rules { tp.clutch_capacity } else { side };
        // Resolution: f64 solve, f32 publication.
        assert!(
            (torque - rating).abs() <= 8.0 * f32::EPSILON * rating,
            "steer {steer}: the crank passes {torque} N m against {rating}"
        );
    }
}

/// A supported park may hand its load to a pivot hold or a service stop at exact rest.
/// Players rely on the static budget surviving a change of passive stop ownership.
#[test]
fn parked_static_load_survives_pivot_and_service_handover() {
    for (fp, tp) in mean_hold_drivetrains() {
        for sign in [-1.0, 1.0] {
            let load = sign * handover_load_per_side(&tp);
            for pivot in [false, true] {
                let mut state = TransmissionState {
                    park: true,
                    ..fresh(&tp)
                };
                let mut inp = input(0.0, 1.0, [0.0; 2], [load; 2]);
                if !pivot {
                    inp.intent = DriveIntent::Brake;
                }
                let report = step(&fp, &tp, &mut state, &inp);
                assert_eq!(report.next_speeds[0] + report.next_speeds[1], 0.0);
                if !pivot {
                    assert_eq!(report.next_speeds, [0.0; 2]);
                }
                assert_eq!(state.steer.holds_mean(), pivot);
            }
        }
    }
}

/// The guards constrain the sum of every crank reaction, including the steering member.
/// The engine model relies on this instead of an energy-adding floor clamp after the solve.
#[test]
fn crank_guards_bound_combined_clutch_and_steering_reactions() {
    for (fp, tp) in class_drivetrains() {
        for pending in [false, true] {
            for steer in [-1.0, 0.0, 1.0] {
                for motion in [-1.0, 0.0, 1.0] {
                    let omega = tp.engine.governed_rpm * RPM_TO_RAD;
                    let speed = motion * omega * tp.sprocket_radius / tp.gears_fwd[0];
                    let mut state = TransmissionState {
                        omega_e: omega,
                        launch: if pending {
                            LaunchState::TakingUp
                        } else {
                            LaunchState::Locked
                        },
                        ..fresh(&tp)
                    };
                    let mut inp = input(1.0, steer, [speed; 2], [tp.brake_capacity_n; 2]);
                    inp.sensed = Some(Sensed::steady(speed, 0.0, 0.0)); // Fixture: no paid gear decision.
                    let [fuel, catch, drag] = engine_torques(&tp, inp.supply, omega, 1.0);
                    let free = omega + (fuel + catch - drag) * DT / tp.engine_inertia;
                    let floor = if pending {
                        tp.launch_omega(1.0)
                    } else {
                        (tp.engine.idle_rpm - engine_control().idle_guard_band_rpm.value)
                            * RPM_TO_RAD
                    }
                    .min(free);
                    let over = (tp.overrev_rpm() * RPM_TO_RAD).max(free);
                    step(&fp, &tp, &mut state, &inp);
                    // Resolution: f64 block arithmetic cast to replicated f32 crank speed.
                    let rounding = 8.0 * f32::EPSILON * over;
                    assert!(
                        state.omega_e >= floor - rounding && state.omega_e <= over + rounding,
                        "combined reactions crossed guard [{floor}, {over}]: {}",
                        state.omega_e
                    );
                }
            }
        }
    }
}

/// A paid shift matches the signed shaft along its ladder. Reverse players rely on the same
/// crank response; using the world's signed mean makes a reverse blip target idle instead.
#[test]
fn paid_rev_matching_uses_the_signed_shaft_on_both_ladders() {
    for (fp, tp) in class_drivetrains() {
        let mut endings = Vec::new();
        for reverse in [false, true] {
            let dir = if reverse { -1.0 } else { 1.0 };
            let target = (tp.engine.idle_rpm + tp.engine.governed_rpm) * 0.5 * RPM_TO_RAD;
            let speed = dir * target * tp.sprocket_radius / tp.ratio(reverse, 1);
            let mut state = TransmissionState {
                reverse,
                shift_ticks: 1,
                ..fresh(&tp)
            };
            let report = step(&fp, &tp, &mut state, &input(0.0, 0.0, [speed; 2], [0.0; 2]));
            assert!(report.shifting && !report.driving);
            assert!(
                state.omega_e > tp.engine.idle_rpm * RPM_TO_RAD,
                "a live rack must blip toward the higher shaft speed"
            );
            endings.push(state.omega_e);
        }
        // Resolution: forming the same target through distinct f32 ladder reductions.
        assert!((endings[0] - endings[1]).abs() <= 8.0 * f32::EPSILON * endings[0].abs());
    }
}

/// Closing a paid interruption must retain the ratio that interruption selected. The Driver
/// relies on a free initial choice never repricing a moving cut's selected gear.
#[test]
fn a_paid_cut_closes_onto_its_selected_ratio() {
    for (fp, tp) in class_drivetrains() {
        let gear = 2; // Fixture: an interior ratio with higher safe gears available.
        let omega = (tp.engine.idle_rpm + tp.engine.governed_rpm) * 0.5 * RPM_TO_RAD;
        let speed = omega * tp.sprocket_radius / tp.ratio(false, gear);
        let mut state = TransmissionState {
            gear,
            omega_e: omega,
            shift_ticks: 1,
            launch: LaunchState::TakingUp,
            ..fresh(&tp)
        };
        let mut inp = driver_input(speed, 0.0, 1.0);
        let cut = step(&fp, &tp, &mut state, &inp);
        assert!(cut.shifting);
        inp.speeds = cut.next_speeds;
        let closed = step(&fp, &tp, &mut state, &inp);
        assert!(
            !closed.shifting && state.gear == gear,
            "the open result of the last cut tick is not another free selector order"
        );
    }
}

/// Supported driver requests obey the same passive handover as Brake.
/// Players rely on the existing static support surviving until side park starts at exact rest.
/// Rest persists when the FULL constrained demand (including differential changes) fits capacity.
#[test]
fn supported_driver_handover_keeps_support_through_an_unequal_ground_steer_ramp() {
    for (fp, tp) in mean_hold_drivetrains() {
        for launch in [
            LaunchState::Unchosen,
            LaunchState::TakingUp,
            LaunchState::Locked,
        ] {
            for path in [0, 1, 2, 4] {
                // Fixture: release, Brake, opposing request and along-ladder request.
                // Loss of staff and stored-crank discharge are covered by the shipped sleep proof.
                let mut st = TransmissionState {
                    launch,
                    steer: HELD,
                    omega_e: 0.0, // Fixture: stored crank energy is absent from this passive-support proof.
                    ..fresh(&tp)
                };
                let mut speeds = [0.018, -0.018]; // Fixture pivot entry, mean exactly resting.
                // Fixture: the full initial differential arrest contributes four times the
                // starting common load, while remaining inside every fixture's static rating.
                let total = (800_000.0 - 80.0) * speeds[0] * 0.25;
                let mut largest_coupled_load = 0.0_f32;
                let mut parked = false;
                for tick in 0..crate::sim_tick::seconds(2) {
                    let wide = detents().wide_travel();
                    let steer = if tick
                        < crate::sim_tick::ticks(std::time::Duration::from_millis(125))
                    {
                        1.0
                    } else if tick < crate::sim_tick::ticks(std::time::Duration::from_millis(250)) {
                        wide
                    } else {
                        0.0
                    };
                    let mut inp = input(0.0, steer, speeds, [0.45 * total, 0.55 * total]);
                    inp.supply.engine_in_action = false; // Fixture: no combustion during passive handover.
                    inp.reaction_slopes = [80.0, 800_000.0]; // Fixture: stiff unequal soil couples differential changes into mean load.
                    if tick >= crate::sim_tick::ticks(std::time::Duration::from_millis(250)) {
                        match path {
                            0 => {}
                            1 => inp.intent = DriveIntent::Brake,
                            2 | 4 => {
                                let throttle = if path == 2 { -1.0 } else { 1.0 };
                                inp.intent = DriveIntent::Axes(DriveAxes {
                                    throttle,
                                    steer: 1.0,
                                });
                                inp.throttle = throttle;
                                inp.steer = 1.0;
                            }
                            _ => unreachable!("the fixture enumerates four driver handover paths"),
                        }
                    }
                    let start = speeds;
                    let before_hold = st.steer.holds_mean();
                    let report = step(&fp, &tp, &mut st, &inp);
                    speeds = report.next_speeds;
                    let delta = ((start[0] - start[1]) - (speeds[0] - speeds[1])) * 0.5;
                    largest_coupled_load = largest_coupled_load
                        .max(((inp.reaction_slopes[1] - inp.reaction_slopes[0]) * delta).abs());
                    if before_hold && !st.steer.holds_mean() {
                        assert_eq!(
                            start, [0.0; 2],
                            "passive replacement must start at exact rest"
                        );
                        if path == 4 {
                            assert!(
                                !st.park,
                                "along-ladder intent takes the one-way launch lever"
                            );
                            assert!(
                                report.next_speeds.iter().all(|v| *v >= 0.0),
                                "the supported static replacement prevents rollback"
                            );
                        } else {
                            assert!(st.park);
                            assert_eq!(report.held, [true; 2], "rest is visible to the sleep gate");
                        }
                        parked = true;
                        break; // An opposing request may drive after its paid reversal, outside this handover.
                    }
                    if path == 4 && st.steer.holds_mean() {
                        assert!(
                            !report.pulling && !report.driving,
                            "propulsion waits for its passive handover instead of fighting the held stop"
                        );
                    }
                    assert_eq!(
                        speeds[0] + speeds[1],
                        0.0,
                        "this fixture's full demand remains supported"
                    );
                }
                assert!(
                    largest_coupled_load > total * 0.25,
                    "the coupling term must be substantial against the load"
                );
                assert!(
                    parked,
                    "every passive exit can finish its exact-rest handover"
                );
            }
        }
    }
}

/// With affine contacts, ground work is external work even when its starting force is zero.
/// `advance`'s three calls (`prepare_advance`, the block solve, `finish_advance`), driven here one
/// solver interval at a time, may transfer energy between crank and belts but cannot create energy
/// beyond endpoint external work (the backward-Euler dissipation inequality), at the solver's own
/// f64 end speeds. The engine burns nothing, so the external work is the ground's, this witness's
/// own from the sampled affine reaction at the end speeds: a belt that takes its reaction explicitly
/// (its slope dropped from its implicit inertia) fails it, and so does engine drag that pushes.
#[test]
fn affine_ground_energy_account_covers_launch_staff_and_latched_states() {
    for (fp, tp) in class_drivetrains() {
        let construction = construction(&fp);
        for launch in [
            LaunchState::Unchosen,
            LaunchState::TakingUp,
            LaunchState::Locked,
        ] {
            for staffed in [false, true] {
                for latched in [false, true] {
                    let mut steer = tp.steering.untouched();
                    if latched {
                        tp.steering.latch_mean(&mut steer);
                        if !steer.holds_mean() {
                            continue;
                        }
                    }
                    let mut st = TransmissionState {
                        launch,
                        steer,
                        omega_e: tp.engine.governed_rpm * RPM_TO_RAD,
                        ..fresh(&tp)
                    };
                    let mut speeds = [1.0, -0.5]; // Fixture incompatible crank/mean/difference entry.
                    for tick in 0..crate::sim_tick::ticks(std::time::Duration::from_millis(750)) {
                        let wide = detents().wide_travel();
                        let steer = if tick
                            < crate::sim_tick::ticks(std::time::Duration::from_millis(250))
                        {
                            1.0
                        } else if tick
                            < crate::sim_tick::ticks(std::time::Duration::from_millis(500))
                        {
                            wide
                        } else {
                            0.0
                        };
                        let mut inp = input(0.0, steer, speeds, [1000.0, -700.0]);
                        inp.reaction_slopes = [80.0, 800_000.0]; // Fixture unequal affine contacts.
                        inp.supply.control_authority = staffed;
                        inp.supply.engine_in_action = false; // The game's damage model: no combustion or catch.
                        // Fixture: the Driver feels ground that holds any turn.
                        inp.sensed = Some(Sensed::steady(0.0, 0.0, f32::INFINITY));
                        let mut state = DriveState {
                            transmission: st,
                            speeds,
                            phases: [0.0; 2],
                        };
                        let orders =
                            prepare_orders(&construction, &tp, &mut state.transmission, &inp);
                        let mut warm = WarmStart::default();
                        let h = crate::sim_tick::SIM_STEP.solver_dt();
                        for _ in 0..crate::sim_tick::SIM_STEP.substeps.get() {
                            let start = state;
                            let prepared = prepare_advance(&construction, &tp, &start, &orders, h);
                            let solved = prepared.mechanical.solve([0.0; 2], &mut warm);
                            let end = &solved.speeds;
                            let before = kinetic_energy(&tp, &fp, &start);
                            let after = 0.5 * f64::from(tp.engine_inertia) * end[0].powi(2)
                                + end[1..]
                                    .iter()
                                    .map(|v| 0.5 * f64::from(fp.inertia) * v.powi(2))
                                    .sum::<f64>();
                            let dt = f64::from(h);
                            let ground_work: f64 = (0..2)
                                .map(|i| {
                                    -(f64::from(inp.reactions[i])
                                        + f64::from(inp.reaction_slopes[i])
                                            * (end[i + 1] - f64::from(inp.speeds[i])))
                                        * end[i + 1]
                                        * dt
                                })
                                .sum();
                            // In exact arithmetic the gain beyond external work is the couplings'
                            // work, never positive, less the backward-Euler loss. Resolution: what
                            // is left is (a) production's f32 start reaction `R(v)`, DERIVED
                            // (`prepare_advance`: three roundings, so to first order
                            // `|δR| ≤ ε(|s(v - v_ref)| + |R|)`), which the belts carry as
                            // `δR h v'`; (b) the block's accepted slip, DERIVED, each row's
                            // `slip_tolerance` against its impulse; (c) f64 rounding, the solve's
                            // and this account's, at 16 roundings a term: a premise, not counted,
                            // which the measurement covers. MEASURED once over every case: the
                            // gain never exceeded zero, and its remainder beside the couplings'
                            // work and the loss stayed within 0.39 of (a) + (c).
                            let reaction = |i: usize| {
                                f64::from(f32::EPSILON)
                                    * (f64::from(
                                        (inp.reaction_slopes[i]
                                            * (start.speeds[i] - inp.speeds[i]))
                                            .abs(),
                                    ) + f64::from(prepared.controls.input.reactions[i].abs()))
                                    * dt
                                    * end[i + 1].abs()
                            };
                            let slip: f64 = (prepared.mechanical.rows.iter())
                                .zip(&solved.rows)
                                .map(|(row, out)| out.impulse.abs() * row.slip_tolerance(end))
                                .sum();
                            let allowance = reaction(0)
                                + reaction(1)
                                + slip
                                + 16.0 * f64::EPSILON * (before + after + ground_work.abs());
                            assert!(
                                after <= before + ground_work + allowance,
                                "unbilled energy: {before} -> {after}, work={ground_work}, allowance={allowance}"
                            );
                            finish_advance(&mut state, &prepared, &solved, h);
                        }
                        st = state.transmission;
                        speeds = state.speeds;
                    }
                }
            }
        }
    }
}

/// A crank-limited launch shares the reactions actually used by clutch and steering.
/// Raising an unused steering rating cannot steal propulsion; an advance reservation does.
#[test]
fn unused_steering_rating_cannot_reduce_a_powered_launch() {
    let (fp, base) = (lab_fp(), lab_tp());
    let omega = base.launch_omega(1.0);
    let d = gear_of(&base).crank_ratio.0 * omega;
    let mean = 0.5 * omega * base.sprocket_radius / base.gears_fwd[0];
    let mut outcomes = Vec::new();
    for share in [2.0, 4.0] {
        // Fixture: two ratings above the solved steering demand.
        let mut tp = base.clone();
        let Steering::Geared(gear) = &mut tp.steering else {
            panic!("the lab steers by gears")
        };
        gear.capacity_n *= share;
        let rating = 2.0 * gear.capacity_n;
        let mut st = TransmissionState {
            omega_e: omega,
            launch: LaunchState::TakingUp,
            ..fresh(&tp)
        };
        let inp = input(1.0, 1.0, [mean + d, mean - d], [0.0; 2]);
        let controls = driver(&construction(&fp), &tp, &mut st, &inp);
        // The Driver decides over the tick; the rows solve one solver interval.
        let h = crate::sim_tick::SIM_STEP.solver_dt();
        let [fuel, catch, drag] = engine_torques(&tp, inp.supply, omega, 1.0);
        let report = advance_rows(
            &construction(&fp),
            &tp,
            &mut st,
            &controls,
            CrankImpulse::of(fuel + catch, drag, h),
            &mut WarmStart::default(),
            h,
        );
        // The clutch drives both belts alike, so what parts them is the steering member's.
        let steering = report.gear_forces[0] - report.gear_forces[1];
        assert!(steering.abs() < rating, "the member rating must be unused");
        assert!(report.driving, "the witness must deliver clutch propulsion");
        outcomes.push(report.forces.iter().sum::<f32>());
    }
    // Resolution: f64 elimination followed by f32 publication, scaled by delivered force.
    assert!((outcomes[0] - outcomes[1]).abs() <= 8.0 * f32::EPSILON * outcomes[0].abs());
    assert!(outcomes[0] > 0.0, "the witness must deliver propulsion");
}

/// A breached passive hold cannot trap the driver under a load it cannot arrest. Forward,
/// service, steer and reverse orders must reach their constructed actuators immediately.
#[test]
fn an_overloaded_sliding_hold_returns_every_driver_authority() {
    for (fp, tp) in mean_hold_drivetrains() {
        for reverse in [false, true] {
            let dir = if reverse { -1.0 } else { 1.0 };
            for path in 0..4 {
                let mut st = TransmissionState {
                    reverse,
                    steer: HELD,
                    launch: LaunchState::Locked,
                    ..fresh(&tp)
                };
                // Fixture: load exceeds the dynamic rating.
                let mut inp = input(0.0, 0.0, [-dir; 2], [4.0 * tp.brake_capacity_n; 2]);
                match path {
                    0 | 3 => {
                        inp.throttle = if path == 0 { dir } else { -dir };
                        inp.intent = DriveIntent::Axes(DriveAxes {
                            throttle: inp.throttle,
                            steer: 0.0,
                        });
                    }
                    1 => inp.intent = DriveIntent::Brake,
                    2 => inp.steer = 1.0,
                    _ => unreachable!(),
                }
                let orders = driver(&construction(&fp), &tp, &mut st, &inp);
                let held = st.steer.holds_mean();
                match path {
                    0 => assert!(orders.propulsive > 0.0 && !held),
                    1 | 3 => {
                        assert!(st.brake_pedal > 0.0 && !held);
                        assert_eq!(
                            passive_rows(
                                &tp,
                                &st,
                                &orders,
                                orders
                                    .order
                                    .foot(st.brake_pedal, inp.speeds.map(|speed| dir * speed)),
                                f64::from(tp.brake_capacity_n * DT),
                                f64::from(DT),
                            )
                            .len(),
                            2
                        );
                    }
                    2 => assert_eq!(orders.input.steer, 1.0),
                    _ => unreachable!(),
                }
            }
        }
    }
}

/// An author can state consistent radii that still yield an unresolved steering/stop basis.
/// Admission must refuse that construction before an operator can reach the solver panic.
#[test]
fn construction_refuses_consistent_but_unresolved_steering_rows() {
    let mut a = lab_drivetrain();
    for (tight, wide) in a.radii().into_iter().flatten() {
        *tight *= 100_000.0;
        *wide *= 100_000.0;
    }
    let error = refusal(&a);
    assert!(
        error.contains("conditioning") && error.contains("transmission.steering"),
        "{error}"
    );
}

/// Tick duration belongs to physics: the hull/contact consumers rely on a tick's solver
/// intervals summing to F*t/I. This oracle derives the impulse without reading the integrator's
/// equations; an interval advanced for the whole tick's duration, or one skipped, fails it.
#[test]
fn free_belts_gain_force_times_tick_duration_over_inertia() {
    let mut fp = lab_fp();
    fp.inertia = 8192.0; // Fixture reflected mass, kg.
    let tp = lab_tp();
    let force = [1024.0, 2048.0]; // Fixture constant applied forces, N.
    let mut inp = input(0.0, 0.0, [4.0, 5.0], force.map(|f| -f));
    // Fixture, the game's damage model: no operator works a brake and a knocked-out transmission
    // passes nothing, so the belts are free.
    inp.supply.control_authority = false;
    inp.supply.transmission_condition = 0.0;
    let mut state = TransmissionState {
        park: false,
        launch: LaunchState::Locked,
        ..fresh(&tp)
    };
    let speeds = step(&fp, &tp, &mut state, &inp).next_speeds;
    let n = crate::sim_tick::SIM_STEP.substeps.get();
    for (i, force) in force.into_iter().enumerate() {
        let expected =
            f64::from(inp.speeds[i]) + f64::from(force) * f64::from(DT) / f64::from(fp.inertia);
        // Resolution, DERIVED: N f32 stores plus duration division; epsilon bounds each rounding.
        let relative = (f64::from(n) + 1.0) * f64::from(f32::EPSILON);
        assert!(
            (f64::from(speeds[i]) - expected).abs() <= expected.abs() * relative / (1.0 - relative)
        );
    }
}

/// A tank at rest launches in the gear the pedal and the load call for, whatever brought it there: a
/// launch in the gear it came to rest in crawls, or waits to buy another. Released, or held up with the
/// key down, in gear or in the middle of a cut, it takes a fresh tank's gear. Mutants: a rest that keeps
/// the old gear, always or under a held key, or the gear a cut was buying, and an idle lock that chooses
/// one.
/// The game's damage model: one history settles with its engine knocked out, then repairs it.
/// Fixture: a grade of a tenth of the weight, which stops the tank coasting in its top gear.
#[test]
fn a_tank_at_rest_launches_alike_after_every_stop() {
    for (fp, tp) in class_drivetrains() {
        let load = 0.1 * fp.grip.side_weight;
        let top = tp.gears_fwd.len() as u8;
        let governed = tp.engine.governed_rpm * RPM_TO_RAD;
        let coasting = locked_in(&tp, top, governed);
        let cutting = TransmissionState {
            launch: LaunchState::TakingUp,
            shift_ticks: tp.shift_ticks.get(),
            ..coasting
        };
        let crank = |omega_e| TransmissionState {
            omega_e,
            ..fresh(&tp)
        };
        let settling = crate::sim_tick::seconds(20);
        let choices = [
            (crank(0.0), [0.0; 2], settling),
            (crank(governed), [0.2, -0.1], settling),
            (coasting, [tp.governed_speed(false); 2], settling),
            (coasting, [0.0; 2], 0),
            (cutting, [0.0; 2], 0),
        ]
        .map(|(mut state, mut speeds, released)| {
            let knocked_out = state.omega_e == 0.0;
            for tick in 0..released {
                let mut idle = input(0.0, 0.0, speeds, [load; 2]);
                idle.supply.engine_in_action = !knocked_out || tick >= crate::sim_tick::seconds(4);
                speeds = step(&fp, &tp, &mut state, &idle).next_speeds;
            }
            assert_eq!(speeds, [0.0; 2]);
            let mut demand = input(1.0, 0.0, speeds, [load; 2]);
            demand.sensed = Some(Sensed::steady(0.0, 2.0 * load, f32::INFINITY));
            // What is left of a cut runs out before the choice.
            for _ in 0..=state.shift_ticks {
                step(&fp, &tp, &mut state, &demand);
            }
            assert_eq!(state.launch, LaunchState::TakingUp);
            state.gear
        });
        assert!(choices[0] < top, "the fixture's top gear is no launch gear");
        assert_eq!(choices, [choices[0]; 5], "launches after each stop");
    }
}

/// The game's damage model: with its engine out of action a tank nose down on a slope rolls off in the
/// gear it stands in under a held travel key, so the engine drags at its belts and the Driver's ceiling
/// holds that gear's crank speed. A player whose engine is out relies on it not to run away. Mutant: a
/// clutch that waits open for a gear nobody can choose. Fixture: a slope pulling a fifth of the weight,
/// held for as long as takes a free hull to twice the ceiling.
#[test]
fn an_engine_out_of_action_holds_the_tank_back_under_a_held_key() {
    for (fp, tp) in class_drivetrains() {
        for dir in [1.0, -1.0] {
            let mut state = TransmissionState {
                reverse: dir < 0.0,
                omega_e: 0.0,
                ..TransmissionState::from_spec(&tp)
            };
            let k = tp.ratio(state.reverse, state.gear) / tp.sprocket_radius;
            let ceiling = tp.engine.crank_limit_rpm * RPM_TO_RAD / k;
            let mut hull = RidingHull::new(&fp, 0.0);
            hull.slope_n = -dir * 0.2 * 2.0 * fp.grip.side_weight;
            hull.supply = DriveSupply {
                task_rate: 0.0,
                engine_in_action: false,
                ..DriveSupply::WHOLE
            };
            let free = 2.0 * ceiling / (0.2 * super::super::derive::G);
            let mut dragged = 0.0;
            for _ in 0..(free / DT).ceil() as usize {
                let report = hull.drive(&fp, &tp, &mut state, dir, 0.0);
                assert_ne!(state.clutch, ClutchState::Out, "at {:?}", hull.belts);
                dragged += dir * report.gear_forces.iter().sum::<f32>();
            }
            assert!(dragged < 0.0, "the engine drove the tank on");
            // Resolution: a hundredth, for f32 integration at the ceiling.
            assert!(
                hull.belts.iter().all(|belt| dir * belt <= 1.01 * ceiling),
                "{:?} m/s past a ceiling of {ceiling}",
                hull.belts
            );
        }
    }
}

/// A tank turning on the spot about its middle is at rest, though its belts move: the travel key that
/// follows launches in the gear it calls for. Mutant: rest read off the belts alone, which keeps the
/// gear the tank coasted down in.
#[test]
fn a_turn_on_the_spot_ends_the_launch() {
    for (fp, tp) in mean_hold_drivetrains() {
        let mut state = TransmissionState {
            gear: tp.gears_fwd.len() as u8,
            launch: LaunchState::Locked,
            steer: HELD,
            ..fresh(&tp)
        };
        let turning = input(0.0, 1.0, [0.2, -0.2], [0.0; 2]); // Fixture: a turn about the middle.
        step(&fp, &tp, &mut state, &turning);
        assert!(state.steer.holds_mean());
        assert_eq!(state.launch, LaunchState::Unchosen);
    }
}

/// A pull that has not moved the tank keeps its gear until it buys another, and then keeps that one. A
/// player pushing an obstacle hears one change down; a free choice reopened at every tick of rest
/// follows each swing of the load. Fixture: belts an obstacle holds, and a load felt light, then past
/// what the light load's launch gear holds until the cut closes, as the Driver feels nothing through
/// one, then light again.
#[test]
fn a_pull_held_at_rest_does_not_hunt_between_gears() {
    for (fp, tp) in class_drivetrains() {
        let obstacle = [fp.grip.side_weight; 2];
        let pull = |state: &mut TransmissionState, load: f32| {
            let mut demand = input(1.0, 0.0, [0.0; 2], obstacle);
            demand.sensed = Some(Sensed::steady(0.0, load, f32::INFINITY));
            step(&fp, &tp, state, &demand);
        };
        let launched = |load: f32| {
            let mut state = fresh(&tp);
            pull(&mut state, load);
            state
        };
        let mut state = launched(0.0);
        let light = state.gear;
        // Fixture: loads a hundredth of the weight apart.
        let heavy = (1..=100_u8)
            .map(|share| 0.02 * f32::from(share) * fp.grip.side_weight)
            .find(|&load| launched(load).gear != light)
            .expect("a load past the light launch gear");
        pull(&mut state, heavy);
        assert!(
            state.gear != light && state.shift_ticks > 0,
            "a pull at rest changes gear only by a cut"
        );
        let bought = state.gear;
        for _ in 0..=state.shift_ticks {
            pull(&mut state, heavy);
        }
        assert_eq!((state.gear, state.shift_ticks), (bought, 0));
        for tick in 0..crate::sim_tick::seconds(4) {
            pull(&mut state, 0.0);
            assert_eq!(state.gear, bought, "tick {tick}");
        }
    }
}

/// The game's driving physics and damage model: an unstaffed parked transmission can receive
/// stored crank work. The steering tie and two side stops are redundant when both belts hold;
/// rest admission and the Driver's delivery flag must not depend on which accepted faces seed it.
#[test]
fn redundant_stops_keep_held_and_driving_independent_of_the_warm_seed() {
    let (fp, tp) = (lab_fp(), lab_tp());
    let fp = construction(&fp);
    let mut warm = WarmStart::default();
    // Fixture: alternate previous loads so the history includes both sides of redundant rows.
    for load in [-1000.0, 1000.0] {
        for crank in [0.0, tp.engine.idle_rpm * RPM_TO_RAD] {
            let mut inp = input(0.0, 0.0, [0.0; 2], [load, -load]);
            inp.supply.control_authority = false;
            let make = || DriveState {
                transmission: TransmissionState {
                    omega_e: crank,
                    ..TransmissionState::from_spec(&tp)
                },
                speeds: inp.speeds,
                phases: [0.0; 2],
            };
            let mut history = make();
            let orders = prepare_orders(&fp, &tp, &mut history.transmission, &inp);
            let h = crate::sim_tick::SIM_STEP.solver_dt();
            advance(&fp, &tp, &mut history, &orders, [0.0; 2], &mut warm, h);
            let mut hot = make();
            let mut cold = make();
            let hot = advance(&fp, &tp, &mut hot, &orders, [0.0; 2], &mut warm, h);
            let cold = advance(
                &fp,
                &tp,
                &mut cold,
                &orders,
                [0.0; 2],
                &mut WarmStart::default(),
                h,
            );
            assert_eq!(hot.held, [true; 2]);
            assert_eq!(hot.held, cold.held);
            assert_eq!(hot.driving, cold.driving);
        }
    }
}
