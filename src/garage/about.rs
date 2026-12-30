//! The window with what is known of the picked variant or paint, over the start screen: beside its rows the
//! photographs of it, where there are any, one of them large.

use bevy::prelude::*;

use super::choices::swatches;
use super::popover::{Keeps, Popover};
use super::{BareRoom, Choice, Garage};
use crate::kind::history::Facts;
use crate::overlay::look;
use crate::photographs;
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
    server: Res<AssetServer>,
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
    let wide = if facts.photographs.is_empty() {
        look.about_window_px.0
    } else {
        look.about_wide_px.0
    };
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
                        width: Val::Px(wide),
                        // Else a photograph's own pixels hold it wider than a narrow screen.
                        min_width: Val::ZERO,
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
                        window.spawn(quiet(&fonts, &paint.worn));
                    }
                    if facts.photographs.is_empty() {
                        tell(window, &fonts, facts);
                        return;
                    }
                    let column = |grows| Node {
                        flex_grow: grows,
                        flex_basis: Val::ZERO,
                        min_width: Val::ZERO,
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(look.row_gap_px.0),
                        ..default()
                    };
                    window
                        .spawn(Node {
                            flex_shrink: 0.0,
                            column_gap: Val::Px(look.strip_gap_px.0),
                            ..default()
                        })
                        .with_children(|both| {
                            both.spawn(column(look.about_photographs_share.0))
                                .with_children(|left| {
                                    picture(left, &fonts, &server, &facts.photographs);
                                });
                            both.spawn(column(1.0))
                                .with_children(|right| tell(right, &fonts, facts));
                        });
                });
            });
    });
}

fn quiet(fonts: &UiFonts, text: &str) -> impl Bundle {
    (
        Text::new(text),
        font(&fonts.body, look::get().lobby.row_px.0),
        TextColor(TEXT_DIM),
    )
}

fn tell(column: &mut ChildSpawnerCommands, fonts: &UiFonts, facts: &Facts) {
    for (about, says) in &facts.rows {
        tank_viewer::fact(column, fonts, about, says);
    }
    column.spawn(quiet(
        fonts,
        &format!("Sources: {}", facts.sources.join(", ")),
    ));
}

/// The photograph shown large.
#[derive(Component)]
struct Large;

/// The words under it.
#[derive(Component, Clone, Copy)]
enum Under {
    Shows,
    Credit,
}

impl Under {
    /// Of the photograph called `name`.
    fn of(self, name: &str) -> &'static str {
        let photograph = photographs::find(name).expect("`History::fit` refuses one not there");
        match self {
            Self::Shows => &photograph.shows,
            Self::Credit => &photograph.credit,
        }
    }
}

/// A photograph's small picture, at which it is shown large.
#[derive(Component)]
struct Small(String);

/// The first of `names` large, under it all of them small where there are several, and under those its words: they
/// take more lines for one than for another, and no small picture moves from under the pointer.
fn picture(
    column: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    server: &AssetServer,
    names: &[String],
) {
    let look = &look::get().lobby;
    // In the files' own shape, so that nothing moves as one loads.
    let frame = |width| Node {
        width,
        aspect_ratio: Some(look.photograph_shape.0),
        flex_shrink: 0.0,
        ..default()
    };
    let filled = |name: &str| {
        let width = Val::Percent(100.0);
        let node = Node { width, ..default() };
        (ImageNode::new(server.load(photographs::file(name))), node)
    };
    let first = &names[0];
    (column.spawn(frame(Val::Percent(100.0)))).with_child((Large, filled(first)));
    if names.len() > 1 {
        let row = Node {
            flex_wrap: FlexWrap::Wrap,
            column_gap: Val::Px(look.row_gap_px.0),
            row_gap: Val::Px(look.row_gap_px.0),
            ..default()
        };
        column.spawn(row).with_children(|row| {
            for name in names {
                row.spawn((
                    Small(name.clone()),
                    Node {
                        border: UiRect::all(Val::Px(look.small_photograph_edge_px.0)),
                        ..frame(Val::Px(look.small_photograph_px.0))
                    },
                    BorderColor::all(edge(name == first)),
                ))
                .observe(enlarge)
                .with_child((Pickable::IGNORE, filled(name)));
            }
        });
    }
    column.spawn(Node::default()).with_child((
        Under::Shows,
        Text::new(Under::Shows.of(first)),
        font(&fonts.body, look.row_px.0),
        TextColor(TEXT),
    ));
    column.spawn(Node::default()).with_child((
        Under::Credit,
        Text::new(Under::Credit.of(first)),
        font(&fonts.body, look.small_px.0),
        TextColor(TEXT_DIM),
    ));
}

/// Round the small picture of the one that `is_large`.
fn edge(is_large: bool) -> Color {
    if is_large { TEXT } else { Color::NONE }
}

fn enlarge(
    click: On<PointerClick>,
    server: Res<AssetServer>,
    mut small: Query<(Entity, &Small, &mut BorderColor)>,
    mut large: Query<&mut ImageNode, With<Large>>,
    mut words: Query<(&Under, &mut Text)>,
) {
    if click.button != PointerButton::Primary {
        return;
    }
    for (button, Small(name), mut border) in &mut small {
        let is_it = button == click.entity;
        border.set_if_neq(BorderColor::all(edge(is_it)));
        if is_it {
            let mut large = (large.single_mut()).expect("the window has one photograph large");
            large.image = server.load(photographs::file(name));
            for (under, mut text) in &mut words {
                text.set_if_neq(Text::new(under.of(name)));
            }
        }
    }
}

fn shut(click: On<PointerClick>, open: Query<Entity, With<Popover>>, mut commands: Commands) {
    if click.button == PointerButton::Primary {
        for popover in &open {
            commands.entity(popover).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle_mode::Lineup;
    use crate::tests::primary_click;

    /// A click on a small photograph brings it large with its own words, and rings it alone: one over the words of
    /// another names the wrong author, against its licence. Fixture: a shipped variant with several.
    #[test]
    fn a_photograph_comes_large_with_its_own_credit() {
        let lineup = Lineup::of_every_shipped_kind();
        let names = (lineup.tanks().flatten())
            .map(|kind| &kind.variant().facts.photographs)
            .find(|names| names.len() > 1)
            .expect("a variant with several photographs");
        let fonts = UiFonts {
            hud: Handle::default(),
            body: Handle::default(),
        };
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>();
        let server = app.world().resource::<AssetServer>().clone();
        (app.world_mut().commands().spawn(Node::default()))
            .with_children(|column| picture(column, &fonts, &server, names));
        app.update();
        // Back to the first last, which is large from the start.
        for name in names.iter().rev() {
            let world = app.world_mut();
            let (small, _) = (world.query::<(Entity, &Small)>().iter(world))
                .find(|(_, small)| small.0 == *name)
                .expect("each has a small one");
            world.trigger(primary_click(small));
            app.update();

            let world = app.world_mut();
            let large = (world.query_filtered::<&ImageNode, With<Large>>())
                .single(world)
                .expect("one is large");
            assert_eq!(large.image, server.load(photographs::file(name)));
            let photograph = photographs::find(name).expect("a shipped one");
            let mut words: Vec<&str> = (world.query::<&Text>().iter(world))
                .map(|text| text.0.as_str())
                .collect();
            words.sort_unstable();
            let mut own = [&*photograph.shows, &*photograph.credit];
            own.sort_unstable();
            assert_eq!(words, own);
            for (small, border) in world.query::<(&Small, &BorderColor)>().iter(world) {
                assert_eq!(*border == BorderColor::all(TEXT), small.0 == *name);
            }
        }
    }
}
