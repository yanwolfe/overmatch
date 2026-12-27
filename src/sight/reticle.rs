//! The sight's HUD: mounts the glass ([`super::glass`]) and the aiming signs ([`super::signs`]), and
//! owns the refusal banner and the black over a view whose crewman is out of action.
//! Crew status is the game's damage-model state: HP pools at stations.
//!
//! Writes only UI nodes, never gun commands. Removing this layer cannot change [`super`]'s aim law.
//!
//! The interface is [`plugin`] (mount the whole layer) plus [`Toast`], the one widget the input half
//! needs to raise ("X unavailable" on a refused view switch).

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::ui::UiSystems;

use crate::camera::GunnerCameraPlaced;
use crate::damage::{ControlledTank, TankKnockedOut};
use crate::damage_cam::pen_cam::game::KillCamGate;
use crate::flow::{Flow, FlowScoped, InMatchSystems, MatchResourceExt};
use crate::overlay::{self, Overlay, Overlays};
use crate::state::GameplaySet;
use crate::tank::{Controlled, TankViews, ViewKind};
use crate::ui_font::{UiFonts, set_text};

use super::glass::{self, fit_glass, place_glass, spawn_glass};
use super::signs::{fit_signs, place_signs, spawn_signs};
use super::{SightMode, view_available};

/// Full-screen black overlay shown when the active view's crewman is out of action, plus a center prompt
/// telling the player to switch to the other view. Hidden while that station is available.
#[derive(Component)]
struct ViewDeathOverlay;

/// Child text is separate from [`ViewDeathOverlay`]'s parent visibility.
#[derive(Component)]
struct ViewDeathText;

/// A brief on-screen message — used when a view switch is *refused* (the target view's crewman is
/// down), so the silent Lshift no-op gets a reason. Ticks down in `update_toast`.
///
/// [`Toast::show`] is the sole interface; private fields keep timing owned here.
#[derive(Resource, Default)]
pub(super) struct Toast {
    message: String,
    remaining: f32,
}

impl Toast {
    pub(super) fn show(&mut self, message: impl Into<String>) {
        self.message = message.into();
        self.remaining = crate::sight::look::get().toast_seconds.0;
    }
}

/// The toast's text node (upper-centre); shown while [`Toast::remaining`] > 0.
#[derive(Component)]
struct ToastText;

/// Mount the presentation layer: spawn the match's HUD nodes on entering a match (the view-death
/// black, an overlay, once at startup), then keep them in step with the sight.
pub(super) fn plugin(app: &mut App) {
    crate::flow::require(app, "sight");
    crate::sight::look::get();
    app.init_match_resource::<Toast>()
        .add_plugins(glass::plugin)
        .add_systems(Startup, spawn_view_death_overlay)
        .add_systems(
            OnEnter(Flow::InMatch),
            (spawn_toast, spawn_glass, spawn_signs),
        )
        .add_systems(
            Update,
            (
                // Declare before shared visibility reconciliation on net; SP writes visibility
                // directly and leaves Declare unconfigured. See `update_view_death_overlay`.
                update_view_death_overlay.in_set(overlay::OverlaySet::Declare),
                update_toast,
            )
                .chain()
                // Show this frame's refusal after `super::toggle_sight`. Only the toggle is input;
                // overlay and toast keep updating with a free cursor, outside `PlayerInputSet`.
                .after(super::toggle_sight)
                .in_set(GameplaySet)
                .in_set(InMatchSystems),
        );
    mount_placement(app);
}

/// Mount the same projection schedule in the client and the headless layout fixture.
fn mount_placement(app: &mut App) {
    // In Update, so that this frame lays out the plates it makes.
    app.add_systems(
        Update,
        (fit_glass, fit_signs)
            .in_set(GameplaySet)
            .in_set(InMatchSystems),
    );
    // Reproject after camera placement and transform propagation: the glass, the signs and the camera
    // read the same drawn gun. The aim commits before the fixed loop; `interpolate_servos` presents the
    // servos' angles in Update.
    app.add_systems(
        PostUpdate,
        (place_glass, place_signs)
            .in_set(GameplaySet)
            .after(TransformSystems::Propagate)
            .after(GunnerCameraPlaced)
            // Read this frame's target scale and write positions before this frame's layout.
            .after(UiSystems::Propagate)
            .before(UiSystems::Layout)
            .in_set(InMatchSystems),
    );
}

/// The full-screen black overlay + center prompt, shown when the active view's crewman is out of action.
/// The prompt offers Lshift only when the other view's station is available. An out-of-action
/// station supplies no sight picture in the game's damage model (design §7a).
fn spawn_view_death_overlay(mut commands: Commands, fonts: Res<UiFonts>) {
    let look = &crate::sight::look::get().view_prompt;
    commands
        .spawn((
            ViewDeathOverlay,
            // Game damage-model UI: the hook's lowest scrim z in SP/net keeps black below "YOU DIED"
            // when every crew station is out of action and Death is latched, regardless of spawn order.
            // On net, the marker delegates visibility to `overlay::apply_overlay_visibility`,
            // which suppresses black under higher scrim owners.
            overlay::OverlayNode(Overlay::ViewDead),
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                position_type: PositionType::Absolute,
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(crate::sight::look::get().view_surround()),
            Visibility::Hidden,
        ))
        .with_children(|parent| {
            parent.spawn((
                ViewDeathText,
                Text::new(""),
                TextFont {
                    // SemiBold: a full-screen crew-death prompt.
                    font: fonts.hud.clone().into(),
                    font_size: FontSize::Px(look.font_ui_px.0),
                    ..default()
                },
                TextColor(look.colour()),
            ));
        });
}

/// Centred upper-third refusal banner, hidden until raised. Text and visibility share one entity/query.
fn spawn_toast(mut commands: Commands, fonts: Res<UiFonts>) {
    let look = crate::sight::look::get();
    commands
        .spawn((
            FlowScoped(Flow::InMatch),
            Node {
                width: Val::Percent(100.0),
                position_type: PositionType::Absolute,
                top: Val::Percent(look.toast_top_percent.0),
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .with_children(|parent| {
            parent.spawn((
                ToastText,
                Text::new(""),
                TextFont {
                    // SemiBold: a centred refusal banner.
                    font: fonts.hud.clone().into(),
                    font_size: FontSize::Px(look.toast.font_ui_px.0),
                    ..default()
                },
                TextColor(look.toast.colour()),
                Visibility::Hidden,
            ));
        });
}

/// Whether the kill cam owns the controlled tank's view: the kill cam is mounted ([`KillCamGate`])
/// and the controlled tank is knocked out.
#[derive(SystemParam)]
struct KillCamView<'w, 's> {
    gate: Option<Res<'w, KillCamGate>>,
    knocked_out: Query<'w, 's, (), (With<Controlled>, With<TankKnockedOut>)>,
}

impl KillCamView<'_, '_> {
    fn owns(&self) -> bool {
        self.gate.is_some() && !self.knocked_out.is_empty()
    }
}

/// Show/hide the black overlay + prompt when the active view's crewman is out of action. The prompt tells
/// the player to press Lshift to switch to the other view if its crewman is available; if both
/// view stations are out of action, the prompt says so.
///
/// Net declares `Overlay::ViewDead` and refreshes text in [`overlay::OverlaySet::Declare`];
/// `overlay::apply_overlay_visibility` then reads the complete set, suppressing this black under
/// death, menu or connect scrims. SP has no `Overlays`; in the game's damage model an out-of-action
/// station shows black + prompt directly.
///
/// Where the kill cam is mounted ([`KillCamGate`]), a knocked-out tank's view is the kill cam's and
/// then its death screen's: no black.
fn update_view_death_overlay(
    mode: Res<SightMode>,
    controlled: ControlledTank,
    kill_cam: KillCamView,
    views: Query<&TankViews, With<Controlled>>,
    overlays: Option<ResMut<Overlays>>,
    mut overlay_vis: Query<&mut Visibility, With<ViewDeathOverlay>>,
    mut label: Query<&mut Text, With<ViewDeathText>>,
) {
    let has_controlled = controlled.entity().is_some();

    let (active_view, other_view, other_label) = match *mode {
        SightMode::ThirdPerson => (ViewKind::Commander, ViewKind::Gunner, "gunner optic"),
        SightMode::Gunner => (ViewKind::Gunner, ViewKind::Commander, "third-person"),
    };

    // The active view's crewman is down — the standalone condition for wanting this overlay. Gated on a
    // controlled tank existing (there is no station without a tank).
    let crewman_down =
        has_controlled && !kill_cam.owns() && !view_available(&controlled, &views, active_view);

    // Net only declares; a visibility write here would double-write from an unreconciled set.
    // Declare before node lookup: presence follows the game's damage-model state, not view hierarchy.
    // Skipping this absolute declaration would latch the previous answer instead of clearing it.
    let single_player = match overlays {
        Some(mut overlays) => {
            overlays.declare(Overlay::ViewDead, crewman_down);
            false
        }
        None => true,
    };

    // The overlay's `Visibility` lives on the full-screen node; its prompt `Text` on the child.
    let mut vis = overlay_vis
        .single_mut()
        .expect("startup spawns exactly one view-death overlay");
    let mut text = label
        .single_mut()
        .expect("the view-death overlay spawns exactly one prompt");

    // Refresh before showing in either mode; stale hidden text is harmless.
    if crewman_down {
        let other_available = view_available(&controlled, &views, other_view);
        let prompt = if other_available {
            format!("Crewman out of action — [Lshift] for {other_label}")
        } else {
            "All view crew out of action".to_string()
        };
        set_text(text.reborrow(), &prompt);
    }

    // Single-player: no authority — draw whenever the active crewman is down.
    if single_player {
        vis.set_if_neq(if crewman_down {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
    }
}

/// Tick the refusal toast: show its message while it has time left, then hide it. Set by
/// `super::toggle_sight` when a view switch is refused (the target view's crewman is down).
fn update_toast(
    time: Res<Time>,
    mut toast: ResMut<Toast>,
    mut label: Query<(&mut Text, &mut Visibility), With<ToastText>>,
) {
    let (mut text, mut visibility) = label
        .single_mut()
        .expect("entering a match spawns exactly one refusal toast");
    if toast.remaining > 0.0 {
        toast.remaining -= time.delta_secs();
        set_text(text.reborrow(), &toast.message);
        visibility.set_if_neq(Visibility::Inherited);
    } else if *visibility != Visibility::Hidden {
        *visibility = Visibility::Hidden;
    }
}

#[cfg(test)]
mod tests {
    use avian3d::collider_tree::{ColliderTreeProxy, ColliderTrees};
    use avian3d::prelude::{
        Collider, ColliderAabb, CollisionLayers, LayerMask, Position, Rotation,
    };
    use bevy::ecs::system::RunSystemOnce;
    use bevy::window::WindowResolution;

    use super::*;
    use crate::Layer;
    use crate::aim::CommittedAim;
    use crate::damage::KnockoutReason;
    use crate::firecontrol::{RangeTable, Ranging, lay::SightLine};
    use crate::settings::Settings;
    use crate::sight::instrument::Instrument;
    use crate::sight::signs::{Sign, tests::assert_shown, tests::shown};
    use crate::tank::{
        GunnerView, Hull, Rig, ServoIndex, ServoRest, ServoRole, ServoSpec, TankServos,
    };
    use crate::view::PlayerView;

    /// Capture hides UI roots, including a toast's parent; a shown child must inherit it.
    #[test]
    fn a_shown_toast_inherits_the_hidden_hud_root() {
        use bevy::ecs::system::RunSystemOnce;
        use bevy::prelude::*;
        let mut world = World::new();
        world.init_resource::<Time>();
        let mut toast = super::Toast::default();
        toast.show("fixture");
        world.insert_resource(toast);
        let root = world.spawn(Visibility::Hidden).id();
        let text = world
            .spawn((
                super::ToastText,
                Text::new(""),
                Visibility::Hidden,
                ChildOf(root),
            ))
            .id();
        world.run_system_once(super::update_toast).unwrap();
        assert_eq!(
            *world.get::<Visibility>(text).unwrap(),
            Visibility::Inherited
        );
    }

    /// Sight appearance must reach the shipped widget spawners; retunes cannot leave a code copy.
    #[test]
    fn sight_widget_appearance_comes_from_data() {
        fn label<M: Component>(world: &mut World, look: &crate::sight::look::LabelLook) {
            let (font, colour) = world
                .query_filtered::<(&TextFont, &TextColor), With<M>>()
                .single(world)
                .unwrap();
            assert_eq!(font.font_size, FontSize::Px(look.font_ui_px.0));
            assert_eq!(colour.0.to_linear(), look.colour().to_linear());
        }

        let mut world = World::new();
        world.insert_resource(UiFonts {
            hud: Handle::default(),
            body: Handle::default(),
        });
        world.run_system_once(spawn_view_death_overlay).unwrap();
        world.run_system_once(spawn_toast).unwrap();
        let look = crate::sight::look::get();
        let backing = world
            .query_filtered::<&BackgroundColor, With<ViewDeathOverlay>>()
            .single(&world)
            .unwrap();
        assert_eq!(backing.0.to_linear(), look.view_surround().to_linear());
        label::<ViewDeathText>(&mut world, &look.view_prompt);
        label::<ToastText>(&mut world, &look.toast);
        let toast_parent = world
            .query_filtered::<&ChildOf, With<ToastText>>()
            .single(&world)
            .unwrap()
            .parent();
        assert_eq!(
            world.get::<Node>(toast_parent).unwrap().top,
            Val::Percent(look.toast_top_percent.0)
        );
        let mut toast = Toast::default();
        toast.show("fixture");
        assert_eq!(toast.remaining, look.toast_seconds.0);
    }

    /// A tank at the origin whose turret and gun turn at `gun_at`, and its gun.
    fn spawn_tank(world: &mut World, gunner: GunnerView, gun_at: Vec3) -> (Entity, Entity) {
        let mut views = crate::tests::tank_views(1.0);
        views.gunner = gunner;
        let tank = world
            .spawn((views, Transform::IDENTITY, TankServos::for_count(2)))
            .id();
        let hull = world.spawn((Hull, Transform::IDENTITY, ChildOf(tank))).id();
        let mut servo = |role, slot, at, parent| {
            let pose = Transform::from_translation(at);
            let (spec, rest) = (
                ServoSpec::test_continuous(role, 1.0),
                ServoRest(Quat::IDENTITY),
            );
            world
                .spawn((pose, spec, rest, ServoIndex(slot), ChildOf(parent)))
                .id()
        };
        let turret = servo(ServoRole::Yaw, 0, gun_at, hull);
        let gun = servo(ServoRole::Pitch, 1, Vec3::ZERO, turret);
        world.entity_mut(tank).insert(Rig {
            hull,
            turret,
            gunner_yaw: turret,
            gun,
            muzzle: gun,
        });
        (tank, gun)
    }

    /// The glass and the signs, laid out by Bevy in a window of this size.
    fn placed_app(viewport: UVec2) -> App {
        let mut app = App::new();
        app.add_plugins(crate::gpu_less_default_plugins(Some(Window {
            resolution: WindowResolution::new(viewport.x, viewport.y)
                .with_scale_factor_override(1.0),
            ..default()
        })))
        .insert_resource(SightMode::Gunner)
        .init_resource::<Ranging>()
        .init_resource::<CommittedAim>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<Settings>()
        // Empty, so every ray ends at the sky.
        .init_resource::<ColliderTrees>()
        .add_systems(Startup, (spawn_glass, spawn_signs))
        .add_plugins((glass::plugin, mount_placement));
        // `App::run` normally drives plugin finish/cleanup; a bare `update()` loop must do it.
        while app.plugins_state() == bevy::app::PluginsState::Adding {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        app.finish();
        app.cleanup();
        app
    }

    /// The camera of the player at `at`, looking along -Z, whose view a glass of the field `field` fits.
    fn spawn_camera(world: &mut World, viewport: UVec2, at: Vec3, field: f32) {
        world.spawn((
            Camera3d::default(),
            Projection::Perspective(PerspectiveProjection {
                fov: glass::lens_fov(field, viewport.x as f32 / viewport.y as f32),
                ..default()
            }),
            Transform::from_translation(at),
            PlayerView,
        ));
    }

    /// One coordinate system for the player: laid out by Bevy's own layout, at any window and UI
    /// scale, each plate's origin stands on the projection of the line it rides, a ring has the range
    /// set at its index, and the surround's hole stands on the glass's axis. The aiming signs stand on
    /// the committed point, over the glass while the mark is away from it, and in third person beside
    /// the gun's mark, which hangs under the point its line reaches at the aim's distance: solid when
    /// it is there, and in the tank's own shape. A gun off the screen, behind the camera too, is shown
    /// on the side the player must turn to, and an aim off the screen not at all. Third person shows no
    /// glass, and a tank that is knocked out in the game's damage model no signs. The camera looks away
    /// from the gun as it does while the gun turns.
    ///
    /// Mutants: a camera-logical point written to `Val::Px` unconverted; the window's scale without
    /// `UiScale`; a stale placement, or the last tank's plates; a hole pinned to the screen's centre;
    /// a plate's corner for its origin; a ring on the mark, still, or turned the wrong way; a sign
    /// that stays over the mark that has reached it; a gun's mark at the bore's end, or from the
    /// muzzle; a gun behind the camera shown where its mirror image is, or left for right; a glass left
    /// over the third-person view.
    #[test]
    fn the_glass_is_laid_out_on_the_drawn_sight() {
        use crate::settings::UiScalePercent;
        use bevy::window::WindowScaleFactorChanged;

        const VIEWPORT: UVec2 = UVec2::new(1280, 720);
        // Fixture: an ordinary display, two fractional desktop scalings and a retina 2x.
        const WINDOW_SCALES: [f32; 5] = [1.0, 1.25, 1.5, 2.0, 1.0];
        /// Fixture: a gun far from the origin.
        const GUN: Vec3 = Vec3::new(137.0, 4.6, -512.0);
        const FIELD_DEG: f32 = 16.0;
        const AXIS_BELOW_DEG: f32 = 2.0;
        /// Physical pixels of slack for round-off through projection and layout.
        const ROUND_OFF: f32 = 0.02;

        let mut app = placed_app(VIEWPORT);
        let sight = SightLine::new(
            Vec3::ZERO,
            Vec3::new(-0.4, 0.1, -0.2),
            Vec2::ZERO,
            1000.0,
            AXIS_BELOW_DEG.to_radians(),
        );
        let round = RangeTable::test_rows(&[(0.0, 0.0), (1000.0, 0.01), (4000.0, 0.06)]);
        let world = app.world_mut();
        spawn_camera(world, VIEWPORT, GUN + sight.lens(), FIELD_DEG.to_radians());
        // One tank for each way of reading the range, with how much of its mark's longer side stands
        // above the mark's point: none of a triangle, half the width of a line with a round end.
        let tanks = [
            (Instrument::threaded(), 0.0),
            (
                Instrument::test(FIELD_DEG, AXIS_BELOW_DEG, 4000.0),
                1.0 / 6.0,
            ),
        ]
        .map(|(instrument, over)| {
            let mut gunner = GunnerView::test(sight, instrument, round.clone());
            gunner.coaxial = Some(round.clone());
            let (tank, gun) = spawn_tank(world, gunner, GUN);
            (tank, gun, over)
        });
        world
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);

        app.update();
        let ui_scales = [UiScalePercent::min(), 100, 115, UiScalePercent::max()];
        for (display, window_scale) in WINDOW_SCALES.into_iter().enumerate() {
            let world = app.world_mut();
            let (window, mut drawn) = world
                .query::<(Entity, &mut Window)>()
                .single_mut(world)
                .unwrap();
            (drawn.resolution).set_scale_factor_override(Some(window_scale));
            // The windowing backend's word, by which alone a camera learns of the new scale.
            world.write_message(WindowScaleFactorChanged {
                window,
                scale_factor: f64::from(window_scale),
            });
            for (turn, percent) in ui_scales.into_iter().enumerate() {
                app.insert_resource(UiScale(UiScalePercent(percent).factor()));
                let ((tank, gun, over), (other, ..)) = match (display + turn) % 2 {
                    0 => (tanks[0], tanks[1]),
                    _ => (tanks[1], tanks[0]),
                };
                app.world_mut().entity_mut(other).remove::<Controlled>();
                app.world_mut().entity_mut(tank).insert(Controlled);
                // The plates are made for a size read in the frame before.
                app.update();
                for step in 0..4_u8 {
                    // The gun off the camera's axis, by angles that cross pixel fractions.
                    let off = f32::from(step);
                    let rotation = Quat::from_rotation_y(0.01 + 1.7e-4 * off)
                        * Quat::from_rotation_x(0.02 + 1.1e-4 * off);
                    // On a dot of the ring.
                    let range = 300.0 + 400.0 * off;
                    let mark = rotation * sight.line(round.superelevation(range));
                    // On even steps the mark has arrived.
                    let arrived = step.is_multiple_of(2);
                    let aside = if arrived { 0.0 } else { 0.02 };
                    let aim = Quat::from_rotation_y(aside) * mark;
                    let lens = GUN + rotation * sight.lens();
                    let point = lens + aim * 300.0;
                    let world = app.world_mut();
                    world
                        .entity_mut(gun)
                        .insert(Transform::from_rotation(rotation));
                    world.resource_mut::<Ranging>().range = range;
                    world.resource_mut::<CommittedAim>().set(tank, point);
                    *world.resource_mut::<SightMode>() = SightMode::Gunner;
                    // The first frame of a new pose must already lay out correctly.
                    app.update();

                    let case = format!("window {window_scale}, UI {percent}, step {step}");
                    let world = app.world_mut();
                    let projected = |world: &mut World, point: Vec3| {
                        let (camera, view) = world
                            .query_filtered::<(&Camera, &GlobalTransform), With<PlayerView>>()
                            .single(world)
                            .unwrap();
                        camera.world_to_viewport(view, point).unwrap()
                            * camera.target_scaling_factor().unwrap()
                    };
                    // The camera has not moved to the drawn lens; the sight's lines start there.
                    let far = lens.length();
                    let centre = projected(world, lens + rotation * sight.axis() * far);
                    let at_mark = projected(world, lens + mark * far);
                    let committed = projected(world, point);
                    let at_mark_there = projected(world, lens + mark * 300.0);
                    glass::tests::assert_laid_out(world, centre, at_mark, ROUND_OFF, &case);

                    let wanted = (!arrived).then_some((Sign::Hollow, committed));
                    assert_shown(world, wanted.as_slice(), ROUND_OFF, &case);

                    *world.resource_mut::<SightMode>() = SightMode::ThirdPerson;
                    app.update();
                    let world = app.world_mut();
                    let glass = world
                        .query_filtered::<&Visibility, With<glass::Glass>>()
                        .single(world)
                        .unwrap();
                    assert_eq!(*glass, Visibility::Hidden, "{case}");
                    let signs = &crate::sight::look::get().signs;
                    let px = window_scale * UiScalePercent(percent).factor();
                    let under = (signs.gap_ui_px.0 + over * signs.mark_ui_px.0) * px;
                    // The player holds the aim and looks round.
                    let gun_sign = if arrived { Sign::Solid } else { Sign::Hollow };
                    let wanted = [
                        (Sign::Middle, VIEWPORT.as_vec2() / 2.0),
                        (Sign::Aim, committed),
                        (gun_sign, at_mark_there + Vec2::Y * under),
                    ];
                    assert_shown(world, &wanted, ROUND_OFF, &case);
                }
            }
        }

        // The player still looks round, along -Z; the gun and the aim by their turns left and up.
        let (tank, gun, _) = tanks[0];
        app.world_mut()
            .entity_mut(tanks[1].0)
            .remove::<Controlled>();
        app.world_mut().entity_mut(tank).insert(Controlled);
        app.update();
        let toward = |left_deg: f32, up_deg: f32| {
            Quat::from_rotation_y(left_deg.to_radians())
                * Quat::from_rotation_x(up_deg.to_radians())
        };
        for (gun_at, aim_at, side) in [
            ((60.0, 0.0), (0.0, 0.0), Vec2::NEG_X),
            ((-60.0, 0.0), (0.0, 0.0), Vec2::X),
            ((0.0, 40.0), (0.0, 0.0), Vec2::NEG_Y),
            ((0.0, -40.0), (0.0, 0.0), Vec2::Y),
            ((170.0, 0.0), (0.0, 0.0), Vec2::NEG_X),
            ((-170.0, 0.0), (0.0, 0.0), Vec2::X),
            ((60.0, 0.0), (60.0, 0.0), Vec2::NEG_X),
            ((170.0, 0.0), (170.0, 0.0), Vec2::NEG_X),
        ] {
            let case = format!("gun at {gun_at:?}, aim at {aim_at:?}");
            let turned = Transform::from_rotation(toward(gun_at.0, gun_at.1));
            let point = GUN + toward(aim_at.0, aim_at.1) * Vec3::NEG_Z * 300.0;
            let world = app.world_mut();
            world.entity_mut(gun).insert(turned);
            world.resource_mut::<CommittedAim>().set(tank, point);
            app.update();
            let shown = shown(app.world_mut());
            let signs: Vec<_> = shown.iter().map(|(sign, _)| *sign).collect();
            let aimed = aim_at == (0.0, 0.0);
            let count = if aimed { 3 } else { 2 };
            assert_eq!(signs.contains(&Sign::Aim), aimed, "{case}: {shown:?}");
            assert_eq!(signs.len(), count, "{case}: {shown:?}");
            let (_, at) = (shown.iter())
                .find(|(sign, _)| *sign == Sign::Hollow)
                .unwrap_or_else(|| panic!("{case}: no gun among {shown:?}"));
            let out = (at - VIEWPORT.as_vec2() / 2.0).normalize();
            assert!(out.dot(side) > 0.95, "{case}: the gun is shown {out}");
        }

        app.world_mut().entity_mut(tank).insert(TankKnockedOut {
            reason: KnockoutReason::CrewLoss,
        });
        app.update();
        let left = shown(app.world_mut());
        assert!(left.is_empty(), "a knocked-out tank: {left:?}");
    }

    /// The camera sees past what hides a place from the gun, and the player is told so while they pick
    /// it; a held aim lies on the mark's own line. The view's middle passes over a wall here, and
    /// neither the gun nor the mark's line does. Mutants: either aim looked for on the other's line.
    #[test]
    fn a_picked_aim_is_the_place_in_the_views_middle() {
        const VIEWPORT: UVec2 = UVec2::new(1280, 720);
        /// Fixture: a gun far from the origin.
        const GUN: Vec3 = Vec3::new(137.0, 4.6, -512.0);

        let mut app = placed_app(VIEWPORT);
        let sight = SightLine::new(
            Vec3::ZERO,
            Vec3::new(-0.4, 0.1, -0.2),
            Vec2::ZERO,
            1000.0,
            0.0,
        );
        let round = RangeTable::test_rows(&[(0.0, 0.0), (1000.0, 0.01), (4000.0, 0.06)]);
        let world = app.world_mut();
        *world.resource_mut::<SightMode>() = SightMode::ThirdPerson;
        spawn_camera(world, VIEWPORT, GUN + sight.lens(), 16_f32.to_radians());
        let mark = sight.line(round.superelevation(world.resource::<Ranging>().range));
        let gunner = GunnerView::test(sight, Instrument::test(16.0, 0.0, 4000.0), round);
        let (tank, _) = spawn_tank(world, gunner, GUN);
        world.entity_mut(tank).insert(Controlled);
        (world.resource_mut::<CommittedAim>()).set(tank, GUN + sight.lens() + mark * 300.0);

        let centre = GUN + Vec3::new(0.0, 0.05 - 5.0, -50.0);
        let size = Vec3::new(100.0, 10.0, 1.0);
        let layers = CollisionLayers::new([Layer::Terrain], LayerMask::ALL);
        let wall = Collider::cuboid(size.x, size.y, size.z);
        let collider = (world.spawn((Position(centre), Rotation::default(), wall, layers))).id();
        let mut trees = world.resource_mut::<ColliderTrees>();
        trees.standalone_tree.add_proxy(
            ColliderAabb::new(centre, size / 2.0).into(),
            ColliderTreeProxy {
                collider,
                body: None,
                layers,
                flags: default(),
            },
        );
        // The plates are made for a size read in the frame before.
        app.update();

        for (held, sign) in [(true, Sign::Solid), (false, Sign::Refused)] {
            let mut mouse = (app.world_mut()).resource_mut::<ButtonInput<MouseButton>>();
            if held {
                mouse.press(MouseButton::Right);
            } else {
                mouse.release(MouseButton::Right);
            }
            app.update();
            let shown = shown(app.world_mut());
            assert!(
                shown.iter().any(|&(shown, _)| shown == sign),
                "held {held}: no {sign:?} among {shown:?}"
            );
        }
    }
}
