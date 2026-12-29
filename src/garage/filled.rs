//! The start screen's filled buttons: lit under the mouse, dark while a press does nothing.

use bevy::picking::hover::Hovered;
use bevy::prelude::*;

use crate::flow::Flow;
use crate::overlay::look;
use crate::ui_font::{TEXT, UiFonts, font};

#[derive(Component, Default, PartialEq, Debug)]
#[require(Hovered)]
pub(crate) struct Filled {
    /// A press does nothing now.
    pub(crate) off: bool,
}

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(Update, light.run_if(in_state(Flow::Lobby)));
}

/// A button as large as `node` says, with `label` on it. What it does is its spawner's.
pub(crate) fn button<'a>(
    parent: &'a mut ChildSpawnerCommands,
    fonts: &UiFonts,
    node: Node,
    label: &str,
) -> EntityCommands<'a> {
    let mut button = bare(parent, node);
    button.with_child((
        Text::new(label),
        font(&fonts.hud, look::get().action_button.label_px.0),
        TextColor(TEXT),
    ));
    button
}

/// The same without a word on it.
pub(crate) fn bare<'a>(parent: &'a mut ChildSpawnerCommands, node: Node) -> EntityCommands<'a> {
    let look = look::get();
    parent.spawn((
        Filled::default(),
        Node {
            flex_shrink: 0.0,
            border_radius: BorderRadius::all(Val::Px(look.action_button.radius_px.0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..node
        },
        BackgroundColor(look::color(look.lobby.button_srgba)),
    ))
}

fn light(
    mut buttons: Query<(&Filled, &Hovered, &Children, &mut BackgroundColor)>,
    mut words: Query<&mut TextColor>,
) {
    let look = &look::get().lobby;
    for (button, hovered, children, mut fill) in &mut buttons {
        let (ground, ink) = match (button.off, hovered.get()) {
            (true, _) => (look.button_disabled_srgba, look::color(look.off_srgba)),
            (false, true) => (look.button_hover_srgba, TEXT),
            (false, false) => (look.button_srgba, TEXT),
        };
        fill.set_if_neq(BackgroundColor(look::color(ground)));
        for &child in children {
            // A drawing keeps its own colour.
            if let Ok(mut word) = words.get_mut(child) {
                word.set_if_neq(TextColor(ink));
            }
        }
    }
}
