//! Field-belt model: an advected pin-line chain with terrain contact read from a **deterministic
//! analytic field** instead of narrow-phase queries — the promoted model the sandbox hosts.
//!
//! The terrain oracle is a rounded-box SDF union over the course's authored blocks
//! ([`TerrainField`], filled by `spawn_environment`). Per link, penetration is evaluated at
//! **fixed link-local collocation stations** (the two pins + the midpoint, on the outer face) and
//! fed to a closed-form pressure profile. There is no witness point, no tie-breaking, and no
//! collision engine anywhere in the course's loop: depth is a pure fixed-order arithmetic function
//! of pose — pose-continuous (C0) and bit-deterministic by construction (the contact-oracle
//! research verdict; see `.agents/docs/design/track-model/contact-oracle-research.md`). The rubble
//! yard's wall and pieces are avian colliders, folded on only where they are near the rig
//! ([`crate::track::contact::rubble`]).
//!
//! The field is **rounded** ([`FIELD_ROUNDING`]): box edges in the SDF turn instead of snapping,
//! so normals and depths stay smooth as links cross bump corners — the "round the field, not the
//! mesh" hardening (Drake margin / Jolt active-edge lesson), and the cure for the washboard
//! slap-down.
//!
//! The shoe enters laterally as three **columns** — the MEASURED shoe faces + centre
//! ([`RigGeom::grip_column_offsets`](crate::track::rig_geom::RigGeom::grip_column_offsets),
//! Simpson-weighted, per-side signed because the shoe is not centred on its pins): each column
//! samples its own three stations, owns its share of the per-metre coefficients, and applies its
//! resultant at its own point — curb-under-one-edge roll torque, cross-slope contact, and
//! half-off-a-ledge support emerge from the application points.
//!
//! The sandbox's track view is the memory-enabled kinematic wrap ([`crate::track::wrap`]) — the
//! SAME module the game's `track::view` runs, and the only track view there is: the road wheels
//! read the field directly ([`articulate_wheels_field`]), then the belt path is *fitted* around the
//! articulated wheels every frame ([`conform_belts_field`]) — tangent wrap + terrain conform +
//! budgeted sag, over a self-healing filter memory.

use super::*;
use crate::track::sim::{DriveKind, PendingDrive};
use avian3d::dynamics::solver::schedule::SubstepSolverSystems;

use crate::track::contact::forces::phase_decompose;
use crate::track::oracle::DepthOracle;
use crate::track::sim::TrackGear;
use crate::track::transmission::{self, TransmissionInput, TransmissionParams};
use crate::track::wheels::{
    WheelParams, wheel_lift_rise_omega, wheel_lift_step, wheel_lift_target,
};
use crate::track::wrap;

/// The sandbox's terrain resource: the track core's [`BlockField`](crate::track::oracle::BlockField), probed at [`contact_probe`]
/// reach by every call site.
pub(super) use crate::track::terrain::TrackField as TerrainField;

/// Each side's **total** belt travel (m) along the reference loop — the readers' copy of the hull's
/// `TrackDrive` phase the drivetrain commits each step, which the pass reads
/// ([`crate::track::contact::forces::SideState::phase`]). `f64` exactly like the shared
/// core (and the game's `TrackDrive`): unbounded travel accumulates past f32 ULP within
/// minutes. Kept unwrapped: consumers wrap mod the link pitch for the sampling offset.
#[derive(Resource, Default)]
pub(super) struct BeltPhase(PerSide<f64>);

impl BeltPhase {
    pub(super) fn get(&self, side: Side) -> f64 {
        *self.0.get(side)
    }
    fn set(&mut self, side: Side, phase: f64) {
        *self.0.get_mut(side) = phase;
    }
}

/// The belt as the physics sees it: the MATERIAL loop's length and its link count. Both come
/// straight off [`RigGeom`] — `pitch × link_count` and `link_count` — because the loop is a real
/// chain of rigid links, not a length budget: there is no slack term to add and no rounding to do.
/// Slack is simply what the authored link count leaves over, reported by `RigGeom::window`.
#[derive(Resource, Default)]
pub(super) struct PinBelt {
    pub(super) length: f32,
    pub(super) count: usize,
}

impl PinBelt {
    pub(super) fn for_rig(geom: &RigGeom) -> Self {
        Self {
            length: geom.belt_len(),
            count: geom.link_count,
        }
    }
}

/// The rig's drivetrain step, open from its opening to its commit inside one physics step, and the
/// warm start it carries to the next.
#[derive(Resource, Default)]
pub(super) struct PendingDrivetrain(Option<PendingDrive>, transmission::WarmStart);

/// The rig's drivetrain, as a game tank's runs (`track::sim`): it opens after the belts' pass
/// settles ([`BeltStep`](crate::track::contact::BeltStep)), drives the belt surfaces through the
/// substeps and commits after them, with the verdict the pass's Close reads.
pub(super) fn drivetrain_plugin(app: &mut App) {
    use avian3d::prelude::*;
    app.init_resource::<PendingDrivetrain>()
        .add_systems(
            PhysicsSchedule,
            open_drivetrain
                .in_set(PhysicsStepSystems::Solver)
                .after(crate::track::contact::BeltStep)
                .before(SolverSystems::PreSubstep)
                .run_if(sim_running)
                .run_if(resource_exists::<RigGeom>),
        )
        .add_systems(
            SubstepSchedule,
            prepare_surface_speeds
                .after(avian3d::dynamics::integrator::IntegrationSystems::Velocity)
                .before(SubstepSolverSystems::WarmStart)
                .run_if(sim_running)
                .run_if(resource_exists::<RigGeom>),
        )
        .add_systems(
            SubstepSchedule,
            collect_surface_speeds
                .after(SubstepSolverSystems::Relax)
                .before(avian3d::dynamics::solver::xpbd::XpbdSolverSystems::SolveConstraints)
                .run_if(sim_running)
                .run_if(resource_exists::<RigGeom>),
        )
        .add_systems(
            PhysicsSchedule,
            commit_drivetrain
                .in_set(SolverSystems::PostSubstep)
                .run_if(sim_running)
                .run_if(resource_exists::<RigGeom>),
        );
}

/// The rig's drivetrain opens each physics step on the load its pass settled, as a game tank's
/// does (`track::sim::open_drivetrains`): the command is slewed, the Driver feels the step, and the
/// orders are prepared from the belt state the pass read.
#[expect(
    clippy::too_many_arguments,
    reason = "one drivetrain opening: the step, the hull, the command, the rig's construction and \
              its drivetrain state"
)]
fn open_drivetrain(
    (time, step): (Res<Time>, Res<crate::track::contact::Step>),
    hull: Query<
        (
            &avian3d::prelude::Position,
            &avian3d::prelude::Rotation,
            &avian3d::prelude::LinearVelocity,
            &avian3d::prelude::ComputedMass,
            &crate::track::sim::TrackDrive,
            &crate::track::contact::Traction,
        ),
        With<Hull>,
    >,
    raw: Res<RawDriveInput>,
    mut shaped: ResMut<ShapedDrive>,
    (rig, transmission): (Res<RigSpec>, Res<RigTransmission>),
    mut trans_state: ResMut<TransState>,
    mut pending: ResMut<PendingDrivetrain>,
    mut pose: ResMut<PassPose>,
) {
    let (position, rotation, velocity, mass, drive, traction) = hull
        .single()
        .expect("RigGeom is published with exactly one sandbox hull in the same command flush");
    let dt = time.delta_secs();
    let load = traction.of(*step);
    let affine = bevy::math::Affine3A::from_rotation_translation(rotation.0, position.0);
    pose.0 = affine;
    // The shared command seam: slew the raw intent, then mix per side.
    shaped.0 = crate::track::drive::shape_drive(shaped.0, raw.0, dt);
    let sensed = crate::track::sim::feel_tick(
        &mut trans_state.1,
        load,
        velocity.0,
        affine.transform_vector3(Vec3::NEG_Z),
        mass.value(),
        dt,
    );
    let speeds = drive.sides.map(|side| side.speed);
    // Orders stay constant while the physics substeps advance the mechanical state.
    let mut tick = transmission::DriveTick::new(
        &transmission::DriveConstruction::new(rig.grip, rig.belt_inertia),
        &transmission.0,
        transmission::DriveState {
            transmission: trans_state.0,
            speeds,
            phases: drive.sides.map(|side| side.phase),
        },
        &TransmissionInput {
            supply: transmission::DriveSupply::WHOLE,
            intent: crate::track::drive::DriveIntent::Axes(raw.0),
            throttle: shaped.0.throttle,
            steer: shaped.0.steer,
            side_commands: shaped.0.side_commands(),
            speeds,
            reactions: load.reaction_at(speeds),
            reaction_slopes: load.slope,
            sensed,
        },
    );
    tick.warm = std::mem::take(&mut pending.1);
    assert!(
        pending.0.is_none(),
        "every drivetrain step commits in the physics step that opened it"
    );
    pending.0 = Some(PendingDrive {
        tick,
        kind: DriveKind::Awake,
    });
}

fn prepare_surface_speeds(
    mut bodies: ResMut<avian3d::dynamics::solver::solver_body::SolverBodies>,
    rig: Res<RigSpec>,
    transmission: Res<RigTransmission>,
    mut pending: ResMut<PendingDrivetrain>,
    hull: Query<&avian3d::dynamics::solver::solver_body::SolverBodyIndex, With<Hull>>,
    time: Res<Time<avian3d::prelude::Substeps>>,
) {
    let index = hull
        .single()
        .expect("the built sandbox has exactly one hull, built never to sleep");
    let fp = transmission::DriveConstruction::new(rig.grip, rig.belt_inertia);
    pending
        .0
        .as_mut()
        .expect("the rig's drivetrain opened in this physics step")
        .tick
        .prepare_contact(&fp, &transmission.0, time.delta_secs(), false)
        .install(
            bodies
                .get_mut(*index)
                .expect("an active sandbox hull has solver state"),
        );
}

fn collect_surface_speeds(
    bodies: Res<avian3d::dynamics::solver::solver_body::SolverBodies>,
    hull: Query<&avian3d::dynamics::solver::solver_body::SolverBodyIndex, With<Hull>>,
    mut pending: ResMut<PendingDrivetrain>,
    transmission: Res<RigTransmission>,
    time: Res<Time<avian3d::prelude::Substeps>>,
) {
    let index = hull
        .single()
        .expect("the built sandbox has exactly one hull, built never to sleep");
    pending
        .0
        .as_mut()
        .expect("surface preparation creates this interval's mechanical state")
        .tick
        .finish_contact(
            &transmission.0,
            crate::track::surface_motion::surface(
                bodies
                    .get(*index)
                    .expect("an active sandbox hull has solver state"),
            ),
            time.delta_secs(),
        );
}

/// Publish the step's mechanical state, and give the pass's Close the drivetrain's verdict as a
/// game tank's commit does (`track::sim::commit_drivetrains`).
fn commit_drivetrain(
    (step, raw): (Res<crate::track::contact::Step>, Res<RawDriveInput>),
    mut pending: ResMut<PendingDrivetrain>,
    mut state: ResMut<TransState>,
    mut telemetry: ResMut<TransTelemetry>,
    (mut belt, mut phase): (ResMut<BeltSpeed>, ResMut<BeltPhase>),
    mut dynamics: ResMut<SideDynamics>,
    mut hull: Query<
        (
            &mut crate::track::sim::TrackDrive,
            &mut crate::track::contact::BeltHold,
        ),
        With<Hull>,
    >,
) {
    let tick = pending
        .0
        .take()
        .expect("the rig's drivetrain opens in every physics step it commits in")
        .tick;
    let report = tick.report(crate::sim_tick::SIM_STEP.substeps.get());
    pending.1 = tick.warm;
    state.0 = tick.state.transmission;
    state.1.drove(&report);
    let (mut motion, mut hold) = hull
        .single_mut()
        .expect("the built sandbox has exactly one hull");
    hold.write(
        *step,
        !crate::track::sim::demand(raw.0, &motion)
            && report.held == [true; 2]
            && !report.brakes_slide,
    );
    telemetry.0 = Some(report);
    for side in Side::ALL {
        let i = side.index();
        belt.set(side, tick.state.speeds[i]);
        phase.set(side, tick.state.phases[i]);
        *dynamics.engine.get_mut(side) = report.forces[i];
        motion.sides[i] = crate::track::sim::TrackDriveSide {
            speed: tick.state.speeds[i],
            phase: tick.state.phases[i],
        };
    }
}

/// The rig's declared transmission, built in [`build_rig`](super::build_rig) through the
/// same validated seam (`TrackSpec::transmission_params`) as the game.
#[derive(Resource)]
pub(super) struct RigTransmission(pub(super) TransmissionParams);

/// The road wheels, placed directly from the terrain FIELD — wheels first, then the belt
/// wraps them (`ground → wheels → belt`, acyclic; a belt-first order is circular). Probe + easing
/// live in [`track::wheels`](crate::track::wheels): implicit critically-damped rise, ballistic
/// fall, deepest of the physics' lateral columns along the lower arc.
pub(super) fn articulate_wheels_field(
    hull: Query<&GlobalTransform, With<Hull>>,
    field: Res<TerrainField>,
    time: Res<Time>,
    geom: Res<RigGeom>,
    suspension: Res<RigSuspension>,
    mut wheels: Query<(
        &RigWheel,
        &super::RoadTread,
        &mut Suspension,
        &mut Transform,
    )>,
) {
    let affine = hull
        .single()
        .expect("RigGeom is published with exactly one sandbox hull in the same command flush")
        .affine();
    let oracle = field
        .field
        .as_ref()
        .expect("the sandbox publishes its field before its rig");
    let down = affine
        .transform_vector3(Vec3::NEG_Y)
        .try_normalize()
        .expect(
            "the sandbox hull pose has a finite nonsingular transform, so its down axis is nonzero",
        );
    for (wheel, tread, mut susp, mut transform) in &mut wheels {
        let params = WheelParams {
            reach: tread.0.radius + geom.thickness,
            ease_omega: wheel_lift_rise_omega(),
            max_lift: suspension.0.bump_stop,
            max_droop: geom.side_droop_travel(wheel.side, &suspension.0).effective,
            lateral_spans: &tread.0.spans,
            probe_reach: contact_probe(),
        };
        let params = &params;
        let target = wheel_lift_target(oracle, &affine, down, susp.pivot_local, params);
        let (mut dy, mut dvel) = (susp.dy, susp.dvel);
        wheel_lift_step(&mut dy, &mut dvel, target, time.delta_secs(), params);
        susp.dy = dy;
        susp.dvel = dvel;
        transform.translation.y = susp.pivot_local.y + susp.dy;
    }
}

/// Per-side live filter memory for the kinematic wrap — the shared [`wrap::WrapState`], indexed
/// `[left, right]`. Mutated ONLY by [`conform_belts_field`]. It is pure FILTER state: it holds no
/// sim truth, cannot tear, and self-heals from the current frame's raw targets on any reset.
#[derive(Resource, Default)]
pub(super) struct WrapMemory {
    states: [wrap::WrapState; 2],
}

impl WrapMemory {
    /// Drop the per-side filter memory — the sandbox's discontinuity paths (`R` reseat, live count
    /// rebuild) call this so the wrap re-inits from the fresh pose instead of settling in from
    /// stale memory, exactly as the game's view resets on a presented-pose snap.
    pub(super) fn reset(&mut self) {
        for state in &mut self.states {
            state.reset();
        }
    }
}

/// Per-frame cost of the track view (µs/frame, cumulative average), written by
/// [`conform_belts_field`] and surfaced in the panel's Telemetry section — the same number the
/// every-512-frames log line prints. Sandbox cost is for ONE tank; the game pays it per rendered
/// tank.
///
/// The field is read only by the `dev_ui` panel, so it reads as dead on the default-feature lane.
#[derive(Resource, Default)]

pub(super) struct ViewPerf {
    /// Kinematic wrap ([`conform_belts_field`]).
    pub(super) wrap_us: f32,
}

/// The track view — the **memory-enabled kinematic wrap**, the one and only track view, run here
/// through the SAME [`wrap`](crate::track::wrap) module the game's `track::view` runs. The path is
/// refitted from scratch every frame as a function of the articulated wheels, the terrain field and
/// the belt phase:
///
/// 1. **taut wrap** — the lower convex envelope of the pin-line circles (tangent segments + wheel
///    arcs, front→rear; a wheel above the taut line between its neighbours simply drops out);
/// 2. **terrain conform** — every ground-facing station displaced along its outward normal by the
///    directional field depth, max over the SAME 3 lateral columns the physics samples (the
///    visual≡physics invariant, kept);
/// 3. **top run** — the leftover belt length as a sag parabola between the drive wheels' upper
///    tangents, clipped from above onto the wheel circles (a slack return run rides its road
///    wheels); the conform feeds the length budget FORWARD, so belly lift shortens the sag
///    the same frame (no smoothed `belly_extra` feedback);
/// 4. **links** — the closed path resampled at link pitch with the belt phase.
///
/// Wrong-side wheel capture, compression zigzag, teleport transients, and solver stability are
/// unrepresentable in the wrap CORE: the envelope+conform+sag geometry has no state to capture,
/// buckle, stale, or diverge. Over it sit the two feel tiers (a hull-frame conform ease under
/// gravity and a slack spring damped by its authored taste, always on), whose CLIENT-LOCAL filter memory means the drawn belt
/// carries this client's own history rather than being a pure function of replicated state
/// (ADR-0014) — cosmetic view juice, while the pins/wheels/gear still derive from replicated state
/// alone.
///
/// This system is a thin ADAPTER over [`wrap::step`](crate::track::wrap::step): it gathers the
/// articulated circles off the sandbox rig and writes the drawn joints into the sandbox draw
/// resources. It additionally asks the wrap for the taut REFERENCE loop, which the game never does
/// — that is the sandbox's `-` diagnostic layer, not a view option.
#[expect(
    clippy::too_many_arguments,
    reason = "the sandbox's track view: hull, wheels, field, belt state, wrap memory, perf and the rig"
)]
pub(super) fn conform_belts_field(
    hull: Query<&GlobalTransform, With<Hull>>,
    wheels: Query<(&RigWheel, &Suspension, &super::RoadTread)>,
    field: Res<TerrainField>,
    pin_belt: Res<PinBelt>,
    phase: Res<BeltPhase>,
    time: Res<Time>,
    mut memory: ResMut<WrapMemory>,
    mut belts: ResMut<ConformedBelts>,
    mut reference: ResMut<TautReference>,
    mut view_perf: ResMut<ViewPerf>,
    geom: Res<RigGeom>,
    // Perf probe: (busy seconds, frames) — the standing per-tank view budget measurement.
    mut perf: Local<(f64, u64)>,
) {
    let t_perf = std::time::Instant::now();
    let affine = hull
        .single()
        .expect("RigGeom is published with exactly one sandbox hull in the same command flush")
        .affine();
    // Articulated pin-line circles per side, front→rear: the hull-fixed sprocket + idler from the
    // rig's `rest` list, the road wheels at their pin radius lifted by the cosmetic suspension travel.
    let circles: [Vec<(Vec2, f32)>; 2] = Side::ALL.map(|side| {
        let rest = geom.rest.get(side);
        let mut roads: Vec<(Vec2, f32)> = wheels
            .iter()
            .filter(|(w, _, _)| w.side == side)
            .map(|(_, s, tread)| {
                (
                    Vec2::new(s.pivot_local.z, s.pivot_local.y + s.dy),
                    tread.0.radius + geom.model.pin_to_inner,
                )
            })
            .collect();
        roads.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
        let mut c = vec![rest[0]];
        c.extend(roads);
        c.push(*rest.last().expect("a side has a sprocket and an idler"));
        c
    });
    let input = wrap::WrapInput {
        dt: time.delta_secs(),
        affine,
        belt_len: pin_belt.length,
        count: pin_belt.count,
        pitch: geom.pitch,
        face_offset: geom.model.pin_to_outer,
        probe_reach: contact_probe(),
        // The sandbox draws the `-` reference layer, so it asks the wrap to build it.
        reference: true,
        sides: Side::ALL.map(|side| wrap::WrapSideInput {
            circles: &circles[side.index()],
            plane_x: geom.side_plane_x(side),
            lateral_stations: geom.grip_stations(side),
            phase: phase.get(side),
        }),
    };
    let oracle = field
        .field
        .as_ref()
        .expect("the sandbox publishes its field before its rig");
    let out = wrap::step(&input, oracle, &mut memory.states);

    for side in Side::ALL {
        let track_x = geom.side_plane_x(side);
        let si = side.index();
        let to_world = |p: &Vec2| affine.transform_point3(Vec3::new(track_x, p.y, p.x));
        let ref_world: Vec<Vec3> = out[si].reference.iter().map(&to_world).collect();
        match side {
            Side::Left => reference.left = ref_world,
            Side::Right => reference.right = ref_world,
        }
        if out[si].joints.len() < 3 {
            continue;
        }
        *belts.get_mut(side) = out[si]
            .joints
            .iter()
            .map(|p| BeltSample {
                local: *p,
                world: to_world(p),
            })
            .collect();
    }
    perf.0 += t_perf.elapsed().as_secs_f64();
    perf.1 += 1;
    // Surface the cumulative average to the panel (the same number the 512-frame log prints).
    view_perf.wrap_us = (perf.0 / perf.1 as f64 * 1e6) as f32;
    if perf.1.is_multiple_of(512) {
        info!(
            "kinematic-wrap perf: {:.0} µs/frame avg ({} frames)",
            perf.0 / perf.1 as f64 * 1e6,
            perf.1
        );
    }
}

/// The `9` viz layer: the collocation stations at the **physics** ring — the CONTACT ENVELOPE
/// itself, pins + mids pushed to the measured outer face PLUS the local free travel (the same
/// per-position [`TravelField`] the live law probes from: full droop over the road-wheel span,
/// tapering to zero at the unsprung sprocket/idler). Grey when clear, orange when penetrating
/// the terrain field, at the law's actual field-probe points. The rubble contact dots show the
/// separate footprint contacts, including those between every probe line.
pub(super) fn draw_sample_points(
    mut gizmos: Gizmos,
    viz: Res<VizLayers>,
    hull: Query<&GlobalTransform, With<Hull>>,
    phase: Res<BeltPhase>,
    field: Res<TerrainField>,
    geom: Res<RigGeom>,
    gear: Res<TrackGear>,
) {
    if !viz.casts {
        return;
    }
    let affine = hull
        .single()
        .expect("RigGeom is published with exactly one sandbox hull in the same command flush")
        .affine();
    let oracle = field
        .field
        .as_ref()
        .expect("the sandbox publishes its field before its rig");
    // Hull lateral axis: column offsets are hull-x measurements (per-side signed shoe faces).
    let lat_axis = affine.transform_vector3(Vec3::X);
    let reach = gear.params().probe_reach;
    for side in Side::ALL {
        let input = gear.side_input(side);
        let pitch = polyline_len(input.loop_pts) / input.count as f32;
        // Resample offset from the canonical decomposition (wrap count unused here).
        let (_, offset) = phase_decompose(phase.get(side), pitch);
        let stations = resample_loop(input.loop_pts, pitch, offset, input.count);
        let n = stations.len();
        for i in 0..n {
            let a = stations[i];
            let b = stations[(i + 1) % n];
            let seg = b - a;
            let len = seg.length();
            if len < 1e-4 {
                continue; // Route joins can repeat a point; there is no segment to sample there.
            }
            let tan2 = seg / len;
            let out2 = Vec2::new(tan2.y, -tan2.x);
            let wa = affine.transform_point3(Vec3::new(input.plane_x, a.y, a.x));
            let wb = affine.transform_point3(Vec3::new(input.plane_x, b.y, b.x));
            let out = affine
                .transform_vector3(Vec3::new(0.0, out2.y, out2.x))
                .try_normalize().expect("a nonzero segment normal remains nonzero under the hull's nonsingular transform");
            // The live law's datum, exactly: measured pin→outer face plus the local travel,
            // gated to ground-facing segments like the law (the return run has no band).
            let grounded = out2.y < 0.0;
            let travel = |z: f32| -> f32 { if grounded { input.travel.at(z) } else { 0.0 } };
            let face_a = out * (geom.model.pin_to_outer + travel(a.x));
            let face_m = out * (geom.model.pin_to_outer + travel((a.x + b.x) / 2.0));
            let face_b = out * (geom.model.pin_to_outer + travel(b.x));
            for &(offset, _) in input.columns.samples() {
                let shift = lat_axis * offset;
                let (ca, cb) = (wa + shift, wb + shift);
                for s in [ca + face_a, (ca + cb) / 2.0 + face_m, cb + face_b] {
                    // Orange into the terrain field, grey when clear. Body contacts come from
                    // the footprint pass and have their own contact dots.
                    let depth = oracle.depth_along(s, out, reach);
                    let color = if depth > 0.0 {
                        Color::srgb_from_array(scene().traction_force_srgb.0)
                    } else {
                        Color::srgb_from_array(scene().cast_srgb.0)
                    };
                    gizmos.sphere(Isometry3d::from_translation(s), 0.015, color);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::rig_geom::{RigGeom, tiger_rig};
    use super::*;
    use crate::track::gear_phase::{fold, tooth_tip_angle};

    /// The flat-ground conformed loop of a side: rest circles (road wheels un-articulated), taut
    /// envelope + sag budgeted to the material length — the same construction family
    /// [`conform_belts_field`] runs, so its polyline carries the same discretisation strain the fix
    /// corrects. Closed (first == last), ready for [`resample`].
    fn flat_loop(geom: &RigGeom, side: Side) -> Vec<Vec2> {
        crate::track::route::build_route(geom.rest.get(side), geom.belt_len()).pts
    }

    /// THE FIX: the wrap view spaces its pins at the MATERIAL pitch and keeps them seated in the
    /// sprocket's gullets over a whole session of driving. Reuses the sprocket machinery
    /// ([`tooth_tip_angle`] + the "a tip bisects the pin pair" rule of
    /// `wheel_view::a_pin_lands_in_a_gullet_at_every_phase`) against the pins THIS module actually
    /// draws — the `station_params` reparametrisation feeding the real `resample`.
    #[test]
    fn the_wrap_view_keeps_its_pins_seated_over_three_hundred_metres() {
        let geom = tiger_rig();
        let tooth = std::f32::consts::TAU / geom.teeth as f32;
        for side in [Side::Left, Side::Right] {
            let loop_pts = flat_loop(&geom, side);
            let poly = polyline_len(&loop_pts);
            let strain = poly / geom.belt_len();
            let origin = geom.belt_origin_angle(side);
            let steps = 20_000;
            // Metres of travel — a session, well past the ~160 m the bug drifts a whole tooth in.
            let total = 350.0_f64;
            for k in 0..=steps {
                let travel = total * k as f64 / steps as f64;
                let (spacing, offset) =
                    wrap::station_params(travel, geom.pitch, poly, geom.link_count);

                // Pin spacing IS the material pitch (to float precision) and the loop closes: the
                // `link_count` stations at `spacing` exactly tile the polyline, so there is no
                // stretched seam at pin 0.
                assert!(
                    (spacing / strain - geom.pitch).abs() < geom.pitch * 1e-5,
                    "{side:?}: drawn pin spacing {} m is not the material pitch",
                    spacing / strain,
                );
                assert!(
                    (spacing * geom.link_count as f32 - poly).abs() < poly * 1e-5,
                    "{side:?}: stations do not close the loop — a seam gap at pin 0",
                );

                // Registration: `resample` lands station 0 at arc `offset`, so its material-link
                // phase is `offset / spacing`. The drawn pin nearest the sprocket-tangent origin
                // therefore sits at `origin + phase·tooth`; the tooth tip is at `tooth_tip_angle`.
                // A tip bisects the pin pair straddling the origin, so the offset is exactly half a
                // tooth — the pin seats in a gullet — at EVERY travel, with no drift.
                let drawn_link_phase = offset / spacing;
                let pin = origin + drawn_link_phase * tooth;
                let tip = tooth_tip_angle(travel, geom.pitch, geom.teeth, origin);
                let seat = fold(tip - pin, tooth).abs();
                assert!(
                    (seat - tooth / 2.0).abs() < 3e-4,
                    "{side:?} at {travel:.1} m ({:.0} links): the drawn pin sits {:.4}° off a tip, \
                     must be {:.4}° (half a tooth) to seat in a gullet",
                    travel / f64::from(geom.pitch),
                    seat.to_degrees(),
                    tooth.to_degrees() / 2.0,
                );
            }
        }
    }
}
