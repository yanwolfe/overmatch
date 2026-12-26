//! The game's damage-model view: camera transform kernels.
//!
//! The game's third-person orbit camera provides free-aim look, scroll-to-zoom dolly, and
//! ground-collision pull-in. The camera is also the aiming device, so look direction stays the
//! player's — zoom only changes the orbit radius, which slides along the view axis and never moves
//! the aim point. [`free_fly_transform`] is the shared pure transform kernel behind the dev
//! sandboxes' distinct ECS adapters.
//!
//! # Who writes the player's camera, and when (`PostUpdate`)
//!
//! One writer of the [`PlayerView`] camera's pose, lens and profile at a time:
//!
//! * the player's own: [`orbit_look`] then `orbit_camera` ([`OrbitCameraSet`]) in third person,
//!   `gunner_look` into `place_optic_camera` ([`GunnerCameraPlaced`]) in the optic;
//! * a captor, while [`CameraCaptive`] holds (the kill cam's lesson and killer beats): its writer
//!   runs in [`CaptiveCameraPlaced`] and all three of the player's stand aside.
//!
//! Every writer's edges, which anything copying the camera (the pen cam's mask cameras) relies on:
//!
//! * a pose written as `Transform` runs after `PhysicsSystems::Writeback` (it reads the tank's
//!   pose) and before `TransformSystems::Propagate`; the gunner's, written as `GlobalTransform`
//!   after propagation, runs before `VisibilitySystems::UpdateFrusta`;
//! * every lens (`Projection`) writer runs before `CameraUpdateSystems`, where bevy derives the
//!   projection matrices;
//! * a profile ([`CameraProfile`](crate::render_policy::CameraProfile)) is resolved into
//!   `RenderLayers` after [`CaptiveCameraPlaced`] (`render_policy`), so a captor's profile draws on
//!   the frame it is set.
//!
//! The copiers order after all three sets: `look::follow_lens` before `CameraUpdateSystems`,
//! `look::follow_pose` before `UpdateFrusta`.

use avian3d::prelude::{PhysicsSystems, SpatialQuery};
use bevy::camera::visibility::VisibilitySystems;
use bevy::camera::{CameraUpdateSystems, Hdr};
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;

use crate::aim::CommittedAim;
use crate::aim::laying::GunnerPost;
use crate::firecontrol::Ranging;
use crate::sight::glass::{DrawnSight, lens_fov};
use crate::sight::{SightMode, in_gunner, in_third_person};
use crate::state::{GameplaySet, PlayerInputSet};
use crate::tank::{Controlled, Hull, Rig, Tank, TankViews, rig_world_pose};
use crate::view::PlayerView;
use crate::world::ground_distance;

include!(concat!(env!("OUT_DIR"), "/camera_authored.rs"));

/// Resolution: stay clear of the Euler singularity so yaw retains a defined horizontal axis.
const PITCH_LIMIT: f32 = std::f32::consts::FRAC_PI_2 - 0.001;

/// Apply one free-fly input frame to `transform`.
///
/// Mouse delta controls yaw/pitch without time scaling. WASD moves on the horizontal heading plane,
/// Shift/Ctrl changes altitude, and translation integrates on real-time `delta_secs`.
#[cfg(feature = "dev_ui")]
pub(crate) fn free_fly_transform(
    transform: &mut Transform,
    keys: &ButtonInput<KeyCode>,
    mouse_delta: Vec2,
    delta_secs: f32,
) {
    let (mut yaw, mut pitch, _) = transform.rotation.to_euler(EulerRot::YXZ);
    yaw -= mouse_delta.x * FREE_FLY_SENSITIVITY;
    pitch = (pitch - mouse_delta.y * FREE_FLY_SENSITIVITY).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    transform.rotation = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0);

    // Looking down and pressing W keeps moving forward over the ground, not into it. Near-vertical
    // look leaves no horizontal heading, so `normalize_or_zero` just no-ops that axis.
    let forward = Vec3::from(transform.forward())
        .with_y(0.0)
        .normalize_or_zero();
    let right = Vec3::from(transform.right())
        .with_y(0.0)
        .normalize_or_zero();
    let mut dir = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) {
        dir += forward;
    }
    if keys.pressed(KeyCode::KeyS) {
        dir -= forward;
    }
    if keys.pressed(KeyCode::KeyD) {
        dir += right;
    }
    if keys.pressed(KeyCode::KeyA) {
        dir -= right;
    }
    if keys.pressed(KeyCode::ShiftLeft) {
        dir += Vec3::Y;
    }
    if keys.pressed(KeyCode::ControlLeft) {
        dir -= Vec3::Y;
    }
    if dir != Vec3::ZERO {
        transform.translation += dir.normalize() * FREE_FLY_SPEED * delta_secs;
    }
}

/// Zoom state on the camera entity. Scroll sets `target_zoom`; `zoom` eases toward it for a
/// smooth dolly. 0 = out (far), 1 = in (near).
#[derive(Component)]
pub(crate) struct OrbitCamera {
    zoom: f32,
    target_zoom: f32,
}

impl OrbitCamera {
    /// The orbit radius the player's zoom sets: the distance `orbit_camera` places the body from
    /// [`orbit_pivot`] before the ground pulls it in. Zoom stays in 0..=1; required near <= far
    /// makes `ORBIT_FAR` an upper bound, including when the camera sits toward another tank.
    pub(crate) fn radius(&self) -> f32 {
        ORBIT_FAR + (ORBIT_NEAR - ORBIT_FAR) * self.zoom
    }
}

/// Whether a captor holds the player's camera: while it does, the orbit look, the orbit placement
/// and the gunner placement do not run, and the captor's writer in [`CaptiveCameraPlaced`] is the
/// camera's one writer of pose, lens and profile. A captor that lets go leaves the camera as it
/// placed it, and the player's writers resume from that pose.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct CameraCaptive(pub(crate) bool);

/// Whether the player's own writers own the camera ([`CameraCaptive`]).
fn camera_free(captive: Option<Res<CameraCaptive>>) -> bool {
    captive.is_none_or(|captive| !captive.0)
}

/// A captor's placement of the player's camera: after the physics writeback, before transform
/// propagation and before bevy derives the projections ([`CameraCaptive`]).
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CaptiveCameraPlaced;

/// Marks the gunner camera placement, which runs *after* transform propagation (it bolts the camera
/// to the gun's live pose and writes its `GlobalTransform` directly). HUD reprojection orders after
/// this set so markers and the rendered view share one consistent, current camera pose.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GunnerCameraPlaced;

/// The third-person orbit camera's system set — an ordering anchor for anything that must read or
/// follow the placed orbit pose. A no-op edge in SP (net layers are net-gated) and on a headless
/// client (no camera to place).
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OrbitCameraSet;

/// The turret-ring pivot as an offset in the tank root's local frame. The camera orbits
/// `root · this`, so it reads the body's interpolated root `Transform` rather than the turret's
/// (one-frame-stale) `GlobalTransform`. Computed once from the sim skeleton's local-transform
/// chain for the current controlled entity. Possession changes invalidate the cache; `None`
/// names the gap before spawn or between possessions.
#[derive(Resource, Default)]
pub(crate) struct TurretPivot(Option<(Entity, Vec3)>);

impl TurretPivot {
    /// The offset, once a controlled tank has supplied it.
    pub(crate) fn offset(&self) -> Option<Vec3> {
        self.0.map(|(_, offset)| offset)
    }

    /// A pivot at `offset`, for a test without a tank's skeleton.
    #[cfg(test)]
    pub(crate) fn at(offset: Vec3) -> Self {
        Self(Some((Entity::PLACEHOLDER, offset)))
    }
}

/// The orbit pivot in world space: the turret ring (root pose × captured offset), lifted a little.
/// THE point the camera body is placed from ([`orbit_camera`]) and the optic-exit re-aim aims from
/// ([`reaim_orbit_on_optic_exit`]) — one formula, because the re-aim's collinearity guarantee
/// (pivot, camera body, committed point on one line) holds only if it reconstructs exactly the
/// pivot the body placement will use.
pub(crate) fn orbit_pivot(tank_transform: &Transform, turret_local: Vec3) -> Vec3 {
    tank_transform.transform_point(turret_local) + Vec3::Y * PIVOT_LIFT
}

pub fn plugin(app: &mut App) {
    // The owner of the camera's `MainPassDepth`, mounted by the module that spawns it.
    app.add_plugins(crate::scene_depth::plugin);
    app.init_resource::<TurretPivot>()
        .init_resource::<CameraCaptive>()
        .configure_sets(
            PostUpdate,
            CaptiveCameraPlaced
                .after(PhysicsSystems::Writeback)
                .before(TransformSystems::Propagate)
                .before(CameraUpdateSystems),
        )
        .add_systems(Startup, spawn_camera)
        .add_systems(
            PostUpdate,
            // Ordering invariant: read the writeback pose, then let propagation derive camera and
            // tank globals from that same frame's transforms.
            // It writes the lens too, so it precedes bevy's projection update.
            orbit_camera
                .run_if(in_third_person)
                .run_if(camera_free)
                .in_set(GameplaySet)
                .in_set(OrbitCameraSet)
                .after(PhysicsSystems::Writeback)
                .before(TransformSystems::Propagate)
                .before(CameraUpdateSystems),
        )
        .add_systems(
            PostUpdate,
            // Input rotation is gated separately; placement must consume this frame's rotation.
            orbit_look
                .run_if(in_third_person)
                .run_if(camera_free)
                .in_set(GameplaySet)
                .in_set(PlayerInputSet)
                .before(orbit_camera)
                .before(TransformSystems::Propagate),
        )
        .add_systems(
            PostUpdate,
            // The one gunner-view camera. It reads the gun's *propagated* pose after propagation and
            // writes its own `GlobalTransform` (no extra propagation pass); HUD markers order after
            // `GunnerCameraPlaced` to reproject through this same pose. Its final pose precedes the
            // frusta and its lens the projection update.
            gunner_look
                .pipe(place_optic_camera)
                .run_if(in_gunner)
                .run_if(camera_free)
                .in_set(GameplaySet)
                .in_set(GunnerCameraPlaced)
                .after(TransformSystems::Propagate)
                .before(CameraUpdateSystems)
                .before(VisibilitySystems::UpdateFrusta),
        );
    mount_pivot_tracking(app);
}

/// All Update handoffs are applied before this chain reads ownership. The exit re-aim consumes
/// the new pivot, then orbit input/placement and any captive camera consume that same frame.
fn mount_pivot_tracking(app: &mut App) {
    app.add_systems(
        PostUpdate,
        (
            capture_turret_pivot,
            reaim_orbit_on_optic_exit
                .run_if(resource_changed::<SightMode>)
                .in_set(GameplaySet),
        )
            .chain()
            .before(orbit_look)
            .before(orbit_camera)
            .before(CaptiveCameraPlaced),
    );
}

/// Compute the turret's position in the tank root's local frame, once, from the sim skeleton's
/// local transforms (`rig_world_pose` with an identity root = the root-relative offset). The
/// chain's translations are static — the turret's own yaw doesn't move its pivot — so this is a
/// constant, derived from spawn-complete data rather than captured from a live `GlobalTransform`
/// (the lazy bind-time capture the sim/view split retired).
fn capture_turret_pivot(
    mut pivot: ResMut<TurretPivot>,
    controlled: Query<(Entity, &Rig), With<Controlled>>,
    parents: Query<&ChildOf>,
    locals: Query<&Transform>,
) {
    let Some((tank, rig)) = crate::tank::controlled_one(controlled.single()) else {
        pivot.0 = None; // Before spawn or between possessions there is no camera anchor.
        return;
    };
    if pivot.0.is_some_and(|(owner, _)| owner == tank) {
        return;
    }
    let (position, _) = rig_world_pose(
        rig.turret,
        tank,
        Vec3::ZERO,
        Quat::IDENTITY,
        &parents,
        &locals,
    )
    .expect("a controlled rig's turret has its complete spawn-time chain to the root");
    pivot.0 = Some((tank, position));
}

/// The controlled tank's Commander FOV; absent before spawn or during a possession gap.
pub fn commander_fov(views: &Query<Option<&TankViews>, With<Controlled>>) -> Option<f32> {
    crate::tank::controlled_one(views.single()).map(|views| {
        views
            .expect("a controlled tank carries its spawn-built TankViews")
            .commander
            .fov
    })
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        // Tracer emissive values require HDR and bloom to produce the intended highlight.
        Hdr,
        Bloom::NATURAL,
        // The scene depth the VFX billboards' soft-particle fade and the hull marks' decals read,
        // copied from this camera's main pass rather than drawn by a prepass (`scene_depth`). It
        // requires `DepthPrepass`, without which the DEPTH_PREPASS shader def is absent: every
        // sprite is hard-edged and no hull mark draws.
        crate::scene_depth::MainPassDepth,
        Transform::from_translation(Vec3::from_array(INITIAL_EYE))
            .looking_at(Vec3::from_array(INITIAL_LOOK), Vec3::Y),
        OrbitCamera {
            zoom: 0.0,
            target_zoom: 0.0,
        },
        // WHAT THIS CAMERA DRAWS. The game's one 3D camera starts in the commander view, which sees
        // the world AND the body it is riding; `sight::apply_sight_camera_profile` swaps this one
        // component for the optic's profile and back. That single write is the whole "hide my own
        // tank in the gunner sight" mechanism — see `render_policy`.
        crate::render_policy::CameraProfile::BattlefieldThirdPerson,
        // WHAT THIS CAMERA HEARS. Every spatial emitter pans and attenuates against this one
        // listener; the ear gap is the panning width (`sfx::listener_ear_gap`), and bevy's default
        // of 4 m would hard-pan anything closer than that.
        #[cfg(feature = "audio")]
        SpatialListener::new(crate::sfx::listener_ear_gap()),
        // WHAT THE PLAYER LOOKS THROUGH. The one declaration behind every reader of the live view
        // — both LOD ladders, the belt selector, the aim projection, the HUD reprojection — none of
        // which may infer "the player's view" from how many cameras happen to exist (`view`).
        PlayerView,
    ));
}

/// Free look: turn the camera from this frame's mouse delta. The one device-reading half of the
/// orbit camera, split out so it hangs on `PlayerInputSet` — with the cursor released the orbit
/// freezes while `orbit_camera` keeps the body following the tank.
fn orbit_look(
    camera: Single<&mut Transform, With<PlayerView>>,
    mouse_motion: Res<AccumulatedMouseMotion>,
    pivot: Res<TurretPivot>,
    tank: Query<(), (With<Tank>, With<Controlled>)>,
) {
    // Before spawn or between possessions there is no rig to anchor the view. Only mouse-look
    // freezes; placement continues following a controlled tank behind an open menu.
    if pivot.offset().is_none() || crate::tank::controlled_one(tank.single()).is_none() {
        return;
    }
    let mut transform = camera.into_inner();
    transform.rotation = orbit_rotation(transform.rotation, mouse_motion.delta);
}

/// The orbit's look law: `rotation` turned by one frame's mouse delta. Yaw and pitch are read back
/// from the rotation, so no orientation state is stored; the delta is already per-frame, so it is
/// not scaled by dt. Pitch stops just short of vertical, where euler angles hit gimbal lock.
pub(crate) fn orbit_rotation(rotation: Quat, mouse_delta: Vec2) -> Quat {
    let (yaw, pitch, _) = rotation.to_euler(EulerRot::YXZ);
    let yaw = yaw - mouse_delta.x * ORBIT_YAW_SENSITIVITY;
    let pitch = (pitch - mouse_delta.y * ORBIT_PITCH_SENSITIVITY).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0)
}

/// The orbit's placement law: the camera body on the line through `pivot` along the view axis
/// `forward`, `distance` behind it, pulled in by `ground` — the distance along a ray, capped at the
/// second argument, at which the ray meets the ground.
pub(crate) fn orbit_body(
    pivot: Vec3,
    forward: Dir3,
    distance: f32,
    ground: impl FnOnce(Ray3d, f32) -> f32,
) -> Vec3 {
    let back_ray = Ray3d::new(pivot, -forward);
    back_ray.get_point(ground(back_ray, distance))
}

fn orbit_camera(
    mut camera: Query<
        (&mut Transform, Option<&mut OrbitCamera>, &mut Projection),
        With<PlayerView>,
    >,
    spatial: SpatialQuery,
    tank: Query<&Transform, (With<Tank>, With<Controlled>, Without<PlayerView>)>,
    views: Query<Option<&TankViews>, With<Controlled>>,
    pivot: Res<TurretPivot>,
    mouse_scroll: Res<AccumulatedMouseScroll>,
    time: Res<Time>,
) {
    let (mut transform, orbit, mut projection) = camera
        .single_mut()
        .expect("the installed orbit camera has exactly one declared player view");
    let mut orbit =
        orbit.expect("the player camera carries OrbitCamera while orbit placement is active");

    // Restore the wide commander-view FOV when returning from the gunner optic (which narrows it).
    if let Projection::Perspective(p) = projection.as_mut() {
        p.fov = commander_fov(&views).unwrap_or(COMMANDER_FOV_BEFORE_BIND);
    }
    let (Some(turret_local), Some(tank_transform)) =
        (pivot.offset(), crate::tank::controlled_one(tank.single()))
    else {
        return;
    };

    // The camera's rotation is set by `orbit_look` (the device-reading half, gated on the cursor and
    // ordered `.before` this) — here we only read it to place the body, so the orbit stays frozen
    // behind the menu while the follow keeps tracking the tank.

    orbit.target_zoom =
        (orbit.target_zoom + mouse_scroll.delta.y * ORBIT_ZOOM_SPEED).clamp(0.0, 1.0);
    // Exponential easing makes the dolly's response independent of frame time.
    let ease = 1.0 - (-ORBIT_ZOOM_GLIDE * time.delta_secs()).exp();
    orbit.zoom += (orbit.target_zoom - orbit.zoom) * ease;

    // Share `orbit_pivot` with optic-exit re-aim.
    let pivot_point = orbit_pivot(tank_transform, turret_local);
    let distance = orbit.radius();
    transform.translation = orbit_body(pivot_point, transform.forward(), distance, |ray, max| {
        ground_distance(&spatial, ray, max)
    });
}

/// Re-aim the orbit camera through the committed point when leaving the gunner view.
///
/// Invariant: the orbit pivot, camera body, and committed point remain collinear. A fresh or newly
/// possessed tank has no keyed [`CommittedAim`], so the transition is a no-op.
fn reaim_orbit_on_optic_exit(
    mode: Res<SightMode>,
    committed: Res<CommittedAim>,
    controlled: Query<(Entity, &Rig), With<Controlled>>,
    tank: Query<&Transform, (With<Tank>, With<Controlled>, Without<PlayerView>)>,
    hull: Query<&GlobalTransform, With<Hull>>,
    pivot: Res<TurretPivot>,
    camera: Single<&mut Transform, With<PlayerView>>,
) {
    // Only the exit direction re-aims; entering the optic needs nothing (`place_optic_camera` owns the
    // pose outright while in it).
    if *mode != SightMode::ThirdPerson {
        return;
    }
    let Some((tank_entity, rig)) = crate::tank::controlled_one(controlled.single()) else {
        return;
    };
    let Some(local) = committed.get(tank_entity) else {
        return;
    };
    let (Some(turret_local), Some(tank_transform)) =
        (pivot.offset(), crate::tank::controlled_one(tank.single()))
    else {
        return;
    };
    let hull_transform = hull
        .get(rig.hull)
        .expect("a controlled rig's hull is constructed with its global pose");

    // The target uses the propagated hull pose while the pivot uses the current rendered root pose;
    // this view-only transition can therefore span one render frame while moving.
    let target = hull_transform.affine().transform_point3(local);
    let pivot_point = orbit_pivot(tank_transform, turret_local);
    let span = target - pivot_point;
    assert!(
        span.is_finite(),
        "a committed aim and the rendered pivot have finite poses"
    );
    if span == Vec3::ZERO {
        return; // A commitment exactly at the orbit pivot has no bearing to re-aim toward.
    }
    let direction = Dir3::new(span).expect("the finite, nonzero aim span defines a direction");
    camera.into_inner().look_to(direction, Vec3::Y);
}

/// The optic camera's pose and the true field its glass shows.
struct OpticPose {
    eye: Vec3,
    look: Dir3,
    up: Vec3,
    field: f32,
}

/// Look through the Gunner's sight: from its lens on the drawn gun, along the glass's axis turned
/// the authored share of the way toward the lay the player asks for ([`Laying::lead`]). So the
/// glass is centred while the gun is at rest, and the view leads it while it turns.
///
/// Up is the gun's own, so the picture rolls with the hull. `None` between possessions.
///
/// The optic's profile hides the player's own tank (`sight::apply_sight_camera_profile`), so
/// nothing of it stands before the lens.
///
/// [`Laying::lead`]: crate::aim::laying::Laying::lead
fn gunner_look(
    sight: DrawnSight,
    post: GunnerPost,
    committed: Res<CommittedAim>,
    ranging: Res<Ranging>,
) -> Option<OpticPose> {
    let sight = sight.pose()?;
    // Nothing to lead toward before a tank's first aim, nor with its turret gone.
    let intent = committed.get(sight.tank).zip(post.laying());
    let lead = intent.map_or(Quat::IDENTITY, |(point, laying)| {
        laying.lead(
            sight.hull.rotation.inverse() * sight.gun.rotation,
            point,
            ranging.range,
            crate::sight::look::get().gunner_blend.0,
        )
    });
    let facing = sight.gun.rotation * lead;
    Some(OpticPose {
        eye: sight.lens(),
        look: facing * sight.gunner.sight.axis(),
        up: facing * Vec3::Y,
        field: sight.gunner.instrument.field(),
    })
}

/// Park the (parentless) camera at the pose, writing both `Transform` (for next frame's
/// bookkeeping) and `GlobalTransform` (for *this* frame's render + HUD reprojection — propagation
/// already ran), and its lens.
fn place_optic_camera(
    In(pose): In<Option<OpticPose>>,
    mut camera: Query<(&mut Transform, &mut GlobalTransform, &mut Projection), With<PlayerView>>,
) {
    let (mut transform, mut global_transform, mut projection) = camera
        .single_mut()
        .expect("gunner placement requires exactly one player camera with its pose and projection");
    let Some(OpticPose {
        eye,
        look,
        up,
        field,
    }) = pose
    else {
        return;
    };
    assert!(
        eye.is_finite() && look.is_finite() && up.is_finite(),
        "the gun's optic pose is finite"
    );
    if let Projection::Perspective(lens) = projection.as_mut() {
        lens.fov = lens_fov(field, lens.aspect_ratio);
    }
    let pose = Transform::from_translation(eye).looking_to(look, up);
    *transform = pose;
    *global_transform = GlobalTransform::from(pose);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::damage::LaunchedTurret;
    use crate::firecontrol::{
        RangeTable,
        lay::{Lay, SightLine},
    };
    use crate::sight::instrument::Instrument;
    use crate::tank::{
        CommanderView, GunnerView, ServoIndex, ServoRest, ServoRole, ServoSpec, TankServos,
        shortest_angle,
    };
    use bevy::ecs::system::RunSystemOnce;

    fn optic_placement_world(cameras: usize) -> World {
        let mut world = World::new();
        world.init_resource::<CommittedAim>();
        world.init_resource::<Ranging>();
        for _ in 0..cameras {
            world.spawn((
                PlayerView,
                Transform::IDENTITY,
                GlobalTransform::IDENTITY,
                Projection::Perspective(PerspectiveProjection {
                    aspect_ratio: 16.0 / 9.0,
                    ..default()
                }),
            ));
        }
        world
    }

    /// The optic cannot silently leave the player without a view, even during possession gaps.
    #[test]
    #[should_panic(expected = "gunner placement requires exactly one player camera")]
    fn gunner_placement_requires_a_camera() {
        optic_placement_world(0)
            .run_system_once(gunner_look.pipe(place_optic_camera))
            .unwrap();
    }

    /// Two camera owners are a composition bug; the player's optic must not silently freeze.
    #[test]
    #[should_panic(expected = "gunner placement requires exactly one player camera")]
    fn gunner_placement_refuses_duplicate_cameras() {
        optic_placement_world(2)
            .run_system_once(gunner_look.pipe(place_optic_camera))
            .unwrap();
    }

    /// A valid camera can wait for possession without requiring a nonexistent rig's view.
    #[test]
    fn gunner_placement_allows_a_possession_gap() {
        optic_placement_world(1)
            .run_system_once(gunner_look.pipe(place_optic_camera))
            .unwrap();
    }

    /// The mark is laid by what the player sees, so the picture must be the drawn gun's own glass:
    /// from the lens, not the pivot, along the glass's axis, not the bore, rolled with the gun, and
    /// its true field over its share of the view's smaller side. The view leads the gun by the
    /// authored blend toward the lay asked for, both taken on the hull. With no aim yet, and in the
    /// game's damage model with the turret launched off a tank that had one, nothing leads it.
    ///
    /// Mutants: the true field written for the camera's own; a lead dropped, or worked from the gun's
    /// place in the world; the lost turret's servos asked for a lay.
    #[test]
    fn the_optic_looks_through_the_drawn_guns_own_glass() {
        // Fixture sight: lens and axis off the pivot and the bore.
        let sight = SightLine::new(
            Vec3::ZERO,
            Vec3::new(-0.4, 0.1, -0.2),
            Vec2::ZERO,
            1000.0,
            0.04,
        );
        const FIELD_DEG: f32 = 16.0;
        let round = RangeTable::test_fixed(0.01);
        // Fixture: a hull far from the origin, turned and rolled, and two lays on it.
        let hull_at = Transform::from_xyz(137.0, 4.0, -512.0).with_rotation(Quat::from_euler(
            EulerRot::YXZ,
            0.7,
            0.11,
            0.23,
        ));
        let drawn = Lay {
            yaw: 0.3,
            pitch: 0.02,
        };
        let asked = Lay {
            yaw: 0.35,
            pitch: 0.05,
        };
        let look = crate::sight::look::get();
        for (aimed, launched, share) in [
            (false, false, 0.0),
            (true, false, look.gunner_blend.0),
            (true, true, 0.0),
        ] {
            let mut world = optic_placement_world(1);
            let mut views = crate::tests::tank_views(COMMANDER_FOV_BEFORE_BIND);
            views.gunner = GunnerView::test(
                sight,
                Instrument::test(FIELD_DEG, 0.04_f32.to_degrees(), 4000.0),
                round.clone(),
            );
            let tank = world
                .spawn((
                    Controlled,
                    views,
                    Transform::IDENTITY,
                    TankServos::for_count(2),
                ))
                .id();
            let gun_at = hull_at * Transform::from_rotation(drawn.rotation());
            let mut node = |parent: Entity, at: Transform| {
                let pose = (Transform::IDENTITY, GlobalTransform::from(at));
                world.spawn((ChildOf(parent), pose)).id()
            };
            let hull = node(tank, hull_at);
            let turret = node(hull, gun_at);
            let gun = node(turret, gun_at);
            for (servo, role, slot) in [(turret, ServoRole::Yaw, 0), (gun, ServoRole::Pitch, 1)] {
                world.entity_mut(servo).insert((
                    ServoSpec::test_continuous(role, 1.0),
                    ServoRest(Quat::IDENTITY),
                    ServoIndex(slot),
                ));
            }
            world.entity_mut(tank).insert(Rig {
                hull,
                turret,
                gunner_yaw: turret,
                gun,
                muzzle: gun,
            });
            if aimed {
                let mark = sight.mark(asked, round.superelevation(0.0));
                let mut committed = world.resource_mut::<CommittedAim>();
                committed.set(tank, mark.get_point(900.0));
            }
            if launched {
                // What both launches take off the turret's node.
                world
                    .entity_mut(turret)
                    .remove::<(ChildOf, ServoIndex, ServoSpec)>()
                    .insert(LaunchedTurret);
            }
            world
                .run_system_once(gunner_look.pipe(place_optic_camera))
                .unwrap();

            let (camera, projection) = world
                .query_filtered::<(&GlobalTransform, &Projection), With<PlayerView>>()
                .single(&world)
                .unwrap();
            let led = Lay {
                yaw: drawn.yaw + share * (asked.yaw - drawn.yaw),
                pitch: drawn.pitch + share * (asked.pitch - drawn.pitch),
            };
            let facing = hull_at.rotation * led.rotation();
            let case = format!("aimed {aimed}, launched {launched}");
            // Slack: roundings of composed rotations, and of a place half a kilometre out.
            let off = camera.forward().distance(facing * *sight.axis());
            assert!(off < 1e-4, "{case}: the view looks {off} rad off");
            // The zero line crosses the gun by the lens's 0.4 m in a kilometre.
            assert!(camera.right().distance(facing * Vec3::X) < 1e-3, "{case}");
            assert!(
                camera.translation().distance(gun_at * sight.lens()) < 1e-3,
                "{case}"
            );
            let Projection::Perspective(lens) = projection else {
                panic!("the optic keeps its perspective");
            };
            // The view is wider than high, so its height is the smaller side.
            let span = (FIELD_DEG.to_radians() / 2.0).tan() / (lens.fov / 2.0).tan();
            assert!((span - look.optic_span_fraction.0).abs() < 1e-5, "{case}");
        }
    }

    /// Only a possession gap has no FOV; the camera must read the controlled rig's authored view.
    #[test]
    fn commander_fov_tracks_control_and_names_the_tankless_gap() {
        let mut world = World::new();
        let read = |views: Query<Option<&TankViews>, With<Controlled>>| commander_fov(&views);
        assert_eq!(world.run_system_once(read).unwrap(), None);
        // Fixture: an arbitrary admitted view, independent of any kind's sheet.
        let fov = 60_f32.to_radians();
        let views = TankViews {
            commander: CommanderView {
                fov,
                requires: Vec::new(),
            },
            ..crate::tests::tank_views(1.0)
        };
        let tank = world.spawn((Controlled, views)).id();
        assert_eq!(world.run_system_once(read).unwrap(), Some(fov));
        world.entity_mut(tank).remove::<Controlled>();
        assert_eq!(world.run_system_once(read).unwrap(), None);
    }

    /// A malformed controlled rig must not acquire pre-bind framing while input remains active.
    #[test]
    #[should_panic(expected = "a controlled tank carries its spawn-built TankViews")]
    fn commander_fov_refuses_a_controlled_tank_without_views() {
        let mut world = World::new();
        world.spawn(Controlled);
        world
            .run_system_once(|views: Query<Option<&TankViews>, With<Controlled>>| {
                commander_fov(&views)
            })
            .unwrap();
    }

    /// Declaring a player camera without orbit state must fail rather than freeze placement.
    #[test]
    #[should_panic(
        expected = "the player camera carries OrbitCamera while orbit placement is active"
    )]
    fn orbit_placement_requires_the_declared_cameras_orbit_state() {
        let mut app = App::new();
        app.init_resource::<avian3d::collider_tree::ColliderTrees>()
            .init_resource::<TurretPivot>()
            .init_resource::<AccumulatedMouseScroll>()
            .init_resource::<Time>()
            .add_systems(Update, orbit_camera);
        app.world_mut().spawn(PlayerView);
        app.update();
    }

    /// A possession write at the end of Update must reach every camera reader this frame. A
    /// capture in Update could precede that write and retain the previous construction's pivot.
    #[test]
    fn a_late_update_handoff_reaches_the_post_update_pivot() {
        let mut app = App::new();
        app.init_resource::<TurretPivot>()
            .init_resource::<SightMode>()
            .init_resource::<CommittedAim>();
        mount_pivot_tracking(&mut app);
        let mut rig = |height| {
            let root = app
                .world_mut()
                .spawn((
                    Transform::IDENTITY,
                    crate::tests::tank_views(COMMANDER_FOV_BEFORE_BIND),
                ))
                .id();
            let turret = app
                .world_mut()
                .spawn((ChildOf(root), Transform::from_xyz(0.0, height, 0.0)))
                .id();
            app.world_mut().entity_mut(root).insert(Rig {
                hull: root,
                turret,
                gunner_yaw: turret,
                gun: turret,
                muzzle: turret,
            });
            root
        };
        let old = rig(1.0); // FIXTURE DATA: different construction offsets, metres.
        let new = rig(5.0);
        app.world_mut().entity_mut(old).insert(Controlled);
        app.update();
        assert_eq!(
            app.world().resource::<TurretPivot>().offset(),
            Some(Vec3::Y)
        );
        app.add_systems(
            Update,
            (move |mut commands: Commands| {
                commands.entity(old).remove::<Controlled>();
                commands.entity(new).insert(Controlled);
            })
            .after(capture_turret_pivot),
        );
        app.update();
        assert_eq!(
            app.world().resource::<TurretPivot>().offset(),
            Some(Vec3::Y * 5.0)
        );
    }

    /// Camera anchoring belongs to the currently possessed construction, and must be cleared in
    /// the tankless gap. Reusing the first tank's offset breaks respawn on a different rig.
    #[test]
    fn the_orbit_pivot_follows_possession_and_clears_between_tanks() {
        let mut app = App::new();
        app.init_resource::<TurretPivot>()
            .add_systems(Update, capture_turret_pivot);
        let root = app
            .world_mut()
            .spawn((
                Controlled,
                Transform::IDENTITY,
                crate::tests::tank_views(COMMANDER_FOV_BEFORE_BIND),
            ))
            .id();
        let turret = app
            .world_mut()
            .spawn((Transform::from_xyz(0.0, 2.0, 0.0), ChildOf(root)))
            .id();
        app.world_mut().entity_mut(root).insert(Rig {
            hull: root,
            turret,
            gunner_yaw: turret,
            gun: turret,
            muzzle: turret,
        });
        app.update();
        assert_eq!(
            app.world().resource::<TurretPivot>().offset(),
            Some(Vec3::Y * 2.0)
        );
        app.world_mut().entity_mut(root).remove::<Controlled>();
        app.update();
        assert_eq!(app.world().resource::<TurretPivot>().offset(), None);
        let other = app
            .world_mut()
            .spawn((
                Controlled,
                Transform::IDENTITY,
                crate::tests::tank_views(COMMANDER_FOV_BEFORE_BIND),
            ))
            .id();
        let turret = app
            .world_mut()
            .spawn((Transform::from_xyz(1.0, 4.0, 0.0), ChildOf(other)))
            .id();
        app.world_mut().entity_mut(other).insert(Rig {
            hull: other,
            turret,
            gunner_yaw: turret,
            gun: turret,
            muzzle: turret,
        });
        app.update();
        assert_eq!(
            app.world().resource::<TurretPivot>().offset(),
            Some(Vec3::new(1.0, 4.0, 0.0))
        );
        app.world_mut().entity_mut(other).remove::<Controlled>();
        app.world_mut().entity_mut(root).insert(Controlled);
        app.update();
        assert_eq!(
            app.world().resource::<TurretPivot>().offset(),
            Some(Vec3::Y * 2.0)
        );
    }

    /// A duplicate control owner must fail, because treating it as a tankless gap would silently
    /// freeze input and the camera while leaving ambiguous ownership alive.
    #[test]
    #[should_panic(expected = "a player controls at most one tank")]
    fn duplicate_control_is_not_a_tankless_camera_state() {
        let mut app = App::new();
        app.init_resource::<TurretPivot>()
            .add_systems(Update, capture_turret_pivot);
        for _ in 0..2 {
            app.world_mut().spawn((
                Controlled,
                crate::tests::tank_views(COMMANDER_FOV_BEFORE_BIND),
                Rig {
                    hull: Entity::PLACEHOLDER,
                    turret: Entity::PLACEHOLDER,
                    gunner_yaw: Entity::PLACEHOLDER,
                    gun: Entity::PLACEHOLDER,
                    muzzle: Entity::PLACEHOLDER,
                },
            ));
        }
        app.update();
    }

    /// The placement law: the body sits `distance` behind the pivot along the view axis, unless the
    /// ground is nearer along that ray.
    #[test]
    fn the_orbit_body_sits_behind_the_pivot_unless_the_ground_is_nearer() {
        let pivot = Vec3::new(3.0, 4.0, -2.0);
        let forward = Dir3::new(Vec3::new(0.2, -0.3, -1.0)).unwrap();
        let free = orbit_body(pivot, forward, ORBIT_FAR, |_, max| max);
        assert!((free - (pivot - *forward * ORBIT_FAR)).length() < 1e-4);
        let obstruction = ORBIT_FAR * 0.5; // Fixture: the ground lies halfway to the free camera.
        let pulled = orbit_body(pivot, forward, ORBIT_FAR, |_, max| max.min(obstruction));
        assert!((pulled.distance(pivot) - obstruction).abs() < 1e-4);
    }

    /// The look law turns yaw and pitch by the delta and stops pitch short of vertical.
    #[test]
    fn the_orbit_look_clamps_pitch() {
        let turned = orbit_rotation(Quat::IDENTITY, Vec2::new(-100.0, 0.0));
        let (yaw, pitch, _) = turned.to_euler(EulerRot::YXZ);
        assert!(
            shortest_angle(yaw - 100.0 * ORBIT_YAW_SENSITIVITY).abs() < 1e-5 && pitch.abs() < 1e-5
        );
        let up = orbit_rotation(
            Quat::IDENTITY,
            Vec2::new(0.0, -2.0 * PITCH_LIMIT / ORBIT_PITCH_SENSITIVITY),
        );
        let (_, pitch, _) = up.to_euler(EulerRot::YXZ);
        assert!((pitch - PITCH_LIMIT).abs() < 1e-4);
    }
}
