use std::path::PathBuf;

use bevy::camera::NormalizedRenderTarget;
use bevy::input::touch::TouchPhase;
use bevy::picking::backend::HitData;
use bevy::picking::pointer::{Location, PointerId};

use super::*;
use crate::battle_mode::Lineup;
use crate::net::ui_ownership::{client_ui_app, enter};
use crate::settings::ScratchDir;

/// The start screen of a player whose choices are kept in `file`.
fn start_screen(file: PathBuf) -> App {
    let mut app = client_ui_app();
    let garage = Garage::kept(Some(file), app.world().resource::<Lineup>());
    app.insert_resource(garage);
    enter(&mut app, Flow::Lobby);
    app
}

fn counts(app: &App) -> Vec<u16> {
    app.world().resource::<Garage>().shells().counts().to_vec()
}

/// What the player reads: each kind's number, the total and the remark.
fn read(app: &mut App) -> (Vec<String>, String, String) {
    let (mut counts, mut total, mut remark) = (Vec::new(), None, None);
    let world = app.world_mut();
    for (says, text) in world.query::<(&Says, &Text)>().iter(world) {
        match says {
            Says::Count(kind) => counts.push((*kind, text.0.clone())),
            Says::Total => total = Some(text.0.clone()),
            Says::Remark => remark = Some(text.0.clone()),
        }
    }
    counts.sort();
    let counts = counts.into_iter().map(|(_, count)| count).collect();
    (counts, total.unwrap(), remark.unwrap())
}

/// A frame in which `passed` has gone by with the mouse button down on `held`, `struck` in it or
/// before. It runs `Update` alone: the device gather of a whole frame would take the hand away.
fn frame(app: &mut App, held: Option<Press>, struck: bool, passed: Duration) {
    let world = app.world_mut();
    let buttons: Vec<(Entity, bool)> = (world.query::<(Entity, &Press)>().iter(world))
        .map(|(at, press)| (at, held == Some(*press)))
        .collect();
    for (at, on) in buttons {
        world.entity_mut(at).insert(Hovered(on));
    }
    let mut mouse = world.resource_mut::<ButtonInput<MouseButton>>();
    mouse.reset_all();
    if held.is_some() {
        mouse.press(MouseButton::Left);
    }
    if !struck {
        mouse.clear_just_pressed(MouseButton::Left);
    }
    world.resource_mut::<Time<Real>>().advance_by(passed);
    world.run_schedule(Update);
}

const FEWER: Press = Press::Shell(0, ShellStep::Fewer);
const MORE: Press = Press::Shell(0, ShellStep::More);

/// A press is one shell, however slow the click; a held button goes on, up to what the sheet takes,
/// and there the player reads why it stops; the usual load is one press away. A click that took
/// several, a button that ran past the places or one that stopped without a word would each leave
/// the player with a load they did not mean.
#[test]
fn a_press_is_one_shell_and_a_held_button_goes_on_until_the_tank_is_full() {
    let scratch = ScratchDir::new("shells-held");
    let mut app = start_screen(scratch.dir.join(crate::garage::FILE));
    let usual = read(&mut app);
    let before = counts(&app)[0];
    let click = Duration::from_secs_f32(look::get().lobby.shells_hold_secs.0).mul_f32(0.9);
    frame(&mut app, Some(FEWER), true, Duration::ZERO);
    frame(&mut app, Some(FEWER), false, click);
    assert_eq!(counts(&app)[0], before - 1);
    assert_eq!(read(&mut app).0[0], (before - 1).to_string());

    frame(&mut app, Some(MORE), true, Duration::ZERO);
    frame(&mut app, Some(MORE), false, Duration::from_secs(60));
    let most = counts(&app)[0];
    let garage = app.world().resource::<Garage>();
    let refused = (garage.shells())
        .with(0, most + 1, garage.tank().sheet())
        .expect_err("a button held for a minute fills the tank");
    let (shown, _, said) = read(&mut app);
    assert_eq!(shown[0], most.to_string());
    assert_eq!(said, remark(Some(refused), 0, 0));

    frame(&mut app, Some(Press::Usual), true, Duration::ZERO);
    assert_eq!(read(&mut app), usual);
}

/// The wheel over a kind is one shell a line, up for more, and a trackpad's small steps add up to a
/// line. A sign or a remainder lost would send the number the wrong way or nowhere.
#[test]
fn a_line_of_the_wheel_is_one_shell_of_the_kind_under_it() {
    let scratch = ScratchDir::new("shells-wheel");
    let mut app = start_screen(scratch.dir.join(crate::garage::FILE));
    let before = counts(&app)[0];
    let world = app.world_mut();
    let picture = (world.query::<(Entity, &Picture)>().iter(world))
        .find_map(|(at, picture)| (picture.0 == 0).then_some(at))
        .expect("each kind has its picture");
    let line = **world.resource::<MouseScrollPixelsPerLine>();
    let nowhere = Location {
        target: NormalizedRenderTarget::None {
            width: 1,
            height: 1,
        },
        position: Vec2::ZERO,
    };
    for (unit, y, after) in [
        (MouseScrollUnit::Line, -1.0, before - 1),
        (MouseScrollUnit::Pixel, line / 2.0, before - 1),
        (MouseScrollUnit::Pixel, line / 2.0, before),
    ] {
        app.world_mut().trigger(PointerScroll {
            entity: picture,
            pointer: Pointer::new(PointerId::Mouse, nowhere.clone()),
            unit,
            x: 0.0,
            y,
            hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
            phase: TouchPhase::Moved,
        });
        assert_eq!(counts(&app)[0], after, "{y} {unit:?}");
    }
}

/// The choice is in the player's file once the hand rests, and when the player leaves the screen or
/// the game before that.
/// Kept in memory alone, it would be gone at the next start.
#[test]
fn the_choice_is_kept_when_the_hand_rests_and_when_the_player_leaves() {
    let scratch = ScratchDir::new("shells-kept");
    let mut app = start_screen(scratch.dir.join(crate::garage::FILE));
    let kept = |app: &App| {
        let lineup = app.world().resource::<Lineup>();
        let next_start = Garage::kept(Some(scratch.dir.join(crate::garage::FILE)), lineup);
        next_start.shells().counts().to_vec()
    };
    let usual = counts(&app);
    frame(&mut app, Some(FEWER), true, Duration::ZERO);
    assert_eq!(kept(&app), usual, "one write for a held button, at its end");
    frame(&mut app, None, false, REST);
    assert_ne!(kept(&app), usual);
    assert_eq!(kept(&app), counts(&app));

    frame(&mut app, Some(FEWER), true, Duration::ZERO);
    enter(&mut app, Flow::Joining);
    assert_eq!(kept(&app), counts(&app));

    enter(&mut app, Flow::Lobby);
    frame(&mut app, Some(FEWER), true, Duration::ZERO);
    app.world_mut().write_message(AppExit::Success);
    app.world_mut().run_schedule(Last);
    assert_eq!(kept(&app), counts(&app));
}
