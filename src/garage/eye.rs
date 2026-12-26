//! The Garage's eye: a camera of its own that fills the window while the start screen shows, and the
//! walk a drag takes it on. It looks at the middle of the stand from wherever it stands.
//!
//! The player's camera is not borrowed: its writers, its captors and its listener stay as they are,
//! and it goes dark for as long as the Garage shows ([`hand_over`]). It stays the declared
//! `PlayerView`, so the levels of detail are still chosen for it, and what stands in the Garage opts
//! out of them.

use bevy::camera::Exposure;
use bevy::math::vec2;
use bevy::prelude::*;
use bevy::ui::IsDefaultUiCamera;
use bevy::window::PrimaryWindow;

use super::room::{self, Walk, in_game};
use crate::camera::window_view;
use crate::flow::Flow;
use crate::render_policy::CameraProfile;
use crate::view::PlayerView;

/// Resolution: how far off an edge of the walk a place still counts as on it, metres.
const ON_THE_WALK: f32 = 1e-3;

/// Where the eye stands on the walk.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Eye {
    /// Metres round the rectangle, growing to the eye's own right.
    along: f32,
    height: f32,
}

impl Eye {
    /// The eye at a place `(x, y, z)` of the room's file; `None` off its walk.
    pub(crate) fn at(place: (f32, f32, f32)) -> Option<Self> {
        Self::on(&room::get().walk, place)
    }

    pub(super) fn on(walk: &Walk, (x, y, z): (f32, f32, f32)) -> Option<Self> {
        let heights = walk.height.0;
        let height = (heights.low..=heights.high).contains(&z).then_some(z)?;
        let along = walk.along(vec2(x, y))?;
        Some(Self { along, height })
    }

    fn pose(self) -> Transform {
        let room = room::get();
        let at = room.walk.place(self.along);
        Transform::from_translation(in_game(at.x, at.y, self.height))
            .looking_at(room.stand.centre.0.0, Vec3::Y)
    }
}

impl Walk {
    /// The rectangle's edges, in the order an eye that steps to its own right meets them.
    fn edges(&self) -> [(Vec2, Vec2); 4] {
        let (x, y) = (self.x.0, self.y.0);
        let corners = [
            vec2(x.high, y.low),
            vec2(x.high, y.high),
            vec2(x.low, y.high),
            vec2(x.low, y.low),
        ];
        std::array::from_fn(|edge| (corners[edge], corners[(edge + 1) % 4]))
    }

    fn length(&self) -> f32 {
        self.edges()
            .iter()
            .map(|(from, to)| from.distance(*to))
            .sum()
    }

    fn place(&self, along: f32) -> Vec2 {
        let mut left = along.rem_euclid(self.length());
        let edges = self.edges();
        for (from, to) in edges {
            let edge = from.distance(to);
            if left <= edge {
                return from.lerp(to, left / edge);
            }
            left -= edge;
        }
        // Rounding alone gets here: the edges sum to the length.
        edges[0].0
    }

    fn along(&self, at: Vec2) -> Option<f32> {
        let mut walked = 0.0;
        for (from, to) in self.edges() {
            let (edge, done) = (from.distance(to), from.distance(at));
            if (done + at.distance(to) - edge).abs() <= ON_THE_WALK {
                return Some(walked + done);
            }
            walked += edge;
        }
        None
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, open)
        .add_systems(OnEnter(Flow::Lobby), hand_over)
        .add_systems(OnExit(Flow::Lobby), hand_over)
        .add_systems(Update, look);
}

/// The camera waits dark from startup, when the player's settings are first given out.
fn open(mut images: ResMut<Assets<Image>>, mut commands: Commands) {
    let room = room::get();
    let eye =
        Eye::at(room.walk.opening.0).expect("the room's data refuses an opening off the walk");
    commands.spawn((
        Name::new("Garage eye"),
        window_view(),
        Camera {
            is_active: false,
            // Before the player's, so no two cameras of the window tie.
            order: -1,
            clear_color: ClearColorConfig::Custom(Color::BLACK),
            ..default()
        },
        CameraProfile::Garage,
        Exposure {
            ev100: room.exposure_ev100.0,
        },
        Projection::Perspective(PerspectiveProjection {
            fov: room.walk.lens.0.to_radians(),
            ..default()
        }),
        // Without one its pipelines would be others than the warm-up built (`sky::settled`).
        room.bounce.light(&mut images),
        // The bounce is all the indirect light there is: without this, Bevy's global 80 cd/m2, nothing
        // to a Battle's daylight, would drown a night's lamps.
        AmbientLight {
            brightness: 0.0,
            ..default()
        },
        eye.pose(),
        eye,
    ));
}

/// The window and its UI belong to the Garage's eye in the start screen and to the player's view on
/// every other. Bevy lays the UI out for the marked camera, and for the topmost one, dark or not,
/// where none is marked.
fn hand_over(
    flow: Res<State<Flow>>,
    mut views: Query<(Entity, &mut Camera, Has<Eye>), Or<(With<Eye>, With<PlayerView>)>>,
    mut commands: Commands,
) {
    let garage = *flow.get() == Flow::Lobby;
    for (view, mut camera, is_eye) in &mut views {
        camera.is_active = is_eye == garage;
        if camera.is_active {
            commands.entity(view).insert(IsDefaultUiCamera);
        } else {
            commands.entity(view).remove::<IsDefaultUiCamera>();
        }
    }
}

/// A drag that begins on the bare room, which the start screen's root covers, takes hold of it: drawn
/// right, it turns right and the eye goes left; drawn down, the eye rises. One that begins on a
/// panel is the panel's.
pub(crate) fn drag(
    drag: On<PointerDrag>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut eyes: Query<&mut Eye>,
) {
    if drag.original_event_target() != drag.entity || drag.button != PointerButton::Primary {
        return;
    }
    let Some(window) = crate::state::primary_window(windows.single()) else {
        return; // The window is closing.
    };
    let mut eye = eyes
        .single_mut()
        .expect("the Garage opens its one eye at startup");
    let room::Room {
        walk, drag: hand, ..
    } = room::get();
    let drawn = drag.delta / window.height();
    let (along, up) = hand.0;
    eye.along = (eye.along - drawn.x * along).rem_euclid(walk.length());
    let heights = walk.height.0;
    eye.height = (eye.height + drawn.y * up).clamp(heights.low, heights.high);
}

fn look(mut eyes: Query<(&Eye, &mut Transform), Changed<Eye>>) {
    for (eye, mut transform) in &mut eyes {
        *transform = eye.pose();
    }
}
