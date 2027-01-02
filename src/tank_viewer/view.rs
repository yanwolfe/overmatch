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
    app.init_resource::<View>()
        .add_systems(Update, (switch, light).chain());
}

/// A group of [`tab`]s.
pub(crate) fn pill<'a>(row: &'a mut ChildSpawnerCommands) -> EntityCommands<'a> {
    row.spawn((
        Node {
            padding: UiRect::all(Val::Px(look::get().views.padding_px.0.0)),
            border_radius: BorderRadius::all(Val::Px(overlay::get().action_button.radius_px.0)),
            ..default()
        },
        BackgroundColor(MODAL_BG),
    ))
}

/// A button of a [`pill`]; what a click does is its spawner's.
#[derive(Component, Default, PartialEq)]
#[require(Hovered)]
pub(crate) struct Tab {
    /// What it stands for is how things are now.
    pub(crate) on: bool,
}

pub(crate) fn tab<'a>(
    pill: &'a mut ChildSpawnerCommands,
    fonts: &UiFonts,
    label: &str,
) -> EntityCommands<'a> {
    let button = &overlay::get().action_button;
    let padding = look::get().views.side_padding_px.0.0;
    let mut tab = pill.spawn((
        Tab::default(),
        Node {
            padding: UiRect::axes(Val::Px(padding.x), Val::Px(padding.y)),
            border_radius: BorderRadius::all(Val::Px(button.radius_px.0)),
            ..default()
        },
        BackgroundColor(Color::NONE),
    ));
    tab.with_child((
        Text::new(label),
        font(&fonts.hud, button.label_px.0),
        TextColor(TEXT_DIM),
    ));
    tab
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
    let look = &look::get().views;
    let group = |row: &mut ChildSpawnerCommands, presses: &[(Press, &str)]| {
        pill(row).with_children(|pill| {
            for &(does, label) in presses {
                tab(pill, fonts, label).insert(does).observe(press);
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
            group(
                row,
                &View::ALL.map(|(view, name)| (Press::Show(view), name)),
            );
            group(row, &[(Press::Reset, "RESET VIEW")]);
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

fn switch(view: Res<View>, mut tabs: Query<(&Press, &mut Tab)>) {
    for (press, mut tab) in &mut tabs {
        let on = matches!(press, Press::Show(what) if what == &*view);
        tab.set_if_neq(Tab { on });
    }
}

fn light(
    mut tabs: Query<(&Tab, &Hovered, &Children, &mut BackgroundColor)>,
    mut words: Query<&mut TextColor>,
) {
    let on = overlay::color(overlay::get().lobby.button_srgba);
    for (tab, hovered, children, mut ground) in &mut tabs {
        let (fill, ink) = match (tab.on, hovered.get()) {
            (true, _) => (on, TEXT),
            (false, true) => (Color::NONE, TEXT),
            (false, false) => (Color::NONE, TEXT_DIM),
        };
        ground.set_if_neq(BackgroundColor(fill));
        for &word in children {
            let mut word = words.get_mut(word).expect("a tab holds its word alone");
            word.set_if_neq(TextColor(ink));
        }
    }
}
