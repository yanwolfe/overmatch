//! The start screen's rows in which the player picks their tank, its variant and its paint. Each names what is
//! picked between the arrows to the one before and after. Under a variant and a paint is a dot for each there
//! is, also where there is one, and beside them the button that tells what is known of them ([`about`]).

use bevy::prelude::*;

use super::filled::{self, Filled};
use super::{Choice, Garage, Step, about};
use crate::battle_mode::Lineup;
use crate::flow::Flow;
use crate::kind::livery::Paint;
use crate::overlay::look;
use crate::ui_font::{TEXT, UiFonts, font};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        tell.run_if(in_state(Flow::Lobby))
            .run_if(resource_changed::<Garage>.or_else(any_match_filter::<Added<Picked>>)),
    );
}

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
struct Arrow(Choice, Step);

/// What of a choice is picked, between its arrows.
#[derive(Component)]
struct Picked(Choice);

pub(crate) fn spawn(strip: &mut ChildSpawnerCommands, fonts: &UiFonts) {
    let look = &look::get().lobby;
    let arrow = |row: &mut ChildSpawnerCommands, choice, step, label| {
        let node = Node {
            width: Val::Px(look.arrow_width_px.0),
            height: Val::Percent(100.0),
            ..default()
        };
        (filled::button(row, fonts, node, label).insert(Arrow(choice, step))).observe(turn);
    };
    strip
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            flex_shrink: 0.0,
            row_gap: Val::Px(look.strip_row_gap_px.0),
            ..default()
        })
        .with_children(|rows| {
            for choice in [Choice::Tank, Choice::Variant, Choice::Paint] {
                rows.spawn(Node {
                    height: Val::Px(look.strip_row_px.0),
                    ..default()
                })
                .with_children(|row| {
                    arrow(row, choice, Step::Previous, "<");
                    // As wide for every name, so an arrow stays under the pointer that clicks it; one that is wider
                    // still takes the rows beside it along.
                    row.spawn((
                        Picked(choice),
                        Node {
                            min_width: Val::Px(look.name_width_px.0),
                            flex_grow: 1.0,
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            row_gap: Val::Px(look.dots_under_px.0),
                            ..default()
                        },
                    ));
                    arrow(row, choice, Step::Next, ">");
                    if choice == Choice::Tank {
                        row.spawn(Node {
                            width: Val::Px(look.about_width_px.0),
                            ..default()
                        });
                    } else {
                        about::button(row, fonts, choice);
                    }
                });
            }
        });
}

/// Every row is live while a join waits: the match is told the tank as its link connects.
fn turn(
    click: On<PointerClick>,
    arrows: Query<(&Arrow, &Filled)>,
    lineup: Res<Lineup>,
    mut garage: ResMut<Garage>,
) {
    let (&Arrow(choice, step), button) =
        (arrows.get(click.entity)).expect("only an arrow is watched");
    if click.button == PointerButton::Primary && !button.off {
        garage.step(choice, step, &lineup);
    }
}

fn tell(
    (garage, lineup, fonts): (Res<Garage>, Res<Lineup>, Res<UiFonts>),
    rows: Query<(Entity, &Picked)>,
    mut arrows: Query<(&Arrow, &mut Filled)>,
    mut commands: Commands,
) {
    let look = &look::get().lobby;
    let kind = garage.tank();
    let paint = (kind.livery().paint(garage.paint())).expect("a garage holds a paint of its tank");
    for (row, &Picked(choice)) in &rows {
        let (name, size) = match choice {
            Choice::Tank => (&kind.sheet().display_name, look.tank_px),
            Choice::Variant => (&kind.variant().name, look.row_px),
            Choice::Paint => (&paint.name, look.row_px),
        };
        let mut row = commands.entity(row);
        row.despawn_children().with_children(|row| {
            row.spawn(Node {
                align_items: AlignItems::Center,
                column_gap: Val::Px(look.row_gap_px.0),
                ..default()
            })
            .with_children(|line| {
                if choice == Choice::Paint {
                    swatches(line, paint);
                }
                line.spawn((
                    Text::new(name),
                    TextLayout::no_wrap(),
                    font(&fonts.hud, size.0),
                    TextColor(TEXT),
                ));
            });
            if choice != Choice::Tank {
                dots(row, garage.place(choice, &lineup));
            }
        });
    }
    for (&Arrow(choice, _), mut button) in &mut arrows {
        let (_, count) = garage.place(choice, &lineup);
        button.set_if_neq(Filled { off: count < 2 });
    }
}

/// The colours of `paint`, its ground first.
pub(super) fn swatches(line: &mut ChildSpawnerCommands, paint: &Paint) {
    let look = &look::get().lobby;
    let side = Val::Px(look.swatch_px.0);
    let patterned = paint.pattern_colours.iter().filter(|colour| colour.w > 0.0);
    line.spawn(Node {
        column_gap: Val::Px(look.swatch_gap_px.0),
        ..default()
    })
    .with_children(|swatches| {
        for colour in std::iter::once(&paint.coat).chain(patterned) {
            swatches.spawn((
                Node {
                    width: side,
                    height: side,
                    border: UiRect::all(Val::Px(look.swatch_edge_px.0)),
                    ..default()
                },
                BorderColor::all(look::color(look.swatch_edge_srgba)),
                BackgroundColor(LinearRgba::from_vec3(colour.truncate()).into()),
            ));
        }
    });
}

/// A dot for each of `count`, the one at `held` lit.
fn dots(row: &mut ChildSpawnerCommands, (held, count): (usize, usize)) {
    let look = &look::get().lobby;
    let side = Val::Px(look.dot_px.0);
    row.spawn(Node {
        column_gap: side,
        ..default()
    })
    .with_children(|dots| {
        for nth in 0..count {
            let ink = if nth == held {
                TEXT
            } else {
                look::color(look.dot_srgba)
            };
            dots.spawn((
                Node {
                    width: side,
                    height: side,
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(ink),
            ));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kind::Kind;
    use crate::tests::primary_click;

    /// A player reads which tank, variant and paint they bring and how many there are of each, also where there
    /// is one, and an arrow brings the next. A row that lagged the arrows, or a dot too few, would take them into
    /// the match in what they did not choose. Fixture: a tank in two of its years, then another in one with a
    /// choice of paint.
    #[test]
    fn the_rows_name_the_pick_and_how_many_there_are() {
        let every = Lineup::of_every_shipped_kind();
        let years = (every.tanks().find(|years| years.len() > 1)).expect("a tank of two years");
        let single = (every.tanks())
            .filter(|other| other[0].id().tank != years[0].id().tank)
            .find(|other| other[0].livery().paints().len() > 1)
            .expect("a second tank with two paints");
        let lineup = Lineup::of_each([&years[0], &years[1], &single[0]].map(Kind::share));

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin))
            .add_plugins((crate::flow::plugin, plugin))
            .insert_resource(UiFonts {
                hud: Handle::default(),
                body: Handle::default(),
            })
            .insert_resource(Garage::of(years[0].share()))
            .insert_resource(lineup);
        app.world_mut()
            .resource_mut::<NextState<Flow>>()
            .set(Flow::Lobby);
        let fonts = app.world().resource::<UiFonts>().clone();
        (app.world_mut().commands().spawn(Node::default()))
            .with_children(|strip| spawn(strip, &fonts));
        app.update();

        // Of each row its name, and its dots with the lit one.
        let read = |app: &mut App| {
            let world = app.world_mut();
            let mut rows = world.query::<(&Picked, &Children)>();
            [Choice::Tank, Choice::Variant, Choice::Paint].map(|choice| {
                let (_, row) = (rows.iter(world))
                    .find(|(picked, _)| picked.0 == choice)
                    .expect("each choice has its row");
                let line = world.get::<Children>(row[0]).expect("a name");
                let name = line.iter().find_map(|child| world.get::<Text>(child));
                let dots: Vec<bool> = (row.get(1))
                    .and_then(|&dots| world.get::<Children>(dots))
                    .into_iter()
                    .flatten()
                    .map(|&dot| world.get::<BackgroundColor>(dot).unwrap().0 == TEXT)
                    .collect();
                (name.expect("a text").0.clone(), dots)
            })
        };
        let shows = |kind: &Kind, variants: &[bool], paint: usize| {
            let paints = kind.livery().paints();
            let lit = (0..paints.len()).map(|nth| nth == paint).collect();
            [
                (kind.sheet().display_name.clone(), vec![]),
                (kind.variant().name.clone(), variants.to_vec()),
                (paints[paint].name.clone(), lit),
            ]
        };
        let click = |app: &mut App, choice, step| {
            let world = app.world_mut();
            let (arrow, _) = (world.query::<(Entity, &Arrow)>().iter(world))
                .find(|(_, arrow)| **arrow == Arrow(choice, step))
                .expect("each row has an arrow each side");
            world.trigger(primary_click(arrow));
            app.update();
        };
        let (years, single) = (
            years[..2].iter().map(Kind::share).collect::<Vec<_>>(),
            single[0].share(),
        );
        assert_eq!(read(&mut app), shows(&years[0], &[true, false], 0));
        click(&mut app, Choice::Variant, Step::Next);
        assert_eq!(read(&mut app), shows(&years[1], &[false, true], 0));
        click(&mut app, Choice::Tank, Step::Next);
        assert_eq!(read(&mut app), shows(&single, &[true], 0));
        click(&mut app, Choice::Paint, Step::Previous);
        let last = single.livery().paints().len() - 1;
        assert_eq!(read(&mut app), shows(&single, &[true], last));
    }
}
