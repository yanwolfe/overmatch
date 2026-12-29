use bevy::camera::NormalizedRenderTarget;
use bevy::picking::backend::HitData;
use bevy::picking::pointer::{Location, PointerId};
use bevy::ui::UiGlobalTransform;

use super::*;
use crate::net::ui_ownership::{client_ui_app, enter};

fn start_screen() -> App {
    let mut app = client_ui_app();
    app.world_mut().spawn(Camera2d);
    enter(&mut app, Flow::Lobby);
    app
}

fn counts(app: &App) -> Vec<u16> {
    app.world().resource::<Garage>().shells().counts().to_vec()
}

/// What the player reads: each kind's number, and how many more of it can be loaded.
fn read(app: &mut App) -> (Vec<String>, Vec<Option<String>>) {
    let (mut counts, mut more) = (Vec::new(), Vec::new());
    let world = app.world_mut();
    for (shows, text, node) in world.query::<(&Shows, &Text, &Node)>().iter(world) {
        let said = (node.display != Display::None).then(|| text.0.clone());
        match shows {
            Shows::Count(kind) => counts.push((*kind, said.expect("a number"))),
            Shows::More(kind) => more.push((*kind, said)),
            Shows::Loaded(_) | Shows::Room(_) => {}
        }
    }
    counts.sort();
    more.sort();
    (
        counts.into_iter().map(|(_, said)| said).collect(),
        more.into_iter().map(|(_, said)| said).collect(),
    )
}

/// A frame in which `passed` has gone by with the mouse button down on `held`, `struck` in it or
/// before. It runs `Update` alone: the device gather of a whole frame would take the hand away.
fn frame(app: &mut App, held: OneShell, struck: bool, passed: Duration) {
    let world = app.world_mut();
    let buttons: Vec<(Entity, bool)> = (world.query::<(Entity, &OneShell)>().iter(world))
        .map(|(at, does)| (at, held == *does))
        .collect();
    for (at, on) in buttons {
        world.entity_mut(at).insert(Hovered(on));
    }
    let mut mouse = world.resource_mut::<ButtonInput<MouseButton>>();
    mouse.reset_all();
    mouse.press(MouseButton::Left);
    if !struck {
        mouse.clear_just_pressed(MouseButton::Left);
    }
    world.resource_mut::<Time<Real>>().advance_by(passed);
    world.run_schedule(Update);
}

const FEWER: OneShell = OneShell {
    kind: 0,
    more: false,
};
const MORE: OneShell = OneShell {
    kind: 0,
    more: true,
};

/// A press is one shell, however slow the click; a held button goes on, up to what the tank takes beside
/// the other kinds, and there it goes dark. A click that took several, or a button that ran past the
/// places or gave no sign of the end, would leave the player with a load they did not mean.
#[test]
fn a_press_is_one_shell_and_a_held_button_goes_on_until_no_more_fit() {
    let mut app = start_screen();
    let before = counts(&app)[0];
    let click = Duration::from_secs_f32(look::get().lobby.shells_hold_secs.0).mul_f32(0.9);
    frame(&mut app, FEWER, true, Duration::ZERO);
    frame(&mut app, FEWER, false, click);
    assert_eq!(counts(&app)[0], before - 1);
    let (shown, more) = read(&mut app);
    assert_eq!(shown[0], (before - 1).to_string());
    let garage = app.world().resource::<Garage>();
    let most = garage.shells().room(0, garage.tank().sheet());
    let left = format!("+{}", most - (before - 1));
    assert_eq!(more[0], Some(left), "the place it left too");

    frame(&mut app, MORE, true, Duration::ZERO);
    frame(&mut app, MORE, false, Duration::from_secs(60));
    assert_eq!(counts(&app)[0], most);
    let (shown, more) = read(&mut app);
    assert_eq!((&shown[0], &more[0]), (&most.to_string(), &None));
    let world = app.world_mut();
    let off = |world: &mut World, which| {
        (world.query::<(&OneShell, &Filled)>().iter(world))
            .find_map(|(does, button)| (*does == which).then_some(button.off))
    };
    assert_eq!(
        (off(world, MORE), off(world, FEWER)),
        (Some(true), Some(false))
    );
}

/// A press on a line loads what lies before it, and no more than there is room for: a line that ran
/// backwards, stopped short of an end or took the other kinds' places would load what was not asked for.
#[test]
fn a_press_on_a_line_loads_as_many_as_lie_before_it() {
    let mut app = start_screen();
    let world = app.world_mut();
    let (line, rail) = (world.query::<(Entity, &Line, &Children)>().iter(world))
        .find_map(|(at, line, rail)| (line.0 == 0).then_some((at, rail[0])))
        .expect("each kind has its line");
    let (rail, lies) = (world
        .query::<(&ComputedNode, &UiGlobalTransform)>()
        .get(world, rail))
    .expect("the line has its rail");
    let (middle, size) = (lies.translation, rail.size.x);
    assert!(size > 0.0, "the fixture lays the screen out");
    let garage = world.resource::<Garage>();
    let sheet = garage.tank().sheet();
    let (room, places) = (
        garage.shells().room(0, sheet),
        sheet.main_gun().shell_places() as u16,
    );
    let tenth = (f32::from(places) / 10.0).round() as u16;
    // As shares of the rail from its middle.
    for (at, loads) in [(-0.4, tenth), (-0.6, 0), (0.5, room)] {
        app.world_mut().trigger(PointerPress {
            entity: line,
            pointer: Pointer::new(
                PointerId::Mouse,
                Location {
                    target: NormalizedRenderTarget::None {
                        width: 1,
                        height: 1,
                    },
                    position: middle + Vec2::X * at * size,
                },
            ),
            button: PointerButton::Primary,
            hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
            count: 1,
        });
        assert_eq!(counts(&app)[0], loads, "{at}");
    }
}
