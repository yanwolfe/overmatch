//! The tank's armour in the Garage: its main plates alone where the tank stood ([`Shown`]), and at the
//! mouse what the plate there is and how thick ([`label`], [`cut`]).

use std::collections::HashMap;

use bevy::picking::hover::Hovered;
use bevy::prelude::*;

use super::stand::{OnStand, set_down};
use crate::battle_mode::Lineup;
use crate::flow::Flow;
use crate::kind::{Kind, KindId};
use crate::overlay::look as overlay;
use crate::render_policy::VisualScope;
use crate::ui_font::{MODAL_BG, TEXT, TEXT_DIM, UiFonts, font};
use crate::warm_up;

mod canvas;
mod cut;
mod label;
mod look;
mod plates;

#[cfg(test)]
pub(super) use label::Says;
pub(crate) use label::spawn_label;
use plates::Plates;

/// What stands in the Garage. Each visit opens on the tank.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Shown {
    #[default]
    Tank,
    Armour,
}

/// The main plates of each tank of the lineup, by [`Kind::id`], and what they are drawn with.
#[derive(Resource)]
struct Armour {
    of: HashMap<KindId, Bare>,
    steel: Handle<StandardMaterial>,
    /// The plate at the mouse.
    pointed: Handle<StandardMaterial>,
}

struct Bare {
    plates: Plates,
    /// Of each plate, in their order.
    meshes: Vec<Handle<Mesh>>,
}

/// A plate as it stands there, by its place in [`Plates`].
#[derive(Component)]
pub(super) struct Piece(usize);

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Shown>()
        .init_resource::<label::Pointed>()
        .add_observer(show_specimens)
        .add_systems(Startup, forge)
        .add_systems(OnEnter(Flow::Lobby), open)
        .add_systems(
            Update,
            (
                back,
                strip.after(set_down),
                label::read,
                (label::light, label::tell).run_if(resource_changed::<label::Pointed>),
                (label::follow, label::draw, refresh_switch),
            )
                .chain()
                .run_if(in_state(Flow::Lobby)),
        );
}

fn forge(
    lineup: Res<Lineup>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let look = look::get();
    let bare = |kind: &Kind| {
        let plates = Plates::of(kind);
        let meshes = (plates.0.iter())
            .map(|plate| meshes.add(plate.mesh()))
            .collect();
        (kind.id().clone(), Bare { plates, meshes })
    };
    commands.insert_resource(Armour {
        of: lineup.kinds().map(bare).collect(),
        steel: materials.add(look.steel.material()),
        pointed: materials.add(look.pointed.material()),
    });
}

impl Armour {
    fn of(&self, kind: &Kind) -> &Bare {
        (self.of.get(kind.id())).expect("a garage holds a tank of the lineup")
    }
}

/// The plates' specimen for the warm-up, which draws in the player's view: its pipelines are the Garage's
/// (`camera::window_view`), and one plate's are every plate's.
fn show_specimens(add: On<Add<warm_up::Rig>>, armour: Res<Armour>, mut commands: Commands) {
    let group = warm_up::group(&mut commands, add.entity, VisualScope::WORLD_SOLID);
    if let Some(plate) = armour.of.values().flat_map(|bare| &bare.meshes).next() {
        warm_up::show(&mut commands, group, plate, &armour.steel);
    }
}

fn open(mut shown: ResMut<Shown>) {
    *shown = Shown::Tank;
}

/// Esc leaves the armour. The start screen has no menu for it to open.
fn back(keys: Res<ButtonInput<KeyCode>>, mut shown: ResMut<Shown>) {
    if keys.just_pressed(KeyCode::Escape) {
        shown.set_if_neq(Shown::Tank);
    }
}

/// Stand the tank's plates in its place, or the tank in theirs. The tank stays, hidden, and its plates
/// hang from it: they stand where it does, and go with it when another is picked.
fn strip(
    shown: Res<Shown>,
    armour: Res<Armour>,
    mut tanks: Query<(Entity, &Kind, &mut Visibility), With<OnStand>>,
    pieces: Query<Entity, With<Piece>>,
    mut commands: Commands,
) {
    let wanted = match *shown {
        Shown::Tank => Visibility::Inherited,
        Shown::Armour => Visibility::Hidden,
    };
    for (tank, kind, mut visibility) in &mut tanks {
        if !visibility.set_if_neq(wanted) {
            continue;
        }
        match *shown {
            Shown::Tank => {
                for piece in &pieces {
                    commands.entity(piece).despawn();
                }
            }
            Shown::Armour => {
                for (nth, plate) in armour.of(kind).meshes.iter().enumerate() {
                    commands.spawn((
                        Name::new("Garage plate"),
                        Piece(nth),
                        Mesh3d(plate.clone()),
                        MeshMaterial3d(armour.steel.clone()),
                        // Its tank is hidden.
                        Visibility::Visible,
                        ChildOf(tank),
                    ));
                }
            }
        }
    }
}

/// The switch between the tank and its armour.
#[derive(Component)]
struct Switch;

/// A side of it: a click there shows this.
#[derive(Component, Clone, Copy)]
struct Side(Shown);

pub(crate) fn spawn_switch(screen: &mut ChildSpawnerCommands, fonts: &UiFonts) {
    let (look, button) = (&look::get().switch, &overlay::get().action_button);
    let padding = look.side_padding_px.0.0;
    let round = BorderRadius::all(Val::Px(button.radius_px.0));
    screen
        .spawn((
            Switch,
            Node {
                align_self: AlignSelf::Center,
                margin: UiRect::bottom(Val::Px(look.above_strip_px.0.0)),
                padding: UiRect::all(Val::Px(look.padding_px.0.0)),
                border_radius: round,
                ..default()
            },
            BackgroundColor(MODAL_BG),
        ))
        .with_children(|switch| {
            for (shows, label) in [(Shown::Tank, "TANK"), (Shown::Armour, "ARMOUR")] {
                switch
                    .spawn((
                        Side(shows),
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
}

fn press(click: On<PointerClick>, sides: Query<&Side>, mut shown: ResMut<Shown>) {
    if click.button == PointerButton::Primary
        && let Ok(side) = sides.get(click.entity)
    {
        shown.set_if_neq(side.0);
    }
}

fn refresh_switch(
    shown: Res<Shown>,
    mut sides: Query<(&Side, &Hovered, &Children, &mut BackgroundColor)>,
    mut words: Query<&mut TextColor>,
) {
    let on = overlay::color(overlay::get().lobby.button_srgba);
    for (side, hovered, children, mut ground) in &mut sides {
        let (fill, ink) = match (side.0 == *shown, hovered.get()) {
            (true, _) => (on, TEXT),
            (false, true) => (Color::NONE, TEXT),
            (false, false) => (Color::NONE, TEXT_DIM),
        };
        ground.set_if_neq(BackgroundColor(fill));
        for &word in children {
            let mut word = words.get_mut(word).expect("a side holds its word alone");
            word.set_if_neq(TextColor(ink));
        }
    }
}
