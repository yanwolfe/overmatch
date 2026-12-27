//! The shells a player takes along, chosen on the start screen's strip. The choice is the
//! [`Garage`]'s and its limits are the tank's sheet's ([`crate::tank::shell_load`]): this asks and
//! shows the answer. The design: `.agents/docs/design/loading.md`.

use std::time::Duration;

use bevy::input::mouse::{MouseScrollPixelsPerLine, MouseScrollUnit};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;

use crate::flow::Flow;
use crate::garage::{Garage, ShellStep};
use crate::overlay::look;
use crate::rounds::RoundRegistry;
use crate::tank::shell_load::{LoadFault, ShellLoad};
use crate::ui_font::{TEXT, TEXT_DIM, UiFonts, font};

/// The start screen's empty node that the choice stands in.
#[derive(Component, Default)]
#[require(Node)]
pub(crate) struct ShellChoice {
    /// The tank, by its place, and the physical pixels to a UI pixel it is laid out for.
    fitted: Option<(u8, f32)>,
    /// Why the last press changed nothing.
    refused: Option<LoadFault>,
}

const ONE_CHOICE: &str =
    "the start screen spawns exactly one shell choice, and these run only there";

/// For [`Flow::Lobby`]. The mounting root owes it a [`Garage`] and the start screen its
/// [`ShellChoice`].
pub(crate) fn plugin(app: &mut App) {
    crate::flow::require(app, "shell_choice");
    app.add_observer(turned)
        .add_systems(
            Update,
            (fit, press, show, keep)
                .chain()
                .run_if(in_state(Flow::Lobby)),
        )
        .add_systems(OnExit(Flow::Lobby), leave)
        .add_systems(Last, leave.run_if(on_message::<AppExit>));
}

/// What a button does; a kind of shell is its place in the [`ShellLoad`], here and below.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Press {
    Shell(usize, ShellStep),
    Usual,
}

/// Until a held button counts again; `None` when it is not held.
#[derive(Component, Default)]
struct Held(Option<Duration>);

/// A kind's part of the strip, and what of a line the wheel has turned over it.
#[derive(Component)]
struct Cell(usize, f32);

#[derive(Component)]
struct Picture(usize);

/// What a text says.
#[derive(Component, Clone, Copy)]
enum Says {
    Count(usize),
    Total,
    /// The places left empty, or why the last press changed nothing.
    Remark,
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
    let (root, mut choice, target) = choice.single_mut().expect(ONE_CHOICE);
    let of = (garage.tank().place(), target.scale_factor());
    // The window's size and scale are known only once a frame has been laid out.
    if target.physical_size() == UVec2::ZERO || choice.fitted == Some(of) {
        return;
    }
    *choice = ShellChoice {
        fitted: Some(of),
        refused: None,
    };
    let look = &look::get().lobby;
    let rounds = RoundRegistry::shipped();
    commands
        .entity(root)
        .insert(Node {
            align_items: AlignItems::Center,
            // On a narrow screen the kinds stand in two rows.
            flex_wrap: FlexWrap::Wrap,
            column_gap: Val::Px(look.shells_gap_px.0),
            row_gap: Val::Px(look.row_gap_px.0),
            ..default()
        })
        .despawn_children()
        .with_children(|strip| {
            for (kind, stowed) in garage
                .tank()
                .sheet()
                .main_gun()
                .stowage()
                .iter()
                .enumerate()
            {
                let (picture, size) = crate::loading_hud::icon(&stowed.round, of.1);
                let name = (rounds.name(&stowed.round))
                    .expect("the sheet's gate resolves every stowed round");
                spawn_kind(strip, &fonts, kind, images.add(picture), size, name);
            }
            spawn_total(strip, &fonts);
        });
}

fn spawn_kind(
    strip: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    of: usize,
    picture: Handle<Image>,
    size: Vec2,
    name: &str,
) {
    let look = &look::get().lobby;
    let cell = Node {
        align_items: AlignItems::Center,
        column_gap: Val::Px(look.row_gap_px.0),
        ..default()
    };
    strip.spawn((Cell(of, 0.0), cell)).with_children(|cell| {
        cell.spawn((
            Picture(of),
            ImageNode::new(picture),
            Node {
                width: Val::Px(size.x),
                height: Val::Px(size.y),
                ..default()
            },
        ));
        cell.spawn(Node {
            flex_direction: FlexDirection::Column,
            ..default()
        })
        .with_children(|beside| {
            beside.spawn((
                Text::new(name),
                font(&fonts.body, look.small_px.0),
                TextColor(TEXT_DIM),
            ));
            let steps = Node {
                align_items: AlignItems::Center,
                ..default()
            };
            beside.spawn(steps).with_children(|steps| {
                button(steps, fonts, Press::Shell(of, ShellStep::Fewer), "–");
                // As wide for every number, so a button stays under the pointer that holds it.
                steps
                    .spawn(Node {
                        width: Val::Px(look.shells_count_width_px.0),
                        justify_content: JustifyContent::Center,
                        ..default()
                    })
                    .with_child((
                        Says::Count(of),
                        Text::new(""),
                        font(&fonts.hud, look.tank_px.0),
                        TextColor(TEXT),
                    ));
                button(steps, fonts, Press::Shell(of, ShellStep::More), "+");
            });
        });
    });
}

fn spawn_total(strip: &mut ChildSpawnerCommands, fonts: &UiFonts) {
    let look = &look::get().lobby;
    // As wide for every remark, so nothing beside it moves.
    let total = Node {
        width: Val::Px(look.shells_total_width_px.0),
        flex_direction: FlexDirection::Column,
        ..default()
    };
    strip.spawn(total).with_children(|total| {
        total.spawn((
            Says::Total,
            Text::new(""),
            font(&fonts.hud, look.row_px.0),
            TextColor(TEXT),
        ));
        total.spawn((
            Says::Remark,
            Text::new(""),
            font(&fonts.body, look.small_px.0),
            TextColor(TEXT_DIM),
        ));
    });
    button(strip, fonts, Press::Usual, "USUAL LOAD");
}

fn button(parent: &mut ChildSpawnerCommands, fonts: &UiFonts, press: Press, label: &str) {
    let look = &look::get().lobby;
    let (width, padding) = match press {
        Press::Shell(..) => (Val::Px(look.shells_step_px.0), Val::ZERO),
        Press::Usual => (Val::Auto, Val::Px(look.list_padding_px.0)),
    };
    parent
        .spawn((
            press,
            Held::default(),
            Hovered::default(),
            Node {
                width,
                height: Val::Px(look.shells_step_px.0),
                padding: UiRect::horizontal(padding),
                border_radius: BorderRadius::all(Val::Px(look.row_radius_px.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(look::color(look.button_srgba)),
        ))
        .with_child((
            Text::new(label),
            font(&fonts.hud, look.row_px.0),
            TextColor(TEXT),
        ));
}

impl Held {
    /// How often a button counts in a frame of `passed`: once as it is `struck`, and again and again
    /// while it is `down` after that.
    fn counts(&mut self, struck: bool, down: bool, mut passed: Duration) -> u32 {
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
    mut buttons: Query<(&Press, &Hovered, &mut Held)>,
    mut garage: ResMut<Garage>,
    mut choice: Query<&mut ShellChoice>,
) {
    let (struck, down) = (
        mouse.just_pressed(MouseButton::Left),
        mouse.pressed(MouseButton::Left),
    );
    for (press, hovered, mut held) in &mut buttons {
        let on = hovered.get();
        let counts = held.counts(struck && on, down && on, time.delta());
        if counts == 0 {
            continue;
        }
        let refused = match press {
            Press::Shell(of, step) => (0..counts)
                .try_for_each(|_| garage.change_shells(*of, *step))
                .err(),
            Press::Usual => {
                garage.usual_shells();
                None
            }
        };
        choice.single_mut().expect(ONE_CHOICE).refused = refused;
    }
}

/// The wheel over a kind: one shell for each line.
fn turned(
    scroll: On<PointerScroll>,
    lines: Res<MouseScrollPixelsPerLine>,
    mut cells: Query<&mut Cell>,
    mut garage: ResMut<Garage>,
    mut choice: Query<&mut ShellChoice>,
) {
    let Ok(mut cell) = cells.get_mut(scroll.entity) else {
        return; // Another node on the way up from what lies under the pointer.
    };
    cell.1 += match scroll.unit {
        MouseScrollUnit::Line => scroll.y,
        MouseScrollUnit::Pixel => scroll.y / *lines,
    };
    let whole = cell.1.trunc();
    cell.1 -= whole;
    let step = if whole > 0.0 {
        ShellStep::More
    } else {
        ShellStep::Fewer
    };
    if whole != 0.0 {
        let refused = (0..whole.abs() as u32).try_for_each(|_| garage.change_shells(cell.0, step));
        choice.single_mut().expect(ONE_CHOICE).refused = refused.err();
    }
}

fn remark(refused: Option<LoadFault>, shells: u32, places: u32) -> String {
    match refused {
        Some(LoadFault::TooMany { most, .. }) => format!("No more than {most} of these fit"),
        Some(LoadFault::Full { .. }) => "Full: take one out first".into(),
        Some(LoadFault::OtherKinds) => {
            unreachable!("a press changes the count of a kind the tank has")
        }
        None => match places - shells {
            0 => String::new(),
            1 => "1 place empty".into(),
            empty => format!("{empty} places empty"),
        },
    }
}

fn show(
    garage: Res<Garage>,
    choice: Query<&ShellChoice>,
    mut texts: Query<(&Says, &mut Text, &mut TextColor)>,
    mut pictures: Query<(&Picture, &mut ImageNode)>,
    mut buttons: Query<(&Press, &Hovered, &mut BackgroundColor, &mut Visibility)>,
) {
    let look = &look::get().lobby;
    let (load, sheet) = (garage.shells(), garage.tank().sheet());
    let load_of = |kind: usize| load.counts()[kind];
    let shells: u32 = load.counts().iter().map(|&count| u32::from(count)).sum();
    let places = sheet.main_gun().shell_places();
    let refused = choice.single().expect(ONE_CHOICE).refused;
    for (says, mut text, mut color) in &mut texts {
        let (said, ink) = match *says {
            Says::Count(of) => match load_of(of) {
                0 => ("0".into(), TEXT_DIM),
                count => (count.to_string(), TEXT),
            },
            Says::Total => (format!("{shells} of {places} shells"), TEXT),
            Says::Remark => {
                let ink = refused.map_or(TEXT_DIM, |_| look::color(look.warn_srgba));
                (remark(refused, shells, places), ink)
            }
        };
        text.set_if_neq(Text::new(said));
        color.set_if_neq(TextColor(ink));
    }
    for (picture, mut image) in &mut pictures {
        let tone = if load_of(picture.0) == 0 {
            look.shells_none.0
        } else {
            1.0
        };
        if image.color.alpha() != tone {
            image.color.set_alpha(tone);
        }
    }
    let usual = *load == ShellLoad::usual(sheet);
    for (press, hovered, mut background, mut visibility) in &mut buttons {
        let idle = matches!(press, Press::Shell(of, ShellStep::Fewer) if load_of(*of) == 0);
        let fill = match (idle, hovered.get()) {
            (true, _) => look.button_disabled_srgba,
            (false, true) => look.button_hover_srgba,
            (false, false) => look.button_srgba,
        };
        background.set_if_neq(BackgroundColor(look::color(fill)));
        visibility.set_if_neq(if usual && *press == Press::Usual {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
}

/// Resolution: how long the choice rests before its file is written, once for a held button or a turn
/// of the wheel. A write waits for the disk and holds the frame up.
const REST: Duration = Duration::from_millis(500);

fn keep(time: Res<Time<Real>>, mut rested: Local<Duration>, mut garage: ResMut<Garage>) {
    *rested = if garage.is_changed() {
        Duration::ZERO
    } else {
        *rested + time.delta()
    };
    if *rested >= REST {
        garage.bypass_change_detection().keep_shells();
    }
}

fn leave(mut garage: ResMut<Garage>) {
    garage.keep_shells();
}

#[cfg(test)]
mod tests;
