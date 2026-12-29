//! What opens over the start screen: Esc or a press beside it closes it.

use std::time::Duration;

use bevy::picking::PickingSettings;
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::{PointerAction, PointerInput};
use bevy::prelude::*;

use crate::flow::Flow;

/// The root of what is open; it goes as it closes.
#[derive(Component)]
pub(crate) struct Popover;

/// A press on it or in it leaves every [`Popover`] open: the body of one, and the button that opens it.
#[derive(Component, Default)]
#[require(Hovered)]
pub(crate) struct Keeps;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, close.run_if(in_state(Flow::Lobby)));
}

/// An Esc that closes something does nothing else: whoever else reads it on the start screen does so after. The
/// second press of the double click that opened it may land beside it, and closes nothing.
pub(super) fn close(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut pointer: MessageReader<PointerInput>,
    open: Query<Entity, With<Popover>>,
    keeps: Query<&Hovered, With<Keeps>>,
    (time, picking): (Res<Time<Real>>, Res<PickingSettings>),
    mut shut: Local<Duration>,
    mut commands: Commands,
) {
    // All of them, so that none from before it opened is left to close it.
    let presses = (pointer.read()).filter(|input| matches!(input.action, PointerAction::Press(_)));
    let is_pressed = presses.count() > 0;
    if open.is_empty() {
        *shut = time.elapsed();
        return;
    }
    let is_new = time.elapsed() - *shut < picking.multi_click_interval;
    let beside = is_pressed && !is_new && !keeps.iter().any(Hovered::get);
    if beside || keys.just_pressed(KeyCode::Escape) {
        keys.clear_just_pressed(KeyCode::Escape);
        for popover in &open {
            commands.entity(popover).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::camera::NormalizedRenderTarget;
    use bevy::picking::pointer::{Location, PointerButton, PointerId};
    use bevy::time::TimeUpdateStrategy;

    use super::*;

    /// Esc and a press beside it close what is open, a press on it does not, and the Esc that closes it is
    /// nobody else's: one that went on would leave the armour view with it. The double click that opened it
    /// leaves it open. Fixture: a reader of Esc beside, and frames as long as two clicks may lie apart.
    #[test]
    fn a_popover_closes_by_esc_or_a_press_beside_it_and_keeps_that_esc() {
        #[derive(Resource, Default)]
        struct Escapes(u32);
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin))
            .add_plugins((crate::flow::plugin, plugin))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<PickingSettings>()
            .add_message::<PointerInput>()
            .init_resource::<Escapes>()
            .add_systems(
                Update,
                (|keys: Res<ButtonInput<KeyCode>>, mut escapes: ResMut<Escapes>| {
                    escapes.0 += u32::from(keys.just_pressed(KeyCode::Escape));
                })
                .after(close),
            );
        let frames = |app: &mut App, long: Duration| {
            app.insert_resource(TimeUpdateStrategy::ManualDuration(long));
        };
        let apart = app
            .world()
            .resource::<PickingSettings>()
            .multi_click_interval;
        frames(&mut app, apart);
        (app.world_mut().resource_mut::<NextState<Flow>>()).set(Flow::Lobby);
        app.update();
        let esc = |app: &mut App| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(KeyCode::Escape);
            app.update();
            (app.world_mut().resource_mut::<ButtonInput<KeyCode>>()).reset_all();
        };
        let press = |app: &mut App| {
            app.world_mut().write_message(PointerInput::new(
                PointerId::Mouse,
                Location {
                    target: NormalizedRenderTarget::None {
                        width: 1,
                        height: 1,
                    },
                    position: Vec2::ZERO,
                },
                PointerAction::Press(PointerButton::Primary),
            ));
            app.update();
        };
        press(&mut app);
        for (on, stays) in [(false, false), (true, true)] {
            let popover = app.world_mut().spawn((Popover, Keeps, Hovered(on))).id();
            app.update();
            assert!(
                app.world().get_entity(popover).is_ok(),
                "closed by a press from before"
            );
            press(&mut app);
            assert_eq!(app.world().get_entity(popover).is_ok(), stays, "{on}");
            if stays {
                esc(&mut app);
            }
        }
        frames(&mut app, Duration::ZERO);
        app.update();
        let popover = app.world_mut().spawn((Popover, Keeps)).id();
        press(&mut app);
        assert!(
            app.world().get_entity(popover).is_ok(),
            "closed by the double click that opened it"
        );
        esc(&mut app);
        let world = app.world_mut();
        assert!(world.query::<&Popover>().iter(world).next().is_none());
        assert_eq!(world.resource::<Escapes>().0, 0);
        esc(&mut app);
        assert_eq!(app.world().resource::<Escapes>().0, 1);
    }
}
