//! Scripted capture harness: run the sandbox with a scenario from the `SANDBOX_HARNESS` env var,
//! record the full sim state per fixed tick as JSONL, then exit. Turns "look at the screen" into
//! numbers — model A/Bs, field validation, and artifact diagnosis become reproducible offline
//! analysis instead of screenshot forensics.
//!
//! `SANDBOX_HARNESS="z=-5,warmup_s=3.0,duration_s=10.0,throttle=0.25,steer=0.4,out=/tmp/run.jsonl"`
//! - `pose` spawn preset: `lane` (default; uses `z`) or `slope_up`/`slope_down`/`slope_left`/
//!   `slope_right` — parked on the 20° pad facing up/down/across the fall line,
//! - `x`, `z` spawn lane position (`x` defaults to 0; the rubble yard's spot is `x=-13,z=1`),
//!   `warmup_s` settle seconds at zero input, `duration_s` recorded seconds after warmup, `throttle`/`steer` constant drive during the recorded window (`switch_at_s` +
//!   `throttle2`/`steer2` switch both at one tick: reversal slam, pivot entry, slalom flip),
//!   `out` JSONL path. Unknown keys and values are errors.
//!
//! Record types (one JSON object per line):
//! - `meta` — the scenario + vehicle constants.
//! - `k` — per fixed tick: hull pose/velocity, belt speed/phase, and every contact (hull-local
//!   position, load, slip) — the physics on one clock. Each tick also carries an `e` line (the
//!   per-element strain telemetry).

use std::fs::File;
use std::io::{BufWriter, Write as _};

use super::*;

/// The parsed scenario (present only when `SANDBOX_HARNESS` is set — every harness system gates
/// on this resource existing).
#[derive(Resource, Debug, PartialEq)]
pub(super) struct Harness {
    /// Spawn preset: `None` = the flat lane at `z`; `Some(yaw)` = the slope pad, hull yawed
    /// `yaw` radians on the incline (0 = nose uphill).
    pose: Option<f32>,
    /// Lane spawn position (x, z); `x` reaches the rubble yard off the lane's left edge.
    x: f32,
    z: f32,
    warmup: u64,
    ticks: u64,
    throttle: f32,
    steer: f32,
    /// Second command phase: from tick `t2` (absolute, incl. warmup) the command becomes
    /// `throttle2`/`steer2` — e.g. accelerate then slam reverse (track compression), or flip
    /// the steer sign (slalom half-cycle).
    t2: u64,
    throttle2: f32,
    steer2: f32,
    /// `pose=runway`: spawn on the flat runway/turn pad facing +X (top-speed and turning
    /// gates — the lane is too obstacle-dense for either).
    runway: bool,
    out: String,
}

impl Default for Harness {
    fn default() -> Self {
        Self {
            pose: None,
            x: 0.0,
            z: 0.0,
            warmup: u64::from(crate::sim_tick::seconds(3)),
            ticks: u64::from(crate::sim_tick::seconds(10)),
            throttle: 0.0,
            steer: 0.0,
            t2: u64::MAX,
            throttle2: 0.0,
            steer2: 0.0,
            runway: false,
            out: "/tmp/track_harness.jsonl".into(),
        }
    }
}

/// The open log + tick counter, created by [`harness_setup`].
#[derive(Resource)]
pub(super) struct HarnessLog {
    tick: u64,
    writer: BufWriter<File>,
}

/// An output file opened before the harness can build a rig. The writer is taken exactly once
/// by setup; its temporary absence lasts only until the same command flush removes this resource.
#[derive(Resource)]
pub(super) struct PendingLog(Option<BufWriter<File>>);

pub(super) fn open_log(harness: &Harness) -> Result<PendingLog, crate::trace::SinkError> {
    let file = File::create(&harness.out)
        .map_err(|error| crate::trace::SinkError::Create(harness.out.clone().into(), error))?;
    Ok(PendingLog(Some(BufWriter::new(file))))
}

/// A refused `SANDBOX_HARNESS` scenario: the operator's lever, refused at startup with this
/// error's text (`refuse_start`).
#[derive(Debug, PartialEq)]
pub(super) enum HarnessError {
    /// Entry `entry` (counted from 1) is not `key=value`.
    NotAPair {
        entry: usize,
        text: String,
    },
    /// Entry `entry` (counted from 1) has an empty key.
    EmptyKey {
        entry: usize,
    },
    UnknownKey(String),
    /// A known key's value, refused.
    Field {
        key: String,
        value: String,
        failure: FieldFailure,
    },
}

/// Why a known key's value is refused.
#[derive(Debug, PartialEq)]
pub(super) enum FieldFailure {
    NotANumber(std::num::ParseFloatError),
    NotFinite,
    /// A drive command outside -1..=1.
    OutsideCommand,
    /// Seconds that are no tick span.
    Span(crate::sim_tick::TickSpanError),
    /// A recorded window of no tick.
    NoTicks,
    UnknownPose,
    Empty,
}

impl std::fmt::Display for HarnessError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAPair { entry, text } => write!(
                f,
                "SANDBOX_HARNESS entry {entry} `{text}`: expected key=value"
            ),
            Self::EmptyKey { entry } => write!(f, "SANDBOX_HARNESS entry {entry} has an empty key"),
            Self::UnknownKey(key) => write!(f, "unknown SANDBOX_HARNESS key `{key}`"),
            Self::Field {
                key,
                value,
                failure,
            } => {
                write!(f, "SANDBOX_HARNESS {key}=`{value}`: ")?;
                match failure {
                    FieldFailure::NotANumber(error) => write!(f, "not a number: {error}"),
                    FieldFailure::NotFinite => write!(f, "must be finite"),
                    FieldFailure::OutsideCommand => write!(f, "must be in -1..=1"),
                    FieldFailure::Span(error) => write!(f, "{error}"),
                    FieldFailure::NoTicks => write!(f, "must record at least one tick"),
                    FieldFailure::UnknownPose => {
                        write!(f, "expected lane, runway, or slope_*")
                    }
                    FieldFailure::Empty => write!(f, "must not be empty"),
                }
            }
        }
    }
}

fn refused(key: &str, value: &str, failure: FieldFailure) -> HarnessError {
    HarnessError::Field {
        key: key.to_owned(),
        value: value.to_owned(),
        failure,
    }
}

fn parse_ticks(key: &str, value: &str) -> Result<u64, HarnessError> {
    let seconds: f64 = value
        .parse()
        .map_err(|error| refused(key, value, FieldFailure::NotANumber(error)))?;
    crate::sim_tick::TickSpan::from_secs(seconds)
        .map(|span| u64::from(span.raw()))
        .map_err(|error| refused(key, value, FieldFailure::Span(error)))
}

fn parse_float(key: &str, value: &str) -> Result<f32, HarnessError> {
    let number: f32 = value
        .parse()
        .map_err(|error| refused(key, value, FieldFailure::NotANumber(error)))?;
    if !number.is_finite() {
        return Err(refused(key, value, FieldFailure::NotFinite));
    }
    if matches!(key, "throttle" | "steer" | "throttle2" | "steer2") && number.abs() > 1.0 {
        return Err(refused(key, value, FieldFailure::OutsideCommand));
    }
    Ok(number)
}

pub(super) fn parse_spec(spec: &str) -> Result<Harness, HarnessError> {
    let mut h = Harness::default();
    for (index, pair) in spec.split(',').enumerate() {
        let pair = pair.trim();
        let Some((key, value)) = pair.split_once('=') else {
            return Err(HarnessError::NotAPair {
                entry: index + 1,
                text: pair.to_owned(),
            });
        };
        let key = key.trim();
        let value = value.trim();
        match key {
            "pose" => {
                h.runway = value == "runway";
                h.pose = match value {
                    "lane" | "runway" => None,
                    "slope_up" => Some(0.0),
                    "slope_down" => Some(std::f32::consts::PI),
                    "slope_left" => Some(std::f32::consts::FRAC_PI_2),
                    "slope_right" => Some(-std::f32::consts::FRAC_PI_2),
                    _ => return Err(refused(key, value, FieldFailure::UnknownPose)),
                };
            }
            "x" => h.x = parse_float(key, value)?,
            "z" => h.z = parse_float(key, value)?,
            "warmup_s" => h.warmup = parse_ticks(key, value)?,
            "duration_s" => {
                h.ticks = parse_ticks(key, value)?;
                if h.ticks == 0 {
                    return Err(refused(key, value, FieldFailure::NoTicks));
                }
            }
            "throttle" => h.throttle = parse_float(key, value)?,
            "steer" => h.steer = parse_float(key, value)?,
            "switch_at_s" => h.t2 = parse_ticks(key, value)?,
            "throttle2" => h.throttle2 = parse_float(key, value)?,
            "steer2" => h.steer2 = parse_float(key, value)?,
            "out" if !value.is_empty() => h.out = value.to_string(),
            "out" => return Err(refused(key, value, FieldFailure::Empty)),
            "" => return Err(HarnessError::EmptyKey { entry: index + 1 }),
            _ => return Err(HarnessError::UnknownKey(key.to_owned())),
        }
    }
    Ok(h)
}

fn arr(vals: impl IntoIterator<Item = f32>) -> String {
    let inner: Vec<String> = vals.into_iter().map(|v| format!("{v:.4}")).collect();
    format!("[{}]", inner.join(","))
}

/// Apply the scenario (spawn) and write the meta record. Runs in `Update` right after the
/// deferred [`build_rig`](super::build_rig) — the rig it poses does not exist at `Startup` any
/// more — and exactly once: writing `HarnessLog` is its own latch.
pub(super) fn harness_setup(
    mut commands: Commands,
    harness: Res<Harness>,
    fixed_time: Res<Time<Fixed>>,
    mut pending: ResMut<PendingLog>,
    geom: Res<RigGeom>,
    rig: Res<RigSpec>,
    mut hull: Query<(&mut Transform, &mut LinearVelocity, &mut AngularVelocity), With<Hull>>,
) {
    let (mut transform, mut lin, mut ang) = hull
        .single_mut()
        .expect("RigGeom is published with exactly one sandbox hull in the same command flush");
    *transform = match harness.pose {
        // Slope pad: rest height along the pad NORMAL, hull tilted with the incline and
        // yawed about it (warmup settles the exact contact pose).
        Some(yaw) => {
            // +0.35 m clearance along the pad normal: a yawed hull's belt lowpoints differ
            // from the flat-lane rest pose, and spawning intersected launches the penalty
            // spring (measured: +4.3 m/s pop). A short drop settles cleanly in warmup.
            let (top, tilt) = slope_pad_pose();
            Transform::from_translation(top + tilt * Vec3::Y * (geom.hull_rest_y + 0.12))
                .with_rotation(tilt * Quat::from_rotation_y(yaw))
        }
        // Runway pad: at rest height facing +X down the 400 m axis (the −Z hull forward
        // yawed −90°).
        None if harness.runway => Transform::from_xyz(
            scene().runway_spawn_m.0[0],
            geom.hull_rest_y,
            scene().runway_spawn_m.0[2],
        )
        .with_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)),
        None => Transform::from_xyz(harness.x, geom.hull_rest_y, harness.z),
    };
    lin.0 = Vec3::ZERO;
    ang.0 = Vec3::ZERO;

    let mut writer = pending
        .0
        .take()
        .expect("harness setup takes its startup-opened writer exactly once");
    // Recorded geometry is the rig that produced the trace.
    let (half_tread, hull_rest_y, thickness) = (geom.plane_x, geom.hull_rest_y, geom.thickness);
    writeln!(
        writer,
        // Schema identifies the telemetry fields; view names the one current renderer.
        "{{\"t\":\"meta\",\"schema\":3,\"view\":\"wrap\",\"pose\":\"{}\",\"slope_deg\":{},\"z\":{:.3},\"warmup\":{},\"ticks\":{},\"throttle\":{:.3},\"steer\":{:.3},\"t2\":{},\"throttle2\":{:.3},\"steer2\":{:.3},\"slew\":{},\"fixed_dt\":{},\"half_tread\":{half_tread},\"weight\":{:.0},\"hull_rest_y\":{hull_rest_y},\"thickness\":{thickness}}}",
        match harness.pose {
            None if harness.runway => "runway".into(),
            None => "lane".into(),
            Some(yaw) => format!("slope_yaw{yaw:.3}"),
        },
        if harness.pose.is_some() {
            scene().slope_pad_deg.0
        } else {
            0.0
        },
        harness.z,
        harness.warmup,
        harness.ticks,
        harness.throttle,
        harness.steer,
        harness.t2,
        harness.throttle2,
        harness.steer2,
        crate::track::drive::drive_feel().rise_per_second.0,
        fixed_time.timestep().as_secs_f64(),
        rig.weight_n,
    )
    .unwrap_or_else(|error| crate::refuse_start(crate::trace::SinkError::Write(harness.out.clone().into(), error)));

    commands.insert_resource(HarnessLog { tick: 0, writer });
    commands.remove_resource::<PendingLog>();
}

/// Drive the scenario: zero input through warmup, then the scripted RAW command — the shared
/// fixed-tick shaper slews it exactly as it slews a player's keys, so the ramp is part of the
/// tested path (a `t2` reversal snaps to neutral, then rises at the authored rate). Runs in
/// FixedUpdate, before the physics step whose drivetrain reads it, so phase boundaries (warmup
/// end, `t2`) land on exact ticks regardless of frame pacing — one half of the harness's bit-repeatability (the other is
/// the manual-duration clock). It overrides whatever `read_drive_input` wrote last frame.
pub(super) fn harness_drive(
    harness: Res<Harness>,
    log: Res<HarnessLog>,
    mut input: ResMut<RawDriveInput>,
) {
    (input.0.throttle, input.0.steer) = if log.tick < harness.warmup {
        (0.0, 0.0)
    } else if log.tick >= harness.t2 {
        (harness.throttle2, harness.steer2)
    } else {
        (harness.throttle, harness.steer)
    };
}

/// Record one `k` line per fixed tick (after the model force systems), then exit when done.
#[expect(
    clippy::too_many_arguments,
    reason = "one log line per tick reads every model output it records"
)]
pub(super) fn harness_record(
    harness: Res<Harness>,
    mut log: ResMut<HarnessLog>,
    hull: Query<
        (
            &Transform,
            &LinearVelocity,
            &AngularVelocity,
            (
                &crate::track::sim::TrackContacts,
                &crate::track::sim::TrackGrip,
                &crate::track::sim::TrackGripElements,
                &crate::track::sim::TrackGripEffect,
            ),
            &crate::track::sim::TrackDrive,
        ),
        With<Hull>,
    >,
    raw: Res<RawDriveInput>,
    shaped: Res<ShapedDrive>,
    dynamics: Res<SideDynamics>,
    (trans_telemetry, trans_state, transmission): (
        Res<TransTelemetry>,
        Res<TransState>,
        Res<RigTransmission>,
    ),
    pose: Res<PassPose>,
    pieces: Query<(&LinearVelocity, &AngularVelocity), With<crate::debris::DebrisPiece>>,
    mut exit: MessageWriter<AppExit>,
) {
    let (transform, lin, ang, (contacts, grip, grip_elements, effect), drive) = hull
        .single()
        .expect("RigGeom is published with exactly one sandbox hull in the same command flush");
    let (yaw, pitch, _) = transform.rotation.to_euler(EulerRot::YXZ);
    // Body-frame yaw rate: world av.y lies on slopes.
    let yawrate_body = ang.0.dot(transform.rotation * Vec3::Y);
    let side_cmd = shaped.0.side_commands();
    let total: f32 = super::all_contacts(contacts).map(|c| c.load).sum();
    // Per-side contact arrays: positional prefix [x,y,z,load,slip,ny] kept from schema 1,
    // appended [load_elastic, slip_lat, f_long, f_lat, capacity_n]; the point is hull-local at
    // the pass's pose, the capacity the emitted `mu × load_elastic` before mobilization.
    let side_rows = |side: Side| -> String {
        contacts.0[side.index()]
            .iter()
            .map(|c| {
                let local = pose.local(c.point);
                format!(
                    "[{:.4},{:.4},{:.4},{:.0},{:.3},{:.4},{:.0},{:.3},{:.1},{:.1},{:.1}]",
                    local.x,
                    local.y,
                    local.z,
                    c.load,
                    c.slip,
                    c.normal.y,
                    c.load_elastic,
                    c.slip_lat,
                    c.f_long,
                    c.f_lat,
                    c.mu * c.load_elastic
                )
            })
            .collect::<Vec<_>>()
            .join(",")
    };
    // Per-side aggregates, named: actual load, elastic load, lateral force. Longitudinal
    // force is the existing `reaction` field; per-contact slips live in the contact arrays.
    let sums = |side: Side| -> [f32; 3] {
        let cs = &contacts.0[side.index()];
        [
            cs.iter().map(|c| c.load).sum(),
            cs.iter().map(|c| c.load_elastic).sum(),
            cs.iter().map(|c| c.f_lat).sum(),
        ]
    };
    let ([ll, lel, lfl], [rl, rel, rfl]) = (sums(Side::Left), sums(Side::Right));
    let k = log.tick;
    writeln!(
        log.writer,
        "{{\"t\":\"k\",\"k\":{k},\"hull\":{},\"q\":{},\"av\":{},\"pitch\":{:.5},\"yaw\":{:.5},\"yawrate\":{:.5},\"raw\":{},\"shaped\":{},\"side_cmd\":{},\"vel\":{},\"belt\":{},\"phase\":{},\"engine\":{},\"reaction\":{},\"qgrip\":[{},{}],\"load\":{},\"load_el\":{},\"flat\":{},\"sup\":{:.0},\"contacts\":[[{}],[{}]]}}",
        arr([
            transform.translation.x,
            transform.translation.y,
            transform.translation.z
        ]),
        arr([
            transform.rotation.x,
            transform.rotation.y,
            transform.rotation.z,
            transform.rotation.w
        ]),
        arr([ang.0.x, ang.0.y, ang.0.z]),
        pitch,
        yaw,
        yawrate_body,
        arr([raw.0.throttle, raw.0.steer]),
        arr([shaped.0.throttle, shaped.0.steer]),
        arr(side_cmd),
        arr([lin.0.x, lin.0.y, lin.0.z]),
        arr(drive.sides.map(|side| side.speed)),
        arr(drive.sides.map(|side| side.phase as f32)),
        arr(dynamics.engine.0),
        arr(effect.belt_reaction),
        arr(grip.sides[Side::Left.index()]),
        arr(grip.sides[Side::Right.index()]),
        arr([ll, rl]),
        arr([lel, rel]),
        arr([lfl, rfl]),
        total,
        side_rows(Side::Left),
        side_rows(Side::Right),
    )
    .unwrap_or_else(|error| crate::refuse_start(crate::trace::SinkError::Write(harness.out.clone().into(), error)));
    // Rubble telemetry (`r` line), only on a tick whose contacts pressed on a body, so open-ground
    // captures stay byte-stable: contacts on bodies and the fastest piece's linear (m/s) and
    // angular (rad/s) speed.
    let touches = super::all_contacts(contacts)
        .filter(|c| c.collider.is_some())
        .count();
    if touches > 0 {
        let (v, w) = pieces.iter().fold((0.0f32, 0.0f32), |(v, w), (lv, av)| {
            (v.max(lv.0.length()), w.max(av.0.length()))
        });
        writeln!(
            log.writer,
            "{{\"t\":\"r\",\"k\":{k},\"touches\":{touches},\"piece_v\":{v:.4},\"piece_w\":{w:.4}}}",
        )
        .unwrap_or_else(|error| {
            crate::refuse_start(crate::trace::SinkError::Write(
                harness.out.clone().into(),
                error,
            ))
        });
    }
    // Per-element strain telemetry (`e` line): per side, the count of elements holding strain and
    // Σ|j| / max|j| (m). A separate line from `k`, so the `k` lines stay byte-stable for the
    // capture-diff gates. Contact-loss erasure shows as a `jsum` sawtooth with no hull motion — the
    // parking-flutter instrument (netcode review defect 1).
    let e_side = |side: Side| -> (usize, f32, f32) {
        let js = &grip_elements.sides[side.index()].strain;
        let n = js.iter().filter(|j| **j != Vec3::ZERO).count();
        let sum: f32 = js.iter().map(|j| j.length()).sum();
        let max = js.iter().map(|j| j.length()).fold(0.0f32, f32::max);
        (n, sum, max)
    };
    let (ln, ls, lm) = e_side(Side::Left);
    let (rn, rs, rm) = e_side(Side::Right);
    writeln!(
        log.writer,
        "{{\"t\":\"e\",\"k\":{k},\"n\":[{ln},{rn}],\"jsum\":[{ls:.6},{rs:.6}],\"jmax\":[{lm:.6},{rm:.6}]}}"
    )
    .unwrap_or_else(|error| crate::refuse_start(crate::trace::SinkError::Write(harness.out.clone().into(), error)));
    // Transmission telemetry follows each tick that has an operating point and joint solve.
    if let Some(t) = &trans_telemetry.0 {
        writeln!(
            log.writer,
            "{{\"t\":\"tr\",\"k\":{k},\"gear\":{},\"rev\":{},\"turn\":{},\"shift\":{},\"rpm\":{:.1},\"pavail\":{:.0},\"q\":[{:.1},{:.1}]}}",
            t.gear,
            u8::from(t.reverse),
            serde_json::json!(transmission.0.turn(&trans_state.0)),
            u8::from(t.shifting),
            t.rpm,
            t.power_available,
            t.forces[0],
            t.forces[1],
        )
        .unwrap_or_else(|error| crate::refuse_start(crate::trace::SinkError::Write(harness.out.clone().into(), error)));
    }
    log.tick += 1;
    if log.tick >= harness.warmup + harness.ticks {
        log.writer.flush().unwrap_or_else(|error| {
            crate::refuse_start(crate::trace::SinkError::Flush(
                harness.out.clone().into(),
                error,
            ))
        });
        info!("harness: wrote {} ticks to {}", log.tick, harness.out);
        exit.write(AppExit::Success);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Harness telemetry must remain finite JSON and normalized input over a recorded window, and
    /// each refusal names the field and the reason the operator must fix. A mutant accepting NaN,
    /// infinity, an out-of-domain command, an unparsed number, a span past the horizon or an empty
    /// window would put invalid state into the fixed-tick run; one blaming the wrong field or
    /// reason misleads the operator.
    #[test]
    fn fields_refuse_values_outside_their_domain() {
        let refuses = |key: &str, value: &str, failure: FieldFailure| {
            assert_eq!(
                parse_spec(&format!("{key}={value}")),
                Err(HarnessError::Field {
                    key: key.into(),
                    value: value.into(),
                    failure,
                })
            );
        };
        for key in ["x", "z", "throttle", "steer", "throttle2", "steer2"] {
            for value in ["NaN", "inf", "-inf"] {
                refuses(key, value, FieldFailure::NotFinite);
            }
        }
        refuses("throttle", "1.1", FieldFailure::OutsideCommand);
        refuses("duration_s", "0.0", FieldFailure::NoTicks);
        let many = "many".parse::<f64>().unwrap_err();
        refuses("duration_s", "many", FieldFailure::NotANumber(many));
        let far = u64::MAX.to_string();
        let horizon = crate::sim_tick::TickSpan::from_secs(u64::MAX as f64).unwrap_err();
        refuses("warmup_s", &far, FieldFailure::Span(horizon));
        let shown = parse_spec("duration_s=many").unwrap_err().to_string();
        assert!(
            shown.contains("duration_s") && shown.contains("many"),
            "{shown}"
        );
    }

    #[test]
    fn unknown_key_is_rejected() {
        // FIXTURE DATA: values are arbitrary; only rejection of an unrecognised key matters.
        for (key, value) in [("throtle", "0.5"), ("model", "4")] {
            assert_eq!(
                parse_spec(&format!("{key}={value}")),
                Err(HarnessError::UnknownKey(key.into()))
            );
        }
    }

    #[test]
    fn valid_scenario_keeps_its_authored_fields() {
        let parsed = parse_spec(
            "pose=slope_left,z=-5.5,warmup_s=0.2,duration_s=0.5,throttle=0.25,steer=-0.4,\
             switch_at_s=0.3,throttle2=-1,steer2=0.75,\
             out=/tmp/capture.jsonl",
        )
        .unwrap();
        assert_eq!(
            parsed,
            Harness {
                pose: Some(std::f32::consts::FRAC_PI_2),
                x: 0.0,
                z: -5.5,
                warmup: u64::from(crate::sim_tick::TickSpan::from_secs(0.2).unwrap().raw()),
                ticks: u64::from(crate::sim_tick::TickSpan::from_secs(0.5).unwrap().raw()),
                throttle: 0.25,
                steer: -0.4,
                t2: u64::from(crate::sim_tick::TickSpan::from_secs(0.3).unwrap().raw()),
                throttle2: -1.0,
                steer2: 0.75,
                runway: false,
                out: "/tmp/capture.jsonl".into(),
            }
        );
    }
}
