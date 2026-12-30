//! The armour view: what a round meets on the outside of the tank on view, in bare steel, and at the mouse
//! what a piece of it is and how thick ([`label`], [`cut`]).
//!
//! A piece is a volume of the sheet as the tank's own model draws it, whose triangles the game's damage model
//! reads: the view claims no protection that is not there. It hangs beside that drawing, so it moves with it.

use std::collections::HashMap;

use bevy::gltf::GltfMaterialName;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use super::damage::faceted;
use super::landing::Landing;
use super::pointing::point;
use super::{Drawn, Thing, Viewed, When};
use crate::battle_mode::Lineup;
use crate::kind::words::Layer;
use crate::kind::{Kind, KindId};
use crate::render_policy::VisualScope;
use crate::spec::VolumeSpec;
use crate::warm_up;

mod canvas;
mod cut;
mod label;
mod look;
mod plates;

#[cfg(test)]
pub(crate) use label::Says;
pub(super) use label::label;
use plates::Plates;

/// What a piece is to the player, who can take each away by itself.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Class {
    Main,
    /// Covers and guards on the main armour or before it.
    External,
    Gear,
    /// What stands outside of the guns and launchers.
    Gun,
}

impl Class {
    pub(super) const ALL: [(Self, &str); 4] = [
        (Self::Main, "Main armour"),
        (Self::External, "External armour"),
        (Self::Gear, "Running gear"),
        (Self::Gun, "Armament"),
    ];

    /// Of the volume `node` of `kind`'s sheet; `None` for what no one sees from outside, which has no words:
    /// the crew and the machinery.
    pub(super) fn of(kind: &Kind, node: &str) -> Option<Self> {
        let words = kind.words();
        let (spot, _) = words.piece(kind.id().year, node)?;
        let is_in = |layer| words.part(&spot.part).is_in(&[layer]);
        Some(match kind.sheet().volumes[node] {
            VolumeSpec::MainArmour => Self::Main,
            _ if is_in(Layer::Gear) => Self::Gear,
            _ if is_in(Layer::Gun) => Self::Gun,
            _ => Self::External,
        })
    }
}

/// What each tank of the lineup has outside, by [`Kind::id`], and what that is drawn in.
#[derive(Resource)]
pub(super) struct Armour {
    of: HashMap<KindId, Plates>,
    steel: Handle<StandardMaterial>,
    /// Of what is no steel, by its row in `materials.ron`.
    others: HashMap<&'static str, Handle<StandardMaterial>>,
}

impl Armour {
    fn of(&self, kind: &Kind) -> &Plates {
        (self.of.get(kind.id())).expect("a tank of the lineup is on view")
    }

    /// Whether `kind` has anything of `class`.
    pub(super) fn has(&self, kind: &Kind, class: Class) -> bool {
        (self.of(kind).steel.iter()).any(|plate| plate.class == class)
    }
}

/// On the root of the tank on view: the nodes that carry each of [`Plates::steel`] and [`Plates::air`].
#[derive(Component)]
struct Carriers {
    steel: Vec<Entity>,
    air: Vec<Entity>,
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<label::Read>()
        .add_observer(show_specimens)
        .add_observer(lay_bare)
        .add_systems(Startup, forge)
        .add_systems(
            Update,
            (
                label::read,
                label::tell.run_if(resource_changed::<label::Read>),
                (label::follow, label::draw),
            )
                .chain()
                .after(point),
        );
}

fn forge(
    lineup: Res<Lineup>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let look = look::get();
    let plates = |kind: &Kind| (kind.id().clone(), Plates::of(kind));
    let others = look.others.iter();
    commands.insert_resource(Armour {
        of: lineup.kinds().map(plates).collect(),
        steel: materials.add(look.steel.material()),
        others: (others.map(|(name, look)| (&**name, materials.add(look.material())))).collect(),
    });
}

/// The pieces' specimens for the warm-up.
fn show_specimens(
    add: On<Add<warm_up::Rig>>,
    glbs: warm_up::Glbs,
    mut meshes: ResMut<Assets<Mesh>>,
    armour: Res<Armour>,
    mut commands: Commands,
) {
    let group = warm_up::group(&mut commands, add.entity, VisualScope::WORLD_SOLID);
    let belt = meshes.add(super::inside::layout()); // As `faceted` lays a mesh out.
    for mesh in glbs.tank_layouts(&meshes).into_iter().chain([belt]) {
        warm_up::show(&mut commands, group, &mesh, &armour.steel);
    }
}

/// Lay each piece of a tank that lands beside its drawing, and its tracks on its root, out of sight until
/// [`super::show`] comes to it.
fn lay_bare(
    ready: On<WorldInstanceReady>,
    landing: Landing,
    tanks: Query<&Kind, With<Viewed>>,
    armour: Res<Armour>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    let Ok(kind) = tanks.get(ready.entity) else {
        return; // A scene that stands elsewhere.
    };
    let plates = armour.of(kind);
    let mut laid = 0;
    let mut lay = |plate: &plates::Plate, mesh: Mesh3d, place: Transform, on: Entity| {
        laid += 1;
        let steel = armour.others.get(&*plate.substance);
        commands.spawn((
            Name::new("Bare plate"),
            Drawn {
                of: Some(Thing::from(plate.spot.clone())),
                when: When::Bare(plate.class),
            },
            mesh,
            MeshMaterial3d(steel.unwrap_or(&armour.steel).clone()),
            GltfMaterialName(plate.substance.clone()),
            place,
            Visibility::Hidden,
            ChildOf(on),
        ));
    };
    for volume in landing.volumes(ready.instance_id, kind) {
        let is_it =
            |plate: &&plates::Plate| plate.node == volume.node && plate.substance == volume.matter;
        let Some(plate) = plates.steel.iter().find(is_it) else {
            continue; // What no one sees from outside.
        };
        lay(plate, volume.mesh, volume.place, volume.on);
    }
    let belts = kind.body().belts();
    for strip in belts.strips() {
        let plate = (plates.steel.iter().find(|plate| plate.node == strip.name))
            .expect("each track is a plate");
        let mesh = meshes.add(faceted(&strip.mesh.positions, &strip.mesh.indices));
        lay(plate, Mesh3d(mesh), Transform::IDENTITY, ready.entity);
    }
    let file = kind.file();
    assert_eq!(laid, plates.steel.len(), "{file}: each plate is drawn once");
    let nodes = landing.nodes(ready.instance_id);
    let carrier = |node: &str| {
        if belts.strips().any(|strip| strip.name == node) {
            return ready.entity;
        }
        *(nodes.get(node)).expect("a volume is a node of the tank's own model")
    };
    let steel = plates.steel.iter().map(|plate| carrier(&plate.node));
    let air = plates.air.iter().map(|air| carrier(&air.node));
    commands.entity(ready.entity).insert(Carriers {
        steel: steel.collect(),
        air: air.collect(),
    });
}
