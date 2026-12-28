//! The Garage's controls, over its room ([`crate::garage`]): title and version, the region picker
//! docked right, and a strip along the bottom with the player's tank between its arrows, a status
//! line, and the Join / Cancel buttons. They are the `Flow::Lobby` screen's.
//!
//! The picker list is rebuilt only when what it shows changes ([`ListView`] compared against the
//! last one drawn into the same list node, so a respawned screen draws at once); the strip is
//! reconciled every frame with change-guarded writes. Clicks are one `PointerClick` observer over
//! [`Target`]; hover is picking's own [`Hovered`].
//!
//! City names, which come from the network, pass through [`printable`] before they reach `Text`: the
//! bundled font has no fallback glyphs.

use std::collections::BTreeSet;

use bevy::picking::hover::Hovered;
use bevy::prelude::*;

use super::picker::{self, GroupView, Tick};
use super::ticket::{self, Phase};
use super::worker::WorkerLink;
use super::{Lobby, Locations};
use crate::battle_mode::Lineup;
use crate::flow::{Flow, FlowScoped};
use crate::garage::{self, Garage, Step};
use crate::overlay::look;
use crate::settings::scroll;
use crate::shell_choice::ShellChoice;
use crate::tank_viewer;
use crate::ui_font::{MODAL_BG, TEXT, TEXT_DIM, UiFonts, font};

// Resolution: full-parent extents let flex layout position the panels and their rows.
const FILL_PARENT: Val = Val::Percent(100.0);

/// What a click on this node does.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub(super) enum Target {
    /// An arrow of the tank row.
    Tank(Step),
    /// An arrow of the [`ChoiceRow::Year`].
    Year(Step),
    /// An arrow of the [`ChoiceRow::Paint`].
    Paint(Step),
    /// The tick box of a continent: select or clear all its locations.
    GroupTick(String),
    /// The rest of a continent's row: list or hide its locations.
    GroupExpand(String),
    Location(String),
    Join,
    Cancel,
    Retry,
}

/// Why the list and the status line each match exactly once where their refreshers run: [`spawn`]
/// builds one of each on entering [`Flow::Lobby`], the refreshers run only in it, and leaving it
/// despawns both.
const LOBBY_SPAWNED: &str = "the lobby screen spawns one list and one status line on entering Flow::Lobby, and its \
     refreshers run only there";

/// What a text about the tank says.
#[derive(Component)]
pub(super) enum TankText {
    /// The tank the player brings.
    Name,
    /// The year they bring it in.
    Year,
    /// The paint it wears, and when a tank wore it.
    Paint,
    Worn,
    /// [`Garage::notice`].
    Notice,
}

/// A row under the tank's in which its year or its paint is picked. A tank with one of them leaves the
/// row unseen and in its place, so the arrows above stay under the pointer that clicks them.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum ChoiceRow {
    Year,
    Paint,
}

#[derive(Component)]
pub(super) struct LobbyList;

#[derive(Component)]
pub(super) struct StatusLine;

/// Everything the list draws; the list is respawned only when this changes.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum ListView {
    Loading,
    Failed(&'static str),
    Groups {
        groups: Vec<GroupView>,
        selection: BTreeSet<String>,
        expanded: BTreeSet<String>,
        editable: bool,
    },
}

/// Replace every character outside printable ASCII: common Latin-1 letters by their base letter,
/// anything else by `?`.
fn printable(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            ' '..='~' => c,
            'À'..='Å' => 'A',
            'à'..='å' => 'a',
            'Ç' => 'C',
            'ç' => 'c',
            'È'..='Ë' => 'E',
            'è'..='ë' => 'e',
            'Ì'..='Ï' => 'I',
            'ì'..='ï' => 'i',
            'Ñ' => 'N',
            'ñ' => 'n',
            'Ò'..='Ö' | 'Ø' => 'O',
            'ò'..='ö' | 'ø' => 'o',
            'Ù'..='Ü' => 'U',
            'ù'..='ü' => 'u',
            'Ý' => 'Y',
            'ý' | 'ÿ' => 'y',
            _ => '?',
        })
        .collect()
}

/// The root spans the window and lets the room show through: what of it no panel covers is the hand's to
/// look round by ([`garage::BareRoom`]).
pub(super) fn spawn(mut commands: Commands, fonts: Res<UiFonts>) {
    commands
        .spawn((
            FlowScoped(Flow::Lobby),
            garage::BareRoom,
            Node {
                // A root in the flow is as high as its content where that is higher than the window.
                position_type: PositionType::Absolute,
                width: FILL_PARENT,
                height: FILL_PARENT,
                flex_direction: FlexDirection::Column,
                ..default()
            },
        ))
        .with_children(|screen| {
            spawn_upper(screen, &fonts);
            garage::spawn_switch(screen, &fonts);
            spawn_strip(screen, &fonts);
            garage::spawn_label(screen, &fonts);
            tank_viewer::tip(screen, &fonts);
        });
}

/// Above the strip: title, version and the card of a tank's part on the left; on the right the region list
/// and under it the tank's layers. Each scrolls where the window is too low for it, and the list stays in view.
fn spawn_upper(screen: &mut ChildSpawnerCommands, fonts: &UiFonts) {
    let look = &look::get().lobby;
    screen
        .spawn((
            Pickable::IGNORE,
            Node {
                width: FILL_PARENT,
                // Resolution: takes the height the strip leaves, whatever the list holds.
                flex_grow: 1.0,
                flex_basis: Val::Px(0.0),
                min_height: Val::Px(0.0),
                padding: UiRect::all(Val::Px(look.margin_px.0)),
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            },
        ))
        .with_children(|upper| {
            let column = Node {
                height: FILL_PARENT,
                flex_direction: FlexDirection::Column,
                ..default()
            };
            upper
                .spawn((Pickable::IGNORE, column.clone()))
                .with_children(|header| {
                    header.spawn((
                        Pickable::IGNORE,
                        Text::new("OVERMATCH"),
                        font(&fonts.hud, look.title_px.0),
                        TextColor(TEXT),
                    ));
                    header.spawn((
                        Pickable::IGNORE,
                        Text::new(format!("VERSION {}", super::super::CLIENT_VERSION)),
                        font(&fonts.body, look.small_px.0),
                        TextColor(TEXT_DIM),
                    ));
                    tank_viewer::card(header);
                });
            let right = Node {
                align_items: AlignItems::FlexEnd,
                justify_content: JustifyContent::SpaceBetween,
                row_gap: Val::Px(look.margin_px.0),
                ..column
            };
            let mut right = upper.spawn((Pickable::IGNORE, right));
            right.with_children(|right| {
                right
                    .spawn((
                        LobbyList,
                        Node {
                            width: Val::Px(look.list_width_px.0),
                            max_height: Val::Percent(look.list_most_percent.0),
                            flex_shrink: 0.0,
                            padding: UiRect::all(Val::Px(look.list_padding_px.0)),
                            border_radius: BorderRadius::all(Val::Px(look.list_radius_px.0)),
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(look.list_row_gap_px.0),
                            overflow: Overflow::scroll_y(),
                            ..default()
                        },
                        BackgroundColor(MODAL_BG),
                    ))
                    .observe(scroll);
                tank_viewer::panel(right, fonts);
            });
        });
}

/// The strip along the bottom: the tank, its year and its paint, what there is to say, and JOIN or CANCEL.
/// [`refresh_tank`] and [`refresh_strip`] fill its texts.
fn spawn_strip(screen: &mut ChildSpawnerCommands, fonts: &UiFonts) {
    let look = &look::get().lobby;
    screen
        .spawn((
            Node {
                width: FILL_PARENT,
                padding: UiRect::axes(
                    Val::Px(look.margin_px.0),
                    Val::Px(look.strip_padding_y_px.0),
                ),
                align_items: AlignItems::Center,
                column_gap: Val::Px(look.strip_gap_px.0),
                ..default()
            },
            BackgroundColor(MODAL_BG),
        ))
        .with_children(|strip| {
            strip
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(look.row_gap_px.0),
                    ..default()
                })
                .with_children(|picks| {
                    let row = Node {
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(look.strip_gap_px.0),
                        ..default()
                    };
                    let name = [(TankText::Name, look.tank_px.0)];
                    (picks.spawn(row.clone()))
                        .with_children(|row| spawn_pick(row, fonts, Target::Tank, name));
                    let year = [(TankText::Year, look.row_px.0)];
                    (picks.spawn((ChoiceRow::Year, row.clone(), Visibility::Hidden)))
                        .with_children(|row| spawn_pick(row, fonts, Target::Year, year));
                    let paint = [
                        (TankText::Paint, look.row_px.0),
                        (TankText::Worn, look.small_px.0),
                    ];
                    (picks.spawn((ChoiceRow::Paint, row, Visibility::Hidden)))
                        .with_children(|row| spawn_pick(row, fonts, Target::Paint, paint));
                });
            strip.spawn(ShellChoice::default());
            strip
                .spawn(Node {
                    // Resolution: takes the width the controls leave, and wraps within it.
                    flex_grow: 1.0,
                    flex_basis: Val::Px(0.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexEnd,
                    ..default()
                })
                .with_children(|said| {
                    said.spawn((
                        TankText::Notice,
                        Text::new(""),
                        font(&fonts.body, look.small_px.0),
                        TextColor(look::color(look.warn_srgba)),
                    ));
                    said.spawn((
                        StatusLine,
                        Text::new(""),
                        font(&fonts.body, look.row_px.0),
                        TextColor(TEXT),
                    ));
                });
            button(strip, fonts, Target::Cancel, "CANCEL");
            button(strip, fonts, Target::Join, "JOIN");
        });
}

/// What is picked, in one line or more, between the arrows that pick another.
fn spawn_pick<const LINES: usize>(
    row: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    to: fn(Step) -> Target,
    lines: [(TankText, f32); LINES],
) {
    let look = &look::get().lobby;
    button(row, fonts, to(Step::Previous), "<");
    // As wide for every name, so an arrow stays under the pointer that clicks it.
    row.spawn(Node {
        width: Val::Px(look.tank_width_px.0),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|column| {
        for (says, size_px) in lines {
            column.spawn((
                says,
                Text::new(""),
                font(&fonts.hud, size_px),
                TextColor(TEXT),
            ));
        }
    });
    button(row, fonts, to(Step::Next), ">");
}

/// Every row is live while a join waits: the match is told the tank as its link connects.
pub(super) fn refresh_tank(
    garage: Res<Garage>,
    lineup: Res<Lineup>,
    mut texts: Query<(&TankText, &mut Text, &mut Node)>,
    mut rows: Query<(&ChoiceRow, &mut Visibility)>,
) {
    let livery = garage.tank().livery();
    let paint = (livery.paint(garage.paint())).expect("a garage holds a paint of its tank");
    for (row, mut visibility) in &mut rows {
        let choices = match row {
            ChoiceRow::Year => garage.years_of_tank(&lineup).len(),
            ChoiceRow::Paint => livery.paints().len(),
        };
        visibility.set_if_neq(if choices > 1 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    for (which, mut text, mut node) in &mut texts {
        let said = match which {
            TankText::Name => Some(printable(&garage.tank().sheet().display_name)),
            TankText::Year => Some(garage.tank().id().year.to_string()),
            TankText::Paint => Some(paint.name.clone()),
            TankText::Worn => Some(paint.worn.clone()),
            TankText::Notice => garage.notice().map(printable),
        };
        let display = if said.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        text.set_if_neq(Text::new(said.unwrap_or_default()));
    }
}

fn button(parent: &mut ChildSpawnerCommands, fonts: &UiFonts, target: Target, label: &str) {
    let look = &look::get().lobby;
    let button = &look::get().action_button;
    parent
        .spawn((
            target,
            Hovered::default(),
            Node {
                padding: UiRect::axes(
                    Val::Px(button.padding_x_px.0),
                    Val::Px(button.padding_y_px.0),
                ),
                border_radius: BorderRadius::all(Val::Px(button.radius_px.0)),
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(look::color(look.button_srgba)),
        ))
        .with_child((
            Text::new(label),
            font(&fonts.hud, button.label_px.0),
            TextColor(TEXT),
        ));
}

/// A fixed-width cell, right-aligned unless `width` is `None` (then it takes the free space).
fn cell(
    parent: &mut ChildSpawnerCommands,
    width: Option<f32>,
    text: impl Into<String>,
    font: TextFont,
    color: Color,
) {
    let node = match width {
        Some(px) => Node {
            width: Val::Px(px),
            justify_content: JustifyContent::FlexEnd,
            ..default()
        },
        None => Node {
            // Resolution: give the label all space left by the fixed-width cells.
            flex_grow: 1.0,
            ..default()
        },
    };
    parent
        .spawn(node)
        .with_child((Text::new(text), font, TextColor(color)));
}

fn row_node(indent: f32) -> Node {
    let look = &look::get().lobby;
    Node {
        width: FILL_PARENT,
        align_items: AlignItems::Center,
        column_gap: Val::Px(look.row_gap_px.0),
        padding: UiRect {
            left: Val::Px(look.row_padding_x_px.0 + indent),
            right: Val::Px(look.row_padding_x_px.0),
            top: Val::Px(look.row_padding_y_px.0),
            bottom: Val::Px(look.row_padding_y_px.0),
        },
        border_radius: BorderRadius::all(Val::Px(look.row_radius_px.0)),
        ..default()
    }
}

fn spawn_group(
    list: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    group: &GroupView,
    selection: &BTreeSet<String>,
    expanded: bool,
    editable: bool,
) {
    let look = &look::get().lobby;
    let tick_color = if editable { TEXT } else { TEXT_DIM };
    list.spawn((
        Target::GroupExpand(group.continent.clone()),
        Hovered::default(),
        // Resolution: group rows align with the list's leading edge.
        row_node(0.0),
        BackgroundColor(Color::NONE),
    ))
    .with_children(|row| {
        row.spawn((
            Target::GroupTick(group.continent.clone()),
            Hovered::default(),
            Node {
                width: Val::Px(look.tick_width_px.0),
                ..default()
            },
        ))
        .with_child((
            Text::new(picker::group_tick(group, selection).glyph()),
            font(&fonts.hud, look.row_px.0),
            TextColor(tick_color),
        ));
        cell(
            row,
            None,
            printable(&group.continent).to_uppercase(),
            font(&fonts.hud, look.row_px.0),
            TEXT,
        );
        cell(
            row,
            Some(look.ping_width_px.0),
            picker::group_ping_label(group),
            font(&fonts.body, look.row_px.0),
            TEXT,
        );
        cell(
            row,
            Some(look.spread_width_px.0),
            "",
            font(&fonts.body, look.small_px.0),
            TEXT_DIM,
        );
        cell(
            row,
            Some(look.matches_width_px.0),
            picker::matches_label(group.matches),
            font(&fonts.body, look.row_px.0),
            TEXT_DIM,
        );
        cell(
            row,
            Some(look.chevron_width_px.0),
            if expanded { "–" } else { "+" },
            font(&fonts.hud, look.row_px.0),
            TEXT_DIM,
        );
    });
    if !expanded {
        return;
    }
    for location in &group.rows {
        let ticked = if selection.contains(&location.id) {
            Tick::All
        } else {
            Tick::None
        };
        list.spawn((
            Target::Location(location.id.clone()),
            Hovered::default(),
            row_node(look.tick_width_px.0),
            BackgroundColor(Color::NONE),
        ))
        .with_children(|row| {
            row.spawn(Node {
                width: Val::Px(look.tick_width_px.0),
                ..default()
            })
            .with_child((
                Text::new(ticked.glyph()),
                font(&fonts.hud, look.row_px.0),
                TextColor(tick_color),
            ));
            cell(
                row,
                None,
                printable(&location.label),
                font(&fonts.body, look.row_px.0),
                TEXT,
            );
            cell(
                row,
                Some(look.ping_width_px.0),
                picker::estimate_label(&location.estimate),
                font(&fonts.body, look.row_px.0),
                TEXT,
            );
            cell(
                row,
                Some(look.spread_width_px.0),
                picker::spread_label(&location.estimate),
                font(&fonts.body, look.small_px.0),
                TEXT_DIM,
            );
            cell(
                row,
                Some(look.matches_width_px.0),
                picker::matches_label(location.matches),
                font(&fonts.body, look.row_px.0),
                TEXT_DIM,
            );
            cell(
                row,
                Some(look.chevron_width_px.0),
                "",
                font(&fonts.hud, look.row_px.0),
                TEXT_DIM,
            );
        });
    }
}

fn list_view(lobby: &Lobby) -> ListView {
    match &lobby.locations {
        Locations::Loading => ListView::Loading,
        Locations::Failed(told) => ListView::Failed(told),
        Locations::Loaded(response) => ListView::Groups {
            groups: picker::groups(response, &lobby.pings),
            selection: lobby.selection.clone(),
            expanded: lobby.expanded.clone(),
            editable: !lobby.flow.busy(),
        },
    }
}

pub(super) fn refresh_list(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    lobby: Res<Lobby>,
    lists: Query<Entity, With<LobbyList>>,
    mut shown: Local<Option<(Entity, ListView)>>,
) {
    let look = &look::get().lobby;
    let list_entity = lists.single().expect(LOBBY_SPAWNED);
    let view = list_view(&lobby);
    if shown
        .as_ref()
        .is_some_and(|(drawn, last)| *drawn == list_entity && *last == view)
    {
        return;
    }
    let mut list = commands.entity(list_entity);
    list.despawn_children();
    list.with_children(|list| match &view {
        ListView::Loading => {
            list.spawn((
                Text::new("Contacting the matchmaker…"),
                font(&fonts.body, look.row_px.0),
                TextColor(TEXT_DIM),
            ));
        }
        ListView::Failed(told) => {
            list.spawn((
                Text::new(*told),
                font(&fonts.body, look.row_px.0),
                TextColor(look::color(look.warn_srgba)),
            ));
            list.spawn(Node {
                margin: UiRect::top(Val::Px(look.retry_margin_px.0)),
                ..default()
            })
            .with_children(|row| button(row, &fonts, Target::Retry, "RETRY"));
        }
        ListView::Groups {
            groups,
            selection,
            expanded,
            editable,
        } => {
            if groups.is_empty() {
                list.spawn((
                    Text::new("No regions are available for this version."),
                    font(&fonts.body, look.row_px.0),
                    TextColor(TEXT_DIM),
                ));
            }
            for group in groups {
                spawn_group(
                    list,
                    &fonts,
                    group,
                    selection,
                    expanded.contains(&group.continent),
                    *editable,
                );
            }
        }
    });
    *shown = Some((list_entity, view));
}

/// Failed joins and lost servers share their wording across the lobby and direct screen.
pub(in crate::net) fn connection_failure_label(told: &str, lost: bool) -> String {
    let heading = if lost {
        "Match server lost"
    } else {
        "Couldn't join"
    };
    format!("{heading}: {told}")
}

/// The status line's text and colour for the current lobby state.
fn status(lobby: &Lobby, now: f64) -> (String, Color) {
    let look = &look::get().lobby;
    let flow = &lobby.flow;
    if let Phase::Connecting { .. } = flow.phase() {
        return ("Connecting to the match server…".into(), TEXT);
    }
    if let (Some(label), Some(elapsed)) = (flow.progress_label(), flow.elapsed(now)) {
        return (format!("{label}  {}", ticket::clock_label(elapsed)), TEXT);
    }
    if let Some(told) = flow.failure() {
        return (
            connection_failure_label(told, false),
            look::color(look.warn_srgba),
        );
    }
    if let Some(told) = flow.ended() {
        return (connection_failure_label(told, true), TEXT);
    }
    match &lobby.locations {
        Locations::Loaded(_) if lobby.selection.is_empty() => {
            ("Tick at least one region to join.".into(), TEXT_DIM)
        }
        _ => (String::new(), TEXT),
    }
}

pub(super) fn refresh_strip(
    lobby: Res<Lobby>,
    time: Res<Time<Real>>,
    mut lines: Query<(&mut Text, &mut TextColor), With<StatusLine>>,
    mut buttons: Query<(&Target, &Hovered, &mut Node, &mut BackgroundColor)>,
) {
    let look = &look::get().lobby;
    let (text, color) = status(&lobby, time.elapsed_secs_f64());
    let (mut line_text, mut line_color) = lines.single_mut().expect(LOBBY_SPAWNED);
    if line_text.0 != text {
        line_text.0 = text;
    }
    line_color.set_if_neq(TextColor(color));

    let idle = !lobby.flow.busy();
    let waiting = matches!(
        lobby.flow.phase(),
        Phase::Requesting { .. } | Phase::Waiting { .. }
    );
    let joinable =
        idle && matches!(lobby.locations, Locations::Loaded(_)) && !lobby.selection.is_empty();
    for (target, hovered, mut node, mut background) in &mut buttons {
        let (shown, enabled, row) = match target {
            Target::Join => (idle, joinable, false),
            Target::Cancel => (waiting, true, false),
            Target::Retry | Target::Tank(_) | Target::Year(_) | Target::Paint(_) => {
                (true, true, false)
            }
            Target::GroupExpand(_) | Target::Location(_) => (true, true, true),
            Target::GroupTick(_) => continue,
        };
        let display = if shown { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        let fill = match (row, enabled, hovered.get()) {
            (true, _, true) => look::color(look.row_hover_srgba),
            (true, _, false) => Color::NONE,
            (false, false, _) => look::color(look.button_disabled_srgba),
            (false, true, true) => look::color(look.button_hover_srgba),
            (false, true, false) => look::color(look.button_srgba),
        };
        background.set_if_neq(BackgroundColor(fill));
    }
}

/// The one click handler for the lobby. Selection changes only while no join is in progress;
/// expanding a continent and picking a tank are always allowed.
pub(super) fn clicked(
    mut click: On<PointerClick>,
    targets: Query<&Target>,
    link: Res<WorkerLink>,
    time: Res<Time<Real>>,
    lineup: Res<Lineup>,
    mut garage: ResMut<Garage>,
    mut lobby: ResMut<Lobby>,
) {
    // A click on any other entity (the room, a label) is not the lobby's to handle.
    let Ok(target) = targets.get(click.entity) else {
        return;
    };
    click.propagate(false);
    if click.button != PointerButton::Primary {
        return;
    }
    let editable = !lobby.flow.busy();
    match target {
        Target::Tank(step) => garage.step(*step, &lineup),
        Target::Year(step) => garage.step_year(*step, &lineup),
        Target::Paint(step) => garage.step_paint(*step),
        Target::GroupExpand(continent) => {
            if !lobby.expanded.remove(continent) {
                lobby.expanded.insert(continent.clone());
            }
        }
        Target::GroupTick(continent) if editable => {
            let Some(groups) = lobby.groups() else { return };
            if let Some(group) = groups.iter().find(|g| &g.continent == continent) {
                picker::toggle_group(group, &mut lobby.selection);
                lobby.touched = true;
            }
        }
        Target::Location(id) if editable => {
            picker::toggle_location(id, &mut lobby.selection);
            lobby.touched = true;
        }
        Target::Join => lobby.join(&link, time.elapsed_secs_f64()),
        Target::Cancel => lobby.flow.cancel(),
        Target::Retry => lobby.reload(&link),
        Target::GroupTick(_) | Target::Location(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use bevy::ui::{ComputedNode, UiGlobalTransform};

    use super::*;
    use crate::kind::Kind;

    #[test]
    fn printable_keeps_ascii_and_folds_latin_letters() {
        assert_eq!(printable("São Paulo"), "Sao Paulo");
        assert_eq!(printable("Zürich, Österreich"), "Zurich, Osterreich");
        assert_eq!(printable("東京"), "??");
        assert_eq!(printable("plain ASCII ~"), "plain ASCII ~");
    }

    /// JOIN stays in the window, however low that is for what stands above it, or a player with a small one could
    /// not join a match. Fixture: a window lower than the tank's layers and the strip under them.
    #[test]
    fn join_stays_in_a_window_too_low_for_what_is_above_it() {
        const HEIGHT: u32 = 600;
        let lineup = Lineup::of_every_shipped_kind();
        let garage = Garage::of(lineup.deal(0).share());
        let window = Window {
            resolution: bevy::window::WindowResolution::new(1280, HEIGHT),
            ..default()
        };
        let mut app = App::new();
        app.add_plugins(crate::gpu_less_default_plugins(Some(window)))
            .add_plugins((crate::ui_font::plugin, crate::flow::plugin))
            .insert_resource(lineup)
            .insert_resource(garage)
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn(Camera2d);
            });
        // A closed local port: the list waits for no location.
        super::super::install(&mut app, "http://127.0.0.1:9");
        while app.plugins_state() == bevy::app::PluginsState::Adding {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        app.finish();
        app.cleanup();
        app.update();
        (app.world_mut().resource_mut::<NextState<Flow>>()).set(Flow::Lobby);
        // The panel's rows have heights of their own, so no font needs to have landed.
        for _ in 0..3 {
            app.update();
        }
        let world = app.world_mut();
        let mut nodes = world.query::<&ComputedNode>();
        assert!(
            (nodes.iter(world)).any(|node| node.content_size.y > node.size.y + 1.0),
            "the fixture's window has room for all"
        );
        let mut targets = world.query::<(&Target, &ComputedNode, &UiGlobalTransform)>();
        let (_, node, lies) = (targets.iter(world))
            .find(|(target, ..)| **target == Target::Join)
            .expect("the strip has its button");
        let lowest = lies.translation.y + node.size.y / 2.0;
        assert!(node.size.y > 0.0 && lowest <= HEIGHT as f32, "{lowest}");
    }

    /// A player reads which tank they bring, in which year and which paint where it has several, and
    /// that the one they saved is gone from this version, until an arrow picks another, while their
    /// join waits too. A row that lagged the arrows, arrows that did nothing under a waiting join, or
    /// a saved tank replaced without a word, would take them into the match in a tank they did not
    /// choose. Fixture: a saved tank of no folder.
    #[test]
    fn the_tank_rows_name_the_pick_and_say_when_the_saved_one_is_gone() {
        let scratch = crate::settings::ScratchDir::new("lobby-tank");
        std::fs::create_dir_all(&scratch.dir).unwrap();
        let file = scratch.dir.join(crate::garage::FILE);
        std::fs::write(&file, "(tank: \"no_such_tank\")").unwrap();
        // Fixture: a tank in two of its years, then another in one with a choice of paint.
        let every = Lineup::of_every_shipped_kind();
        let years = (every.tanks().find(|years| years.len() > 1))
            .expect("the fixture needs a tank of two years");
        let single = (every
            .tanks()
            .filter(|other| other[0].id().tank != years[0].id().tank)
            .find(|other| other[0].livery().paints().len() > 1))
        .expect("the fixture needs a second tank with two paints");
        let lineup = Lineup::of_each([&years[0], &years[1], &single[0]].map(Kind::share));
        let name = |kind: &Kind| Some(printable(&kind.sheet().display_name));
        // One year is no choice, nor is one paint, and its row is not shown.
        let paint = |kind: &Kind, nth: usize| {
            let paints = kind.livery().paints();
            (paints.len() > 1).then(|| (paints[nth].name.clone(), paints[nth].worn.clone()))
        };
        let of = |kind: &Kind, nth| {
            (
                name(kind),
                Some(kind.id().year.to_string()),
                paint(kind, nth),
            )
        };
        let first = of(&years[0], 0);
        let next = |nth| (name(&single[0]), None, paint(&single[0], nth));
        let other_year = of(&years[1], 0);
        let next = [next(0), next(1)];
        let other = years[1].id().clone();
        let garage = Garage::kept(Some(file), &lineup);
        let notice = garage.notice().expect("the saved tank is gone").to_owned();

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin))
            .add_plugins(crate::flow::plugin)
            .insert_resource(UiFonts {
                hud: Handle::default(),
                body: Handle::default(),
            })
            .insert_resource(lineup)
            .insert_resource(garage);
        // A closed local port: the tank row waits for no location.
        super::super::install(&mut app, "http://127.0.0.1:9");
        app.world_mut()
            .resource_mut::<NextState<Flow>>()
            .set(Flow::Lobby);
        app.update();
        let row = |app: &mut App| {
            let world = app.world_mut();
            let (mut name, mut year, mut notice) = (None, None, None);
            let (mut paint, mut worn) = (None, None);
            for (which, text, node) in world.query::<(&TankText, &Text, &Node)>().iter(world) {
                let shown = (node.display != Display::None).then(|| text.0.clone());
                match which {
                    TankText::Name => name = shown,
                    TankText::Year => year = shown,
                    TankText::Paint => paint = shown,
                    TankText::Worn => worn = shown,
                    TankText::Notice => notice = shown,
                }
            }
            let mut rows = world.query::<(&ChoiceRow, &Visibility)>();
            let mut seen = |which: ChoiceRow| {
                (rows.iter(world))
                    .any(|(row, visibility)| *row == which && *visibility != Visibility::Hidden)
            };
            let (years, paints) = (seen(ChoiceRow::Year), seen(ChoiceRow::Paint));
            let shown = (
                name,
                year.filter(|_| years),
                paint.zip(worn).filter(|_| paints),
            );
            (shown, notice)
        };
        let click = |app: &mut App, arrow: Target| {
            let world = app.world_mut();
            let (arrow, _) = world
                .query::<(Entity, &Target)>()
                .iter(world)
                .find(|(_, target)| **target == arrow)
                .expect("each row has an arrow each side");
            world.trigger(super::super::primary_click(arrow));
            app.update();
        };
        assert_eq!(row(&mut app), (first.clone(), Some(notice)));
        click(&mut app, Target::Tank(Step::Next));
        assert_eq!(row(&mut app), (next[0].clone(), None));
        click(&mut app, Target::Paint(Step::Next));
        assert_eq!(row(&mut app), (next[1].clone(), None));

        let join = app.world_mut().resource_mut::<Lobby>().flow.join(0.0);
        assert!(join.is_some(), "a join waits");
        click(&mut app, Target::Tank(Step::Next));
        assert_eq!(row(&mut app), (first, None));
        click(&mut app, Target::Year(Step::Next));
        assert_eq!(row(&mut app), (other_year, None));
        assert!(app.world().resource::<Lobby>().flow.busy());
        assert_eq!(*app.world().resource::<Garage>().tank().id(), other);
    }
}
