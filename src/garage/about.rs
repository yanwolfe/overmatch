//! The window with what is known of the picked variant or paint, over the start screen.

use bevy::prelude::*;

use super::choices::swatches;
use super::popover::{Keeps, Popover};
use super::{BareRoom, Choice, Garage};
use crate::overlay::look;
use crate::settings::scroll;
use crate::tank_viewer;
use crate::ui_font::{TEXT, TEXT_DIM, UiFonts, font};

/// The button that opens it.
#[derive(Component)]
pub(super) struct About(Choice);

/// An "i" in a ring.
pub(super) fn button(row: &mut ChildSpawnerCommands, fonts: &UiFonts, choice: Choice) {
    let look = &look::get().lobby;
    let side = Val::Px(look.about_px.0);
    row.spawn((
        About(choice),
        Node {
            width: Val::Px(look.about_width_px.0),
            // Beside its arrow, away from the shells.
            padding: UiRect::left(Val::Px(look.strip_row_gap_px.0)),
            align_items: AlignItems::Center,
            ..default()
        },
    ))
    .observe(open)
    .with_child((
        Node {
            width: side,
            height: side,
            border: UiRect::all(Val::Px(look.about_ring_px.0)),
            border_radius: BorderRadius::MAX,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BorderColor::all(TEXT_DIM),
        children![(
            Text::new("i"),
            font(&fonts.hud, look.small_px.0),
            TextColor(TEXT_DIM),
        )],
    ));
}

fn open(
    click: On<PointerClick>,
    buttons: Query<&About>,
    garage: Res<Garage>,
    fonts: Res<UiFonts>,
    screen: Query<Entity, With<BareRoom>>,
    mut commands: Commands,
) {
    if click.button != PointerButton::Primary {
        return;
    }
    let choice = (buttons.get(click.entity))
        .expect("each button is observed by itself")
        .0;
    let screen = screen
        .single()
        .expect("the button stands on the start screen, which is one");
    let look = &look::get().lobby;
    let kind = garage.tank();
    let paint = (kind.livery().paint(garage.paint())).expect("a garage holds a paint of its tank");
    let (name, facts, worn) = match choice {
        Choice::Tank => unreachable!("a tank has no button of its own: its variants have"),
        Choice::Variant => (&kind.variant().name, &kind.variant().facts, None),
        Choice::Paint => (&paint.name, kind.history().paint(&paint.name), Some(paint)),
    };
    let (sideways, high) = look.about_padding_px.0;
    commands.entity(screen).with_children(|screen| {
        screen
            .spawn((
                Popover,
                Node {
                    position_type: PositionType::Absolute,
                    // Resolution: over the whole screen, so nothing under it takes a press.
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    padding: UiRect::all(Val::Px(look.margin_px.0)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(look::color(look.about_veil_srgba)),
            ))
            .with_children(|veil| {
                veil.spawn((
                    Keeps,
                    Node {
                        width: Val::Px(look.about_window_px.0),
                        max_height: Val::Percent(100.0),
                        padding: UiRect::axes(Val::Px(sideways), Val::Px(high)),
                        border_radius: BorderRadius::all(Val::Px(look.list_radius_px.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(look.row_gap_px.0),
                        overflow: Overflow::scroll_y(),
                        ..default()
                    },
                    BackgroundColor(look::color(look.popover_srgba)),
                ))
                .observe(scroll)
                .with_children(|window| {
                    let quiet = |text: &str| {
                        (
                            Text::new(text),
                            font(&fonts.body, look.row_px.0),
                            TextColor(TEXT_DIM),
                        )
                    };
                    window
                        .spawn(Node {
                            flex_shrink: 0.0,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(look.strip_gap_px.0),
                            ..default()
                        })
                        .with_children(|head| {
                            head.spawn((
                                Text::new(name),
                                font(&fonts.hud, look.title_px.0),
                                TextColor(TEXT),
                            ));
                            if let Some(paint) = worn {
                                swatches(head, paint);
                            }
                            head.spawn(Node {
                                flex_grow: 1.0,
                                ..default()
                            });
                            tank_viewer::cross(head, &fonts).observe(shut);
                        });
                    if let Some(paint) = worn {
                        window.spawn(quiet(&paint.worn));
                    }
                    for (about, says) in &facts.rows {
                        tank_viewer::fact(window, &fonts, about, says);
                    }
                    window.spawn(quiet(&format!("Sources: {}", facts.sources.join(", "))));
                });
            });
    });
}

fn shut(click: On<PointerClick>, open: Query<Entity, With<Popover>>, mut commands: Commands) {
    if click.button == PointerButton::Primary {
        for popover in &open {
            commands.entity(popover).despawn();
        }
    }
}
