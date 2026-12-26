//! The sight's HUD beside the glass itself ([`super::glass`]): the cursor, the range readout, the
//! refusal banner and the black over a view whose crewman is out of action.
//! Crew status is the game's damage-model state: HP pools at stations.
//!
//! Writes only UI nodes, never gun commands. Removing this layer cannot change [`super`]'s aim law.
//!
//! The interface is [`plugin`] (mount the whole layer) plus [`Toast`], the one widget the input half
//! needs to raise ("X unavailable" on a refused view switch).

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::ui::UiSystems;

use crate::aim::CommittedAim;
use crate::camera::GunnerCameraPlaced;
use crate::damage::{ControlledTank, TankKnockedOut};
use crate::damage_cam::pen_cam::game::KillCamGate;
use crate::firecontrol::Ranging;
use crate::flow::{Flow, FlowScoped, InMatchSystems, MatchResourceExt};
use crate::overlay::{self, Overlay, Overlays};
use crate::state::GameplaySet;
use crate::tank::{Controlled, TankViews, ViewKind};
use crate::ui_font::{UiFonts, set_text};

use super::glass::{self, OnScreen, fit_glass, place_glass, spawn_glass};
use super::{SightMode, view_available};

/// The on-screen intent cursor, the marker the gun chases: it moves with the mouse at once, and the
/// mark follows.
#[derive(Component)]
struct IntentReticle;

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

/// HUD dialed-range readout, hidden outside gunner view.
#[derive(Component)]
pub(crate) struct RangeReadout;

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
            (
                spawn_intent_reticle,
                spawn_toast,
                spawn_range_readout,
                spawn_glass,
            ),
        )
        .add_systems(
            Update,
            (
                // Declare before shared visibility reconciliation on net; SP writes visibility
                // directly and leaves Declare unconfigured. See `update_view_death_overlay`.
                update_view_death_overlay.in_set(overlay::OverlaySet::Declare),
                update_toast,
                update_range_readout,
            )
                .chain()
                // Show this frame's refusal after `super::toggle_sight`. Only the toggle is input;
                // overlay/toast/range keep updating with a free cursor, outside `PlayerInputSet`.
                .after(super::toggle_sight)
                .in_set(GameplaySet)
                .in_set(InMatchSystems),
        );
    mount_placement(app);
}

/// Mount the same projection schedule in the client and the headless layout fixture.
fn mount_placement(app: &mut App) {
    // In Update, so that this frame lays out the plates it makes.
    app.add_systems(Update, fit_glass.in_set(GameplaySet).in_set(InMatchSystems));
    // Reproject after camera placement and transform propagation: the glass and the camera read the
    // same drawn gun. The aim commits before the fixed loop; `interpolate_servos` presents the
    // servos' angles in Update.
    app.add_systems(
        PostUpdate,
        (update_intent_reticle, place_glass)
            .in_set(GameplaySet)
            .after(TransformSystems::Propagate)
            .after(GunnerCameraPlaced)
            // Read this frame's target scale and write positions before this frame's layout.
            .after(UiSystems::Propagate)
            .before(UiSystems::Layout)
            .in_set(InMatchSystems),
    );
}

fn spawn_intent_reticle(mut commands: Commands) {
    let look = &crate::sight::look::get().intent;
    commands.spawn((
        FlowScoped(Flow::InMatch),
        IntentReticle,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Px(look.diameter_ui_px.0),
            height: Val::Px(look.diameter_ui_px.0),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(look.colour()),
        Visibility::Hidden,
    ));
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

/// The dialed-range readout, bottom-left over the drive readout; populated/shown only in the optic.
pub(crate) fn spawn_range_readout(mut commands: Commands, fonts: Res<UiFonts>) {
    let look = crate::sight::look::get();
    commands.spawn((
        FlowScoped(Flow::InMatch),
        RangeReadout,
        Text::new(""),
        TextFont {
            // SemiBold: an all-caps gunnery readout ("RANGE ... m").
            font: fonts.hud.clone().into(),
            font_size: FontSize::Px(look.range.font_ui_px.0),
            ..default()
        },
        TextColor(look.range.colour()),
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(crate::drive_hud::top_px() + look.range_inset_ui_px.0),
            left: Val::Px(look.range_inset_ui_px.0),
            ..default()
        },
        Visibility::Hidden,
    ));
}

/// Whether the dialed-range readout shows: in the gunner optic, and only over a controlled tank —
/// `SightMode` outlives a match, so the mode alone would print a range with nothing to range.
fn range_readout_visible(mode: SightMode, has_tank: bool) -> bool {
    has_tank && mode == SightMode::Gunner
}

/// Show the dialed range in the optic so the player can read and correct their estimate; hidden in
/// third-person (where scroll is the camera dolly, not ranging).
fn update_range_readout(
    mode: Res<SightMode>,
    ranging: Res<Ranging>,
    controlled: Query<(), With<Controlled>>,
    mut readout: Query<(&mut Text, &mut Visibility), With<RangeReadout>>,
) {
    let (mut text, mut visibility) = readout
        .single_mut()
        .expect("entering a match spawns exactly one range readout");
    if range_readout_visible(*mode, !controlled.is_empty()) {
        set_text(
            text.reborrow(),
            &format!("RANGE {} m", ranging.range as i32),
        );
        visibility.set_if_neq(Visibility::Visible);
    } else {
        visibility.set_if_neq(Visibility::Hidden);
    }
}

/// Where the mark will stand: the committed point, seen through the glass. The dot fades as the mark
/// arrives, so at rest nothing covers the target.
///
/// Reads the memory `super::drive_gunner_aim` wrote before this frame's fixed loop, on the hull and
/// through the camera this frame draws.
fn update_intent_reticle(
    on_screen: OnScreen,
    committed: Res<CommittedAim>,
    mut reticle: Query<
        (
            &mut Node,
            &mut BackgroundColor,
            &mut Visibility,
            &ComputedUiRenderTargetInfo,
        ),
        With<IntentReticle>,
    >,
) {
    let (mut node, mut background, mut visibility, target) = reticle
        .single_mut()
        .expect("entering a match spawns exactly one intent cursor");
    // Before a tank's first commitment there is no point to draw.
    let seen = on_screen.picture().and_then(|picture| {
        let point = committed.get(picture.sight.tank)?;
        let at = on_screen.project(picture.sight.hull * point)?;
        // Physical pixels to this node's own.
        let scale = target.scale_factor();
        Some((at / scale, at.distance(picture.mark) / scale))
    });
    let look = crate::sight::look::get();
    let (gone, whole) = look.intent_fade_ui_px.0;
    let Some((at, left)) = seen.filter(|(_, left)| *left > gone) else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    let corner = at - Vec2::splat(look.intent.diameter_ui_px.0 / 2.0);
    node.left = Val::Px(corner.x);
    node.top = Val::Px(corner.y);
    let colour = look.intent.colour();
    let share = ((left - gone) / (whole - gone)).min(1.0);
    background.0 = colour.with_alpha(colour.alpha() * share);
    visibility.set_if_neq(Visibility::Visible);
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
    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::firecontrol::{RangeTable, lay::SightLine};
    use crate::sight::instrument::Instrument;
    use crate::tank::{GunnerView, Hull, Rig};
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
        world.run_system_once(spawn_intent_reticle).unwrap();
        world.run_system_once(spawn_view_death_overlay).unwrap();
        world.run_system_once(spawn_toast).unwrap();
        world.run_system_once(spawn_range_readout).unwrap();
        let look = crate::sight::look::get();
        let (node, colour) = world
            .query_filtered::<(&Node, &BackgroundColor), With<IntentReticle>>()
            .single(&world)
            .unwrap();
        assert_eq!(node.width, Val::Px(look.intent.diameter_ui_px.0));
        assert_eq!(node.height, Val::Px(look.intent.diameter_ui_px.0));
        assert_eq!(colour.0.to_linear(), look.intent.colour().to_linear());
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
        label::<RangeReadout>(&mut world, &look.range);
        let readout = world
            .query_filtered::<&Node, With<RangeReadout>>()
            .single(&world)
            .unwrap();
        assert_eq!(readout.left, Val::Px(look.range_inset_ui_px.0));
        assert_eq!(
            readout.bottom,
            Val::Px(crate::drive_hud::top_px() + look.range_inset_ui_px.0)
        );
        let mut toast = Toast::default();
        toast.show("fixture");
        assert_eq!(toast.remaining, look.toast_seconds.0);
    }

    /// One coordinate system for the player: laid out by Bevy's own layout, at any window and UI
    /// scale, each plate's origin stands on the projection of the line it rides, a ring has the range
    /// set at its index, the surround's hole stands on the glass's axis, and the cursor on the
    /// committed point. Third person shows none of it. The camera looks away from the gun as it does
    /// while the gun turns.
    ///
    /// Mutants: a camera-logical point written to `Val::Px` unconverted; the window's scale without
    /// `UiScale`; a stale placement, or the last tank's plates; a hole pinned to the screen's centre;
    /// a plate's corner for its origin; a ring on the mark, still, or turned the wrong way; a cursor
    /// that stays over the mark it has reached; a glass left over the third-person view.
    #[test]
    fn the_glass_is_laid_out_on_the_drawn_sight() {
        use crate::settings::UiScalePercent;
        use bevy::window::WindowResolution;

        type SightNodes = Or<(With<glass::Glass>, With<IntentReticle>)>;
        const VIEWPORT: UVec2 = UVec2::new(1280, 720);
        // Fixture: an ordinary display, two fractional desktop scalings and a retina 2x.
        const WINDOW_SCALES: [f32; 5] = [1.0, 1.25, 1.5, 2.0, 1.0];
        /// Fixture: a gun far from the origin.
        const GUN: Vec3 = Vec3::new(137.0, 4.6, -512.0);
        const FIELD_DEG: f32 = 16.0;
        const AXIS_BELOW_DEG: f32 = 2.0;
        /// Physical pixels of slack for round-off through projection and layout.
        const ROUND_OFF: f32 = 0.02;

        let mut app = App::new();
        app.add_plugins(crate::gpu_less_default_plugins(Some(Window {
            resolution: WindowResolution::new(VIEWPORT.x, VIEWPORT.y)
                .with_scale_factor_override(1.0),
            ..default()
        })))
        .insert_resource(SightMode::Gunner)
        .init_resource::<Ranging>()
        .add_systems(Startup, (spawn_intent_reticle, spawn_glass))
        .init_resource::<CommittedAim>()
        .add_plugins((
            glass::plugin,
            mount_placement,
            crate::aim::tests::mount_layout_fixture,
        ));
        // `App::run` normally drives plugin finish/cleanup; a bare `update()` loop must do it.
        while app.plugins_state() == bevy::app::PluginsState::Adding {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        app.finish();
        app.cleanup();

        let sight = SightLine::new(
            Vec3::ZERO,
            Vec3::new(-0.4, 0.1, -0.2),
            Vec2::ZERO,
            1000.0,
            AXIS_BELOW_DEG.to_radians(),
        );
        let round = RangeTable::test_rows(&[(0.0, 0.0), (1000.0, 0.01), (4000.0, 0.06)]);
        let world = app.world_mut();
        world.spawn((
            Camera3d::default(),
            Projection::Perspective(PerspectiveProjection {
                fov: glass::lens_fov(
                    FIELD_DEG.to_radians(),
                    VIEWPORT.x as f32 / VIEWPORT.y as f32,
                ),
                ..default()
            }),
            Transform::from_translation(GUN + sight.lens()),
            PlayerView,
        ));
        let gun = world.spawn(Transform::from_translation(GUN)).id();
        let hull = world.spawn((Hull, Transform::IDENTITY)).id();
        // One tank for each way of reading the range.
        let tanks = [
            Instrument::threaded(),
            Instrument::test(FIELD_DEG, AXIS_BELOW_DEG, 4000.0),
        ]
        .map(|instrument| {
            let mut views = crate::tests::tank_views(1.0);
            views.gunner = GunnerView::test(sight, instrument, round.clone());
            views.gunner.coaxial = Some(round.clone());
            let rig = Rig {
                hull,
                turret: hull,
                gunner_yaw: gun,
                gun,
                muzzle: gun,
            };
            world.spawn((views, rig)).id()
        });
        world
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);

        app.update();
        let ui_scales = [UiScalePercent::min(), 100, 115, UiScalePercent::max()];
        for (window, window_scale) in WINDOW_SCALES.into_iter().enumerate() {
            let world = app.world_mut();
            world
                .query::<&mut Window>()
                .single_mut(world)
                .unwrap()
                .resolution
                .set_scale_factor_override(Some(window_scale));
            for (turn, percent) in ui_scales.into_iter().enumerate() {
                app.insert_resource(UiScale(UiScalePercent(percent).factor()));
                let (tank, other) = match (window + turn) % 2 {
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
                        .insert(Transform::from_translation(GUN).with_rotation(rotation));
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
                    glass::tests::assert_laid_out(world, centre, at_mark, ROUND_OFF, &case);

                    let (cursor, visibility) = world
                        .query_filtered::<(&UiGlobalTransform, &Visibility), With<IntentReticle>>()
                        .single(world)
                        .unwrap();
                    assert_eq!(*visibility == Visibility::Hidden, arrived, "{case}");
                    // Layout rounds a plain node to the pixel grid.
                    let rounded = 0.5 + ROUND_OFF;
                    let miss = |a: Vec2, b: Vec2| (a - b).abs().max_element();
                    assert!(
                        arrived || miss(cursor.translation, committed) <= rounded,
                        "{case}: the cursor at {} misses {committed}",
                        cursor.translation,
                    );

                    *world.resource_mut::<SightMode>() = SightMode::ThirdPerson;
                    app.update();
                    let world = app.world_mut();
                    let bore =
                        projected(world, GUN + rotation * Vec3::NEG_Z * *crate::aim::MAX_RANGE);
                    let shown: Vec<_> = world
                        .query_filtered::<&Visibility, SightNodes>()
                        .iter(world)
                        .copied()
                        .collect();
                    assert_eq!(shown, [Visibility::Hidden; 2], "{case}");
                    let dots = crate::aim::tests::laid_out_indicator_centres(world);
                    for ((kind, at), want) in dots.into_iter().zip([bore, committed]) {
                        assert!(
                            miss(at, want) <= rounded,
                            "{case}: the {kind} dot at {at} misses {want}"
                        );
                    }
                }
            }
        }
    }
}
