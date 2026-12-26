//! What the specimens take from the view glbs: the tanks' and the rounds' own meshes and materials,
//! read from the loaded files, before any view stands to take them from. The tanks are every kind
//! this client can show ([`Looks`]).

use std::collections::HashSet;
use std::hash::Hash;

use bevy::ecs::system::SystemParam;
use bevy::gltf::{Gltf, GltfMaterialName, GltfMesh};
use bevy::mesh::{MeshVertexAttributeId, PrimitiveTopology, VertexFormat};
use bevy::prelude::*;
use bevy::world_serialization::WorldAsset;

use crate::assets::PresentationLoads;
use crate::kind::{Look, Looks};
use crate::rounds::BodyModel;
use crate::track::side::Side;

/// A mesh's share of the choice of its pipeline: its topology and vertex attributes.
pub(crate) type Layout = (
    PrimitiveTopology,
    Vec<(MeshVertexAttributeId, VertexFormat)>,
);

pub(crate) fn layout(mesh: &Mesh) -> Layout {
    let attributes = mesh.attributes().map(|(a, _)| (a.id, a.format)).collect();
    (mesh.primitive_topology(), attributes)
}

/// The first of `items` of each `key`.
fn one_of_each<T, K: Eq + Hash>(
    items: impl IntoIterator<Item = T>,
    key: impl Fn(&T) -> K,
) -> Vec<T> {
    let mut seen = HashSet::new();
    let items = items.into_iter();
    items.filter(|item| seen.insert(key(item))).collect()
}

/// A mesh as a glb's scene draws it.
#[derive(Clone)]
pub(crate) struct Authored {
    pub(crate) mesh: Handle<Mesh>,
    pub(crate) material: Handle<StandardMaterial>,
    /// The material's name; a glb may leave one unnamed.
    pub(crate) name: Option<String>,
}

/// The rounds' scenes, each asked for as what draws it live asks, so both share one load. They are
/// in [`PresentationLoads`], which [`super::raise`] waits for, so what reads them ([`Glbs`]) finds
/// them whole.
#[derive(Resource)]
pub(super) struct Rounds(Vec<Handle<WorldAsset>>);

/// Load what [`Glbs`] reads.
pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<PresentationLoads>()
        .add_systems(PreStartup, request);
}

/// Ask for the [`Rounds`].
fn request(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut required: ResMut<PresentationLoads>,
) {
    let root = crate::assets::asset_root();
    let rounds = BodyModel::shipped().iter().map(|model| {
        crate::assets::require_file(&root, model.scene, "rounds::BodyModel");
        let scene = asset_server.load(GltfAssetLabel::Scene(0).from_asset(model.scene));
        (required.0).push((model.scene.to_owned(), scene.clone().untyped()));
        scene
    });
    commands.insert_resource(Rounds(rounds.collect()));
}

/// Why [`Glbs`] finds what it reads loaded.
const LOADED: &str = "no rig stands before every view glb has loaded";

/// Reads the view glbs for an observer of `Add<Rig>`.
#[derive(SystemParam)]
pub(crate) struct Glbs<'w> {
    rounds: Res<'w, Rounds>,
    looks: Res<'w, Looks>,
    gltfs: Res<'w, Assets<Gltf>>,
    gltf_meshes: Res<'w, Assets<GltfMesh>>,
    scenes: Res<'w, Assets<WorldAsset>>,
}

impl Glbs<'_> {
    /// One of the tanks' meshes of each layout, their levels of detail included.
    pub(crate) fn tank_layouts(&self, meshes: &Assets<Mesh>) -> Vec<Handle<Mesh>> {
        let tanks = (self.looks.made()).map(|(glb, _)| self.gltfs.get(glb).expect(LOADED));
        let drawn = tanks.flat_map(|tank| &tank.meshes).flat_map(|mesh| {
            let mesh = self.gltf_meshes.get(mesh);
            let mesh = mesh.expect("a loaded glb's meshes load with it");
            mesh.primitives
                .iter()
                .map(|primitive| primitive.mesh.clone())
        });
        one_of_each(drawn, |mesh| layout_of(meshes, mesh))
    }

    /// The tanks' scenes, one mesh of each layout and material.
    pub(crate) fn tank(&self, meshes: &Assets<Mesh>) -> Vec<Authored> {
        let tanks = self.looks.made();
        let drawn = tanks.flat_map(|(_, look)| self.scene(look.scene()));
        one_of_each(drawn, |authored| key(meshes, authored))
    }

    /// The tanks' scenes without their shoes, which the belts draw, at every level of detail: a
    /// level wears its source's material (`geometry_lod`). One mesh of each layout and material.
    pub(crate) fn tank_body(&self, meshes: &Assets<Mesh>) -> Vec<Authored> {
        let tanks = self.looks.made();
        let levels = tanks.flat_map(|(_, look)| self.body_levels(look));
        one_of_each(levels, |authored| key(meshes, authored))
    }

    fn body_levels(&self, look: &Look) -> Vec<Authored> {
        let mut levels = Vec::new();
        // A bare shoe and all that hangs under it is hidden as the scene lands.
        let bare = |scene: &World, mesh: Entity| {
            let above = |&node: &Entity| scene.get::<ChildOf>(node).map(ChildOf::parent);
            let mut nodes = std::iter::successors(above(&mesh), above);
            nodes.any(|node| (scene.get::<Name>(node)).is_some_and(|name| look.shoes().lists(name)))
        };
        for authored in self.drawn(look.scene(), |scene, mesh| !bare(scene, mesh)) {
            let chain = look.chains().of_mesh(authored.mesh.id());
            for rung in chain.into_iter().flat_map(|chain| chain.rungs()) {
                levels.push(Authored {
                    mesh: rung.clone(),
                    ..authored.clone()
                });
            }
            levels.push(authored);
        }
        levels
    }

    /// The rounds' scenes, one mesh of each layout and material.
    pub(crate) fn rounds(&self, meshes: &Assets<Mesh>) -> Vec<Authored> {
        let rounds = self.rounds.0.iter().flat_map(|round| self.scene(round));
        one_of_each(rounds, |authored| key(meshes, authored))
    }

    /// The tanks' track shoes, one of each layout and material among every rung's, each with the
    /// material a belt draws it in.
    pub(crate) fn shoes(&self, meshes: &Assets<Mesh>) -> Vec<(Mesh, Handle<StandardMaterial>)> {
        let shoes = (self.looks.made()).map(|(_, look)| look.shoes());
        let drawn = shoes.flat_map(|shoes| {
            let rungs = 0..shoes.rungs();
            let drawn = rungs.flat_map(move |rung| shoes.rung_meshes(rung, Side::Right));
            drawn.map(move |mesh| {
                let mesh = meshes.get(mesh);
                (
                    mesh.expect("a look holds every level of its shoes"),
                    shoes.material(),
                )
            })
        });
        let drawn = one_of_each(drawn, |(shoe, material)| (layout(shoe), material.id()));
        let own = |(shoe, material): (&Mesh, &Handle<_>)| (shoe.clone(), material.clone());
        drawn.into_iter().map(own).collect()
    }

    /// Every mesh of `scene`.
    fn scene(&self, scene: &Handle<WorldAsset>) -> Vec<Authored> {
        self.drawn(scene, |_, _| true)
    }

    /// The meshes of `scene` whose entities in it `keep` takes.
    fn drawn(
        &self,
        scene: &Handle<WorldAsset>,
        keep: impl Fn(&World, Entity) -> bool,
    ) -> Vec<Authored> {
        let world = &self.scenes.get(scene).expect(LOADED).world;
        let mut drawn = world
            .try_query::<(Entity, &Mesh3d, &MeshMaterial3d<StandardMaterial>)>()
            .expect("a view glb's scene draws meshes in its materials");
        let authored = |(entity, mesh, material): (_, &Mesh3d, &MeshMaterial3d<_>)| Authored {
            mesh: mesh.0.clone(),
            material: material.0.clone(),
            name: world
                .get::<GltfMaterialName>(entity)
                .map(|name| name.0.clone()),
        };
        (drawn.iter(world))
            .filter(|(entity, ..)| keep(world, *entity))
            .map(authored)
            .collect()
    }
}

fn layout_of(meshes: &Assets<Mesh>, mesh: &Handle<Mesh>) -> Layout {
    layout(
        meshes
            .get(mesh)
            .expect("a loaded glb's meshes load with it"),
    )
}

fn key(meshes: &Assets<Mesh>, authored: &Authored) -> (Layout, AssetId<StandardMaterial>) {
    (layout_of(meshes, &authored.mesh), authored.material.id())
}
