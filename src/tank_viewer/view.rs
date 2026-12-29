//! The ways to look at a tank, and the buttons that switch between them.

use bevy::picking::hover::Hovered;
use bevy::prelude::*;

use super::look;
use crate::overlay::look as overlay;
use crate::ui_font::{MODAL_BG, TEXT, TEXT_DIM, UiFonts, font};

/// How the tank on view is looked at. Its layers, the section and what moves work in each.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum View {
    /// As it is drawn, and what lies inside it.
    #[default]
    Tank,
    /// What a round meets on its outside ([`super::armour`]).
    Armour,
    /// All that a round meets in it ([`super::damage`]).
    Damage,
}

impl View {
    const ALL: [(Self, &str); 3] = [
        (Self::Tank, "TANK"),
        (Self::Armour, "ARMOUR"),
        (Self::Damage, "DAMAGE MODEL"),
    ];
}

/// The player wants the eye where it began. Whoever shows the tank moves it.
#[derive(Event)]
pub(crate) struct ResetView;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<View>().add_systems(Update, refresh);
}

/// The row of buttons.
#[derive(Component)]
pub(super) struct Switch;

/// What a click there does.
#[derive(Component, Clone, Copy)]
enum Press {
    Show(View),
    Reset,
}

/// The buttons, in the middle of a screen that is a column.
pub(crate) fn views(screen: &mut ChildSpawnerCommands, fonts: &UiFonts) {
    let (look, button) = (&look::get().views, &overlay::get().action_button);
    let padding = look.side_padding_px.0.0;
    let round = BorderRadius::all(Val::Px(button.radius_px.0));
    let pill = |row: &mut ChildSpawnerCommands, presses: &[(Press, &str)]| {
        row.spawn((
            Node {
                padding: UiRect::all(Val::Px(look.padding_px.0.0)),
                border_radius: round,
                ..default()
            },
            BackgroundColor(MODAL_BG),
        ))
        .with_children(|pill| {
            for &(does, label) in presses {
                pill.spawn((
                    does,
                    Hovered::default(),
                    Node {
                        padding: UiRect::axes(Val::Px(padding.x), Val::Px(padding.y)),
                        border_radius: round,
                        ..default()
                    },
                    BackgroundColor(Color::NONE),
                ))
                .observe(press)
                .with_child((
                    Text::new(label),
                    font(&fonts.hud, button.label_px.0),
                    TextColor(TEXT_DIM),
                ));
            }
        });
    };
    screen
        .spawn((
            Switch,
            Pickable::IGNORE,
            Node {
                align_self: AlignSelf::Center,
                margin: UiRect::bottom(Val::Px(look.under_px.0.0)),
                column_gap: Val::Px(look.gap_px.0.0),
                ..default()
            },
        ))
        .with_children(|row| {
            pill(
                row,
                &View::ALL.map(|(view, name)| (Press::Show(view), name)),
            );
            pill(row, &[(Press::Reset, "RESET VIEW")]);
        });
}

fn press(
    click: On<PointerClick>,
    presses: Query<&Press>,
    mut view: ResMut<View>,
    mut commands: Commands,
) {
    if click.button != PointerButton::Primary {
        return;
    }
    match *(presses.get(click.entity)).expect("each button is observed by itself") {
        Press::Show(what) => {
            view.set_if_neq(what);
        }
        Press::Reset => commands.trigger(ResetView),
    }
}

fn refresh(
    view: Res<View>,
    mut presses: Query<(&Press, &Hovered, &Children, &mut BackgroundColor)>,
    mut words: Query<&mut TextColor>,
) {
    let on = overlay::color(overlay::get().lobby.button_srgba);
    for (press, hovered, children, mut ground) in &mut presses {
        let is_on = matches!(press, Press::Show(what) if what == &*view);
        let (fill, ink) = match (is_on, hovered.get()) {
            (true, _) => (on, TEXT),
            (false, true) => (Color::NONE, TEXT),
            (false, false) => (Color::NONE, TEXT_DIM),
        };
        ground.set_if_neq(BackgroundColor(fill));
        for &word in children {
            let mut word = words.get_mut(word).expect("a button holds its word alone");
            word.set_if_neq(TextColor(ink));
        }
    }
}
