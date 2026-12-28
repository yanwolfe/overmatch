//! The game's damage-model view: gunner sight input and aim-point commitment.
//!
//! What the Gunner looks through is [`glass`], drawn from the tank's [`instrument`]; the rest of
//! the sight's HUD lives behind [`reticle`], which this module otherwise touches only to raise a
//! [`Toast`].

pub(crate) mod glass;
mod glyphs;
pub(crate) mod instrument;
pub(crate) mod look;
mod plate;
mod reticle;
mod signs;

use avian3d::prelude::SpatialQuery;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::prelude::*;

use crate::aim::laying::GunnerPost;
use crate::aim::{AimCommit, CommittedAim, MAX_RANGE, aim_distance};
use crate::command::{AimIntent, TankCommand, TankDeviceSet, gather_commands};
use crate::damage::ControlledTank;
use crate::firecontrol::Ranging;
use crate::flow::MatchResourceExt;
use crate::render_policy::VisualScope;
use crate::settings::{MouseSpeedPercent, Settings};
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

pub fn plugin(app: &mut App) {
    app.init_match_resource::<SightMode>()
        // Every HUD widget the sight draws, and the systems that keep them in step. The presentation
        // half orders itself against `toggle_sight` below.
        .add_plugins(reticle::plugin)
        .add_systems(
            Update,
            // Only the Lshift view toggle is player input (gated on the cursor); the overlay and
            // toast are presentation and keep updating with the cursor free.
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
        .add_systems(Update, mark_view_subject_body.in_set(GameplaySet));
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

/// Declare WHOSE BODY the local camera is riding, so that a view can leave it out: the kill cam's
/// lesson, which stands that body's glass in its place.
///
/// One [`VisualScope`] write per tank ROOT — never per mesh: `render_policy` supplies
/// application-level inheritance, so the whole body (hull, turret, ~194 track shoes, every glb leaf
/// that has not even loaded yet) follows this one component.
///
/// Runs every frame with no `run_if` and no ordering edge: control can move between tanks with no
/// event of the view's (a multiplayer respawn), and a tank can appear at any time. `set_if_neq` makes
/// the steady state a read of one component per tank and nothing downstream: `render_policy` only
/// re-resolves the subtree on a CHANGE.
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
    settings: Res<Settings>,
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
        // A fresh tank, or a held point no lay reaches, starts from where the gun stands.
        let mut lay = held
            .and_then(|point| laying.lay_for(point, ranging.range))
            .unwrap_or(laying.present);
        if motion.delta != Vec2::ZERO {
            let gain = mouse_gain(instrument.field(), settings.sight_mouse_speed);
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

/// What one count of the mouse turns the lay behind a glass of the true field `field` (radians).
fn mouse_gain(field: f32, speed: MouseSpeedPercent) -> f32 {
    look::get().mouse_sensitivity_per_fov.0 * field * speed.factor()
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::render_policy::{self, CameraProfile};

    /// A slow hand follows a far tank's edge only where the least a mouse reports, one count, moves
    /// the picture by less than a pixel: any more shows as steps, whatever the mouse. Held for every
    /// shipped sight at the speed the game ships with, on a view of 1440 lines, the limit chosen
    /// between a fine step and a quick hand: a view of 2160 steps by up to 1.5 pixels (DERIVED).
    #[test]
    fn one_count_of_the_mouse_moves_a_sight_less_than_a_pixel_at_1440_lines() {
        const VIEW: Vec2 = Vec2::new(2560.0, 1440.0);
        let shipped = instrument::InstrumentRegistry::shipped();
        for (key, _) in crate::armaments_index::SIGHT_FILES {
            let field = shipped.get(key).unwrap().field();
            let turn = mouse_gain(field, Settings::default().sight_mouse_speed);
            let half_height = (glass::lens_fov(field, VIEW.x / VIEW.y) / 2.0).tan();
            let pixels = turn.tan() / half_height * VIEW.y / 2.0;
            assert!(pixels < 1.0, "{key}: one count moves the glass {pixels} px");
        }
    }

    /// The game's shape in miniature: the one view that leaves the player's own tank out, the sun,
    /// and tanks, with the subject's marking and the `render_policy` resolver as the client mounts them.
    struct Views {
        app: App,
        lesson: Entity,
        sun: Entity,
    }

    impl Views {
        fn new() -> Self {
            let mut app = App::new();
            app.add_plugins(render_policy::plugin);
            app.add_systems(Update, mark_view_subject_body);
            let world = app.world_mut();
            let lesson = world.spawn(CameraProfile::KillCamLesson).id();
            let sun = world
                .spawn(render_policy::LightProfile::BattlefieldSun)
                .id();
            Self { app, lesson, sun }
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

        /// Does the lesson draw this mesh right now? The law, not the bit.
        fn drawn(&self, mesh: Entity) -> bool {
            render_policy::reaches(self.app.world(), self.lesson, mesh)
        }
    }

    /// The body left out of the lesson is the one the player controls, whole: with what lies deeper in
    /// it, with a mesh that arrives late as a glb does, and, the moment control moves to another tank
    /// (a multiplayer respawn, with no event of the view's), the new tank instead of the old. Mutants:
    /// a stamp made once, at a change of view or at spawn.
    #[test]
    fn the_view_subject_follows_control_and_late_meshes() {
        let mut views = Views::new();
        let own = views.tank(true);
        let direct = views.mesh(own);
        let node = views.app.world_mut().spawn(ChildOf(own)).id();
        let nested = views.mesh(node);
        let other = views.tank(false);
        let opponent = views.mesh(other);
        views.app.update();
        assert!(!views.drawn(direct) && !views.drawn(nested));
        assert!(views.drawn(opponent));

        let late = views.mesh(own);
        views.app.update();
        assert!(!views.drawn(late), "a late mesh is its tank's");

        let world = views.app.world_mut();
        world.entity_mut(own).remove::<Controlled>();
        world.entity_mut(other).insert(Controlled);
        views.app.update();
        for mesh in [direct, nested, late] {
            assert!(views.drawn(mesh), "the tank left behind is world geometry");
        }
        assert!(!views.drawn(opponent), "the tank taken over is the subject");
    }

    /// The controlled tank casts though a view leaves it out: hiding a body from one camera and taking
    /// it from the sun are two decisions. So does the shadow proxy under it, which no camera draws and
    /// which would fail unseen.
    #[test]
    fn the_view_subject_and_its_shadow_proxy_keep_casting() {
        let mut views = Views::new();
        let tank = views.tank(true);
        let hull = views.mesh(tank);
        let proxy = (
            Mesh3d(Handle::default()),
            VisualScope::SHADOW_PROXY,
            ChildOf(tank),
        );
        let ribbon = views.app.world_mut().spawn(proxy).id();
        views.app.update();
        for caster in [hull, ribbon] {
            let world = views.app.world();
            assert!(!views.drawn(caster));
            assert!(render_policy::reaches(world, views.sun, caster));
            assert!(render_policy::casts_shadow(world, caster));
        }
    }
}
