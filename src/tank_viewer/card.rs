//! The card of a part: what it is, its figures and where its shape is from. It stays until it is closed,
//! another part is clicked or the part is taken away.

use bevy::input::mouse::MouseScrollPixelsPerLine;
use bevy::prelude::*;

use super::look::{self, colour};
use super::{Layers, Viewed};
use crate::kind::Kind;
use crate::kind::words::{Part, Sure, filled};
use crate::ui_font::{TEXT, UiFonts, font};

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Open>().add_systems(
        Update,
        (
            close.run_if(resource_changed::<Layers>),
            write.run_if(resource_changed::<Open>.or_else(any_match_filter::<Added<Viewed>>)),
        )
            .chain(),
    );
}

/// The part whose card is open.
#[derive(Resource, Default, PartialEq)]
pub(super) struct Open(Option<Opened>);

#[derive(PartialEq)]
struct Opened {
    /// By its id in the tank's words.
    part: String,
    /// Whether its details are.
    details: bool,
}

impl Open {
    pub(super) fn at(part: String) -> Self {
        Self(Some(Opened {
            part,
            details: false,
        }))
    }

    pub(super) fn part(&self) -> Option<&String> {
        self.0.as_ref().map(|opened| &opened.part)
    }
}

#[derive(Component)]
struct Card;

/// What a click does.
#[derive(Component, Clone, Copy)]
enum Press {
    Close,
    Details,
}

/// Room for the card, away until a part is clicked.
pub(crate) fn card(beside: &mut ChildSpawnerCommands) {
    let look = &look::get().card;
    let (padding, panel) = (look.padding_px.0.0, &look::get().panel);
    beside
        .spawn((
            Card,
            Node {
                display: Display::None,
                width: Val::Px(look.width_px.0.0),
                margin: UiRect::top(Val::Px(look.under_title_px.0.0)),
                min_height: Val::ZERO,
                padding: UiRect::axes(Val::Px(padding.x), Val::Px(padding.y)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(look.gap_px.0.0),
                overflow: Overflow::scroll_y(),
                ..default()
            },
            BackgroundColor(colour(look::get().ground.0, panel.ground_share.0.0)),
        ))
        .observe(scroll);
}

/// The card goes with the last layer its part is in.
fn close(layers: Res<Layers>, tanks: Query<&Kind, With<Viewed>>, mut open: ResMut<Open>) {
    let part = open.part().zip(tanks.iter().next());
    if part.is_some_and(|(part, kind)| !layers.shows(kind.words().part(part))) {
        *open = Open::default();
    }
}

fn write(
    open: Res<Open>,
    tanks: Query<&Kind, With<Viewed>>,
    fonts: Res<UiFonts>,
    mut cards: Query<(Entity, &mut Node), With<Card>>,
    mut commands: Commands,
) {
    let opened = open.0.as_ref().zip(tanks.iter().next());
    for (card, mut node) in &mut cards {
        let mut card = commands.entity(card);
        card.despawn_children().insert(ScrollPosition::default());
        node.display = if opened.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if let Some((opened, kind)) = opened {
            let part = kind.words().part(&opened.part);
            card.with_children(|card| tell(card, &fonts, part, opened.details, kind));
        }
    }
}

/// `part`'s card, its figures as `kind` has them.
fn tell(card: &mut ChildSpawnerCommands, fonts: &UiFonts, part: &Part, details: bool, kind: &Kind) {
    let look = &look::get().card;
    let quiet = colour(look::get().quiet.0, 1.0);
    let said = |text: &str| {
        filled(text, kind.sheet()).expect("`Words::fit` refuses a figure the sheet lacks")
    };
    let text = |text: String, ink: Color| {
        (
            Text::new(text),
            font(&fonts.body, look.text_px.0.0),
            TextColor(ink),
        )
    };
    let about = part.card.as_ref();

    card.spawn(Node {
        justify_content: JustifyContent::SpaceBetween,
        flex_shrink: 0.0,
        ..default()
    })
    .with_children(|head| {
        head.spawn((
            Text::new(said(about.map_or(&part.name, |about| &about.name))),
            font(&fonts.hud, look.name_px.0.0),
            TextColor(TEXT),
        ));
        let side = Val::Px(look.close_px.0.0);
        head.spawn((
            Press::Close,
            Node {
                width: side,
                height: side,
                flex_shrink: 0.0,
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .observe(press)
        .with_child((
            Text::new("×"),
            font(&fonts.body, look.name_px.0.0),
            TextColor(quiet),
        ));
    });
    if let Some(about) = about {
        // Its maker's name heads the card, so the part's own follows here.
        let what = about.what.as_ref().map(|what| format!(". {}", said(what)));
        let named = said(&part.name) + &what.unwrap_or_default();
        card.spawn(text(named, quiet));
        for (name, says) in &about.rows {
            card.spawn((
                Node {
                    flex_shrink: 0.0,
                    border: UiRect::top(Val::Px(look.line_px.0.0)),
                    padding: UiRect::top(Val::Px(look.row_gap_px.0.0)),
                    ..default()
                },
                BorderColor::all(colour(look::get().line.0, 1.0)),
            ))
            .with_children(|row| {
                row.spawn(Node {
                    width: Val::Px(look.row_name_px.0.0),
                    flex_shrink: 0.0,
                    ..default()
                })
                .with_child(text(said(name), quiet));
                row.spawn(Node {
                    flex_grow: 1.0,
                    flex_basis: Val::ZERO,
                    ..default()
                })
                .with_child(text(said(says), TEXT));
            });
        }
    }
    if let Some(line) = &part.line {
        card.spawn(text(said(line), TEXT));
    }

    let more = about.map_or(&[][..], |about| &about.more);
    let heading = if more.is_empty() { "Source" } else { "Details" };
    let sign = if details { "–" } else { "+" };
    card.spawn((
        Press::Details,
        Node {
            flex_shrink: 0.0,
            ..default()
        },
    ))
    .observe(press)
    .with_child(text(format!("{sign} {heading}"), quiet));
    if !details {
        return;
    }
    for more in more {
        card.spawn(text(said(more), TEXT));
    }
    let sure = match part.sure {
        Sure::Drawn => "From drawings",
        Sure::Partly => "Partly reconstructed",
        Sure::Guessed => "Reconstructed",
    };
    card.spawn(text(format!("{sure}. {}", said(&part.how)), quiet));
    if let Some(about) = about.filter(|about| !about.sources.is_empty()) {
        let sources = about.sources.join(", ");
        card.spawn(text(format!("Sources: {sources}"), quiet));
    }
}

fn press(click: On<PointerClick>, presses: Query<&Press>, mut open: ResMut<Open>) {
    if click.button != PointerButton::Primary {
        return;
    }
    match presses.get(click.entity) {
        Ok(Press::Close) => *open = Open::default(),
        Ok(Press::Details) => {
            if let Some(opened) = &mut open.0 {
                opened.details = !opened.details;
            }
        }
        Err(_) => {} // Its word, whose click comes up to it next.
    }
}

/// The wheel over a card longer than its room. Bevy holds what it draws to the text, and not the place
/// kept here, which would first have to be wound back.
fn scroll(
    scroll: On<PointerScroll>,
    line: Res<MouseScrollPixelsPerLine>,
    mut cards: Query<(&ComputedNode, &mut ScrollPosition), With<Card>>,
) {
    let Ok((card, mut at)) = cards.get_mut(scroll.entity) else {
        return; // Its text, whose wheel comes up to it next.
    };
    let scale = card.inverse_scale_factor();
    let most = ((card.content_size().y - card.size().y) * scale).max(0.0);
    let by = scroll.to_lines(&line).y * look::get().card.text_px.0.0;
    at.0.y = (at.0.y - by).clamp(0.0, most);
}
