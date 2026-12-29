//! The shells a player takes along, chosen on the start screen's strip: a row for each kind, with a line as
//! long as all the tank's places. Bright on it is what is loaded; pale, with its number at the end, what can
//! still be loaded beside the other kinds. The choice is the [`Garage`]'s and its limits are the tank's
//! sheet's ([`crate::tank::shell_load`]). The design: `.agents/docs/design/loading.md`.

use std::time::Duration;

use bevy::ecs::system::SystemParam;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{UiScale, UiTransform, Val2};

use crate::flow::Flow;
use crate::garage::Garage;
use crate::garage::filled::{self, Filled};
use crate::overlay::look;
use crate::rail;
use crate::rounds::RoundRegistry;
use crate::ui_font::{TEXT, TEXT_DIM, UiFonts, font};

/// The start screen's empty node that the choice stands in; the tank, by its place, and the physical pixels
/// to a UI pixel it is laid out for.
#[derive(Component, Default)]
#[require(Node)]
pub(crate) struct ShellChoice(Option<(u8, f32)>);

/// For [`Flow::Lobby`]. The mounting root owes it a [`Garage`] and the start screen its
/// [`ShellChoice`].
pub(crate) fn plugin(app: &mut App) {
    crate::flow::require(app, "shell_choice");
    app.add_systems(
        Update,
        (fit, press, show).chain().run_if(in_state(Flow::Lobby)),
    );
}

/// The button that loads one shell more of a kind, or one fewer. A kind of shell is its place in the
/// [`crate::tank::shell_load::ShellLoad`], here and below.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
struct OneShell {
    kind: usize,
    more: bool,
}

/// Until a held button counts again; `None` when it is not held.
#[derive(Component, Default)]
struct Held(Option<Duration>);

/// As high as the row, so that it is easy to grab: a press or a drag loads what lies before the mouse. Its one
/// child is the rail the knob's middle runs on.
#[derive(Component)]
struct Line(usize);

#[derive(Component)]
struct Picture(usize);

/// What of a kind a node shows.
#[derive(Component, Clone, Copy)]
enum Shows {
    Count(usize),
    /// From the rail's start to the knob.
    Loaded(usize),
    /// From there to the most that can be loaded now.
    Room(usize),
    /// How many more that is.
    More(usize),
}

/// Lay the choice out for the tank in the Garage. Whoever picks a tank in `Update` does so before
/// this: [`show`] reads the load by the kinds laid out here.
pub(crate) fn fit(
    garage: Res<Garage>,
    fonts: Res<UiFonts>,
    mut choice: Query<(Entity, &mut ShellChoice, &ComputedUiRenderTargetInfo)>,
    mut images: ResMut<Assets<Image>>,
    mut commands: Commands,
) {
    let (root, mut choice, target) = (choice.single_mut())
        .expect("the start screen spawns exactly one shell choice, and this runs only there");
    let of = (garage.tank().place(), target.scale_factor());
    // The window's size and scale are known only once a frame has been laid out.
    if target.physical_size() == UVec2::ZERO || choice.0 == Some(of) {
        return;
    }
    choice.0 = Some(of);
    let look = &look::get().lobby;
    let rounds = RoundRegistry::shipped();
    let step = look.shells_step_px.0;
    commands
        .entity(root)
        .insert(Node {
            display: Display::Grid,
            flex_basis: Val::Px(look.shells_width_px.0),
            min_width: Val::ZERO,
            align_self: AlignSelf::FlexStart,
            align_items: AlignItems::Center,
            grid_template_columns: vec![
                GridTrack::auto(),
                GridTrack::max_content(),
                GridTrack::px(step),
                GridTrack::flex(1.0),
                GridTrack::px(step),
                GridTrack::px(look.shells_count_width_px.0),
            ],
            grid_auto_rows: vec![GridTrack::px(look.strip_row_px.0)],
            column_gap: Val::Px(look.shells_gap_px.0),
            row_gap: Val::Px(look.strip_row_gap_px.0),
            ..default()
        })
        .despawn_children()
        .with_children(|rows| {
            let stowage = garage.tank().sheet().main_gun().stowage();
            for (kind, stowed) in stowage.iter().enumerate() {
                let height = look.strip_row_px.0;
                let (picture, size) = crate::loading_hud::icon(&stowed.round, height, of.1);
                let name = (rounds.name(&stowed.round))
                    .expect("the sheet's gate resolves every stowed round");
                rows.spawn((
                    Picture(kind),
                    ImageNode::new(images.add(picture)),
                    Node {
                        width: Val::Px(size.x),
                        height: Val::Px(size.y),
                        ..default()
                    },
                ));
                rows.spawn((
                    Text::new(name),
                    font(&fonts.body, look.row_px.0),
                    TextColor(TEXT_DIM),
                ));
                spawn_step(rows, &fonts, OneShell { kind, more: false }, "–");
                spawn_line(rows, &fonts, kind);
                spawn_step(rows, &fonts, OneShell { kind, more: true }, "+");
                rows.spawn((
                    Shows::Count(kind),
                    Text::default(),
                    font(&fonts.hud, look.tank_px.0),
                    TextColor(TEXT),
                    Node {
                        justify_self: JustifySelf::End,
                        ..default()
                    },
                ));
            }
        });
}

fn spawn_step(rows: &mut ChildSpawnerCommands, fonts: &UiFonts, does: OneShell, label: &str) {
    let side = Val::Px(look::get().lobby.shells_step_px.0);
    let node = Node {
        width: side,
        height: side,
        ..default()
    };
    filled::button(rows, fonts, node, label).insert((does, Held::default()));
}

fn spawn_line(rows: &mut ChildSpawnerCommands, fonts: &UiFonts, kind: usize) {
    let look = &look::get().lobby;
    let (knob_wide, knob_high) = look.shells_knob_px.0;
    let (tick_wide, tick_high) = look.shells_tick_px.0;
    let rail_high = look.shells_rail_px.0;
    // A part of the rail from its start, whose end shows a mark `high` over the rail's middle.
    let part = |shows, ink: Color, wide: f32, high: f32, radius: f32| {
        (
            shows,
            Node {
                position_type: PositionType::Absolute,
                height: Val::Percent(100.0),
                ..default()
            },
            BackgroundColor(ink),
            children![(
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(-wide / 2.0),
                    top: Val::Px((rail_high - high) / 2.0),
                    width: Val::Px(wide),
                    height: Val::Px(high),
                    border_radius: BorderRadius::all(Val::Px(radius)),
                    ..default()
                },
                BackgroundColor(ink),
            )],
        )
    };
    rows.spawn((
        Line(kind),
        Node {
            height: Val::Px(look.strip_row_px.0),
            min_width: Val::ZERO,
            padding: UiRect::horizontal(Val::Px(knob_wide / 2.0)),
            align_items: AlignItems::Center,
            ..default()
        },
    ))
    .observe(grab)
    .observe(draw)
    .with_children(|line| {
        line.spawn((
            Node {
                flex_grow: 1.0,
                height: Val::Px(rail_high),
                ..default()
            },
            BackgroundColor(look::color(look.shells_rail_srgba)),
        ))
        .with_children(|rail| {
            let room = look::color(look.shells_room_srgba);
            rail.spawn(part(Shows::Room(kind), room, tick_wide, tick_high, 0.0));
            rail.spawn((
                Shows::More(kind),
                Text::default(),
                font(&fonts.body, look.small_px.0),
                TextColor(TEXT_DIM),
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(look.shells_more_over_px.0),
                    ..default()
                },
            ));
            let radius = look.shells_knob_radius_px.0;
            rail.spawn(part(
                Shows::Loaded(kind),
                TEXT,
                knob_wide,
                knob_high,
                radius,
            ));
        });
    });
}

/// The lines on the screen, and the load they set.
#[derive(SystemParam)]
struct Lines<'w, 's> {
    lines: Query<'w, 's, (&'static Line, &'static Children)>,
    rails: Query<'w, 's, rail::Lies>,
    ui_scale: Res<'w, UiScale>,
    garage: ResMut<'w, Garage>,
}

impl Lines<'_, '_> {
    /// Load as many as lie before `mouse` on `line`, the screen's logical pixels.
    fn load(&mut self, line: Entity, mouse: Vec2) {
        let (&Line(kind), rail) = self.lines.get(line).expect("only a line is watched");
        let rail = self.rails.get(rail[0]).expect("a line has its rail");
        let Some(share) = rail::share(mouse, rail, &self.ui_scale) else {
            return; // Not laid out yet.
        };
        let places = self.garage.tank().sheet().main_gun().shell_places();
        self.garage
            .load_shells(kind, (share * places as f32).round() as u16);
    }
}

fn grab(press: On<PointerPress>, mut lines: Lines) {
    if press.button == PointerButton::Primary {
        lines.load(press.entity, press.pointer.position);
    }
}

fn draw(drag: On<PointerDrag>, mut lines: Lines) {
    if drag.button == PointerButton::Primary {
        lines.load(drag.entity, drag.pointer.position);
    }
}

impl Held {
    /// How often a button counts in a frame of `passed`: once as it is `struck`, and again and again
    /// while it is `down` after that.
    fn counts(&mut self, struck: bool, down: bool, mut passed: Duration) -> u16 {
        let look = &look::get().lobby;
        if struck {
            self.0 = Some(Duration::from_secs_f32(look.shells_hold_secs.0));
            return 1;
        }
        let Some(mut left) = self.0.filter(|_| down) else {
            self.0 = None;
            return 0;
        };
        let every = Duration::from_secs_f32(look.shells_repeat_secs.0);
        let mut counts = 0;
        while passed >= left {
            (passed, left, counts) = (passed - left, every, counts + 1);
        }
        self.0 = Some(left - passed);
        counts
    }
}

fn press(
    time: Res<Time<Real>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut buttons: Query<(&OneShell, &Hovered, &mut Held)>,
    mut garage: ResMut<Garage>,
) {
    let (struck, down) = (
        mouse.just_pressed(MouseButton::Left),
        mouse.pressed(MouseButton::Left),
    );
    for (&OneShell { kind, more }, hovered, mut held) in &mut buttons {
        let on = hovered.get();
        let counts = held.counts(struck && on, down && on, time.delta());
        if counts > 0 {
            let loaded = garage.shells().counts()[kind];
            garage.load_shells(
                kind,
                if more {
                    loaded.saturating_add(counts)
                } else {
                    loaded.saturating_sub(counts)
                },
            );
        }
    }
}

fn show(
    garage: Res<Garage>,
    mut shown: Query<(
        &Shows,
        &mut Node,
        Option<(&mut Text, &mut TextColor)>,
        &mut UiTransform,
    )>,
    mut pictures: Query<(&Picture, &mut ImageNode)>,
    mut buttons: Query<(&OneShell, &mut Filled)>,
) {
    let (load, sheet) = (garage.shells(), garage.tank().sheet());
    let of = |kind: usize| (load.counts()[kind], load.room(kind, sheet));
    let places = sheet.main_gun().shell_places() as f32;
    for (&shows, mut node, text, mut place) in &mut shown {
        let (Shows::Count(kind) | Shows::Loaded(kind) | Shows::Room(kind) | Shows::More(kind)) =
            shows;
        let (loaded, room) = of(kind);
        let to = 100.0 * f32::from(room) / places;
        let (is_there, width, says) = match shows {
            Shows::Count(_) => (true, Val::Auto, loaded.to_string()),
            Shows::Loaded(_) => {
                let to = 100.0 * f32::from(loaded) / places;
                (true, Val::Percent(to), String::new())
            }
            Shows::Room(_) => (room > loaded, Val::Percent(to), String::new()),
            Shows::More(_) => (room > loaded, Val::Auto, format!("+{}", room - loaded)),
        };
        let display = if is_there {
            Display::Flex
        } else {
            Display::None
        };
        if (node.display, node.width) != (display, width) {
            (node.display, node.width) = (display, width);
        }
        if let Some((mut text, mut ink)) = text {
            text.set_if_neq(Text::new(says));
            if matches!(shows, Shows::Count(_)) {
                ink.set_if_neq(TextColor(if loaded == 0 { TEXT_DIM } else { TEXT }));
            }
        }
        // Over the end of the room, and never past an end of the rail.
        if matches!(shows, Shows::More(_)) {
            if node.left != Val::Percent(to) {
                node.left = Val::Percent(to);
            }
            place.set_if_neq(UiTransform::from_translation(Val2::percent(-to, 0.0)));
        }
    }
    for (&Picture(kind), mut image) in &mut pictures {
        let tone = if of(kind).0 == 0 {
            look::get().lobby.shells_none.0
        } else {
            1.0
        };
        if image.color.alpha() != tone {
            image.color.set_alpha(tone);
        }
    }
    for (&OneShell { kind, more }, mut button) in &mut buttons {
        let (loaded, room) = of(kind);
        let end = if more { room } else { 0 };
        button.set_if_neq(Filled { off: loaded == end });
    }
}

#[cfg(test)]
mod tests;
