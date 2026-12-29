//! The armour view: what a round meets on the outside of the tank on view, in bare steel, and at the mouse
//! what a piece of it is and how thick ([`label`], [`cut`]).
//!
//! A piece is a volume of the sheet as the tank's own model draws it, whose triangles the game's damage model
//! reads: the view claims no protection that is not there. It hangs beside that drawing, so it moves with it.

use std::collections::HashMap;

use bevy::gltf::GltfMaterialName;
use bevy::prelude::*;
use bevy::world_serialization::{WorldInstanceReady, WorldInstanceSpawner};

use super::pointing::point;
use super::{Drawn, Thing, Viewed, When};
use crate::battle_mode::Lineup;
use crate::kind::words::Layer;
use crate::kind::{Kind, KindId};
use crate::render_policy::VisualScope;
use crate::spec::VolumeSpec;
use crate::substances::SubstanceRegistry;
use crate::tank_cut::{CutMaterial, Cuts, TankCut};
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
    fn of(kind: &Kind, node: &str) -> Option<Self> {
        let words = kind.words();
        let (spot, _) = words.piece(kind.id().year, node)?;
        Some(match kind.sheet().volumes[node] {
            VolumeSpec::MainArmour => Self::Main,
            VolumeSpec::External if words.part(&spot.part).is_in(&[Layer::Gear]) => Self::Gear,
            VolumeSpec::External => Self::External,
            VolumeSpec::Component(_) => Self::Gun,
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

/// The pieces' specimens for the warm-up, whole and cut.
fn show_specimens(
    add: On<Add<warm_up::Rig>>,
    glbs: warm_up::Glbs,
    meshes: Res<Assets<Mesh>>,
    armour: Res<Armour>,
    mut cut: ResMut<Assets<CutMaterial>>,
    mut commands: Commands,
) {
    let group = warm_up::group(&mut commands, add.entity, VisualScope::WORLD_SOLID);
    let cut = cut.add(look::get().steel.material().cut_by(TankCut::SPECIMEN));
    for mesh in glbs.tank_layouts(&meshes) {
        warm_up::show(&mut commands, group, &mesh, &armour.steel);
        warm_up::show(&mut commands, group, &mesh, &cut);
    }
}

/// Lay each piece of a tank that lands beside its drawing, out of sight until [`super::show`] comes to it.
fn lay_bare(
    ready: On<WorldInstanceReady>,
    scenes: Res<WorldInstanceSpawner>,
    tanks: Query<&Kind, With<Viewed>>,
    drawn: Query<(&ChildOf, &Mesh3d, &Transform, Option<&GltfMaterialName>)>,
    names: Query<&Name>,
    armour: Res<Armour>,
    mut commands: Commands,
) {
    let Ok(kind) = tanks.get(ready.entity) else {
        return; // A scene that stands elsewhere.
    };
    let (plates, substances) = (armour.of(kind), SubstanceRegistry::shipped_static());
    let (mut nodes, mut laid) = (HashMap::new(), 0);
    for entity in scenes.iter_instance_entities(ready.instance_id) {
        let Ok((node, mesh, place, worn)) = drawn.get(entity) else {
            if let Ok(name) = names.get(entity) {
                nodes.insert(name.as_str(), entity);
            }
            continue;
        };
        let name = names.get(node.parent()).expect("a glb's node has a name");
        let matter = worn.and_then(|worn| substances.matter_of(&worn.0));
        let is_it = |plate: &&plates::Plate| {
            plate.node == name.as_str() && matter.is_some_and(|(row, _)| row == plate.substance)
        };
        let Some(plate) = plates.steel.iter().find(is_it) else {
            continue;
        };
        laid += 1;
        let steel = armour.others.get(&*plate.substance);
        commands.spawn((
            Name::new("Bare plate"),
            Drawn {
                of: Some(Thing::from(plate.spot.clone())),
                when: When::Bare(plate.class),
            },
            mesh.clone(),
            MeshMaterial3d(steel.unwrap_or(&armour.steel).clone()),
            GltfMaterialName(plate.substance.clone()),
            *place,
            Visibility::Hidden,
            ChildOf(node.parent()),
        ));
    }
    assert_eq!(
        laid,
        plates.steel.len(),
        "{}: draws its volumes",
        kind.file()
    );
    let carrier =
        |node: &str| *(nodes.get(node)).expect("a volume is a node of the tank's own model");
    commands.entity(ready.entity).insert(Carriers {
        steel: plates
            .steel
            .iter()
            .map(|plate| carrier(&plate.node))
            .collect(),
        air: plates.air.iter().map(|air| carrier(&air.node)).collect(),
    });
}
