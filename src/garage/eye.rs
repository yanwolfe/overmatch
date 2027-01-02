//! The Garage's eye: a camera of its own that fills the window while the start screen shows, and what the
//! player's hand does with it. It turns about a point of the tank, as near or far as they like, and never
//! under the floor. It may leave the room, which opens for it (`super::building`).
//!
//! The player's camera is not borrowed: its writers, its captors and its listener stay as they are,
//! and it goes dark for as long as the Garage shows ([`hand_over`]). It stays the declared
//! `PlayerView`, so the levels of detail are still chosen for it, and what stands in the Garage opts
//! out of them.

use bevy::camera::{Exposure, Hdr, RenderTarget};
use bevy::input::mouse::MouseScrollPixelsPerLine;
use bevy::picking::hover::DirectlyHovered;
use bevy::prelude::*;
use bevy::ui::IsDefaultUiCamera;
use bevy::window::PrimaryWindow;

use super::Garage;
use super::room::{self, Room, in_game};
use super::stand::Places;
use crate::camera::window_view;
use crate::curve::CURVE;
use crate::flow::{Flow, FlowScoped};
use crate::render_policy::CameraProfile;
use crate::render_scale::NativeResolution;
use crate::settings::Settings;
use crate::view::PlayerView;
use crate::warm_up;

/// Resolution: metres before the eye from which things are drawn, close enough to look at a bolt.
const NEAR: f32 = 0.05;

/// Where the eye is, kept from one visit to the next.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub(crate) struct Eye {
    /// The point it turns about and looks at, in the game's axes.
    about: Vec3,
    /// Radians round that point, growing to the eye's own right, and over it.
    round: f32,
    over: f32,
    /// Metres from it.
    off: f32,
}

impl Eye {
    /// The place the Garage first opens at.
    pub(crate) fn opening() -> Self {
        Self::at(room::get().eye.opening.0).expect("`Room::check` refuses an opening out of reach")
    }

    /// The eye at a place `(x, y, z)` of the room's file, turned to the point it looks at as the Garage opens;
    /// `None` where no hand can bring it.
    pub(crate) fn at(place: (f32, f32, f32)) -> Option<Self> {
        Self::within(room::get(), place)
    }

    pub(super) fn within(room: &Room, (x, y, z): (f32, f32, f32)) -> Option<Self> {
        let about = room.view().looks_at.0.0;
        let (out, off) = (in_game(x, y, z) - about).normalize_and_length();
        let eye = Self {
            about,
            round: out.x.atan2(out.z),
            over: out.y.asin(),
            off,
        };
        let reach = room.eye.nearest.0.0..=room.view().farthest.0.0;
        (reach.contains(&off) && eye.held(room) == eye).then_some(eye)
    }

    /// Kept from standing on its head and off the floor, by rising round its point.
    fn held(self, room: &Room) -> Self {
        let steepest = room.eye.steepest.0.0.to_radians();
        let to_the_floor = (self.about.y - room.view().lowest.0.0) / self.off;
        let lowest = -to_the_floor.min(1.0).asin();
        Self {
            over: self.over.clamp(lowest.max(-steepest), steepest),
            ..self
        }
    }

    pub(super) fn pose(self) -> Transform {
        let eye = self.held(room::get());
        let turned = Quat::from_euler(EulerRot::YXZ, eye.round, -eye.over, 0.0);
        Transform::from_translation(eye.about + turned * Vec3::Z * eye.off).with_rotation(turned)
    }

    /// Turned by a hand ([`Drawn::Round`]).
    fn turned(self, turn: Vec2) -> Self {
        let room = room::get();
        let eye = self.held(room);
        Self {
            round: eye.round - turn.x,
            over: eye.over + turn.y,
            ..eye
        }
        .held(room)
    }

    /// The point it would turn about once a hand has drawn the tank along with it by `drawn`.
    fn drawn_along(self, drawn: Vec2) -> Vec3 {
        let pose = self.pose();
        let half = (room::get().eye.lens.0.0 / 2.0).to_radians().tan();
        self.about + (pose.up() * drawn.y - pose.right() * drawn.x) * (2.0 * half * self.off)
    }

    /// `times` as far off.
    fn away(self, times: f32) -> Self {
        let room = room::get();
        let off = self.off * times;
        Self {
            off: off.clamp(room.eye.nearest.0.0, room.view().farthest.0.0),
            ..self
        }
    }
}

/// The eye's camera.
#[derive(Component)]
pub(super) struct EyeCamera;

/// What the lit room gives the tank and all that shines. Bevy draws a view without its maps until
/// they are on the GPU, by other pipelines than the warm-up built, so they are made while the game
/// loads and not as the camera is.
#[derive(Resource)]
struct Bounced(EnvironmentMapLight);

pub(super) fn plugin(app: &mut App) {
    app.insert_resource(Eye::opening())
        .add_systems(Startup, bounce)
        .add_systems(OnEnter(Flow::Lobby), (hand_over, open))
        .add_systems(OnExit(Flow::Lobby), hand_over)
        .add_systems(
            Update,
            (
                stay_on.run_if(resource_changed::<Garage>),
                look.run_if(resource_changed::<Eye>),
            )
                .chain(),
        )
        .add_observer(warm_the_last_pass)
        .add_observer(cover)
        .add_observer(uncover)
        .add_observer(drag)
        .add_observer(wheel);
}

fn bounce(mut images: ResMut<Assets<Image>>, mut commands: Commands) {
    commands.insert_resource(Bounced(room::files().bounce.light(&mut images)));
}

/// The camera lives as long as the start screen shows: one that waited dark would hold the textures
/// of its last frame through every Battle.
fn open(eye: Res<Eye>, settings: Res<Settings>, bounced: Res<Bounced>, mut commands: Commands) {
    let room = room::get();
    commands.spawn((
        Name::new("Garage eye"),
        EyeCamera,
        FlowScoped(Flow::Lobby),
        window_view(*settings),
        Camera {
            // Before the player's, so no two cameras of the window tie.
            order: -1,
            clear_color: ClearColorConfig::Custom(Color::BLACK),
            ..default()
        },
        IsDefaultUiCamera,
        CameraProfile::Garage,
        Exposure {
            ev100: room.exposure_ev100.0.0,
        },
        CURVE,
        Projection::Perspective(PerspectiveProjection {
            fov: room.eye.lens.0.0.to_radians(),
            near: NEAR,
            ..default()
        }),
        bounced.0.clone(),
        // The player's view has the map's haze, and a fog is in the key of every pipeline a view draws
        // with. The room's air is clear.
        DistanceFog {
            falloff: FogFalloff::Exponential { density: 0.0 },
            ..default()
        },
        eye.pose(),
    ));
}

/// The pass that lays the curve on is a pipeline of its own without a map's contrast, and no specimen in the
/// player's view asks for that one. So a camera of the Garage does, under the map where nothing of it stands,
/// and draws nowhere.
fn warm_the_last_pass(add: On<Add<warm_up::Rig>>, mut commands: Commands) {
    commands.spawn((
        Name::new("Garage last pass specimen"),
        Camera3d::default(),
        Hdr,
        CURVE,
        CameraProfile::Garage,
        RenderTarget::None { size: UVec2::ONE },
        NativeResolution,
        // Bevy skips a camera that clears and has nowhere to draw.
        Camera {
            clear_color: ClearColorConfig::None,
            ..default()
        },
        ChildOf(add.entity),
    ));
}

/// The window and its UI belong to the Garage's eye in the start screen and to the player's view on
/// every other. Bevy lays the UI out for the marked camera, and for the topmost one, dark or not,
/// where none is marked.
fn hand_over(
    flow: Res<State<Flow>>,
    mut views: Query<(Entity, &mut Camera), With<PlayerView>>,
    mut commands: Commands,
) {
    let garage = *flow.get() == Flow::Lobby;
    for (view, mut camera) in &mut views {
        camera.is_active = !garage;
        if garage {
            commands.entity(view).remove::<IsDefaultUiCamera>();
        } else {
            commands.entity(view).insert(IsDefaultUiCamera);
        }
    }
}

/// On what covers the whole start screen: the room behind it is not drawn.
#[derive(Component, Default)]
pub(crate) struct Covers;

fn cover(_over: On<Add<Covers>>, mut eyes: Query<&mut CameraProfile, With<EyeCamera>>) {
    for mut profile in &mut eyes {
        *profile = CameraProfile::CoveredGarage;
    }
}

/// The eye may have gone before, with its screen.
fn uncover(_gone: On<Remove<Covers>>, mut eyes: Query<&mut CameraProfile, With<EyeCamera>>) {
    for mut profile in &mut eyes {
        *profile = CameraProfile::Garage;
    }
}

/// The start screen's root, which covers the window behind its panels: where the mouse is on no panel, it
/// is on the room. A drag that begins there, and the wheel there, move the eye; elsewhere they are the
/// panel's.
#[derive(Component)]
#[require(DirectlyHovered)]
pub(crate) struct BareRoom;

/// What a hand that drags over a tank does, here and wherever a player looks at one.
pub(crate) enum Drawn {
    /// It turns it: radians by which the eye goes to its own left round the tank, and over it.
    Round(Vec2),
    /// It draws it along, by shares of the window's height.
    Along(Vec2),
}

impl Drawn {
    /// With the left button the hand turns the tank: drawn right, the eye goes left; drawn down, the eye rises. With the
    /// right one, or Shift held, it draws it along. `None` where it does neither, and in a window that is minimised.
    pub(crate) fn by(
        drag: &PointerDrag,
        window: &Window,
        keys: &ButtonInput<KeyCode>,
    ) -> Option<Self> {
        let height = window.height();
        if height == 0.0 {
            return None; // Minimised.
        }
        let drawn = drag.delta / height;
        let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
        match drag.button {
            PointerButton::Primary if !shift => Some(Self::Round(
                drawn * room::get().eye.turn.0.0 * f32::to_radians(1.0),
            )),
            PointerButton::Primary | PointerButton::Secondary => Some(Self::Along(drawn)),
            PointerButton::Middle => None,
        }
    }
}

/// How many times as far from a tank the wheel puts the eye: drawn up, it brings the tank nearer.
pub(crate) fn wheeled(scroll: &PointerScroll, line: &MouseScrollPixelsPerLine) -> f32 {
    // A wheel that is spun tells of several notches at once.
    let notches = scroll.to_lines(line).y.clamp(-1.0, 1.0);
    (-notches * room::get().eye.zoom.0.0).exp()
}

/// How near a tank an eye may come (m), and how steeply it may look down on it (radians).
pub(crate) fn nearest_and_steepest() -> (f32, f32) {
    let eye = &room::get().eye;
    (eye.nearest.0.0, eye.steepest.0.0.to_radians())
}

/// The hand takes hold of the tank.
fn drag(
    drag: On<PointerDrag>,
    rooms: Query<(), With<BareRoom>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    keys: Res<ButtonInput<KeyCode>>,
    (garage, places): (Res<Garage>, Res<Places>),
    mut eye: ResMut<Eye>,
) {
    if drag.original_event_target() != drag.entity || !rooms.contains(drag.entity) {
        return;
    }
    let Some(window) = crate::state::primary_window(windows.single()) else {
        return; // The window is closing.
    };
    match Drawn::by(&drag, window, &keys) {
        Some(Drawn::Round(turn)) => *eye = eye.turned(turn),
        Some(Drawn::Along(drawn)) => {
            eye.about = places.nearest(garage.tank(), eye.drawn_along(drawn));
        }
        None => {}
    }
}

fn wheel(
    scroll: On<PointerScroll>,
    rooms: Query<(), With<BareRoom>>,
    line: Res<MouseScrollPixelsPerLine>,
    mut eye: ResMut<Eye>,
) {
    if scroll.original_event_target() != scroll.entity || !rooms.contains(scroll.entity) {
        return;
    }
    *eye = eye.away(wheeled(&scroll, &line));
}

/// Another tank is picked, perhaps a smaller one: the eye turns about a point of that one.
fn stay_on(garage: Res<Garage>, places: Res<Places>, eye: ResMut<Eye>) {
    let about = places.nearest(garage.tank(), eye.about);
    eye.map_unchanged(|eye| &mut eye.about).set_if_neq(about);
}

pub(super) fn look(eye: Res<Eye>, mut cameras: Query<&mut Transform, With<EyeCamera>>) {
    for mut transform in &mut cameras {
        *transform = eye.pose();
    }
}
