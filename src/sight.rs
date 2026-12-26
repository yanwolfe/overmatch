//! The game's damage-model view: gunner sight input and aim-point commitment.
//!
//! The presentation half — every HUD widget that draws the sight picture — lives behind
//! [`reticle`], which this module mounts and otherwise touches only to raise a [`Toast`].

#[expect(dead_code, reason = "no plate is drawn from it yet")]
pub(crate) mod instrument;
pub(crate) mod look;
mod reticle;

use avian3d::prelude::SpatialQuery;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::prelude::*;

use crate::aim::laying::GunnerPost;
use crate::aim::{AimCommit, CommittedAim, MAX_RANGE, aim_distance};
use crate::command::{AimIntent, TankCommand, TankDeviceSet, gather_commands};
use crate::damage::ControlledTank;
use crate::firecontrol::Ranging;
use crate::flow::MatchResourceExt;
use crate::render_policy::{CameraProfile, VisualScope};
use crate::state::{GameplaySet, PlayerInputSet};
use crate::tank::{Controlled, Tank, TankViews, ViewKind};

use reticle::Toast;

/// Whether the controlled tank's `kind` view is usable — its authored `requires` met (a knocked-out
/// gunner closes the optic, a knocked-out commander closes third-person). No controlled tank
/// before spawn or between possessions means neither view is available.
fn view_available(
    controlled: &ControlledTank,
    views: &Query<&TankViews, With<Controlled>>,
    kind: ViewKind,
) -> bool {
    crate::tank::controlled_one(views.single())
        .is_some_and(|views| controlled.meets(views.requires(kind)))
}

/// Which view the player is in. Default is the third-person commander view.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum SightMode {
    #[default]
    ThirdPerson,
    Gunner,
}

/// Ordering anchor for systems reacting to a sight-mode change in the same frame.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SightToggled;

/// Run condition: the gunner optic is active AND the gunner is alive (otherwise the view is dark
/// and the player gets a prompt to switch).
pub fn in_gunner(mode: Res<SightMode>) -> bool {
    *mode == SightMode::Gunner
}

/// Run condition: the free third-person view is active AND the commander is alive.
pub fn in_third_person(mode: Res<SightMode>) -> bool {
    *mode == SightMode::ThirdPerson
}

/// Fixture: endpoints and interior blend fractions for the optic's geometric invariants.
#[cfg(test)]
pub(crate) const BLEND_SAMPLES: [f32; 6] = [0.0, 0.35, 0.5, 0.65, 0.8, 1.0];

/// Hull-local unit direction for a `(yaw, pitch)` sight bearing, for the camera-placement systems
/// (`camera.rs`). Yaw is about hull up (0 = forward, +left), pitch is elevation.
pub fn hull_local_dir(yaw: f32, pitch: f32) -> Vec3 {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    Vec3::new(-sy * cp, sp, -cy * cp)
}

/// Inverse of [`hull_local_dir`]: recover `(yaw, pitch)` from a hull-local direction.
pub fn yaw_pitch_of(dir: Vec3) -> (f32, f32) {
    (
        (-dir.x).atan2(-dir.z),
        dir.y.atan2((dir.x * dir.x + dir.z * dir.z).sqrt()),
    )
}

pub fn plugin(app: &mut App) {
    app.init_match_resource::<SightMode>()
        // Every HUD widget the sight draws, and the systems that keep them in step. The presentation
        // half orders itself against `toggle_sight` below.
        .add_plugins(reticle::plugin)
        .add_systems(
            Update,
            // Only the Lshift view toggle is player input (gated on the cursor); the overlay, toast,
            // and range readout are presentation and keep updating with the cursor free.
            toggle_sight
                .in_set(PlayerInputSet)
                .in_set(TankDeviceSet)
                .in_set(SightToggled)
                .in_set(GameplaySet),
        )
        // After this frame's gather_commands, before DeviceCommand snapshots the aim for transport.
        // It reads sampled servo angles and the last restored sim-node ancestry on a client,
        // fixed-step truth offline, and never the render camera.
        .add_systems(
            RunFixedMainLoop,
            // The one gunner commit — the sole author of `CommittedAim` while the optic is up (the
            // single-writer invariant).
            drive_gunner_aim
                .run_if(in_gunner)
                .after(gather_commands)
                .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop)
                .in_set(AimCommit)
                .in_set(PlayerInputSet)
                .in_set(TankDeviceSet)
                .in_set(GameplaySet),
        )
        // Declare the two view facts `render_policy` resolves: whose body the camera is riding, and
        // which channels the camera draws. Continuous derived render state, no `run_if`/ordering
        // edge (see each system's doc comment — event-driven was the original defect). Both are
        // `set_if_neq` writes on ONE component per tank root and one per camera, so an
        // unconditional schedule costs a handful of reads in steady state.
        .add_systems(
            Update,
            (mark_view_subject_body, apply_sight_camera_profile).in_set(GameplaySet),
        );
}

/// Toggle only to a view with a live crewman.
///
/// Invariant: both modes share [`aim::CommittedAim`], so switching modes never performs an aim handoff.
fn toggle_sight(
    keys: Res<ButtonInput<KeyCode>>,
    mut mode: ResMut<SightMode>,
    controlled: ControlledTank,
    views: Query<&TankViews, With<Controlled>>,
    mut toast: ResMut<Toast>,
) {
    if !keys.just_pressed(KeyCode::ShiftLeft) {
        return;
    }
    if controlled.rig().is_none() {
        return;
    }
    *mode = match *mode {
        SightMode::ThirdPerson => {
            if !view_available(&controlled, &views, ViewKind::Gunner) {
                toast.show(format!("{} unavailable", ViewKind::Gunner.label()));
                return;
            }
            SightMode::Gunner
        }
        SightMode::Gunner => {
            if !view_available(&controlled, &views, ViewKind::Commander) {
                toast.show(format!("{} unavailable", ViewKind::Commander.label()));
                return;
            }
            SightMode::ThirdPerson
        }
    };
}

/// Declare WHOSE BODY the local camera is riding, so the optic can drop it.
///
/// One [`VisualScope`] write per tank ROOT — never per mesh: `render_policy` supplies
/// application-level inheritance, so the whole body (hull, turret, ~194 track shoes, every glb leaf
/// that has not even loaded yet) follows this one component.
///
/// Runs every frame with no `run_if` and no ordering edge, for the reason the per-mesh sweep it
/// replaces did: control can move between tanks with NO sight-mode event (a multiplayer respawn),
/// and a tank can appear at any time. `set_if_neq` makes the steady state a read of one component
/// per tank and nothing downstream — `render_policy` only re-resolves the subtree on a CHANGE.
fn mark_view_subject_body(
    controlled: Query<Entity, With<Controlled>>,
    mut tanks: Query<(Entity, &mut VisualScope), With<Tank>>,
) {
    let subject = crate::tank::controlled_one(controlled.single());
    for (tank, mut scope) in &mut tanks {
        scope.set_if_neq(if Some(tank) == subject {
            VisualScope::VIEW_SUBJECT_BODY
        } else {
            VisualScope::WORLD_SOLID
        });
    }
}

/// Point every camera of the player's view at the channel set the current view wants. A camera
/// with another profile (the pen cam's inset and masks) keeps its own.
///
/// This is the entire "hide the player's own tank in the gunner optic" mechanism now: ONE
/// component per camera, O(1) in the size of the world. The optic profile drops
/// `ViewSubjectBody` and keeps drawing everything else — it is not a "hide" flag and it is not a
/// second camera.
fn apply_sight_camera_profile(
    mode: Res<SightMode>,
    mut cameras: Query<&mut CameraProfile, With<Camera3d>>,
) {
    let want = match *mode {
        SightMode::Gunner => CameraProfile::BattlefieldOptic,
        SightMode::ThirdPerson => CameraProfile::BattlefieldThirdPerson,
    };
    for mut profile in &mut cameras {
        if matches!(
            *profile,
            CameraProfile::BattlefieldOptic | CameraProfile::BattlefieldThirdPerson
        ) {
            profile.set_if_neq(want);
        }
    }
}

/// The gun's SIGHT LINE as a world direction: its bore (the gun node's −Z) depressed by the
/// superelevation `theta` about that node's own right axis (+X), undoing the lob
/// `aim::drive_aim_servos` laid on for the dialed range. This is the line the shell arcs back down
/// onto, so it — not the raised bore — is the optic's centre (`camera::gunner_camera`) and the
/// ranging reticle's zero mark (`reticle`); both take it from here so the two cannot drift apart.
///
/// Pitching about the node's right axis keeps the sight line, that right axis and the node's up
/// mutually orthonormal, so a caller may use the same frame's up unchanged.
///
/// `firecontrol::lob` is the inverse, about `v × Y` instead of the trunnion: the two axes coincide
/// in the hull's frame, where the turret's yaw keeps `v × Y` on the trunnion, and diverge in world
/// space under hull roll — so that form belongs where the aim is solved (hull-local) and this one
/// here, where the barrel's physical pitch axis is what the view and the reticle must follow.
pub(crate) fn sight_line(gun_rotation: Quat, theta: f32) -> Vec3 {
    Quat::from_axis_angle(gun_rotation * Vec3::X, -theta) * (gun_rotation * Vec3::NEG_Z)
}

/// The optic's aim commit: the wheel sets the range, the mouse moves the point the mark is meant to
/// lie on, and the gun is sent its own point for it.
///
/// The view, the working lay and the gun all ride the hull, so the aim travels hull-local,
/// unchanged across the delivery gap (ADR-0038).
///
/// Invariants: with neither wheel nor mouse the committed point stands, whatever the lens can see
/// of it; setting the range keeps the lay, so neither the gun's yaw nor its pitch moves; only mouse
/// motion is held to the glass, so a far aim brought in from third person waits for the gun.
#[expect(
    clippy::too_many_arguments,
    reason = "a system spanning the mouse and its wheel, the gunner, the range set and aim-ray geometry"
)]
pub(crate) fn drive_gunner_aim(
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    spatial: SpatialQuery,
    armour: crate::ballistics::armour_set::LiveArmour,
    post: GunnerPost,
    mut ranging: ResMut<Ranging>,
    mut committed: ResMut<CommittedAim>,
    mut tank_commands: Query<&mut TankCommand>,
) {
    let Some(laying) = post.laying() else {
        return;
    };
    let (tank, look) = (laying.tank, look::get());
    let instrument = &laying.gunner.instrument;
    let range =
        (ranging.range + scroll.delta.y * look.range_step_m.0).clamp(0.0, instrument.scale_end_m());
    let held = committed.get(tank);
    if held.is_none() || motion.delta != Vec2::ZERO || range != ranging.range {
        let mut lay = held
            .and_then(|point| laying.lay_for(point, ranging.range))
            .unwrap_or(laying.present);
        if motion.delta != Vec2::ZERO {
            // The gain follows the field, so one hand movement crosses as much of any glass.
            let gain = look.mouse_sensitivity_per_fov.0 * instrument.field();
            lay = laying.steered(lay, motion.delta * gain, range);
        }
        ranging.range = range;
        let mark = laying.mark(lay, range);
        let hull = post.hulls.world(tank, laying.rig);
        let distance = aim_distance(
            &spatial,
            &armour,
            Ray3d::new(hull * mark.origin, hull * mark.direction),
            *MAX_RANGE,
            tank,
        );
        committed.set(tank, mark.get_point(distance));
    }
    let point = committed
        .get(tank)
        .expect("a tank without a committed point is given one above");
    tank_commands
        .get_mut(tank)
        .expect("Tank requires its command component in the same construction flush")
        .aim = laying
        .gun_point(point, ranging.range)
        .map(AimIntent::HullLocal);
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::render_policy;

    /// The game's shape in miniature: one camera, the sun, two tanks with meshes at two depths, and
    /// both sight systems plus the `render_policy` resolver wired exactly as the client mounts them.
    struct Views {
        app: App,
        camera: Entity,
        sun: Entity,
    }

    impl Views {
        fn new() -> Self {
            let mut app = App::new();
            app.init_resource::<SightMode>();
            app.add_plugins(render_policy::plugin);
            app.add_systems(Update, (mark_view_subject_body, apply_sight_camera_profile));
            let camera = app
                .world_mut()
                .spawn((Camera3d::default(), CameraProfile::BattlefieldThirdPerson))
                .id();
            let sun = app
                .world_mut()
                .spawn(render_policy::LightProfile::BattlefieldSun)
                .id();
            Self { app, camera, sun }
        }

        fn tank(&mut self, controlled: bool) -> Entity {
            let mut tank = self.app.world_mut().spawn((Tank, VisualScope::WORLD_SOLID));
            if controlled {
                tank.insert(Controlled);
            }
            tank.id()
        }

        fn mesh(&mut self, parent: Entity) -> Entity {
            self.app
                .world_mut()
                .spawn((Mesh3d(Handle::default()), ChildOf(parent)))
                .id()
        }

        fn set_mode(&mut self, mode: SightMode) {
            *self.app.world_mut().resource_mut::<SightMode>() = mode;
        }

        /// Does the player SEE this mesh right now? The law, not the bit.
        fn drawn(&self, mesh: Entity) -> bool {
            render_policy::reaches(self.app.world(), self.camera, mesh)
        }

        fn lit_by_sun(&self, mesh: Entity) -> bool {
            render_policy::reaches(self.app.world(), self.sun, mesh)
        }
    }

    /// Regression, carried over from the per-frame layer sweep this replaces: the five transitions
    /// that each cost a bug once. Phase 3 (a mesh attaching asynchronously while the optic is up)
    /// and phase 4 (control moving between tanks with NO `SightMode` write — the multiplayer
    /// respawn) are the two that a one-shot, event-driven stamp gets wrong.
    ///
    /// Stated as "is it drawn", never as a layer number: the guarantees are about what the player
    /// sees, and they must survive a renumbering of the channels.
    #[test]
    fn the_view_subject_follows_control_and_late_meshes() {
        let mut views = Views::new();
        let tank_a = views.tank(true);
        let a_direct = views.mesh(tank_a);
        let a_subnode = views.app.world_mut().spawn(ChildOf(tank_a)).id();
        let a_nested = views.mesh(a_subnode);
        let tank_b = views.tank(false);
        let b_mesh = views.mesh(tank_b);

        // 1. Third person: everything is drawn, both tanks.
        views.app.update();
        for mesh in [a_direct, a_nested, b_mesh] {
            assert!(views.drawn(mesh), "third person: mesh {mesh:?} is drawn");
        }

        // 2. Gunner: the controlled tank's body drops out; the opponent's does not.
        views.set_mode(SightMode::Gunner);
        views.app.update();
        assert!(!views.drawn(a_direct), "gunner: own direct mesh hidden");
        assert!(!views.drawn(a_nested), "gunner: own nested mesh hidden");
        assert!(views.drawn(b_mesh), "gunner: opponent stays visible");

        // 3. A NEW mesh attaches under the controlled tank WHILE in the optic — the async glb
        // arrival the one-shot stamp missed.
        let a_late = views.mesh(tank_a);
        views.app.update();
        assert!(
            !views.drawn(a_late),
            "a mesh attached while the optic is up inherits its tank's scope"
        );

        // 4. Move `Controlled` to the opponent with NO `SightMode` write — the multiplayer respawn.
        views
            .app
            .world_mut()
            .entity_mut(tank_a)
            .remove::<Controlled>();
        views.app.world_mut().entity_mut(tank_b).insert(Controlled);
        views.app.update();
        for mesh in [a_direct, a_nested, a_late] {
            assert!(
                views.drawn(mesh),
                "respawn: the stepped-out tank's mesh {mesh:?} is world geometry again"
            );
        }
        assert!(
            !views.drawn(b_mesh),
            "respawn: the newly controlled tank drops out with no SightMode change (the bug)"
        );

        // 5. Back to third person: everything drawn again.
        views.set_mode(SightMode::ThirdPerson);
        views.app.update();
        for mesh in [a_direct, a_nested, a_late, b_mesh] {
            assert!(views.drawn(mesh), "back to third person: {mesh:?} is drawn");
        }
    }

    /// The controlled tank must keep CASTING while the player is inside its optic. Hiding a body
    /// from one camera and removing it from the sun are two different decisions, and the mechanism
    /// this replaces could not tell them apart — anything it hid stopped casting, which is why the
    /// track ribbon needed an exemption and an alpha trick to survive.
    ///
    /// Asserted in the SHAPE the game builds: an ordinary hull mesh and a shadow-proxy ribbon under
    /// the same controlled tank, across the mode transition, because the proxy's whole failure mode
    /// is being invisible while it fails.
    #[test]
    fn the_view_subject_and_its_shadow_proxy_keep_casting_in_the_gunner_optic() {
        let mut views = Views::new();
        let tank = views.tank(true);
        let hull = views.mesh(tank);
        let ribbon = views
            .app
            .world_mut()
            .spawn((
                Mesh3d(Handle::default()),
                VisualScope::SHADOW_PROXY,
                ChildOf(tank),
            ))
            .id();

        for mode in [SightMode::ThirdPerson, SightMode::Gunner] {
            views.set_mode(mode);
            views.app.update();
            assert!(
                views.lit_by_sun(hull) && render_policy::casts_shadow(views.app.world(), hull),
                "the player's own hull casts in every view"
            );
            assert!(
                views.lit_by_sun(ribbon) && render_policy::casts_shadow(views.app.world(), ribbon),
                "the track ribbon casts in every view — off the sun's mask the controlled tank's \
                 tracks lose their shadow for as long as the sight is up"
            );
            assert!(
                !views.drawn(ribbon),
                "and no camera ever draws it, in either view"
            );
        }
        assert!(
            !views.drawn(hull),
            "the hull is still dropped by the optic — the shadow guarantee is not a blanket"
        );
    }
}
