//! The volumes of a tank as it lands: what a round meets of it, as its own model draws it.

use std::collections::HashMap;

use bevy::ecs::system::SystemParam;
use bevy::gltf::GltfMaterialName;
use bevy::prelude::*;
use bevy::world_serialization::{InstanceId, WorldInstanceSpawner};

use crate::kind::Kind;
use crate::substances::SubstanceRegistry;

#[derive(SystemParam)]
pub(super) struct Landing<'w, 's> {
    scenes: Res<'w, WorldInstanceSpawner>,
    names: Query<'w, 's, &'static Name>,
    drawn: Query<
        'w,
        's,
        (
            &'static ChildOf,
            &'static Mesh3d,
            &'static Transform,
            Option<&'static GltfMaterialName>,
        ),
    >,
}

/// A mesh that draws a volume, or one substance of it.
pub(super) struct VolumeMesh {
    /// The node it is on, and that node's name.
    pub(super) on: Entity,
    pub(super) carrier: String,
    /// The volume's name, the component's for a mesh that is more of one.
    pub(super) node: String,
    /// Its substance, by its row in `materials.ron`.
    pub(super) matter: String,
    pub(super) mesh: Mesh3d,
    pub(super) place: Transform,
}

impl Landing<'_, '_> {
    pub(super) fn has(&self, model: InstanceId) -> bool {
        self.scenes.instance_is_ready(model)
    }

    /// The nodes of `model`, which has landed, by name.
    pub(super) fn nodes(&self, model: InstanceId) -> HashMap<&str, Entity> {
        // A mesh may have its node's name.
        (self.scenes.iter_instance_entities(model))
            .filter(|&node| !self.drawn.contains(node))
            .filter_map(|node| Some((self.names.get(node).ok()?.as_str(), node)))
            .collect()
    }

    /// The meshes that draw the volumes of `kind`, whose `model` has landed.
    pub(super) fn volumes(&self, model: InstanceId, kind: &Kind) -> Vec<VolumeMesh> {
        let substances = SubstanceRegistry::shipped_static();
        let volumes: Vec<_> = (self.scenes.iter_instance_entities(model))
            .filter_map(|entity| {
                let (node, mesh, place, worn) = self.drawn.get(entity).ok()?;
                let carrier = self.names.get(node.parent()).ok()?.as_str();
                let (name, _) = kind.sheet().volume_on(carrier)?;
                let (matter, _) = substances.matter_of(&worn?.0)?;
                Some(VolumeMesh {
                    on: node.parent(),
                    carrier: carrier.to_owned(),
                    node: name.to_owned(),
                    matter: matter.to_owned(),
                    mesh: mesh.clone(),
                    place: *place,
                })
            })
            .collect();
        let geometry = kind.body().geometry();
        let met =
            (geometry.ballistic_volumes.iter()).map(|&at| geometry.nodes[at].primitives.len());
        assert_eq!(
            volumes.len(),
            met.sum::<usize>(),
            "{}: the model draws what a round meets",
            kind.file()
        );
        volumes
    }
}
