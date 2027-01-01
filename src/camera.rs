//! The game's damage-model view: camera transform kernels.
//!
//! The game's third-person orbit camera provides free-aim look and scroll-to-zoom dolly, and gets out
//! of the way of what hides the tank ([`clearance`]). Both move it on one [`Path`]: in along the look,
//! and over its last stretch down to the commander's eyes, out of their hatch. The camera is also the
//! aiming device: the aim is picked past the centre it turns about ([`OrbitCamera::past_centre`]), and as
//! that slides over the bend, the look turns by the parallax alone, so that the aim stays under the mark
//! ([`held_on`]). [`free_fly_transform`] is the shared pure transform kernel behind the dev sandboxes'
//! distinct ECS adapters.
//!
//! # Who writes the player's camera, and when (`PostUpdate`)
//!
//! One writer of the [`PlayerView`] camera's pose, lens and profile at a time:
//!
//! * the player's own: [`orbit_look`] then [`orbit_eye`] ([`OrbitCameraSet`]) in third person,
//!   `gunner_look` into `place_optic_camera` ([`GunnerCameraPlaced`]) in the optic;
//! * a captor, while [`CameraCaptive`] holds (the kill cam's lesson and killer beats): its writer
//!   runs in [`CaptiveCameraPlaced`] and all three of the player's stand aside.
//!
//! Every writer's edges, which anything reading the camera in the frame relies on:
//!
//! * a pose written as `Transform` runs after `PhysicsSystems::Writeback` (it reads the tank's
//!   pose) and before `TransformSystems::Propagate`; the gunner's, written as `GlobalTransform`
//!   after propagation, runs before `VisibilitySystems::UpdateFrusta`;
//! * every lens (`Projection`) writer runs before `CameraUpdateSystems`, where bevy derives the
//!   projection matrices;
//! * a profile ([`CameraProfile`](crate::render_policy::CameraProfile)) is resolved into
//!   `RenderLayers` after [`CaptiveCameraPlaced`] (`render_policy`), so a captor's profile draws on
//!   the frame it is set.

use std::sync::Arc;

use avian3d::prelude::PhysicsSystems;
use bevy::camera::visibility::VisibilitySystems;
use bevy::camera::{CameraProjection, CameraUpdateSystems, Hdr};
use bevy::ecs::query::QueryData;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;

use crate::aim::CommittedAim;
use crate::aim::laying::GunnerPost;
use crate::fill::ShownFill;
use crate::firecontrol::Ranging;
use crate::near_blur::Pupil;
use crate::settings::Settings;
use crate::sight::glass::{DrawnSight, lens_fov};
use crate::sight::instrument::Instrument;
use crate::sight::{SightMode, in_gunner, in_third_person};
use crate::state::{GameplaySet, PlayerInputSet};
use crate::tank::{CommanderView, Controlled, Hull, Rig, Tank, TankViews};
use crate::view::PlayerView;

mod clearance;

use clearance::{Path, Room, Surroundings};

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

/// The orbit's state on the camera entity. Scroll sets `target_zoom`; `zoom` eases toward it for a
/// smooth dolly. 0 = out (far), 1 = in (at the commander's eyes).
#[derive(Component, Default)]
pub(crate) struct OrbitCamera {
    zoom: f32,
    target_zoom: f32,
    /// `None` before it has stood behind a tank.
    room: Option<Room>,
    /// How far behind its centre ([`Path::centre`]) [`orbit_eye`] last put it (m).
    behind: f32,
    /// How far that centre stood off [`orbit_pivot`].
    slid: Vec3,
}

impl OrbitCamera {
    /// The orbit radius the player's zoom sets: the farthest behind its centre that [`orbit_eye`] places
    /// the camera. Zoom stays in 0..=1, so `ORBIT_FAR` is an upper bound.
    pub(crate) fn radius(&self) -> f32 {
        ORBIT_FAR * (1.0 - self.zoom)
    }

    /// Of `look`, the line of sight from this camera through the view's middle, what lies past the
    /// orbit's centre. The aim is picked on it: nothing between the camera and its tank takes the aim's
    /// place, and it is the same wherever on that line the camera stands.
    pub(crate) fn past_centre(&self, look: Ray3d) -> Ray3d {
        Ray3d::new(look.get_point(self.behind), look.direction)
    }
}

#[cfg(test)]
impl OrbitCamera {
    /// Standing `behind` (m) its centre.
    pub(crate) fn standing(behind: f32) -> Self {
        Self {
            behind,
            ..default()
        }
    }
}

/// The share of the way an exponential easing of `per_s` goes in `dt` seconds, the same at any frame
/// rate.
fn eased(per_s: f32, dt: f32) -> f32 {
    1.0 - (-per_s * dt).exp()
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

/// The orbit pivot in world space: the turret's place on the tank ([`CommanderView::pivot`]), lifted
/// a little.
/// THE point the camera body is placed from ([`orbit_eye`]) and the optic-exit re-aim aims from
/// ([`reaim_orbit_on_optic_exit`]) — one formula, because the re-aim's collinearity guarantee
/// (pivot, camera body, committed point on one line) holds only if it reconstructs exactly the
/// pivot the body placement will use.
pub(crate) fn orbit_pivot(tank_transform: &Transform, turret_local: Vec3) -> Vec3 {
    tank_transform.transform_point(turret_local) + Vec3::Y * PIVOT_LIFT
}

pub fn plugin(app: &mut App) {
    // The camera's `Pupil`, mounted by the module that spawns it.
    app.add_plugins(crate::near_blur::plugin);
    app.init_resource::<CameraCaptive>()
        .init_resource::<ShownFill>()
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
            orbit_eye
                .pipe(place_orbit_camera)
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
            // It turns the camera for this frame's look and placement.
            reaim_orbit_on_optic_exit
                .run_if(resource_changed::<SightMode>)
                .in_set(GameplaySet)
                .before(orbit_look)
                .before(OrbitCameraSet)
                .before(CaptiveCameraPlaced),
        )
        .add_systems(
            PostUpdate,
            // Input rotation is gated separately; placement must consume this frame's rotation.
            orbit_look
                .run_if(in_third_person)
                .run_if(camera_free)
                .in_set(GameplaySet)
                .in_set(PlayerInputSet)
                .before(OrbitCameraSet)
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
}

/// The controlled tank's Commander view; absent before spawn or during a possession gap.
pub(crate) fn commander_view<'a>(
    views: &'a Query<Option<&TankViews>, With<Controlled>>,
) -> Option<&'a CommanderView> {
    crate::tank::controlled_one(views.single()).map(|views| {
        &views
            .expect("a controlled tank carries its spawn-built TankViews")
            .commander
    })
}

/// What every camera that fills the window draws through. One bundle, because a mesh's pipeline is
/// built for the view it is drawn in: what the warm-up draws in the player's view, a view of the
/// same bundle finds built. `settings` gives a view its rows as it is spawned, and
/// `settings::apply_settings` each change after that.
pub(crate) fn window_view(settings: Settings) -> impl Bundle {
    (
        Camera3d::default(),
        settings.msaa.to_msaa(),
        // Tracer emissive values require HDR and bloom to produce the intended highlight.
        Hdr,
        Bloom {
            max_mip_dimension: settings.bloom.max_mip_dimension(),
            ..Bloom::NATURAL
        },
        // Copied from this camera's main pass rather than drawn by a prepass, for the readers that
        // `scene_depth` names: without it every sprite is hard-edged.
        crate::scene_depth::MainPassDepth,
    )
}

pub(crate) fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        // The shipped rows: the player's are written before it first draws.
        window_view(Settings::default()),
        Transform::from_translation(Vec3::from_array(INITIAL_EYE))
            .looking_at(Vec3::from_array(INITIAL_LOOK), Vec3::Y),
        OrbitCamera::default(),
        // WHAT THIS CAMERA DRAWS. The player's camera starts in the commander view, which sees
        // the world AND the body it is riding, in the sight too. See `render_policy`.
        crate::render_policy::CameraProfile::Battlefield,
        // WHAT THIS CAMERA HEARS: the one listener every placed sound pans and fades against.
        #[cfg(feature = "audio")]
        crate::sfx::listener(),
        // WHAT THE PLAYER LOOKS THROUGH. The one declaration behind every reader of the live view
        // — both LOD ladders, the belt selector, the aim projection, the HUD reprojection — none of
        // which may infer "the player's view" from how many cameras happen to exist (`view`).
        PlayerView,
    ));
}

/// Free look: turn the camera from this frame's mouse delta. The one device-reading half of the
/// orbit camera, split out so it hangs on `PlayerInputSet` — with the cursor released the orbit
/// freezes while [`orbit_eye`] keeps the body following the tank.
fn orbit_look(
    mut camera: Query<&mut Transform, With<PlayerView>>,
    mouse_motion: Res<AccumulatedMouseMotion>,
    settings: Res<Settings>,
    tank: Query<(), (With<Tank>, With<Controlled>)>,
) {
    // Before spawn or between possessions there is no tank to anchor the view. Only mouse-look
    // freezes; placement continues following a controlled tank behind an open menu.
    if crate::tank::controlled_one(tank.single()).is_none() {
        return;
    }
    let mut transform = camera
        .single_mut()
        .expect("the installed orbit camera has exactly one declared player view");
    let hand = mouse_motion.delta * settings.camera_mouse_speed.factor();
    transform.rotation = orbit_rotation(transform.rotation, hand);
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

/// How the player's camera sees: its lens, and the pupil behind it. Each writer of the camera says it
/// whole, so nothing of the sight stays behind when the player leaves it.
#[derive(QueryData)]
#[query_data(mutable)]
pub(crate) struct Eye {
    projection: &'static mut Projection,
    pupil: &'static mut Pupil,
}

impl EyeItem<'_, '_> {
    /// The picture from outside, of the vertical field `fov`: sharp from the lens on.
    pub(crate) fn unaided(&mut self, fov: f32) -> &PerspectiveProjection {
        self.see(fov, PerspectiveProjection::default().near, Pupil::PINHOLE)
    }

    /// A gunner's eye behind `instrument`, looking past the muzzle, `muzzle_m` off: what stands nearer
    /// is soft, and the sight's own tube, nearer still, is not drawn.
    fn through(&mut self, instrument: &Instrument, muzzle_m: f32) {
        let look = crate::sight::look::get();
        let fov = lens_fov(instrument.field(), self.lens().aspect_ratio);
        let pupil = Pupil {
            width_m: look.eye_pupil_m() * instrument.magnification(),
            past_m: muzzle_m,
        };
        self.see(fov, look.optic_near_m.0, pupil);
    }

    fn see(&mut self, fov: f32, near: f32, pupil: Pupil) -> &PerspectiveProjection {
        self.pupil.set_if_neq(pupil);
        let lens = self.lens();
        (lens.fov, lens.near) = (fov, near);
        lens
    }

    fn lens(&mut self) -> &mut PerspectiveProjection {
        let Projection::Perspective(lens) = &mut *self.projection else {
            panic!("every writer of the player camera's projection keeps it a perspective one");
        };
        lens
    }
}

/// How large the eye is: the radius (m) of the ball about it that holds the whole near plane. The
/// picture begins there, so the player sees through whatever comes nearer.
pub(crate) fn eye_ball(lens: &PerspectiveProjection) -> f32 {
    // The near plane's corners come first, all as far from the eye.
    let [corner, ..] = lens.get_frustum_corners(-lens.near, -lens.far);
    corner.length()
}

/// The kill cam's placement law: the camera body on the line through `pivot` along the view axis
/// `forward`, `distance` behind it, pulled in by `ground` — how far along a ray, capped at the second
/// argument, the [`eye_ball`] goes before it touches the ground.
pub(crate) fn orbit_body(
    pivot: Vec3,
    forward: Dir3,
    distance: f32,
    ground: impl FnOnce(Ray3d, f32) -> f32,
) -> Vec3 {
    let back_ray = Ray3d::new(pivot, -forward);
    back_ray.get_point(ground(back_ray, distance))
}

/// `look`, turned as its centre has `slid` so that what it has under its mark stays there: the `aim`, told
/// from where the centre stood. An aim nearer than [`AIM_HELD_FROM`] over the ground is taken for one that
/// far off: close before a wall, holding the place on it would swing the look about.
fn held_on(aim: Vec3, look: Quat, slid: Vec3) -> Quat {
    let forward = look * Vec3::NEG_Z;
    // The look keeps off the vertical ([`PITCH_LIMIT`]).
    let far = (forward.dot(aim)).max(AIM_HELD_FROM / forward.xz().length());
    Transform::IDENTITY
        .looking_to(forward * far - slid, Vec3::Y)
        .rotation
}

/// Give the outside camera its lens, and tell its pose this frame: as far back on its path as the
/// player's zoom sets and [`clearance`] allows. `None` without a tank to stand behind.
///
/// Its rotation is [`orbit_look`]'s (the device-reading half, gated on the cursor and ordered before
/// this), turned by the parallax alone ([`held_on`]), so the orbit stays frozen behind the menu while
/// the follow keeps tracking the tank.
fn orbit_eye(
    mut camera: Query<(&Transform, Option<&mut OrbitCamera>, Eye), With<PlayerView>>,
    mut surroundings: Surroundings,
    tank: Query<(Entity, &Transform), (With<Tank>, With<Controlled>)>,
    views: Query<Option<&TankViews>, With<Controlled>>,
    mode: Res<SightMode>,
    committed: Res<CommittedAim>,
    mouse_scroll: Res<AccumulatedMouseScroll>,
    time: Res<Time>,
) -> Option<Transform> {
    let (transform, orbit, mut eye) = camera
        .single_mut()
        .expect("the installed orbit camera has exactly one declared player view");
    let mut orbit =
        orbit.expect("the player camera carries OrbitCamera while orbit placement is active");

    let view = commander_view(&views);
    let lens = eye.unaided(view.map_or(COMMANDER_FOV_BEFORE_BIND, |view| view.fov));
    let (view, (tank, tank_transform)) = view.zip(crate::tank::controlled_one(tank.single()))?;

    let dt = time.delta_secs();
    orbit.target_zoom =
        (orbit.target_zoom + mouse_scroll.delta.y * ORBIT_ZOOM_SPEED).clamp(0.0, 1.0);
    orbit.zoom += (orbit.target_zoom - orbit.zoom) * eased(ORBIT_ZOOM_GLIDE, dt);

    let path = Path {
        // Shared with the optic-exit re-aim.
        pivot: orbit_pivot(tank_transform, view.pivot),
        eyes: surroundings.eyes(tank, view),
        back: transform.back(),
        ball: eye_ball(lens),
    };
    let met = surroundings.along(tank, path);
    // Behind another tank, and back out of the sight, the camera cuts to where it may stand.
    let mut room = (orbit.room)
        .filter(|room| room.tank == tank && !mode.is_changed())
        .unwrap_or_else(|| Room::new(tank, met.way));
    room.follow(&met, dt);
    orbit.behind = met.stand(orbit.radius().min(room.back));
    orbit.room = Some(room);

    let centre = path.centre(orbit.behind);
    let slid = centre - path.pivot;
    let was = std::mem::replace(&mut orbit.slid, slid);
    let mut look = transform.rotation;
    // Nothing is under the mark before a tank's first aim.
    if slid != was
        && let Some(aim) = committed.get(tank)
    {
        let aim = surroundings.on_hull(tank, aim) - (path.pivot + was);
        look = held_on(aim, look, slid - was);
    }
    let stands = centre + look * (Vec3::Z * orbit.behind);
    Some(Transform::from_translation(stands).with_rotation(look))
}

fn place_orbit_camera(
    In(pose): In<Option<Transform>>,
    camera: Single<&mut Transform, With<PlayerView>>,
) {
    if let Some(pose) = pose {
        *camera.into_inner() = pose;
    }
}

/// Re-aim the orbit camera through the committed point when leaving the gunner view.
///
/// Invariant: the look leaves here from the orbit pivot through the committed point, and the placement
/// holds that point as its centre slides off the pivot ([`held_on`]). A fresh or newly possessed tank has
/// no keyed [`CommittedAim`], so the transition is a no-op.
fn reaim_orbit_on_optic_exit(
    mode: Res<SightMode>,
    committed: Res<CommittedAim>,
    controlled: Query<(Entity, &Rig), With<Controlled>>,
    tank: Query<&Transform, (With<Tank>, With<Controlled>, Without<PlayerView>)>,
    hull: Query<&GlobalTransform, With<Hull>>,
    views: Query<Option<&TankViews>, With<Controlled>>,
    camera: Single<(&mut Transform, &mut OrbitCamera), With<PlayerView>>,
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
    let (Some(view), Some(tank_transform)) = (
        commander_view(&views),
        crate::tank::controlled_one(tank.single()),
    ) else {
        return;
    };
    let hull_transform = hull
        .get(rig.hull)
        .expect("a controlled rig's hull is constructed with its global pose");

    // The target uses the propagated hull pose while the pivot uses the current rendered root pose;
    // this view-only transition can therefore span one render frame while moving.
    let target = hull_transform.affine().transform_point3(local);
    let pivot_point = orbit_pivot(tank_transform, view.pivot);
    let span = target - pivot_point;
    assert!(
        span.is_finite(),
        "a committed aim and the rendered pivot have finite poses"
    );
    if span == Vec3::ZERO {
        return; // A commitment exactly at the orbit pivot has no bearing to re-aim toward.
    }
    let direction = Dir3::new(span).expect("the finite, nonzero aim span defines a direction");
    let (mut camera, mut orbit) = camera.into_inner();
    camera.look_to(direction, Vec3::Y);
    orbit.slid = Vec3::ZERO;
}

/// The optic camera's pose and the instrument it looks through.
struct OpticPose {
    eye: Vec3,
    look: Dir3,
    up: Vec3,
    instrument: Arc<Instrument>,
    /// How far off the gun's muzzle stands. Relies on no part of the own tank in the glass standing
    /// deeper: it would turn from soft to sharp there.
    muzzle_m: f32,
}

/// Look through the Gunner's sight: from its lens on the drawn gun, along the glass's axis turned
/// the authored share of the way toward the lay the player asks for ([`Laying::lead`]). So the
/// glass is centred while the gun is at rest, and the view leads it while it turns.
///
/// Up is the gun's own, so the picture rolls with the hull. `None` between possessions.
///
/// The player's own tank is in the picture, soft as a near thing is ([`Eye`]): the barrel beside the
/// glass, which recoils there and leads or trails the view as the gun turns.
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
    let eye = sight.lens();
    Some(OpticPose {
        eye,
        look: facing * sight.gunner.sight.axis(),
        up: facing * Vec3::Y,
        instrument: sight.gunner.instrument.clone(),
        // Not its depth, a little less: the muzzle's rim stands deeper than its middle when the view
        // leads the gun.
        muzzle_m: sight.muzzle.distance(eye),
    })
}

/// Park the (parentless) camera at the pose, writing both `Transform` (for next frame's
/// bookkeeping) and `GlobalTransform` (for *this* frame's render + HUD reprojection — propagation
/// already ran), and its lens.
fn place_optic_camera(
    In(pose): In<Option<OpticPose>>,
    mut camera: Query<(&mut Transform, &mut GlobalTransform, Eye), With<PlayerView>>,
) {
    let (mut transform, mut global_transform, mut seeing) = camera
        .single_mut()
        .expect("gunner placement requires exactly one player camera with its pose and projection");
    let Some(OpticPose {
        eye,
        look,
        up,
        instrument,
        muzzle_m,
    }) = pose
    else {
        return;
    };
    assert!(
        eye.is_finite() && look.is_finite() && up.is_finite() && muzzle_m.is_finite(),
        "the gun's optic pose is finite"
    );
    seeing.through(&instrument, muzzle_m);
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
    use crate::settings::MouseSpeedPercent;
    use crate::tank::{
        GunnerView, ServoIndex, ServoRest, ServoRole, ServoSpec, TankServos, rig_world_pose,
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

    /// In the sight the pupil stands at the lens as many times wider as the glass magnifies, softens
    /// nothing beyond the muzzle, and the sight's own tube is cut off; back outside all is as before,
    /// sharp and drawn from near on.
    /// Mutants: the eye's bare pupil; the muzzle's distance not handed on; a view that stays soft, or
    /// cut off, when the player leaves the sight.
    #[test]
    fn near_things_are_soft_in_the_sight_alone() {
        let mut world = optic_placement_world(1);
        let mut eyes = world.query_filtered::<Eye, With<PlayerView>>();
        let mut eye = eyes.single_mut(&mut world).unwrap();
        let near = eye.unaided(1.0).near;
        assert_eq!(*eye.pupil, Pupil::PINHOLE);

        let (glass, look) = (Instrument::threaded(), crate::sight::look::get());
        eye.through(&glass, 3.0);
        assert!(glass.magnification() > 1.0);
        let pupil = Pupil {
            width_m: look.eye_pupil_m() * glass.magnification(),
            past_m: 3.0,
        };
        assert_eq!(*eye.pupil, pupil);
        assert_eq!(eye.lens().near, look.optic_near_m.0);

        let lens = eye.unaided(1.0);
        assert_eq!((lens.fov, lens.near), (1.0, near));
        assert_eq!(*eye.pupil, Pupil::PINHOLE);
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
    /// place in the world; the lost turret's servos asked for a lay; what is soft ended by the bore's
    /// length instead of the way from the lens.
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
            let muzzle = node(gun, gun_at * Transform::from_xyz(0.0, 0.0, -4.0));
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
                muzzle,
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

            let (camera, projection, pupil) = world
                .query_filtered::<(&GlobalTransform, &Projection, &Pupil), With<PlayerView>>()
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
            // The muzzle is the last thing drawn soft.
            let off = camera
                .translation()
                .distance(gun_at * Vec3::new(0.0, 0.0, -4.0));
            assert!((off - pupil.past_m).abs() < 1e-3, "{case}");
        }
    }

    /// Only a possession gap has no FOV; the camera must read the controlled rig's authored view.
    #[test]
    fn commander_fov_tracks_control_and_names_the_tankless_gap() {
        let mut world = World::new();
        let read = |views: Query<Option<&TankViews>, With<Controlled>>| {
            commander_view(&views).map(|view| view.fov)
        };
        assert_eq!(world.run_system_once(read).unwrap(), None);
        // Fixture: an arbitrary admitted view, independent of any kind's sheet.
        let fov = 60_f32.to_radians();
        let views = TankViews {
            commander: CommanderView {
                fov,
                pivot: Vec3::ZERO,
                eyes: Vec3::ZERO,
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
                commander_view(&views).map(|view| view.fov)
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
            .init_resource::<AccumulatedMouseScroll>()
            .init_resource::<Time>()
            .init_resource::<ShownFill>()
            .init_resource::<SightMode>()
            .init_resource::<CommittedAim>()
            .add_systems(Update, orbit_eye.pipe(place_orbit_camera));
        app.world_mut().spawn(PlayerView);
        app.update();
    }

    /// The orbit turns about the place the controlled tank's turret was built at. In the game's damage
    /// model a turret can be launched off its tank, and the player may take that tank over; its turret
    /// then hangs on no tank. Mutants: a place read from the live hierarchy, which has none to give;
    /// another node's place.
    #[test]
    fn the_orbit_turns_about_where_the_turret_was_built() {
        let mut world = World::new();
        world.init_resource::<avian3d::collider_tree::ColliderTrees>();
        world.init_resource::<AccumulatedMouseScroll>();
        world.init_resource::<Time>();
        world.init_resource::<ShownFill>();
        world.init_resource::<SightMode>();
        world.init_resource::<CommittedAim>();
        let camera = world
            .spawn((
                PlayerView,
                OrbitCamera::default(),
                Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, 0.4, -0.2, 0.0)),
                Projection::default(),
            ))
            .id();
        // Fixture: a tank turned, off the world's origin.
        let at = Transform::from_xyz(40.0, 2.0, -70.0).with_rotation(Quat::from_rotation_y(0.6));
        let tank = crate::kind::fixture().spawn(&mut world.commands(), (Controlled, at));
        world.flush();
        let turret = world.get::<Rig>(tank).unwrap().turret;
        let (built, _) = world
            .run_system_once(move |parents: Query<&ChildOf>, locals: Query<&Transform>| {
                rig_world_pose(turret, tank, at.translation, at.rotation, &parents, &locals)
            })
            .unwrap()
            .expect("a fresh tank's turret hangs on it");
        (world.entity_mut(turret))
            .remove::<ChildOf>()
            .insert(LaunchedTurret);

        (world.run_system_once(orbit_eye.pipe(place_orbit_camera))).unwrap();
        let body = world.get::<Transform>(camera).unwrap();
        let centre = body.translation + ORBIT_FAR * *body.forward();
        let off = centre.distance(built + Vec3::Y * PIVOT_LIFT);
        // Slack: `f32` roundings at a hundred metres from the origin.
        assert!(off < 1e-3, "the orbit turns about a place {off} m off");
    }

    /// A duplicate control owner must fail, because treating it as a tankless gap would silently
    /// freeze input and the camera while leaving ambiguous ownership alive.
    #[test]
    #[should_panic(expected = "a player controls at most one tank")]
    fn duplicate_control_is_not_a_tankless_camera_state() {
        let mut world = World::new();
        for _ in 0..2 {
            world.spawn((
                Controlled,
                crate::tests::tank_views(COMMANDER_FOV_BEFORE_BIND),
            ));
        }
        world
            .run_system_once(|views: Query<Option<&TankViews>, With<Controlled>>| {
                commander_view(&views).map(|view| view.fov)
            })
            .unwrap();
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

    /// The camera turns by its own mouse speed. Mutants: a look that ignores the player's setting,
    /// and one that reads the sight's.
    #[test]
    fn the_orbit_look_follows_the_cameras_mouse_speed() {
        let mut world = World::new();
        // Fixture: two speeds apart from each other and from the shipped one.
        world.insert_resource(Settings {
            camera_mouse_speed: MouseSpeedPercent(200),
            sight_mouse_speed: MouseSpeedPercent(50),
            ..default()
        });
        let delta = Vec2::new(-100.0, 0.0);
        world.insert_resource(AccumulatedMouseMotion { delta });
        world.spawn((Tank, Controlled));
        let camera = world.spawn((PlayerView, Transform::IDENTITY)).id();
        world.run_system_once(orbit_look).unwrap();
        let turned = world.get::<Transform>(camera).unwrap().rotation;
        assert_eq!(turned, orbit_rotation(Quat::IDENTITY, delta * 2.0));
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
