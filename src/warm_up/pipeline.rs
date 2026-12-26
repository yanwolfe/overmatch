//! What chooses a mesh's pipeline, for the tests that hold what is drawn against the specimens.

use std::any::type_name;
use std::hash::{DefaultHasher, Hash, Hasher};

use bevy::pbr::Lightmap;
use bevy::prelude::*;

use super::glbs::{Layout, layout};

/// What chooses a mesh's pipeline, its camera's view key apart.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Pipeline {
    layout: Layout,
    /// The material's type.
    pub(crate) material: &'static str,
    blend: String,
    key: u64,
    /// Lit by a [`Lightmap`], and whether through its bicubic filter.
    lightmap: Option<bool>,
}

impl Pipeline {
    /// `mesh`'s, if it wears an `M`.
    pub(crate) fn of<M: Material>(world: &World, mesh: Entity) -> Option<Self>
    where
        M::Data: Hash,
    {
        let worn = world.get::<MeshMaterial3d<M>>(mesh)?;
        let material = world.resource::<Assets<M>>().get(&worn.0);
        let material = material.expect("a drawn mesh's material");
        let mut key = DefaultHasher::new();
        material.bind_group_data().hash(&mut key);
        let drawn = world.get::<Mesh3d>(mesh).expect("a drawn mesh");
        let drawn = world.resource::<Assets<Mesh>>().get(&drawn.0);
        Some(Self {
            layout: layout(drawn.expect("a drawn mesh's asset")),
            material: type_name::<M>(),
            blend: format!("{:?}", material.alpha_mode()),
            key: key.finish(),
            lightmap: (world.get::<Lightmap>(mesh)).map(|lightmap| lightmap.bicubic_sampling),
        })
    }
}
