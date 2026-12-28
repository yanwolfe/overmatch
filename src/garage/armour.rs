//! The tank's armour in the Garage: its main plates alone where the tank stood ([`Shown`]), and at the
//! mouse what the plate there is and how thick ([`label`], [`cut`]).

use std::collections::HashMap;

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::world_serialization::{WorldInstanceReady, WorldInstanceSpawner};

use super::stand::{OnStand, set_down};
use crate::battle_mode::Lineup;
use crate::flow::Flow;
use crate::kind::{Kind, KindId};
use crate::overlay::look as overlay;
use crate::render_policy::VisualScope;
use crate::spec::VolumeSpec;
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

impl Shown {
    /// Of the plates, which hang in a tank that is hidden while they show.
    fn plates(self) -> Visibility {
        match self {
            Self::Tank => Visibility::Hidden,
            Self::Armour => Visibility::Visible,
        }
    }
}

/// The main plates of each tank of the lineup, by [`Kind::id`], and what they are drawn with.
#[derive(Resource)]
struct Armour {
    of: HashMap<KindId, Plates>,
    steel: Handle<StandardMaterial>,
    /// The plate at the mouse.
    pointed: Handle<StandardMaterial>,
}

/// A main plate as the tank's own file draws it, in bare steel, by its node there.
#[derive(Component)]
pub(super) struct Piece(String);

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Shown>()
        .init_resource::<label::Pointed>()
        .add_observer(show_specimens)
        .add_observer(lay_bare)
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
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let look = look::get();
    let plates = |kind: &Kind| (kind.id().clone(), Plates::of(kind));
    commands.insert_resource(Armour {
        of: lineup.kinds().map(plates).collect(),
        steel: materials.add(look.steel.material()),
        pointed: materials.add(look.pointed.material()),
    });
}

impl Armour {
    fn of(&self, kind: &Kind) -> &Plates {
        (self.of.get(kind.id())).expect("a garage holds a tank of the lineup")
    }
}

/// The plates' specimens for the warm-up, which draws in the player's view: its pipelines are the Garage's
/// (`camera::window_view`).
fn show_specimens(
    add: On<Add<warm_up::Rig>>,
    glbs: warm_up::Glbs,
    meshes: Res<Assets<Mesh>>,
    armour: Res<Armour>,
    mut commands: Commands,
) {
    let group = warm_up::group(&mut commands, add.entity, VisualScope::WORLD_SOLID);
    for mesh in glbs.tank_layouts(&meshes) {
        warm_up::show(&mut commands, group, &mesh, &armour.steel);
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

/// Each main plate of a tank that lands on the stand once more, in bare steel, where its own drawing hangs.
fn lay_bare(
    ready: On<WorldInstanceReady>,
    scenes: Res<WorldInstanceSpawner>,
    tanks: Query<&Kind, With<OnStand>>,
    drawn: Query<(&ChildOf, &Mesh3d, &Transform)>,
    names: Query<&Name>,
    (shown, armour): (Res<Shown>, Res<Armour>),
    mut commands: Commands,
) {
    let Ok(kind) = tanks.get(ready.entity) else {
        return; // A scene that stands elsewhere.
    };
    let volumes = &kind.sheet().volumes;
    let mut laid = 0;
    for entity in scenes.iter_instance_entities(ready.instance_id) {
        let Ok((node, mesh, place)) = drawn.get(entity) else {
            continue; // A node.
        };
        let name = names.get(node.parent()).expect("a glb's node has a name");
        if !matches!(volumes.get(name.as_str()), Some(VolumeSpec::MainArmour)) {
            continue;
        }
        laid += 1;
        commands.spawn((
            Name::new("Garage plate"),
            Piece(name.to_string()),
            mesh.clone(),
            MeshMaterial3d(armour.steel.clone()),
            *place,
            shown.plates(),
            ChildOf(node.parent()),
        ));
    }
    let plates = armour.of(kind).0.len();
    assert_eq!(laid, plates, "{}: draws its main plates", kind.file());
}

/// Show the tank or its plates. Both stand there, one of them hidden.
fn strip(
    shown: Res<Shown>,
    mut tanks: Query<&mut Visibility, (With<OnStand>, Without<Piece>)>,
    mut pieces: Query<&mut Visibility, With<Piece>>,
) {
    for mut tank in &mut tanks {
        tank.set_if_neq(match *shown {
            Shown::Tank => Visibility::Inherited,
            Shown::Armour => Visibility::Hidden,
        });
    }
    for mut piece in &mut pieces {
        piece.set_if_neq(shown.plates());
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
