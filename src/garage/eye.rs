//! The Garage's eye: a camera of its own that fills the window while the start screen shows, and the
//! walk a drag takes it on. It looks at the tank from wherever it stands.
//!
//! The player's camera is not borrowed: its writers, its captors and its listener stay as they are,
//! and it goes dark for as long as the Garage shows ([`hand_over`]). It stays the declared
//! `PlayerView`, so the levels of detail are still chosen for it, and what stands in the Garage opts
//! out of them.

use bevy::camera::{Exposure, Hdr, RenderTarget};
use bevy::math::vec2;
use bevy::picking::hover::DirectlyHovered;
use bevy::prelude::*;
use bevy::ui::IsDefaultUiCamera;
use bevy::window::PrimaryWindow;

use super::room::{self, Walk, in_game};
use crate::camera::window_view;
use crate::curve::CURVE;
use crate::flow::{Flow, FlowScoped};
use crate::render_policy::CameraProfile;
use crate::render_scale::NativeResolution;
use crate::settings::Settings;
use crate::view::PlayerView;
use crate::warm_up;

/// Resolution: how far off an edge of the walk a place still counts as on it, metres.
const ON_THE_WALK: f32 = 1e-3;

/// Where the eye stands on the walk, kept from one visit to the next.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub(crate) struct Eye {
    /// Metres round the rectangle, growing to the eye's own right.
    along: f32,
    height: f32,
}

/// The eye's camera.
#[derive(Component)]
pub(super) struct EyeCamera;

impl Eye {
    /// The place the Garage first opens at.
    pub(crate) fn opening() -> Self {
        Self::at(room::get().opening.0).expect("the room's data refuses an opening off the walk")
    }

    /// The eye at a place `(x, y, z)` of the room's file; `None` off its walk.
    pub(crate) fn at(place: (f32, f32, f32)) -> Option<Self> {
        Self::on(room::get().walk(), place)
    }

    pub(super) fn on(walk: &Walk, (x, y, z): (f32, f32, f32)) -> Option<Self> {
        let heights = walk.height.0;
        let height = (heights.low..=heights.high).contains(&z).then_some(z)?;
        let along = walk.along(vec2(x, y))?;
        Some(Self { along, height })
    }

    pub(super) fn pose(self) -> Transform {
        let room = room::get();
        let at = room.walk().place(self.along);
        Transform::from_translation(in_game(at.x, at.y, self.height))
            .looking_at(room.walk().looks_at.0.0, Vec3::Y)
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

    pub(super) fn length(&self) -> f32 {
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

    /// How far inside the rectangle `at` lies, metres; below zero outside it.
    pub(super) fn inside(&self, at: Vec2) -> f32 {
        let (low, high) = (
            vec2(self.x.0.low, self.y.0.low),
            vec2(self.x.0.high, self.y.0.high),
        );
        (at - low).min(high - at).min_element()
    }
}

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
                look.run_if(resource_changed::<Eye>),
                fit.run_if(in_state(Flow::Lobby)),
            ),
        )
        .add_observer(warm_the_last_pass);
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
        Projection::Perspective(PerspectiveProjection::default()), // `fit` sets its field.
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

/// The start screen's root, which covers the window behind its panels: where the mouse is on no panel, it
/// is on the room.
#[derive(Component)]
#[require(DirectlyHovered)]
pub(crate) struct BareRoom;

/// A drag that begins on the [`BareRoom`] takes hold of it: drawn
/// right, it turns right and the eye goes left; drawn down, the eye rises. One that begins on a
/// panel is the panel's.
pub(crate) fn drag(
    drag: On<PointerDrag>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut eye: ResMut<Eye>,
) {
    if drag.original_event_target() != drag.entity || drag.button != PointerButton::Primary {
        return;
    }
    let Some(window) = crate::state::primary_window(windows.single()) else {
        return; // The window is closing.
    };
    let (room, drawn) = (room::get(), drag.delta / window.height());
    let (walk, (along, up)) = (room.walk(), room.drag.0);
    eye.along = (eye.along - drawn.x * along.0).rem_euclid(walk.length());
    let heights = walk.height.0;
    eye.height = (eye.height + drawn.y * up.0).clamp(heights.low, heights.high);
}

fn look(eye: Res<Eye>, mut cameras: Query<&mut Transform, With<EyeCamera>>) {
    for mut transform in &mut cameras {
        *transform = eye.pose();
    }
}

/// Fit the eye's field to the window.
fn fit(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut eyes: Query<&mut Projection, With<EyeCamera>>,
) {
    let Some(window) = crate::state::primary_window(windows.single()) else {
        return; // The window is closing.
    };
    if window.physical_height() == 0 {
        return; // Minimised, it shows nothing.
    }
    let field = field(room::get().walk(), window.width() / window.height());
    for mut lens in &mut eyes {
        if let Projection::Perspective(now) = lens.as_ref()
            && now.fov != field
        {
            *lens = Projection::Perspective(PerspectiveProjection {
                fov: field,
                ..now.clone()
            });
        }
    }
}

/// The vertical field, radians, of a picture `aspect` times as wide as high: the file's lens, and
/// less of it in a picture wider than the yard is cut for, whose sides would show the yard's end.
fn field(walk: &Walk, aspect: f32) -> f32 {
    let half = (walk.lens.0.0 / 2.0).to_radians().tan();
    2.0 * (half * (walk.widest.0.0 / aspect).min(1.0)).atan()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No window sees past the yard's sides, however wide, and every one the yard is cut for sees by
    /// the file's lens. Mutant: a field that forgets the window's width.
    #[test]
    fn a_window_wider_than_the_yard_is_cut_for_sees_no_wider() {
        let walk = room::get().walk();
        let (lens, widest) = (walk.lens.0.0.to_radians(), walk.widest.0.0);
        let across = |aspect: f32| (field(walk, aspect) / 2.0).tan() * aspect;
        for aspect in [4.0 / 3.0, 16.0 / 9.0, widest] {
            assert!((field(walk, aspect) - lens).abs() < 1e-5, "{aspect}");
        }
        for aspect in [widest * 1.01, 32.0 / 9.0, 48.0 / 9.0] {
            assert!((across(aspect) - across(widest)).abs() < 1e-5, "{aspect}");
        }
    }
}
