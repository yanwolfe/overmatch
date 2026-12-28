//! The tank's layers, each there or not.

use bevy::picking::hover::Hovered;
use bevy::prelude::*;

use super::look::{self, colour};
use super::{Layers, Viewed};
use crate::kind::words::Layer;
use crate::ui_font::{TEXT, UiFonts, font};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, (stand, refresh));
}

impl Layer {
    /// From the outside in.
    const ALL: [Self; 8] = [
        Self::Fittings,
        Self::Armour,
        Self::Gear,
        Self::Gun,
        Self::Crew,
        Self::Shells,
        Self::Drive,
        Self::Cooling,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Fittings => "External fittings",
            Self::Armour => "Armour",
            Self::Gear => "Running gear",
            Self::Gun => "Armament and turret drive",
            Self::Crew => "Crew stations",
            Self::Shells => "Ammunition",
            Self::Drive => "Powertrain",
            Self::Cooling => "Cooling and fuel",
        }
    }
}

/// A panel of the viewer's, away while no tank shows.
#[derive(Component)]
struct Panel;

/// What a click does.
#[derive(Component, Clone, Copy)]
enum Press {
    Turn(Layer),
    All,
    None,
}

/// Its knob, in the frame of its switch.
#[derive(Component)]
struct Knob(Layer);

#[derive(Component)]
struct Switch(Layer);

/// The layers' panel.
pub(crate) fn panel(beside: &mut ChildSpawnerCommands, fonts: &UiFonts) {
    let look = &look::get().panel;
    let padding = look.padding_px.0.0;
    let quiet = TextColor(colour(look::get().quiet.0, 1.0));
    let row = Node {
        height: Val::Px(look.row_px.0.0),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        ..default()
    };
    let word = |parent: &mut ChildSpawnerCommands, press: Press, says: &str| {
        (parent.spawn((press, Hovered::default(), Node::default())))
            .observe(turn)
            .with_child((Text::new(says), font(&fonts.body, look.text_px.0.0), quiet));
    };
    beside
        .spawn((
            Panel,
            Node {
                width: Val::Px(look.width_px.0.0),
                flex_shrink: 0.0,
                padding: UiRect::axes(Val::Px(padding.x), Val::Px(padding.y)),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            BackgroundColor(colour(look::get().ground.0, look.ground_share.0.0)),
        ))
        .with_children(|panel| {
            panel.spawn(row.clone()).with_children(|head| {
                head.spawn((
                    Text::new("Layers"),
                    font(&fonts.hud, look.text_px.0.0),
                    TextColor(TEXT),
                ));
                let both = Node {
                    column_gap: Val::Px(look.head_gap_px.0.0),
                    ..default()
                };
                head.spawn(both).with_children(|both| {
                    word(both, Press::All, "All");
                    word(both, Press::None, "None");
                });
            });
            for layer in Layer::ALL {
                (panel.spawn((Press::Turn(layer), Hovered::default(), row.clone())))
                    .observe(turn)
                    .with_children(|row| {
                        row.spawn((
                            Text::new(layer.name()),
                            font(&fonts.body, look.text_px.0.0),
                            quiet,
                        ));
                        spawn_switch(row, layer);
                    });
            }
        });
}

fn spawn_switch(row: &mut ChildSpawnerCommands, layer: Layer) {
    let look = &look::get().panel;
    let (size, knob) = (look.switch_px.0.0, look.knob_px.0.0);
    row.spawn((
        Switch(layer),
        Node {
            width: Val::Px(size.x),
            height: Val::Px(size.y),
            border: UiRect::all(Val::Px(look.edge_px.0.0)),
            border_radius: BorderRadius::MAX,
            padding: UiRect::horizontal(Val::Px((size.y - knob) / 2.0 - look.edge_px.0.0)),
            align_items: AlignItems::Center,
            ..default()
        },
        BorderColor::all(Color::NONE),
        BackgroundColor(Color::NONE),
    ))
    .with_child((
        Knob(layer),
        Node {
            width: Val::Px(knob),
            height: Val::Px(knob),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(Color::NONE),
    ));
}

fn turn(click: On<PointerClick>, presses: Query<&Press>, mut layers: ResMut<Layers>) {
    if click.button != PointerButton::Primary {
        return;
    }
    match presses.get(click.entity) {
        Ok(&Press::Turn(layer)) => {
            if !layers.off.remove(&layer) {
                layers.off.insert(layer);
            }
        }
        Ok(Press::All) => layers.off.clear(),
        Ok(Press::None) => layers.off = Layer::ALL.into(),
        Err(_) => {} // What lies on it, whose click comes up to it next.
    }
}

/// The panels stand while the tank does.
fn stand(tanks: Query<&Visibility, With<Viewed>>, mut panels: Query<&mut Node, With<Panel>>) {
    let shows = tanks.iter().any(|tank| *tank != Visibility::Hidden);
    let display = if shows { Display::Flex } else { Display::None };
    for mut panel in &mut panels {
        if panel.display != display {
            panel.display = display;
        }
    }
}

fn refresh(
    layers: Res<Layers>,
    presses: Query<(&Press, &Hovered, &Children)>,
    mut words: Query<&mut TextColor>,
    mut switches: Query<(&Switch, &mut BorderColor, &mut BackgroundColor), Without<Knob>>,
    mut knobs: Query<(&Knob, &mut Node, &mut BackgroundColor)>,
) {
    let ink = |on: bool| {
        if on {
            TEXT
        } else {
            colour(look::get().quiet.0, 1.0)
        }
    };
    let is_on = |layer: &Layer| !layers.off.contains(layer);
    for (press, hovered, children) in &presses {
        let on = hovered.get() || matches!(press, Press::Turn(layer) if is_on(layer));
        for &child in children {
            if let Ok(mut word) = words.get_mut(child) {
                word.set_if_neq(TextColor(ink(on)));
            }
        }
    }
    for (Switch(layer), mut edge, mut fill) in &mut switches {
        let on = is_on(layer);
        edge.set_if_neq(BorderColor::all(ink(on)));
        fill.set_if_neq(BackgroundColor(if on { TEXT } else { Color::NONE }));
    }
    for (Knob(layer), mut node, mut fill) in &mut knobs {
        let on = is_on(layer);
        // The knob lies at the right end while its layer is there.
        let left = if on { Val::Auto } else { Val::ZERO };
        if node.margin.left != left {
            node.margin.left = left;
        }
        let tone = if on {
            colour(look::get().ground.0, 1.0)
        } else {
            ink(on)
        };
        fill.set_if_neq(BackgroundColor(tone));
    }
}
