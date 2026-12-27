//! Isolated continuous-track locomotion sandbox (ADR-0025; origins in ADR-0005).
//!
//! The deterministic course and scripted harness isolate track work from netcode. The vehicle is a
//! tank kind as the game builds it, the folder the `tank` line of `assets/dev/track_sandbox.ron`
//! names: a different lab vehicle would invalidate a game verdict. The field-belt contact model is
//! shared with `track::contact::forces`.
//!
//! [`build_rig`] spawns the whole rig at `Startup`. Its [`Hull`] carries the [`Kind`], and a system
//! that needs a fact of the tank reads it there, so a retune ([`retune`]) reaches all of them at
//! once.
//!
//! # Control surface
//!
//! The `dev_ui`-only egui [`panel`] owns non-driving controls (Tune / Layers / Telemetry / Scene);
//! run with `cargo track`; egui stays out of the shipping client. Arrow keys drive;
//! `WASD`+mouse+Shift/Ctrl free-fly; `R` cycles reset spots; `Esc` pauses/releases the cursor; `L`
//! logs; `;`/`'` and `n`/`m` tune link/tooth counts. [`PanelWantsInput`] gates driving/camera input
//! while a widget has focus.
//!
//! Panel and keyboard share each commit path: [`Retune`], which [`retune`] answers, and
//! [`ResetRequested`], which [`reset_rig`] does.

use avian3d::prelude::{
    AngularInertia, AngularVelocity, Collider, CollisionLayers, LayerMask, LinearVelocity, Mass,
    NoAutoAngularInertia, NoAutoCenterOfMass, NoAutoMass, Physics, PhysicsDebugPlugin,
    PhysicsGizmos, PhysicsTime, RigidBody, SleepingDisabled,
};
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::time::Real;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

use crate::Layer;
use crate::battle_mode::Lineup;
use crate::kind::{Kind, Kinds, Looks};
use crate::spec::{SuspensionSpec, TankSpec};
use crate::track::circles::{Lift, WrapRole};
use crate::track::contact::bump_stop::{BumpStop, SidePlate, spawn_track_colliders};
use crate::track::contact::run_face::RunFace;
use crate::track::sim::{TrackContacts, TrackGrip, TrackGripElements};

/// The headless measurement beds over the harness (`-- --ignored`).
#[cfg(test)]
mod bed;
mod harness;
// Instances the asset's shoe mesh at resampled belt stations; other track overlays are lines.
mod link_view;
// Shared field-belt force/view adapters.
mod belt;
// Hull solid/x-ray/hidden and `*_Collider` / `*_Ballistic` off/on-top/solid/x-ray layers.
// The overlay camera composites on-top volumes; `mesh_layers` owns the panel's state enums.
mod mesh_layers;
// The rubble yard: loose brick pieces and a standing wall section cut from the shipped house, for
// the belts to climb and push. `pub(crate)`: the track scorecard builds its heap with the yard's
// own builder.
pub(crate) mod rubble;
// Binds glb wheel/arm/sprocket/idler nodes by name and renders suspension travel + belt phase;
// otherwise `articulate_wheels_field` would update state without moving the rendered wheels.
mod wheel_view;
// Shared suspension laws and the running gear's geometry. Re-exports preserve submodules'
// `super::derive` / `super::rig_geom` paths.
pub(crate) use crate::track::derive;
pub(crate) use crate::track::rig_geom;
// Rest/droop/compression cast routes, grip columns and sprocket ring follow the live hull pose.
// Text readouts belong to `panel`.
pub(crate) mod suspension_viz;

mod data;
mod panel;
use data::scene;

use belt::{
    TerrainField, ViewPerf, WrapMemory, articulate_wheels_field, conform_belts_field,
    draw_sample_points,
};
use derive::SuspensionParams;
use mesh_layers::{MeshState, VolumeState};
use rig_geom::{Pose, Ride};
// Re-export the shared geometry core for model submodules using `super::*`.
pub(crate) use crate::track::oracle::{BlockField, TerrainBlock};
pub(crate) use crate::track::route::{polyline_len, resample_loop};
pub(crate) use crate::track::side::{PerSide, Side};

// Rig lengths, radii, centres and counts come from the kind's `RigGeom`, derived from glb markers
// and tank data; contact-model policies are not geometry measurements.

/// Why a query for the rig's hull finds one.
const ONE_HULL: &str = "the sandbox spawns its one hull at Startup, before any system reads it";

/// The rig's combat weight (N): the support-fraction readouts' scale.
fn weight_n(kind: &Kind) -> f32 {
    kind.sheet().mass * derive::G
}

/// The pad's top-face centre and tilt; harness slope poses share this construction.
pub(super) fn slope_pad_pose() -> (Vec3, Quat) {
    let data = scene();
    let rot = Quat::from_rotation_x(data.slope_pad_deg.0.to_radians());
    (
        Vec3::from_array(data.slope_pad_center_m.0)
            + rot * Vec3::Y * (data.slope_pad_thickness_m.0 / 2.0),
        rot,
    )
}

// Station spacing is `geom.pitch`; material length is `geom.belt_len()` = pitch × link_count.
// Per-metre coefficients keep total force independent of sampling resolution. Slack is the
// authored loop minus taut perimeter (`RigGeom::link_window`), not an extra budget.

// Vehicle data supplies the drivetrain envelope; `track::contact::forces` derives wheelspin, skid,
// engine braking, hill hold and top speed from belt/ground slip. Friction is the material pair.

// The belt alone supplies ground support/traction across gaps; wheels carry no force.
// Authored collision proxies handle walls and failed bridges (see `report_collision_proxies`).
// Visuals flow ground → wheels → belt (`articulate_wheels_field`): belt-first would be circular.
// Instant rise avoids terrain entering a lagging wheel; for feel the shared wheel law uses
// critically damped rise instead (`crate::track::wheels::wheel_lift_step`). Fall is ballistic.
// Cosmetic travel spans the physical envelope (`Ride::travel`), not an arbitrary clamp.

/// A single wheel of the code-generated rig: its side and which wheel of that side it is. Spawned
/// as a child of the hull, so its `GlobalTransform` follows the hull (and, for road wheels, its own
/// cosmetic travel).
#[derive(Component)]
struct RigWheel {
    side: Side,
    role: WrapRole,
}

/// The physical tread belongs to the declared station from its construction flush onward.
#[derive(Component)]
struct RoadTread(crate::spec::WheelTread);

/// The spec node whose baked station this carrier represents; names address, never classify.
#[derive(Component)]
struct StationAddress(String);

/// Visual-only road-wheel placement: its station on its side, its hull-local axle at rest, where it
/// stands on its arm and its ballistic fall speed `dvel`. Rise/fall and travel bounds follow the
/// wheel doctrine above [`RigWheel`].
#[derive(Component)]
struct Suspension {
    station: usize,
    axle_rest: Vec3,
    lift: Lift,
    dvel: f32,
}

/// One station of the conformed belt: its hull-local side-plane position on the rigid reference loop
/// (z, y — *pre*-conform, used to tell the belly from the top run and to align with wheels) and its
/// conformed world position (raised onto terrain).
struct BeltSample {
    local: Vec2,
    world: Vec3,
}

/// Loop-ordered belt around articulated wheels, conformed to terrain once per frame by
/// `conform_belts_field`. The drawn spline uses this exact path.
#[derive(Resource, Default)]
struct ConformedBelts(PerSide<Vec<BeltSample>>);

impl ConformedBelts {
    fn get(&self, side: Side) -> &[BeltSample] {
        self.0.get(side)
    }

    fn get_mut(&mut self, side: Side) -> &mut Vec<BeltSample> {
        self.0.get_mut(side)
    }
}

/// Marker for the rig's hull body, which carries the rig's [`Kind`], and the frame every piece of
/// hull-local geometry ([`rig_geom::RigGeom`]) is expressed in.
#[derive(Component)]
struct Hull;

/// The free-fly inspection camera (own copy, like `armor_sandbox`'s).
#[derive(Component)]
struct FreeFlyCam;

/// The sandbox's lineup: the tank its scene names, alone. Mounted after [`crate::kind::plugin`].
fn lineup(app: &mut App) {
    let lineup = Lineup::named(
        "assets/dev/track_sandbox.ron: tank",
        [scene().tank.as_str()],
        app.world().resource::<Kinds>(),
    );
    app.insert_resource(lineup);
}

pub fn plugin(app: &mut App) {
    crate::track::wheels::wheel_lift_rise_omega();
    crate::track::wrap::wrap_feel_zeta();
    app.add_plugins((
        // The kinds, the rig's among them, and what it is drawn with. The scene's data is refused
        // here, before anything is spawned from it.
        (crate::kind::plugin, lineup, crate::kind::look::plugin),
        // The live view the shoe's chain is selected through.
        crate::view::plugin,
        crate::geometry_lod::plugin,
    ));
    // Inspect the authored surface at every distance: belt wrap, suspension envelope and tooth
    // mesh are checked by eye against millimetre overlays (`suspension_viz::draw_sprocket`).
    // Reducing the measured mesh through the certificate being checked would invalidate that
    // inspection.
    app.insert_resource(crate::geometry_lod::SourceDetailOnly);
    // Windowed `DefaultPlugins` needs `crate::quit` to avoid Bevy's exit deadlock.
    app.add_plugins(crate::quit::plugin)
        .add_plugins(suspension_viz::plugin)
        // The shoes, the running gear and the mesh layers each bind the glb as it lands.
        .add_plugins(link_view::plugin)
        .add_plugins(wheel_view::plugin)
        .add_plugins(mesh_layers::plugin)
        .add_plugins(crate::offline_physics())
        // The belts' pass inside the physics step, as the game runs it, on matter that returns
        // whatever presses it; and the rig's drivetrain around it.
        .add_plugins(crate::track::contact::plugin::<()>)
        .add_plugins(belt::drivetrain_plugin)
        .add_plugins(crate::contact_transfer::sim_plugin)
        // Registers the `PhysicsGizmos` group for the collider-wireframe layer; starts disabled in
        // `configure_collider_gizmos`.
        .add_plugins(PhysicsDebugPlugin)
        .init_resource::<SideDynamics>()
        .init_resource::<PassPose>()
        .init_resource::<TransTelemetry>()
        .init_resource::<Paused>()
        .init_resource::<ResetSpot>()
        .init_resource::<RawDriveInput>()
        .init_resource::<ShapedDrive>()
        .init_resource::<ConformedBelts>()
        .init_resource::<VizLayers>()
        .init_resource::<TautReference>()
        .init_resource::<TerrainField>()
        // `conform_belts_field` mutates this memory; reseats clear it. Feel laws are
        // unconditional; the slack spring's damping is its authored taste.
        .init_resource::<WrapMemory>()
        .init_resource::<ViewPerf>()
        .init_resource::<ResetRequested>()
        .init_resource::<PanelWantsInput>()
        .init_resource::<Retune>()
        .add_systems(
            Startup,
            (
                build_rig,
                spawn_camera,
                // A harness run must not steal the user's cursor while it captures.
                grab_cursor.run_if(not(resource_exists::<harness::Harness>)),
                spawn_environment,
                rubble::spawn_rubble_yard,
                configure_collider_gizmos,
            ),
        )
        .add_systems(
            Update,
            (
                // A retune lands before anything is drawn from the kind it replaces. Then the wheel
                // doctrine above `RigWheel` owns the data order. Esc pauses Avian, not Update:
                // stateful visuals must stop too, or wheels/wrap deform while paused.
                // Immediate-mode gizmos still redraw the frozen state.
                (
                    tune_counts,
                    retune,
                    articulate_wheels_field.run_if(sim_running),
                    conform_belts_field.run_if(sim_running),
                    draw_rig_gizmos,
                )
                    .chain(),
                reset_rig,
                log_state,
                draw_contacts,
                draw_sample_points,
                rubble::draw_rubble,
            ),
        )
        .add_systems(
            Update,
            (
                // Panel drags/clicks must not leak into camera/drive input. Cursor lock also
                // gates flying, since freeing the cursor to reach the panel stops mouse-look.
                fly_camera
                    .run_if(cursor_locked)
                    .run_if(not(panel_capturing)),
                read_drive_input.run_if(not(panel_capturing)),
                toggle_pause,
                // `apply_mesh_visibility` owns the every-frame visibility invariant.
                apply_mesh_visibility,
                sync_collider_gizmos.run_if(resource_changed::<VizLayers>),
                draw_taut_reference,
            ),
        );

    app.add_plugins(panel::plugin);

    // `SANDBOX_HARNESS`: scenario in, JSONL out, exit. Bit-repeatability requires one fixed
    // tick per rendered frame, no wall-clock sim input, and scripted throttle inside FixedUpdate
    // before forces so phase boundaries land on exact ticks. Otherwise pacing causes
    // MEASURED ~mm-level hull drift between identical runs and A/B gates become statistical.
    if let Some(spec) = crate::env_text("SANDBOX_HARNESS").unwrap_or_else(crate::refuse_start) {
        mount_harness(
            app,
            harness::parse_spec(&spec).unwrap_or_else(crate::refuse_start),
        );
    }
}

/// Mount the scripted harness for `scenario` (module doc of `harness`).
fn mount_harness(app: &mut App, scenario: harness::Harness) {
    let log = harness::open_log(&scenario).unwrap_or_else(crate::refuse_start);
    app.insert_resource(log)
        .insert_resource(scenario)
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            crate::sim_tick::SIM_STEP.timestep, // one fixed step
        ))
        // The rig is posed before the first fixed tick, the scenario's tick 0.
        .add_systems(Startup, harness::harness_setup.after(build_rig))
        .add_systems(FixedUpdate, harness::harness_drive)
        .add_systems(
            FixedPostUpdate,
            harness::harness_record.after(avian3d::prelude::PhysicsSystems::Writeback),
        );
}

/// The hull's pose at its last contact pass: the frame the hull's [`TrackContacts`] were read
/// at, which the rig's drivetrain records as it opens. A reader after the physics step places them
/// on the hull with it (hull-local, so a dot rides the interpolated rig), not on the pose the step
/// moved the hull to.
#[derive(Resource, Default)]
struct PassPose(bevy::math::Affine3A);

impl PassPose {
    fn local(&self, point: Vec3) -> Vec3 {
        self.0.inverse().transform_point3(point)
    }
}

/// Every contact of the hull's last pass, both sides.
fn all_contacts(
    contacts: &TrackContacts,
) -> impl Iterator<Item = &crate::track::contact::forces::BeltContact> {
    contacts.0.iter().flatten()
}

/// The hull's belt state at rest, at the force field's resolution (`TrackGripElements::for_links`).
fn rest_grip_elements() -> TrackGripElements {
    let resolution = crate::track::contact::forces::CONTACT_RESOLUTION;
    TrackGripElements::for_links(resolution.stations, resolution.lateral_points)
}

/// Per-side engine force applied, from the drivetrain's report. Harness rows only.
#[derive(Resource, Default)]
struct SideDynamics {
    engine: PerSide<f32>,
}

/// The joint transmission's state (gear, shift countdown, steering, direction) and the
/// Driver's ledger — the sandbox analogue of the game's `TankTransmission` and `DriverSense`
/// components. Reset with the rig.
#[derive(Resource)]
struct TransState(
    crate::track::transmission::TransmissionState,
    crate::track::driver::DriverSense,
);

impl TransState {
    fn fresh(params: &crate::track::transmission::TransmissionParams) -> Self {
        Self(
            crate::track::transmission::TransmissionState::from_spec(params),
            crate::track::driver::DriverSense::for_cut(params.shift_ticks),
        )
    }
}

/// Last tick's transmission report (gear/rpm/power scale) — harness `tr` rows + the
/// legend. `None` before the first tick.
#[derive(Resource, Default)]
struct TransTelemetry(Option<crate::track::transmission::TransmissionReport>);

/// Whether the sim is frozen (`Esc`). The belt model gates on this so it doesn't accumulate force
/// against a paused physics world.
#[derive(Resource, Default)]
struct Paused(bool);

fn sim_running(paused: Res<Paused>) -> bool {
    !paused.0
}

/// Independent panel Layers switches. Boot shows an x-ray hull, running gear and shoes;
/// other diagnostics start hidden to avoid clutter.
/// `Copy + PartialEq` lets the panel write only real changes, keeping the change-gated
/// `sync_collider_gizmos` from firing every frame.
#[derive(Resource, Clone, Copy, PartialEq)]
struct VizLayers {
    /// Hull `*_Visual` solid/x-ray/hidden loop, driven by [`mesh_layers`]. X-ray exposes the
    /// suspension through a translucent shell. Late-writer handling follows
    /// [`apply_mesh_visibility`]'s every-frame invariant.
    hull: MeshState,
    /// The asset's authored `*_Collider` proxy meshes — the two convex-hull backstops (`Hull_Collider`,
    /// `Turret_Collider`) rendered as translucent AMBER volumes (off → on-top → solid → x-ray). These
    /// are the same glb meshes the raw `WorldAssetRoot` spawn instantiates. DISTINCT from
    /// [`Self::colliders`], which draws the AVIAN physics collider WIREFRAMES via `PhysicsGizmos`.
    collider_volumes: VolumeState,
    /// The asset's authored `*_Ballistic` armour/component meshes, rendered as translucent STEEL-BLUE
    /// volumes (off → on-top → solid → x-ray). Render-only in this tool — the sandbox builds no
    /// ballistic colliders.
    ballistic_volumes: VolumeState,
    /// Scene-root course meshes from [`spawn_environment`], classified by [`mesh_layers`]
    /// ancestry rather than name so hull x-ray cannot ghost the world. Solid by default: this
    /// is ground, not a diagnostic. X-ray is a dim neutral ghost to keep the tank prominent;
    /// hidden clears close-up clutter. Visibility/material only; colliders and analytic terrain
    /// stay unchanged, preserving physics.
    world: MeshState,
    /// Scene-root glb running gear bound by [`wheel_view`]. Like the shoes, it overrides
    /// inherited visibility for "model off, running gear on" tooth-mesh inspection.
    wheels: bool,
    /// The conformed belt line (the drawn pin line).
    belt_line: bool,
    /// The outer-face companion line.
    outer: bool,
    /// The hub marker spheres.
    hubs: bool,
    /// The contact dots (load-sized, slip-coloured).
    dots: bool,
    /// The contact-normal lines.
    normals: bool,
    /// Force vectors per contact: support (magenta) + traction (orange), N-scaled.
    forces: bool,
    /// The collocation stations at the *physics* ring (where the physics thinks the shoes are, vs
    /// the drawn view).
    casts: bool,
    /// Avian collider wireframes (hull box, bump stops, side plates, terrain).
    colliders: bool,
    /// The taut reference loop (the belt's rest path, vs the conformed/solved view).
    reference: bool,
    /// [`link_view`] instances the asset's shoe at each material link station.
    /// On at boot: shoes are the track, not a diagnostic.
    links: bool,
    /// [`wheel_view`] motion: suspension travel, belt-derived spin, tooth-locked sprocket phase.
    /// Off parks nodes at authored poses for comparison with the derived-rest suspension overlay.
    /// Unlike other layers, changes motion, not visibility. On at boot: wheels should turn.
    running_gear: bool,
}

impl Default for VizLayers {
    fn default() -> Self {
        Self {
            // X-ray exposes rest/droop routes instead of burying them in the hull.
            hull: MeshState::Xray,
            collider_volumes: VolumeState::Hidden,
            ballistic_volumes: VolumeState::Hidden,
            world: MeshState::Solid,
            wheels: true,
            // The line is diagnostic; the shoes are the track.
            belt_line: false,
            outer: false,
            hubs: false,
            dots: false,
            normals: false,
            forces: false,
            casts: false,
            colliders: false,
            reference: false,
            links: true,
            running_gear: true,
        }
    }
}

/// Wheel visibility uses `Visible` rather than `Inherited` so a hidden hull cannot hide the
/// running gear during tooth-mesh inspection ([`VizLayers::wheels`]). [`mesh_layers`] owns hull
/// visuals. Covers mesh-less [`RigWheel`] carriers and rendered [`wheel_view`] glb nodes;
/// the latter also seed the override when bound, before this system can run.
///
/// Re-assert every frame: an edge-triggered mirror loses to async glb instantiation, hot reload,
/// or a scene landing after a toggle. `set_if_neq` avoids writes/visibility propagation unless
/// needed.
fn apply_mesh_visibility(
    viz: Res<VizLayers>,
    mut wheels: Query<&mut Visibility, Or<(With<RigWheel>, With<wheel_view::GearNode>)>>,
) {
    let wheel_vis = if viz.wheels {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for mut v in &mut wheels {
        v.set_if_neq(wheel_vis);
    }
}

/// Collider wireframes start disabled; the panel's collider layer enables them.
fn configure_collider_gizmos(mut store: ResMut<GizmoConfigStore>) {
    store.config_mut::<PhysicsGizmos>().0.enabled = false;
}

fn sync_collider_gizmos(viz: Res<VizLayers>, mut store: ResMut<GizmoConfigStore>) {
    store.config_mut::<PhysicsGizmos>().0.enabled = viz.colliders;
}

/// World-space taut rest path around articulated wheels, requested through
/// [`wrap::WrapInput::reference`](crate::track::wrap::WrapInput), written by
/// [`conform_belts_field`] and drawn by the panel's reference layer. Deviations show terrain/slack
/// effects. Diagnostic only: the game never requests it.
#[derive(Resource, Default)]
pub(super) struct TautReference {
    pub(super) left: Vec<Vec3>,
    pub(super) right: Vec<Vec3>,
}

fn draw_taut_reference(mut gizmos: Gizmos, reference: Res<TautReference>, viz: Res<VizLayers>) {
    if !viz.reference {
        return;
    }
    for pts in [&reference.left, &reference.right] {
        if pts.len() < 2 {
            continue;
        }
        gizmos.linestrip(
            pts.iter().copied().chain(pts.first().copied()),
            Color::srgb_from_array(scene().reference_srgb.0),
        );
    }
}

/// Which reset spot `R` will drop the rig at next (index into [`reset_spots`]).
#[derive(Resource, Default)]
struct ResetSpot(usize);

/// Reset witnesses follow the declared trenches; adding one needs no Rust index or label.
fn reset_spots() -> Vec<(f32, f32, &'static str)> {
    let mut spots = vec![(0.0, 0.0, "flat ground")];
    spots.extend(
        scene()
            .trenches
            .iter()
            .map(|trench| (0.0, -trench.forward_m.0, trench.label.as_str())),
    );
    let spot = rubble::rubble_spot();
    spots.push((
        spot.x,
        spot.y,
        "rubble yard (brick pile ahead, wall section on the left)",
    ));
    spots
}

/// Unshaped throttle/steer in [-1, 1] from arrows (WASD stays with the camera) or harness.
/// The rig's drivetrain shapes it in each physics step with the game's
/// [`crate::track::drive::shape_drive`], including slew in the harness-tested path.
#[derive(Resource, Default)]
struct RawDriveInput(crate::track::drive::DriveAxes);

/// The slewed drive state — the sandbox's analogue of the game's `DriveSignal`,
/// advanced in each physics step as the rig's drivetrain opens (never in `Update`:
/// frame-rate-independent shaping is half of what makes harness runs bit-repeatable).
#[derive(Resource, Default)]
struct ShapedDrive(crate::track::drive::DriveAxes);

/// `Esc` toggles cursor capture and pauses Avian dynamics for inspection/screenshots. [`read_drive_input`] clears raw
/// input while the cursor is free; [`cursor_locked`] gates flying.
fn toggle_pause(
    keys: Res<ButtonInput<KeyCode>>,
    mut windows: Query<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut physics: ResMut<Time<Physics>>,
    mut paused: ResMut<Paused>,
    mut raw: ResMut<RawDriveInput>,
    mut shaped: ResMut<ShapedDrive>,
) {
    if !keys.just_pressed(KeyCode::Escape) {
        return;
    }
    for (mut window, mut cursor) in &mut windows {
        if cursor.grab_mode == CursorGrabMode::Locked {
            cursor.grab_mode = CursorGrabMode::None;
            cursor.visible = true;
            physics.pause();
            paused.0 = true;
            // The paused drivetrain cannot slew this down; clear it to avoid stale thrust
            // on resume.
            raw.0 = crate::track::drive::DriveAxes::default();
            shaped.0 = crate::track::drive::DriveAxes::default();
        } else {
            let center = window.size() / 2.0;
            window.set_cursor_position(Some(center));
            cursor.grab_mode = CursorGrabMode::Locked;
            cursor.visible = false;
            physics.unpause();
            paused.0 = false;
        }
    }
}

fn spawn_camera(mut commands: Commands) {
    // A side-on-ish vantage so the belt profile (the Z–Y plane) and its envelope read at a glance.
    commands
        .spawn((
            Camera3d::default(),
            Transform::from_translation(Vec3::from_array(scene().camera_eye_m.0))
                .looking_at(Vec3::from_array(scene().camera_target_m.0), Vec3::Y),
            FreeFlyCam,
            // `view` and belt selection use this camera. The overlay shares its pose and
            // carries no PlayerView: it is not another world view.
            crate::view::PlayerView,
        ))
        .with_children(|parent| {
            // Child overlay shares the fly pose and draws after the main pass, without clear,
            // on `OVERLAY_LAYER`. Its own depth buffer composites on-top volumes over the scene
            // even inside the hull, as in `crate::sandbox`.
            parent.spawn((
                Camera3d::default(),
                Camera {
                    order: 1,
                    clear_color: bevy::camera::ClearColorConfig::None,
                    ..default()
                },
                bevy::camera::visibility::RenderLayers::layer(mesh_layers::OVERLAY_LAYER),
                mesh_layers::OverlayCamera,
            ));
        });
}

/// Lock + hide the cursor for mouse-look (a query, so a not-yet-present cursor is a no-op).
fn grab_cursor(mut windows: Query<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>) {
    for (mut window, mut cursor) in &mut windows {
        let center = window.size() / 2.0;
        window.set_cursor_position(Some(center));
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }
}

/// Lighting and a deterministic −Z course: trenches, step, ramp and washboards.
/// All blocks use `Terrain`, so belt contact sees known geometry uniformly.
fn spawn_environment(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        DirectionalLight {
            illuminance: scene().light_lux.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_translation(Vec3::from_array(scene().light_eye_m.0))
            .looking_at(Vec3::ZERO, Vec3::Y),
    ));

    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let ground_mat = materials.add(Color::srgb_from_array(scene().ground_srgb.0));
    let obstacle_mat = materials.add(Color::srgb_from_array(scene().obstacle_srgb.0));

    // Every block also lands in the analytic terrain field (the belt's oracle) — colliders and
    // field are built from the same transforms, so the two representations cannot drift.
    let mut field: Vec<TerrainBlock> = Vec::new();
    // Every block is terrain, so each carries the game terrain's friction.
    let ground_friction = crate::ground_types::GroundTypes::load_shipped().terrain_friction();

    let block = |commands: &mut Commands,
                 field: &mut Vec<TerrainBlock>,
                 transform: Transform,
                 mat: &Handle<StandardMaterial>| {
        field.push(TerrainBlock::new(
            transform.translation,
            transform.rotation,
            transform.scale,
        ));
        commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(mat.clone()),
            transform,
            RigidBody::Static,
            Collider::cuboid(1.0, 1.0, 1.0),
            crate::track::terrain::FieldSurface,
            CollisionLayers::new([Layer::Terrain], LayerMask::ALL),
            ground_friction,
        ));
    };
    // A ground slab spanning z_hi..z_lo (z_hi > z_lo), top face at y=0.
    let ground = |commands: &mut Commands, field: &mut Vec<TerrainBlock>, z_hi: f32, z_lo: f32| {
        block(
            commands,
            field,
            Transform::from_xyz(0.0, -scene().slab_thickness_m.0 / 2.0, (z_hi + z_lo) / 2.0)
                .with_scale(Vec3::new(
                    scene().lane_width_m.0,
                    scene().slab_thickness_m.0,
                    z_hi - z_lo,
                )),
            &ground_mat,
        );
    };

    // Walk declared trench gaps nearest→farthest, including their hard floors.
    let mut cursor = scene().lane_near_m.0;
    for trench in &scene().trenches {
        let (tz, tw) = (trench.forward_m.0, trench.width_m.0);
        let near_lip = -(tz - tw / 2.0);
        let far_lip = -(tz + tw / 2.0);
        ground(&mut commands, &mut field, cursor, near_lip);
        block(
            &mut commands,
            &mut field,
            Transform::from_xyz(
                0.0,
                scene().trench_floor_y_m.0 - scene().slab_thickness_m.0 / 2.0,
                -tz,
            )
            .with_scale(Vec3::new(
                scene().lane_width_m.0,
                scene().slab_thickness_m.0,
                tw,
            )),
            &ground_mat,
        );
        cursor = far_lip;
    }
    ground(&mut commands, &mut field, cursor, scene().lane_far_m.0);

    // The declared curb provides a hard vertical climbing edge beyond the trenches.
    block(
        &mut commands,
        &mut field,
        Transform::from_xyz(0.0, scene().step_height_m.0 / 2.0, scene().step_z_m.0).with_scale(
            Vec3::new(
                scene().obstacle_width_m.0,
                scene().step_height_m.0,
                scene().step_depth_m.0,
            ),
        ),
        &obstacle_mat,
    );

    // The declared ramp checks climb/envelope, with a sunk entry and a drop after its crest.
    let (run, thick, deg) = (
        scene().ramp_run_m.0,
        scene().ramp_thickness_m.0,
        scene().ramp_deg.0,
    );
    let (sin, cos) = deg.to_radians().sin_cos();
    let center_y = scene().ramp_entry_y_m.0 - (thick / 2.0) * cos + (run / 2.0) * sin;
    block(
        &mut commands,
        &mut field,
        Transform::from_xyz(0.0, center_y, scene().ramp_z_m.0)
            .with_rotation(Quat::from_rotation_x(deg.to_radians()))
            .with_scale(Vec3::new(scene().obstacle_width_m.0, thick, run)),
        &obstacle_mat,
    );

    // The slope pad (see `slope_pad_pose`).
    block(
        &mut commands,
        &mut field,
        Transform::from_translation(Vec3::from_array(scene().slope_pad_center_m.0))
            .with_rotation(Quat::from_rotation_x(scene().slope_pad_deg.0.to_radians()))
            .with_scale(Vec3::new(
                scene().slope_pad_size_m.0,
                scene().slope_pad_thickness_m.0,
                scene().slope_pad_size_m.0,
            )),
        &obstacle_mat,
    );

    // The runway/turn pad shares the lane's ground datum.
    block(
        &mut commands,
        &mut field,
        Transform::from_xyz(
            scene().runway_center_m.0[0],
            -scene().slab_thickness_m.0 / 2.0,
            scene().runway_center_m.0[2],
        )
        .with_scale(Vec3::new(
            scene().runway_size_m.0[0],
            scene().slab_thickness_m.0,
            scene().runway_size_m.0[1],
        )),
        &ground_mat,
    );

    for &(start, period, bumps, height) in &scene().washboards.0 {
        let thickness = period / scene().washboard_thickness_divisor.0;
        for i in 0..bumps {
            let z = -(start + i as f32 * period);
            block(
                &mut commands,
                &mut field,
                Transform::from_xyz(0.0, height / 2.0, z).with_scale(Vec3::new(
                    scene().obstacle_width_m.0,
                    height,
                    thickness,
                )),
                &obstacle_mat,
            );
        }
    }

    // The sandbox course paints no ground: the base pack's, as the game's flat world.
    let ground = crate::ground_field::GroundField::unpainted(
        &crate::ground_types::GroundTypes::load_shipped(),
    );
    commands.insert_resource(TerrainField {
        revision: None,
        field: Some(BlockField::new(field).with_ground(Some(ground))),
    });
}

/// Spawn the rig: the hull with its kind, its model, its colliders and its wheel carriers, and the
/// drivetrain's state.
fn build_rig(mut commands: Commands, lineup: Res<Lineup>, looks: Res<Looks>) {
    let kind = lineup.deal(0);
    let spec = kind.sheet();
    let geom = kind.running_gear().geometry();
    info!(
        "rig: {} (glb markers) — {} road wheels/side, pitch {:.4} m × {}; ride height {:.3} m, \
         track plane ±{:.3} m",
        kind.file(),
        geom.wheel_count(Side::Right),
        geom.pitch,
        loop_readout(kind),
        geom.hull_rest_y,
        geom.plane_x,
    );
    commands.insert_resource(TransState::fresh(kind.drivetrain().trans()));

    // Authored full x/y/z inertia extents govern mass distribution/handling, not collision
    // silhouette. Sharing the box would make yaw retuning move the collision hull (counterexample:
    // CLAIMED 3.0 m inertia width vs ±1.89 m track span). Collision uses authored proxies below.
    let inertia_box = Cuboid::new(
        spec.inertia_extents.0,
        spec.inertia_extents.1,
        spec.inertia_extents.2,
    );

    // Check proxies before spawn; `report_collision_proxies` owns the constraints.
    report_collision_proxies(kind);

    // Rotate the data carriers' Y-up axle onto X (+90° about Z).
    let axle = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);

    let hull = commands
        .spawn((
            Hull,
            kind.share(),
            crate::track::sim::TrackDrive::default(),
            // The tank's belt state, as a game tank carries it.
            rest_grip_elements(),
            TrackGrip::default(),
            TrackContacts::default(),
            // At `hull_rest_y` the rest belt exactly kisses flat ground — the datum the geometry
            // derives from the rest envelope's own lowest point, not an authored ride height.
            Transform::from_xyz(0.0, geom.hull_rest_y, 0.0),
            // Supply visibility inheritance to the render-only glb child.
            Visibility::default(),
            crate::eased_dynamic_body(),
            CollisionLayers::new([Layer::Vehicle], LayerMask::ALL),
            // Mass properties are authored, not derived from the colliders (`NoAuto*`), exactly as
            // the game does: the spec's combat mass in the spec's inertia box.
            (
                Mass(spec.mass),
                AngularInertia::from_shape(&inertia_box, spec.mass),
                NoAutoMass,
                NoAutoAngularInertia,
                NoAutoCenterOfMass,
            ),
            // The sandbox mirrors no rest judgement: its hull stays awake, so every physics step
            // reads, settles and drives it.
            SleepingDisabled,
        ))
        .with_children(|parent| {
            // The game's scene has authored hull-local vertices: an identity child aligns
            // the visual exactly with the derived geometry overlay.
            parent.spawn((looks.view(kind), Transform::IDENTITY, Visibility::default()));

            // Authored `*_Collider` proxies declared in tank data, built through the game's
            // `MeshGeometry::convex_hull_colliders`: node-local POSITION buffers, one hull per
            // loose part. Matching collision construction makes lab feel verdicts valid in game.
            // Downward belt rays cannot resist vertical walls; proxies also catch failed trench
            // bridges. On normal terrain they clear the ground and the belt carries all weight.
            let geometry = kind.body().geometry();
            for &index in &geometry.collision_proxies {
                let node = &geometry.nodes[index];
                for primitive in &node.primitives {
                    let colliders = primitive.convex_hull_colliders().unwrap_or_else(|| {
                        panic!(
                            "collision proxy `{}` has a degenerate hull source",
                            node.name
                        )
                    });
                    for collider in colliders {
                        parent.spawn((
                            collider,
                            // Flatten the baked root-relative pose: this render-only glb has no
                            // physics node chain. The game uses Avian `ColliderTransform` through
                            // real nodes. Translation/rotation flattening is exact only without
                            // scale; `report_collision_proxies` checks every ancestor (the shipped
                            // Hull→Hull_Collider and Hull→Turret_Yaw→Turret_Collider chains are
                            // identity TRS). Turret yaw stays at rest: this tool has no traverse.
                            Transform::from_translation(node.root_position)
                                .with_rotation(node.root_rotation),
                            CollisionLayers::new([Layer::Vehicle], LayerMask::ALL),
                            // Its substance's, as the game's proxies carry.
                            crate::tank::proxy_friction(spec, &node.name),
                        ));
                    }
                }
            }

            for side in Side::ALL {
                // Mesh-less, collider-less road-wheel carriers: `Suspension` for cosmetics,
                // `RigWheel` for lookup. The glb renders wheels and the belt carries ground load.
                // Preserve each node's lateral x: interleaved rows do not all sit on the track plane.
                for (index, station) in geom.stations.get(side).iter().enumerate() {
                    parent.spawn((
                        StationAddress(spec.roadwheels[station.row].node.clone()),
                        RoadTread(station.tread.clone()),
                        RigWheel {
                            side,
                            role: WrapRole::RoadWheel(index),
                        },
                        Transform::from_translation(station.centre),
                        Suspension {
                            station: index,
                            axle_rest: station.centre,
                            lift: Lift::REST,
                            dvel: 0.0,
                        },
                    ));
                }

                // Sprocket/idler data carriers for the hub-gizmo layer — NO colliders. The RED
                // bump-stop prism (`track::contact::bump_stop`) is the whole rig's penetration backstop,
                // its end arcs riding the unsprung wheels' outer shoe surface.
                for (role, (centre, _radius)) in geom.rest.get(side).roles() {
                    if let WrapRole::End(_) = role {
                        parent.spawn((
                            RigWheel { side, role },
                            // Side-plane `(z, y)` back to 3-D on this side's track plane.
                            Transform::from_xyz(geom.side_plane_x(side), centre.y, centre.x)
                                .with_rotation(axle),
                        ));
                    }
                }
            }
        })
        .id();

    // The tracks' own colliders, through the constructor every game tank's body uses.
    spawn_track_colliders(&mut commands, hull, kind.body().track_colliders());
}

/// Check flattened proxies and log their ground clearance.
/// `NodeGeometry::root_position` / `root_rotation` omit scale, so scaled ancestors would silently
/// mis-size/mis-place the sandbox's flattened proxies. The game composes real nodes through Avian;
/// this constraint is specific to the sandbox.
/// A proxy below the rest belt would carry the tank and replace belt contact with a box on a floor.
/// Log its rest bottom above y = 0 every run so that cause of a dead-feeling belt is visible.
fn report_collision_proxies(kind: &Kind) {
    let hull_rest_y = kind.running_gear().geometry().hull_rest_y;
    let geometry = kind.body().geometry();
    let nodes = &geometry.nodes;
    for &index in &geometry.collision_proxies {
        let node = &nodes[index];
        // Walk the chain to the scene root; any non-identity scale invalidates the flattening.
        let mut ancestor = Some(index);
        while let Some(i) = ancestor {
            let scale = nodes[i].transform.scale;
            assert!(
                (scale - Vec3::ONE).abs().max_element() < 1e-4,
                "collision proxy `{}` sits under a scaled node (`{}` scale {scale:?}): the sandbox \
                 flattens proxies to their baked root-relative pose, which carries no scale — hang \
                 them under real node entities (as `tank::spawn` does) before authoring scale here",
                node.name,
                nodes[i].name,
            );
            ancestor = nodes[i].parent;
        }
        // Hull-local AABB over the raw hull source, then the rest-pose world height of its floor.
        let (mut lo, mut hi) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for primitive in &node.primitives {
            for p in &primitive.positions {
                let p = node.root_rotation * Vec3::from(*p) + node.root_position;
                lo = lo.min(p);
                hi = hi.max(p);
            }
        }
        info!(
            "rig: collision proxy `{}` — hull-local x∈[{:.3},{:.3}] y∈[{:.3},{:.3}] z∈[{:.3},{:.3}]; \
             floor sits {:.3} m above flat ground at rest",
            node.name,
            lo.x,
            hi.x,
            lo.y,
            hi.y,
            lo.z,
            hi.z,
            lo.y + hull_rest_y,
        );
    }
}

/// State indexed by loop count or travel phase. Teleports ([`reset_rig`]) and count changes
/// ([`retune`]) invalidate the same set; bundling owns that list once and keeps
/// `reset_rig` under Bevy's 16-param ceiling.
#[derive(bevy::ecs::system::SystemParam)]
struct BeltState<'w, 's> {
    dynamics: ResMut<'w, SideDynamics>,
    hull: Query<
        'w,
        's,
        (
            &'static mut crate::track::sim::TrackDrive,
            &'static mut TrackContacts,
            &'static mut TrackGrip,
            &'static mut TrackGripElements,
        ),
        With<Hull>,
    >,
    wrap: ResMut<'w, WrapMemory>,
}

impl BeltState<'_, '_> {
    /// Cold state sized for force resolution ([`rest_grip_elements`] owns the slab invariant).
    /// Keep speed, drive command, transmission gear and hull pose: they are not loop-indexed,
    /// and a count tweak must not stop a rolling tank. [`reset_rig`] clears them for a teleport.
    fn reseat(&mut self) {
        // Stale contacts/dynamics display the pre-teleport tick, and
        // stale bristle strain is shear the pads never took.
        *self.dynamics = SideDynamics::default();
        let (mut drive, mut contacts, mut grip, mut elements) =
            self.hull.single_mut().expect(ONE_HULL);
        // The pass places its stations at the hull's belt phase.
        for side in &mut drive.sides {
            side.phase = 0.0;
        }
        *contacts = TrackContacts::default();
        *grip = TrackGrip::default();
        *elements = rest_grip_elements();
        // Pose and loop both invalidate filter cells; re-init rather than settle from stale ones.
        self.wrap.reset();
    }

    /// Stop both belts: a teleport drops the rig at rest.
    fn stop(&mut self) {
        let (mut drive, ..) = self.hull.single_mut().expect(ONE_HULL);
        *drive = crate::track::sim::TrackDrive::default();
    }
}

/// Panel Scene "Reset tank" intent consumed by [`reset_rig`], sharing `R`'s executor without
/// borrowing all reset state in egui.
#[derive(Resource, Default)]
struct ResetRequested(bool);

/// `R` or [`ResetRequested`] cycles [`reset_spots`], dropping the rig at rest.
#[expect(
    clippy::too_many_arguments,
    reason = "a reset spanning input, the hull, belt, drive, transmission and wheels"
)]
fn reset_rig(
    keys: Res<ButtonInput<KeyCode>>,
    mut requested: ResMut<ResetRequested>,
    mut hull: Query<
        (
            &mut Transform,
            &mut LinearVelocity,
            &mut AngularVelocity,
            &Kind,
        ),
        With<Hull>,
    >,
    mut spot: ResMut<ResetSpot>,
    mut belt_state: BeltState,
    mut raw: ResMut<RawDriveInput>,
    mut shaped: ResMut<ShapedDrive>,
    mut trans_state: ResMut<TransState>,
    mut wheels: Query<&mut Suspension>,
) {
    // Touch `ResetRequested` (a `ResMut` deref) ONLY on a frame that actually resets — an
    // unconditional clear would mark the resource changed every frame for nothing.
    if !keys.just_pressed(KeyCode::KeyR) && !requested.0 {
        return;
    }
    requested.0 = false;
    let spots = reset_spots();
    let (x, z, label) = spots[spot.0];
    spot.0 = (spot.0 + 1) % spots.len();
    let (mut transform, mut lin, mut ang, kind) = hull.single_mut().expect(ONE_HULL);
    *transform = Transform::from_xyz(x, kind.running_gear().geometry().hull_rest_y, z);
    lin.0 = Vec3::ZERO;
    ang.0 = Vec3::ZERO;
    belt_state.stop();
    // A reset is a fresh at-rest rig: stale command state would re-thrust it immediately.
    raw.0 = crate::track::drive::DriveAxes::default();
    shaped.0 = crate::track::drive::DriveAxes::default();
    belt_state.reseat();
    // A fresh rig is in 1st gear with no shift in flight.
    *trans_state = TransState::fresh(kind.drivetrain().trans());
    // Stale cosmetic wheel lift survives the teleport otherwise: for the first CLAIMED ~100 ms the
    // conform solves against phantom raised wheel circles while the hull settles.
    for mut susp in &mut wheels {
        susp.lift = Lift::REST;
        susp.dvel = 0.0;
    }
    info!("reset → {label} (x = {x:.1}, z = {z:.1})");
}

/// What the tool tunes on the rig's sheet: the suspension, as the rig's gear follows it, and the
/// belt's counts.
#[derive(Clone, Copy, PartialEq)]
struct Tuning {
    ride: Ride,
    link_count: usize,
    teeth: u32,
}

impl Tuning {
    fn of(kind: &Kind) -> Self {
        let sheet = kind.sheet();
        Self {
            ride: *kind.running_gear().ride(),
            link_count: sheet.track.link_count,
            teeth: sheet.track.sprocket.teeth,
        }
    }

    fn write(self, sheet: &mut TankSpec) {
        let SuspensionParams {
            ride_frequency,
            damping_ratio,
            bump_stop,
        } = *self.ride.params();
        let track = &mut sheet.track;
        track.suspension = SuspensionSpec {
            ride_frequency,
            damping_ratio,
            bump_stop,
            ..track.suspension
        };
        track.link_count = self.link_count;
        track.sprocket.teeth = self.teeth;
    }
}

/// The operator's tuning on its way to the rig, from the panel and the keys alike. A retune rebuilds
/// a whole kind, so a slider in hand only previews.
#[derive(Resource, Clone, Copy, Default, PartialEq)]
enum Retune {
    /// The rig is as asked.
    #[default]
    Settled,
    /// A slider is held here: the overlay draws it, and the rig keeps its kind.
    Held(Tuning),
    /// Let go: [`retune`] answers it.
    Asked(Tuning),
}

impl Retune {
    /// The tuning on show: the operator's, else the one the rig's kind declares.
    fn shown(self, kind: &Kind) -> Tuning {
        match self {
            Self::Settled => Tuning::of(kind),
            Self::Held(tuning) | Self::Asked(tuning) => tuning,
        }
    }
}

/// `;`/`'` tune links; `n`/`m` tune teeth, each by one repeat of the shoe list, since the sheet's
/// check refuses a count the list does not divide. Commit a chosen `track.link_count` or
/// `track.sprocket.teeth` by hand in the kind's own sheet, which the log names: no save key, because
/// that file also configures the game and committing it is the user's decision.
fn tune_counts(
    keys: Res<ButtonInput<KeyCode>>,
    hull: Query<&Kind, With<Hull>>,
    mut asked: ResMut<Retune>,
) {
    let step = |down, up| i32::from(keys.just_pressed(up)) - i32::from(keys.just_pressed(down));
    let links = step(KeyCode::Semicolon, KeyCode::Quote);
    let teeth = step(KeyCode::KeyN, KeyCode::KeyM);
    if links == 0 && teeth == 0 {
        return;
    }
    let kind = hull.single().expect(ONE_HULL);
    let repeat = kind.sheet().track.shoes.len();
    let mut tuning = asked.shown(kind);
    tuning.link_count = (tuning.link_count).saturating_add_signed(links as isize * repeat as isize);
    tuning.teeth = tuning.teeth.saturating_add_signed(teeth * repeat as i32);
    *asked = Retune::Asked(tuning);
}

/// Give the rig the kind it was asked to be, built and checked whole as a tank folder is
/// ([`Kind::retuned`]). The tracks' colliders are cut from the kind, so they are hung anew; changed
/// counts reseat what is indexed by the loop. A sheet the check refuses is logged with its cause, and
/// the rig keeps its kind.
fn retune(
    mut commands: Commands,
    mut asked: ResMut<Retune>,
    hull: Query<(Entity, &Kind), With<Hull>>,
    cut: Query<Entity, Or<(With<BumpStop>, With<SidePlate>, With<RunFace>)>>,
    mut belt_state: BeltState,
) {
    let Retune::Asked(tuning) = *asked else {
        return; // Nothing is asked of the rig.
    };
    *asked = Retune::Settled;
    let (hull, kind) = hull.single().expect(ONE_HULL);
    let tuned = match kind.retuned(|sheet| tuning.write(sheet)) {
        Ok(tuned) => tuned,
        Err(findings) => {
            let cause = crate::bake::render(&findings);
            warn!("track sandbox: refused tuning: {cause}");
            return;
        }
    };
    for entity in &cut {
        commands.entity(entity).despawn();
    }
    spawn_track_colliders(&mut commands, hull, tuned.body().track_colliders());
    let was = Tuning::of(kind);
    if (tuning.link_count, tuning.teeth) != (was.link_count, was.teeth) {
        belt_state.reseat();
    }
    // Keep tuning verdicts in the log for choosing values to commit to the sheet.
    info!(
        "tuned {}: {:?}, {} teeth, {}",
        tuned.file(),
        tuning.ride.params(),
        tuning.teeth,
        loop_readout(&tuned)
    );
    commands.entity(hull).insert(tuned);
}

/// A kind's belt loop and its [`LinkWindow`](rig_geom::LinkWindow), for the rig and tuning logs.
fn loop_readout(kind: &Kind) -> String {
    let gear = kind.running_gear();
    let (geom, ride) = (gear.geometry(), gear.ride());
    let window = geom.link_window(ride);
    format!(
        "{} links = {:.3} m loop vs a {:.3} m rest wrap (slack {:+.3} m, {:?}-limited; n_min {}, \
         n_droop {}, n_max {})",
        geom.link_count,
        geom.belt_len(),
        geom.taut_perimeter(Side::Right, Pose::Rest, ride),
        window.slack_rest,
        window.limiter,
        window.n_min,
        window.n_droop,
        window.n_max,
    )
}

/// `L` logs exact model diagnostics beside the panel: height, grounded stations, support/weight,
/// belt vs hull speed (slip/wheelspin), taut-implied vs authored links and derived mass.
/// [`derive::link_count`] and model mass feed both displays.
fn log_state(
    keys: Res<ButtonInput<KeyCode>>,
    hull: Query<
        (
            &Transform,
            &LinearVelocity,
            &TrackContacts,
            &crate::track::sim::TrackDrive,
            &Kind,
        ),
        With<Hull>,
    >,
) {
    if !keys.just_pressed(KeyCode::KeyL) {
        return;
    }
    let (transform, lin, contacts, drive, kind) = hull.single().expect(ONE_HULL);
    let geom = kind.running_gear().geometry();
    let count = all_contacts(contacts).count();
    let total: f32 = all_contacts(contacts).map(|c| c.load).sum();
    let weight = weight_n(kind);
    let speed = lin.0.dot(transform.forward().into());
    let taut = geom.taut_perimeter(Side::Right, Pose::Rest, kind.running_gear().ride());
    let implied_links = derive::link_count(taut, geom.pitch);
    info!(
        "hull y = {:.3} m | stations = {count} | support = {:.0}% of weight | belt L/R = {:.1}/{:.1} m/s | tank = {:.1} m/s",
        transform.translation.y,
        100.0 * total / weight,
        drive.sides[Side::Left.index()].speed,
        drive.sides[Side::Right.index()].speed,
        speed,
    );
    info!(
        "model: mass {:.0} kg | taut wrap {taut:.3} m -> {implied_links} links (authored {})",
        geom.model.mass, geom.link_count,
    );
}

/// Present hubs and [`ConformedBelts`]: terrain-raised lower run, drive-wheel arcs and sagging
/// return. The procedural links follow this same path.
fn draw_rig_gizmos(
    mut gizmos: Gizmos,
    wheels: Query<(&RigWheel, &GlobalTransform)>,
    belts: Res<ConformedBelts>,
    hull: Query<(&GlobalTransform, &Kind), With<Hull>>,
    viz: Res<VizLayers>,
) {
    // Distinguish sprocket/idler hubs from road wheels by colour.
    if viz.hubs {
        for (wheel, gt) in &wheels {
            let color = match wheel.role {
                WrapRole::RoadWheel(_) => Color::srgb_from_array(scene().hub_srgb.0),
                WrapRole::End(_) => Color::srgb_from_array(scene().drive_hub_srgb.0),
            };
            gizmos.sphere(
                Isometry3d::from_translation(gt.translation()),
                scene().hub_radius_m.0,
                color,
            );
        }
    }

    let (hull, kind) = hull.single().expect(ONE_HULL);
    let geom = kind.running_gear().geometry();
    for side in Side::ALL {
        if viz.belt_line {
            let mut world = belts.get(side).iter().map(|s| s.world);
            gizmos.linestrip(world.clone(), Color::srgb_from_array(scene().belt_srgb.0));
            if let (Some(a), Some(b)) = (world.next_back(), world.next()) {
                gizmos.line(a, b, Color::srgb_from_array(scene().belt_srgb.0));
            }
        }

        // The outward normal follows neighbour tangents; construction owns the face offset.
        // The dimmer outer-face companion exposes shoe thickness: dark on ground, wheels on light.
        if !viz.outer {
            continue;
        }
        let samples = belts.get(side);
        let n = samples.len();
        if n < 3 {
            continue;
        }
        let affine = hull.affine();
        let track_x = geom.side_plane_x(side);
        let outer: Vec<Vec3> = (0..n)
            .map(|i| {
                let tan2 = (samples[(i + 1) % n].local - samples[(i + n - 1) % n].local)
                    .try_normalize().expect("ConformedBelts samples a positive-pitch closed route with distinct neighbouring stations");
                let out2 = Vec2::new(tan2.y, -tan2.x);
                let p = samples[i].local + out2 * geom.model.pin_to_outer;
                affine.transform_point3(Vec3::new(track_x, p.y, p.x))
            })
            .collect();
        gizmos.linestrip(
            outer.iter().copied().chain(outer.first().copied()),
            Color::srgb_from_array(scene().belt_outer_srgb.0),
        );
    }
}

/// Contact dots: load-sized, slip-coloured (green grip → red slide/wheelspin), placed from the
/// current hull pose to follow interpolation. Show support normals and N-scaled force arrows:
/// support along the normal, traction in the contact plane.
fn draw_contacts(
    mut gizmos: Gizmos,
    hull: Query<(&GlobalTransform, &TrackContacts, &Kind), With<Hull>>,
    pose: Res<PassPose>,
    viz: Res<VizLayers>,
) {
    if !(viz.dots || viz.normals || viz.forces) {
        return;
    }
    let (hull, contacts, kind) = hull.single().expect(ONE_HULL);
    let gear = kind.running_gear();
    // Per-station stiffness (N/m), from the per-metre-of-belt law.
    let k = gear.params().support_stiffness_per_m * gear.geometry().pitch;
    for c in all_contacts(contacts) {
        let p = hull.transform_point(pose.local(c.point));
        // elastic load / k ≈ the station's penetration (m) — a stable size cue (the damped
        // actual load would add velocity-driven size flicker).
        let r = scene().dot_min_radius_m.0
            + (c.load_elastic / k).clamp(0.0, scene().dot_max_growth_m.0);
        if viz.dots {
            // Slip fraction 0→1 grades green to red at the display scale `scene().slip_saturation_mps.0`.
            let t = (c.slip.abs() / scene().slip_saturation_mps.0).clamp(0.0, 1.0);
            let color = Color::srgb(t, 1.0 - scene().slip_green_fall.0 * t, scene().slip_blue.0);
            gizmos.sphere(Isometry3d::from_translation(p), r, color);
        }
        if viz.normals {
            gizmos.line(
                p,
                p + c.normal * (scene().normal_stub_m.0 + r),
                Color::srgb_from_array(scene().normal_srgb.0),
            );
        }
        if viz.forces {
            gizmos.arrow(
                p,
                p + c.normal * (c.load * force_viz_scale()),
                Color::srgb_from_array(scene().support_force_srgb.0),
            );
            if c.tangential_force().length_squared() > scene().traction_min_n_squared.0 {
                gizmos.arrow(
                    p,
                    p + c.tangential_force() * force_viz_scale(),
                    Color::srgb_from_array(scene().traction_force_srgb.0),
                );
            }
        }
    }
}

/// Diagnostic metres per newton; the declared taste scales physical force.
fn force_viz_scale() -> f32 {
    1.0 / scene().force_n_per_m.0
}

/// Panel keyboard/pointer focus, written each frame under `dev_ui`. [`panel_capturing`] gates
/// camera/drive input so slider drags and text edits cannot leak into the sim.
#[derive(Resource, Default)]
struct PanelWantsInput {
    keyboard: bool,
    pointer: bool,
}

fn panel_capturing(want: Res<PanelWantsInput>) -> bool {
    want.keyboard || want.pointer
}

/// Read the driver's arrow-key intent as the RAW axes. Zeroed while the cursor is free
/// (paused / unfocused) so a released window doesn't keep driving.
fn read_drive_input(
    keys: Res<ButtonInput<KeyCode>>,
    cursors: Query<&CursorOptions, With<PrimaryWindow>>,
    mut input: ResMut<RawDriveInput>,
) {
    let locked = crate::run_window::primary_or_headless(cursors.single())
        .is_some_and(|c| c.grab_mode == CursorGrabMode::Locked);
    let axis = |pos, neg| keys.pressed(pos) as i8 as f32 - keys.pressed(neg) as i8 as f32;
    (input.0.throttle, input.0.steer) = if locked {
        (
            axis(KeyCode::ArrowUp, KeyCode::ArrowDown),
            axis(KeyCode::ArrowRight, KeyCode::ArrowLeft),
        )
    } else {
        (0.0, 0.0)
    };
}

/// Free-fly the inspection camera. Mouse look (yaw/pitch read from the current rotation), WASD on the
/// heading plane, Shift/Ctrl for altitude — on real time so you can reposition freely.
fn fly_camera(
    mut camera: Query<&mut Transform, With<FreeFlyCam>>,
    keys: Res<ButtonInput<KeyCode>>,
    motion: Res<AccumulatedMouseMotion>,
    time: Res<Time<Real>>,
) {
    let mut transform = camera
        .single_mut()
        .expect("the sandbox spawns exactly one free-fly camera at Startup");
    crate::camera::free_fly_transform(&mut transform, &keys, motion.delta, time.delta_secs());
}

fn cursor_locked(cursors: Query<&CursorOptions, With<PrimaryWindow>>) -> bool {
    crate::run_window::primary_or_headless(cursors.single())
        .is_some_and(|cursor| cursor.grab_mode == CursorGrabMode::Locked)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use bevy::ecs::system::RunSystemOnce;

    use super::*;

    /// A retune reaches the whole rig: the hull's kind, which the belts' pass reads, and the
    /// colliders cut from it, each once. A refused one leaves both as they stand. Mutants: a retune
    /// that hangs the new shapes beside the old, or takes the rig apart before the check answers.
    #[test]
    fn a_retune_replaces_the_rigs_kind_and_a_refused_one_leaves_it() {
        fn ask(world: &mut World, tuning: Tuning) {
            world.insert_resource(Retune::Asked(tuning));
            world.run_system_once(retune).expect("the retune runs");
        }
        fn hung(world: &mut World) -> HashSet<Entity> {
            let mut shapes = world.query_filtered::<Entity, (With<Collider>, With<ChildOf>)>();
            shapes.iter(world).collect()
        }
        let kind = crate::kind::fixture();
        let mut world = World::new();
        world.init_resource::<SideDynamics>();
        world.init_resource::<WrapMemory>();
        let hull = world
            .spawn((
                Hull,
                kind.share(),
                crate::track::sim::TrackDrive::default(),
                rest_grip_elements(),
                TrackGrip::default(),
                TrackContacts::default(),
            ))
            .id();
        spawn_track_colliders(&mut world.commands(), hull, kind.body().track_colliders());
        world.flush();
        let cut = hung(&mut world);
        assert!(!cut.is_empty());

        // FIXTURE DATA: a tenth less wheel travel.
        let mut tuning = Tuning::of(kind);
        let mut knobs = *tuning.ride.params();
        knobs.bump_stop *= 0.9;
        let geom = kind.running_gear().geometry();
        tuning.ride = (geom.ride(knobs)).expect("the arms reach a shorter travel");
        ask(&mut world, tuning);
        let declared = |world: &World| Tuning::of(world.get::<Kind>(hull).expect("the rig"));
        assert!(declared(&world) == tuning);
        let recut = hung(&mut world);
        assert_eq!(recut.len(), cut.len());
        assert!(recut.is_disjoint(&cut));

        // FIXTURE DATA: three links close around no running gear.
        let short = Tuning {
            link_count: 3,
            ..tuning
        };
        ask(&mut world, short);
        assert!(declared(&world) == tuning);
        assert_eq!(hung(&mut world), recut);
    }
}
