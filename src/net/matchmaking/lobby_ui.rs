//! The Garage's controls, over its room ([`crate::garage`]): title and version, and a strip along the bottom
//! with the player's tank, its shells, and at its end JOIN with what there is to say over it and the button
//! that opens the region list beside it. They are the `Flow::Lobby` screen's.
//!
//! The list is rebuilt only when what it shows changes ([`ListView`] compared against the last one drawn into
//! the same node, so a list that opens draws at once); the rest is reconciled every frame with
//! change-guarded writes.
//!
//! City names, which come from the network, pass through [`printable`] before they reach `Text`: the
//! bundled font has no fallback glyphs.

use std::collections::BTreeSet;

use bevy::ecs::query::QuerySingleError;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;

use super::picker::{self, GroupView, Tick};
use super::ticket::{self, Phase, ReadyMatch};
use super::worker::WorkerLink;
use super::{Lobby, Locations, MatchReady};
use crate::damage_cam::hits::HitsTaken;
use crate::damage_cam::pen_cam::game::hits_button;
use crate::flow::{Flow, FlowScoped};
use crate::garage::filled::{self, Filled};
use crate::garage::popover::{Keeps, Popover};
use crate::garage::{self, Garage, choices};
use crate::overlay::look;
use crate::settings::scroll;
use crate::shell_choice::ShellChoice;
use crate::tank_viewer;
use crate::ui_font::{MODAL_BG, TEXT, TEXT_DIM, UiFonts, font};

// Resolution: full-parent extents let flex layout position the panels and their rows.
const FILL_PARENT: Val = Val::Percent(100.0);

const CONTACTING: &str = "Contacting the matchmaker…";
const NO_REGIONS: &str = "No regions are available for this version.";

/// What a click on this node does.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub(super) enum Target {
    /// The tick box of a continent: select or clear all its locations.
    GroupTick(String),
    /// The rest of a continent's row: list or hide its locations.
    GroupExpand(String),
    Location(String),
    /// Open the region list, or close it.
    Regions,
    /// What [`act`] says.
    Act,
}

/// The one thing the big button does now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Join,
    Cancel,
    /// Ask for the regions once more.
    Retry,
}

/// What the big button does in the lobby's state, and whether it can.
fn act(lobby: &Lobby) -> (Act, bool) {
    match (lobby.flow.phase(), &lobby.locations) {
        (Phase::Requesting { .. } | Phase::Waiting { .. }, _) => (Act::Cancel, true),
        (Phase::Connecting { .. }, _) => (Act::Join, false),
        (Phase::Idle, Locations::Named(_)) => (Act::Join, true),
        (Phase::Idle, Locations::Failed(_)) => (Act::Retry, true),
        (Phase::Idle, Locations::Loading) => (Act::Join, false),
        (Phase::Idle, Locations::Loaded(_)) => (Act::Join, !lobby.selection.is_empty()),
    }
}

/// There while it is open.
#[derive(Component)]
pub(super) struct LobbyList;

/// What a line over the big button says.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum Line {
    /// [`Garage::notice`].
    Notice,
    /// [`status`].
    Status,
}

/// On the [`Target::Regions`] while a join needs the player to look there.
#[derive(Component)]
pub(super) struct Mark;

/// The strip along the bottom, which the list opens over.
#[derive(Component)]
pub(super) struct Strip;

/// Everything the list draws; the list is respawned only when this changes.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum ListView {
    /// One line in place of a list.
    Line(String, Color),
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
pub(super) fn spawn(mut commands: Commands, fonts: Res<UiFonts>, hits: Res<HitsTaken>) {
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
            tank_viewer::views(screen, &fonts);
            spawn_strip(screen, &fonts, &hits);
            tank_viewer::tip(screen, &fonts);
        });
}

/// Above the strip: title, version and the card of a tank's part on the left, the viewer's tools on the right.
/// Each scrolls where the window is too low for it.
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
                justify_content: JustifyContent::FlexEnd,
                ..column
            };
            let mut right = upper.spawn((Pickable::IGNORE, right));
            right.with_children(|right| {
                tank_viewer::panel(right, fonts);
            });
        });
}

/// The strip along the bottom: the tank with its variant and paint, its shells, and the way into a match.
fn spawn_strip(screen: &mut ChildSpawnerCommands, fonts: &UiFonts, hits: &HitsTaken) {
    let look = &look::get().lobby;
    screen
        .spawn((
            Strip,
            Node {
                width: FILL_PARENT,
                padding: UiRect::axes(
                    Val::Px(look.margin_px.0),
                    Val::Px(look.strip_padding_y_px.0),
                ),
                column_gap: Val::Px(look.strip_gap_px.0),
                ..default()
            },
            BackgroundColor(MODAL_BG),
        ))
        .with_children(|strip| {
            choices::spawn(strip, fonts);
            hits_button(strip, fonts, hits);
            strip.spawn(ShellChoice::default());
            strip.spawn(Node {
                // Resolution: takes the width the controls leave.
                flex_grow: 1.0,
                ..default()
            });
            strip
                .spawn(Node {
                    width: Val::Px(look.join_width_px.0),
                    flex_shrink: 0.0,
                    flex_direction: FlexDirection::Column,
                    // The buttons stay where they are, whatever is said over them.
                    justify_content: JustifyContent::FlexEnd,
                    row_gap: Val::Px(look.strip_row_gap_px.0),
                    ..default()
                })
                .with_children(|join| spawn_join(join, fonts));
        });
}

fn spawn_join(join: &mut ChildSpawnerCommands, fonts: &UiFonts) {
    let look = &look::get().lobby;
    let height = Val::Px(look.strip_row_px.0);
    for (line, ink) in [
        (Line::Notice, look::color(look.warn_srgba)),
        (Line::Status, TEXT),
    ] {
        join.spawn((
            line,
            Text::new(""),
            font(&fonts.body, look.said_px.0),
            TextColor(ink),
        ));
    }
    join.spawn(Node {
        column_gap: Val::Px(look.strip_row_gap_px.0),
        ..default()
    })
    .with_children(|buttons| {
        let regions = Node {
            width: Val::Px(look.regions_width_px.0),
            height,
            ..default()
        };
        filled::bare(buttons, regions)
            .insert((Target::Regions, Keeps))
            .with_children(|button| {
                spawn_servers(button);
                let side = Val::Px(look.mark_px.0);
                let off = Val::Px(look.mark_off_edge_px.0);
                button.spawn((
                    Mark,
                    Node {
                        position_type: PositionType::Absolute,
                        top: off,
                        right: off,
                        width: side,
                        height: side,
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BackgroundColor(look::color(look.warn_srgba)),
                    Visibility::Hidden,
                ));
            });
        let act = Node {
            // Resolution: all the width beside the other.
            flex_grow: 1.0,
            height,
            ..default()
        };
        filled::button(buttons, fonts, act, "").insert(Target::Act);
    });
}

/// Two servers in a rack.
fn spawn_servers(button: &mut ChildSpawnerCommands) {
    let look = &look::get().lobby;
    let (wide, high) = look.server_px.0;
    let light = Val::Px(look.server_light_px.0);
    button
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(look.server_gap_px.0),
            ..default()
        })
        .with_children(|rack| {
            for _ in 0..2 {
                rack.spawn((
                    Node {
                        width: Val::Px(wide),
                        height: Val::Px(high),
                        border: UiRect::all(Val::Px(look.server_edge_px.0)),
                        padding: UiRect::left(light),
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BorderColor::all(TEXT),
                    children![(
                        Node {
                            width: light,
                            height: light,
                            ..default()
                        },
                        BackgroundColor(TEXT),
                    )],
                ));
            }
        });
}

/// The region list, over the strip's end; [`refresh_list`] fills it.
fn spawn_list(strip: &mut ChildSpawnerCommands) {
    let look = &look::get().lobby;
    strip
        .spawn((
            LobbyList,
            Popover,
            Keeps,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(look.margin_px.0),
                bottom: FILL_PARENT,
                margin: UiRect::bottom(Val::Px(look.list_over_strip_px.0)),
                width: Val::Px(look.list_width_px.0),
                max_height: Val::Vh(look.list_most_percent.0),
                padding: UiRect::all(Val::Px(look.list_padding_px.0)),
                border_radius: BorderRadius::all(Val::Px(look.list_radius_px.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(look.list_row_gap_px.0),
                overflow: Overflow::scroll_y(),
                ..default()
            },
            BackgroundColor(look::color(look.popover_srgba)),
        ))
        .observe(scroll);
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
        Locations::Named(addr) => ListView::Line(addr.to_string(), TEXT),
        Locations::Loading => ListView::Line(CONTACTING.into(), TEXT_DIM),
        Locations::Failed(told) => {
            ListView::Line((*told).into(), look::color(look::get().lobby.warn_srgba))
        }
        Locations::Loaded(response) => ListView::Groups {
            groups: picker::groups(response, &lobby.pings),
            selection: lobby.selection.clone(),
            expanded: lobby.expanded.clone(),
            editable: !lobby.flow.busy(),
        },
    }
}

/// The region list; `None` while it is closed.
fn open_list(lists: &Query<Entity, With<LobbyList>>) -> Option<Entity> {
    match lists.single() {
        Ok(list) => Some(list),
        Err(QuerySingleError::NoEntities(_)) => None,
        Err(QuerySingleError::MultipleEntities(_)) => {
            panic!("the button that opens the region list closes the open one")
        }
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
    let Some(list_entity) = open_list(&lists) else {
        return;
    };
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
        ListView::Line(says, ink) => {
            list.spawn((
                Text::new(says),
                font(&fonts.body, look.row_px.0),
                TextColor(*ink),
            ));
        }
        ListView::Groups {
            groups,
            selection,
            expanded,
            editable,
        } => {
            if groups.is_empty() {
                list.spawn((
                    Text::new(NO_REGIONS),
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

fn connection_failure_label(told: &str, lost: bool) -> String {
    let heading = if lost {
        "Match server lost"
    } else {
        "Couldn't join"
    };
    format!("{heading}: {told}")
}

/// Whether the player is to pick a region before they can join: they have unticked all of them.
fn wants_region(lobby: &Lobby) -> bool {
    matches!(lobby.locations, Locations::Loaded(_)) && lobby.touched && lobby.selection.is_empty()
}

/// The status line's text and colour for the current lobby state; `asked`: the pointer is on the button of the
/// regions, which are named then.
fn status(lobby: &Lobby, now: f64, asked: bool) -> (String, Color) {
    let warn = look::color(look::get().lobby.warn_srgba);
    let flow = &lobby.flow;
    if let Phase::Connecting { .. } = flow.phase() {
        return ("Connecting to the match server…".into(), TEXT);
    }
    if let (Some(label), Some(elapsed)) = (flow.progress_label(), flow.elapsed(now)) {
        return (format!("{label}  {}", ticket::clock_label(elapsed)), TEXT);
    }
    if !asked {
        // Why the last match was lost or not joined stays until the next join, also with no list to join in.
        if let Some(told) = flow.failure() {
            return (connection_failure_label(told, false), warn);
        }
        if let Some(told) = flow.ended() {
            return (connection_failure_label(told, true), TEXT);
        }
    }
    let joins_in = match &lobby.locations {
        Locations::Named(addr) => addr.to_string(),
        Locations::Failed(told) => return ((*told).into(), warn),
        Locations::Loading => return (CONTACTING.into(), TEXT_DIM),
        Locations::Loaded(response) => {
            let groups = picker::groups(response, &lobby.pings);
            if groups.is_empty() {
                return (NO_REGIONS.into(), warn);
            }
            if wants_region(lobby) {
                return ("No region selected".into(), warn);
            }
            if lobby.selection.is_empty() {
                return ("Measuring pings…".into(), TEXT_DIM);
            }
            let ticked =
                |group: &&GroupView| picker::group_tick(group, &lobby.selection) != Tick::None;
            let ticked = groups.iter().filter(ticked);
            let names: Vec<String> = ticked.map(|group| printable(&group.continent)).collect();
            names.join(", ")
        }
    };
    (if asked { joins_in } else { String::new() }, TEXT_DIM)
}

/// The lines over the big button, its word, and the mark on the one beside it.
pub(super) fn refresh_join(
    (lobby, garage, time): (Res<Lobby>, Res<Garage>, Res<Time<Real>>),
    mut lines: Query<(&Line, &mut Text, &mut TextColor, &mut Node)>,
    mut buttons: Query<(&Target, &mut Filled, &Hovered, &Children)>,
    mut words: Query<&mut Text, Without<Line>>,
    mut marks: Query<&mut Visibility, With<Mark>>,
) {
    let (does, can) = act(&lobby);
    let mut asked = false;
    for (target, mut button, hovered, children) in &mut buttons {
        match target {
            Target::Regions => asked = hovered.get(),
            Target::Act => {
                button.set_if_neq(Filled { off: !can });
                let mut word = words.get_mut(children[0]).expect("the button has its word");
                word.set_if_neq(Text::new(match does {
                    Act::Join => "JOIN",
                    Act::Cancel => "CANCEL",
                    Act::Retry => "RETRY",
                }));
            }
            Target::GroupTick(_) | Target::GroupExpand(_) | Target::Location(_) => {}
        }
    }
    let (status, color) = status(&lobby, time.elapsed_secs_f64(), asked);
    for mut mark in &mut marks {
        mark.set_if_neq(if wants_region(&lobby) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    for (line, mut text, mut ink, mut node) in &mut lines {
        let (said, color) = match line {
            Line::Notice => (garage.notice().unwrap_or_default(), ink.0),
            Line::Status => (&*status, color),
        };
        let display = if said.is_empty() {
            Display::None
        } else {
            Display::Flex
        };
        if node.display != display {
            node.display = display;
        }
        if text.0 != said {
            text.0 = said.to_owned();
        }
        ink.set_if_neq(TextColor(color));
    }
}

/// The row of the list under the pointer.
pub(super) fn light_rows(mut rows: Query<(&Target, &Hovered, &mut BackgroundColor)>) {
    let lit = look::color(look::get().lobby.row_hover_srgba);
    for (target, hovered, mut ground) in &mut rows {
        if matches!(target, Target::GroupExpand(_) | Target::Location(_)) {
            let fill = if hovered.get() { lit } else { Color::NONE };
            ground.set_if_neq(BackgroundColor(fill));
        }
    }
}

/// The one click handler for the lobby. The selection changes only while no join is in progress.
pub(super) fn clicked(
    mut click: On<PointerClick>,
    targets: Query<&Target>,
    (strips, lists): (Query<Entity, With<Strip>>, Query<Entity, With<LobbyList>>),
    (link, time): (Option<Res<WorkerLink>>, Res<Time<Real>>),
    (mut lobby, mut garage): (ResMut<Lobby>, ResMut<Garage>),
    mut ready: MessageWriter<MatchReady>,
    mut commands: Commands,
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
    let worker = || {
        (link.as_deref()).expect("`install` gives every lobby without a named server its Worker")
    };
    match target {
        Target::GroupExpand(continent) => {
            if !lobby.expanded.remove(continent) {
                lobby.expanded.insert(continent.clone());
            }
        }
        Target::GroupTick(continent) if editable => {
            let Some(groups) = lobby.groups() else { return };
            if let Some(group) = groups.iter().find(|g| &g.continent == continent) {
                picker::toggle_group(group, &mut lobby.selection);
                lobby.choose(&mut garage);
            }
        }
        Target::Location(id) if editable => {
            picker::toggle_location(id, &mut lobby.selection);
            lobby.choose(&mut garage);
        }
        // The second click of a double one is not meant for what the first made of the button.
        Target::Regions | Target::Act if click.count > 1 => {}
        Target::Regions => {
            if let Some(list) = open_list(&lists) {
                commands.entity(list).despawn();
            } else {
                let strip = strips
                    .single()
                    .expect("the button stands on the strip, which is one");
                commands.entity(strip).with_children(spawn_list);
            }
        }
        Target::Act => match act(&lobby) {
            (_, false) => {}
            (Act::Join, true) => {
                if let Locations::Named(addr) = lobby.locations {
                    lobby.flow.named();
                    // The key every server holds that no one hosts for matchmaking.
                    ready.write(MatchReady(ReadyMatch { addr, key: [0; 32] }));
                } else {
                    lobby.join(worker(), time.elapsed_secs_f64());
                }
            }
            (Act::Cancel, true) => lobby.flow.cancel(),
            (Act::Retry, true) => lobby.reload(worker()),
        },
        Target::GroupTick(_) | Target::Location(_) => {}
    }
}

/// Test seam: press JOIN as a player does. False while the lobby is not on screen.
#[cfg(test)]
pub(in crate::net) fn press_join(world: &mut World) -> bool {
    let button = (world.query::<(Entity, &Target)>().iter(world))
        .find_map(|(at, target)| (*target == Target::Act).then_some(at));
    if let Some(button) = button {
        world.trigger(crate::tests::primary_click(button));
    }
    button.is_some()
}

#[cfg(test)]
mod tests {
    use bevy::ui::{ComputedNode, UiGlobalTransform};

    use super::super::Servers;
    use super::super::contract::{Continent, Location, LocationsResponse};
    use super::*;
    use crate::battle_mode::Lineup;

    #[test]
    fn printable_keeps_ascii_and_folds_latin_letters() {
        assert_eq!(printable("São Paulo"), "Sao Paulo");
        assert_eq!(printable("Zürich, Österreich"), "Zurich, Osterreich");
        assert_eq!(printable("東京"), "??");
        assert_eq!(printable("plain ASCII ~"), "plain ASCII ~");
    }

    fn lobby_app(window: Window, garage: Garage, lineup: Lineup) -> App {
        let mut app = App::new();
        app.add_plugins(crate::gpu_less_default_plugins(Some(window)))
            .add_plugins((crate::ui_font::plugin, crate::flow::plugin))
            .insert_resource(lineup)
            .insert_resource(garage)
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn(Camera2d);
            });
        // A closed local port: the regions never come.
        super::super::install(&mut app, Servers::Worker("http://127.0.0.1:9"));
        while app.plugins_state() == bevy::app::PluginsState::Adding {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        app.finish();
        app.cleanup();
        app.update();
        (app.world_mut().resource_mut::<NextState<Flow>>()).set(Flow::Lobby);
        for _ in 0..3 {
            app.update();
        }
        app
    }

    fn button(world: &mut World, which: &Target) -> Entity {
        (world.query::<(Entity, &Target)>().iter(world))
            .find_map(|(at, target)| (target == which).then_some(at))
            .expect("the strip has its buttons")
    }

    /// JOIN stays in the window, however small that is for what stands above and beside it, or a player with a
    /// small one could not join a match. Fixture: a window with less room than the tank's layers and the strip
    /// under them need. The strip's parts have sizes of their own, so no font needs to have landed.
    #[test]
    fn join_stays_in_a_window_too_low_for_what_is_above_it() {
        const SIZE: UVec2 = UVec2::new(1024, 600);
        let lineup = Lineup::of_every_shipped_kind();
        let garage = Garage::of(lineup.deal(0).share());
        let window = Window {
            resolution: bevy::window::WindowResolution::new(SIZE.x, SIZE.y),
            ..default()
        };
        let mut app = lobby_app(window, garage, lineup);
        let world = app.world_mut();
        let mut nodes = world.query::<&ComputedNode>();
        assert!(
            (nodes.iter(world)).any(|node| node.content_size.y > node.size.y + 1.0),
            "the fixture's window has room for all"
        );
        let join = button(world, &Target::Act);
        let mut laid = world.query::<(&ComputedNode, &UiGlobalTransform)>();
        let (node, lies) = laid.get(world, join).unwrap();
        let far = lies.translation + node.size / 2.0;
        assert!(
            node.size.min_element() > 0.0 && far.cmple(SIZE.as_vec2()).all(),
            "{far}"
        );
    }

    /// The region list opens full each time and closes at the same button. One that was filled only the first
    /// time, or stayed, would keep the player from the regions or from the tank behind them.
    #[test]
    fn the_region_list_opens_full_each_time_and_closes() {
        let lineup = Lineup::of_every_shipped_kind();
        let garage = Garage::of(lineup.deal(0).share());
        let mut app = lobby_app(Window::default(), garage, lineup);
        for _ in 0..2 {
            for open in [true, false] {
                let button = button(app.world_mut(), &Target::Regions);
                app.world_mut().trigger(crate::tests::primary_click(button));
                app.update();
                let world = app.world_mut();
                let lists: Vec<bool> = (world
                    .query_filtered::<&Children, With<LobbyList>>()
                    .iter(world))
                .map(|rows| !rows.is_empty())
                .collect();
                assert_eq!(lists, if open { vec![true] } else { vec![] });
            }
        }
    }

    /// A region the player ticks or unticks is their choice from then on, for the next start too: left out of
    /// the Garage, it would be one to make each time.
    #[test]
    fn a_tick_in_the_list_is_the_garages_to_keep() {
        let lineup = Lineup::of_every_shipped_kind();
        let garage = Garage::of(lineup.deal(0).share());
        let mut app = lobby_app(Window::default(), garage, lineup);
        let world = app.world_mut();
        let row = world.spawn(Target::Location("fra".into())).id();
        for ticked in [vec!["fra"], vec![]] {
            world.trigger(crate::tests::primary_click(row));
            let kept = world.resource::<Garage>().regions();
            assert_eq!(kept.iter().collect::<Vec<_>>(), ticked);
            assert!(world.resource::<Lobby>().touched);
        }
    }

    /// The big button does the one thing the lobby's state allows, and JOIN is lit only with a region to join
    /// in: a player who presses a lit JOIN that does nothing, or has no way out of a wait, is stuck.
    #[test]
    fn the_button_joins_cancels_or_retries_as_the_lobby_stands() {
        let regions = LocationsResponse {
            version: "fixture".into(),
            continents: vec![Continent {
                continent: "Europe".into(),
                matches: 0,
                locations: vec![Location {
                    id: "fra".into(),
                    city: "Frankfurt".into(),
                    country: "Germany".into(),
                    beacon: None,
                    matches: 0,
                }],
            }],
        };
        let mut lobby = Lobby::default();
        assert_eq!(act(&lobby), (Act::Join, false));
        lobby.locations = Locations::Failed("no answer");
        assert_eq!(act(&lobby), (Act::Retry, true));
        lobby.locations = Locations::Named("127.0.0.1:9".parse().unwrap());
        assert_eq!(
            act(&lobby),
            (Act::Join, true),
            "one that is named needs no region"
        );
        lobby.locations = Locations::Loaded(regions);
        assert_eq!(act(&lobby), (Act::Join, false));
        assert!(!wants_region(&lobby), "the lobby picks one");
        lobby.touched = true;
        assert!(wants_region(&lobby));
        lobby.selection.insert("fra".into());
        assert_eq!(act(&lobby), (Act::Join, true));
        assert!(!wants_region(&lobby));
        lobby.flow.join(0.0);
        assert_eq!(act(&lobby), (Act::Cancel, true));
        lobby.flow.cancel();
        assert_eq!(act(&lobby), (Act::Join, true));
    }

    /// A player reads that the tank they saved is gone from this version until they pick another: one replaced
    /// without a word would take them into the match in a tank they did not choose. Fixture: a saved tank of no
    /// folder.
    #[test]
    fn the_strip_says_when_the_saved_tank_is_gone_until_another_is_picked() {
        let scratch = crate::settings::ScratchDir::new("lobby-tank");
        std::fs::create_dir_all(&scratch.dir).unwrap();
        let file = scratch.dir.join(crate::garage::FILE);
        std::fs::write(&file, "(tank: \"no_such_tank\")").unwrap();
        let lineup = Lineup::of_every_shipped_kind();
        let garage = Garage::kept(Some(file), &lineup);
        let notice = garage.notice().expect("the saved tank is gone").to_owned();
        let other = lineup.deal(0).share();
        let mut app = lobby_app(Window::default(), garage, lineup);
        let said = |app: &mut App| {
            let world = app.world_mut();
            (world.query::<(&Line, &Text, &Node)>().iter(world))
                .find(|(line, ..)| **line == Line::Notice)
                .and_then(|(_, text, node)| (node.display != Display::None).then(|| text.0.clone()))
        };
        assert_eq!(said(&mut app), Some(notice));
        app.world_mut().resource_mut::<Garage>().pick(&other);
        app.update();
        assert_eq!(said(&mut app), None);
    }
}
