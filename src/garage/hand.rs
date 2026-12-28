//! The player's hand on the tank: where they point ([`Sight`], which the viewer and the armour's label
//! read) and what they click.

use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::system::SystemParam;
use bevy::picking::hover::DirectlyHovered;
use bevy::picking::pointer::{PointerId, PointerLocation, PointerPressState};
use bevy::prelude::*;

use super::eye::{BareRoom, EyeCamera};
use crate::flow::Flow;
use crate::tank_viewer::{Look, Pick, Sight, Sighted};

/// Resolution: a button let go within so many logical pixels of where it went down is a click, and past
/// them the drag that turned the tank. A hand shakes by one or two.
const CLICK: f32 = 4.0;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, look.in_set(Sighted).run_if(in_state(Flow::Lobby)))
        .add_systems(OnExit(Flow::Lobby), leave)
        .add_observer(press)
        .add_observer(click);
}

/// The mouse, as picking knows it: a capture's hand moves no pointer of the window.
#[derive(SystemParam)]
struct Mouse<'w, 's> {
    pointers: Query<
        'w,
        's,
        (
            &'static PointerId,
            &'static PointerLocation,
            &'static PointerPressState,
        ),
    >,
    windows: Query<'w, 's, &'static Window>,
}

impl Mouse<'_, '_> {
    /// Where it is on its screen, in that screen's own logical pixels, while it holds no button. `None` out
    /// of the window too.
    fn free(&self) -> Option<Vec2> {
        let mut pointers = self.pointers.iter();
        let (_, at, pressed) = pointers.find(|(id, ..)| **id == PointerId::Mouse)?;
        let at = at.location().filter(|_| !pressed.is_any_pressed())?;
        // Picking keeps the place where the mouse left the window.
        let gone = match at.target {
            NormalizedRenderTarget::Window(window) => (self.windows.get(window.entity()))
                .is_ok_and(|window| window.cursor_position().is_none()),
            _ => false,
        };
        (!gone).then_some(at.position)
    }
}

/// The eye the player sees the tank with.
type Eyes<'w, 's> = Query<'w, 's, (&'static Camera, &'static GlobalTransform), With<EyeCamera>>;

/// The line of sight through `mouse`; `None` through an eye that has not yet drawn.
fn through(mouse: Vec2, eyes: &Eyes) -> Option<Ray3d> {
    let (camera, eye) = eyes.iter().next()?;
    camera.viewport_to_world(eye, mouse).ok()
}

/// No panel lies under the mouse, and it does not move the eye.
fn look(
    mouse: Mouse,
    rooms: Query<&DirectlyHovered, With<BareRoom>>,
    eyes: Eyes,
    mut sight: ResMut<Sight>,
) {
    let on_the_room = rooms.iter().any(DirectlyHovered::get);
    let mouse = mouse.free().filter(|_| on_the_room);
    let look = mouse.and_then(|mouse| {
        let line = through(mouse, &eyes)?;
        Some(Look { line, mouse })
    });
    sight.set_if_neq(Sight(look));
}

fn leave(mut sight: ResMut<Sight>) {
    *sight = Sight::default();
}

/// Where the button went down on the room.
#[derive(Component)]
struct Pressed(Vec2);

fn press(press: On<PointerPress>, rooms: Query<(), With<BareRoom>>, mut commands: Commands) {
    if press.button == PointerButton::Primary
        && press.original_event_target() == press.entity
        && rooms.contains(press.entity)
    {
        let at = press.pointer.position;
        commands.entity(press.entity).insert(Pressed(at));
    }
}

fn click(
    click: On<PointerClick>,
    rooms: Query<&Pressed, With<BareRoom>>,
    eyes: Eyes,
    mut commands: Commands,
) {
    let Ok(pressed) = rooms.get(click.entity) else {
        return; // Another node.
    };
    let at = click.pointer.position;
    if click.button == PointerButton::Primary
        && click.original_event_target() == click.entity
        && at.distance(pressed.0) < CLICK
        && let Some(line) = through(at, &eyes)
    {
        commands.trigger(Pick(line));
    }
}
