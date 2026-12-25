//! What the specimens take from the view glbs: the tank's and the rounds' own meshes and materials,
//! read from the loaded files, before any view stands to take them from. One tank's file is read
//! because the game opens one ([`crate::tank::TANK_GLB_PATH`]): what a second one alone draws with
//! would be built in play.

use std::collections::HashSet;
use std::hash::Hash;

use bevy::ecs::system::SystemParam;
use bevy::gltf::{Gltf, GltfMaterialName, GltfMesh, GltfNode, GltfPrimitive};
use bevy::mesh::{MeshVertexAttributeId, PrimitiveTopology, VertexFormat};
use bevy::prelude::*;
use bevy::world_serialization::WorldAsset;

use crate::assets::PresentationLoads;
use crate::geometry_lod::{ChainRef, GeometryLodChains};
use crate::rounds::BodyModel;
use crate::track::link_view;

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

/// The view glbs, each asked for as what draws it live asks (the tank's file, a round's scene), so
/// both share one load (`tank::view::ViewGlb`). Every one of them is in [`PresentationLoads`],
/// which [`super::raise`] waits for, so what reads them ([`Glbs`]) finds them whole.
#[derive(Resource)]
pub(super) struct Handles {
    tank: Handle<Gltf>,
    rounds: Vec<Handle<WorldAsset>>,
}

/// Load what [`Glbs`] reads.
pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<PresentationLoads>()
        .add_systems(PreStartup, request);
}

/// Ask for the [`Handles`].
fn request(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut required: ResMut<PresentationLoads>,
) {
    let root = crate::assets::asset_root();
    let mut require = |path: &str, load: UntypedHandle| required.0.push((path.to_owned(), load));
    let tank: Handle<Gltf> = asset_server.load(crate::tank::TANK_GLB_PATH);
    require(crate::tank::TANK_GLB_PATH, tank.clone().untyped());
    let rounds = BodyModel::shipped().iter().map(|model| {
        crate::assets::require_file(&root, model.scene, "rounds::BodyModel");
        let scene = asset_server.load(GltfAssetLabel::Scene(0).from_asset(model.scene));
        require(model.scene, scene.clone().untyped());
        scene
    });
    let rounds = rounds.collect();
    commands.insert_resource(Handles { tank, rounds });
}

/// Reads the view glbs for an observer of `Add<Rig>`.
#[derive(SystemParam)]
pub(crate) struct Glbs<'w> {
    handles: Res<'w, Handles>,
    gltfs: Res<'w, Assets<Gltf>>,
    nodes: Res<'w, Assets<GltfNode>>,
    gltf_meshes: Res<'w, Assets<GltfMesh>>,
    scenes: Res<'w, Assets<WorldAsset>>,
    chains: Res<'w, GeometryLodChains>,
}

impl Glbs<'_> {
    /// One of the tank's meshes of each layout, its levels of detail included.
    pub(crate) fn tank_layouts(&self, meshes: &Assets<Mesh>) -> Vec<Handle<Mesh>> {
        let tank = self.tank_glb();
        let drawn = tank.meshes.iter().flat_map(|mesh| {
            let mesh = self.gltf_meshes.get(mesh);
            let mesh = mesh.expect("a loaded glb's meshes load with it");
            mesh.primitives
                .iter()
                .map(|primitive| primitive.mesh.clone())
        });
        one_of_each(drawn, |mesh| layout_of(meshes, mesh))
    }

    /// The tank's scene, one mesh of each layout and material.
    pub(crate) fn tank(&self, meshes: &Assets<Mesh>) -> Vec<Authored> {
        one_of_each(self.tank_scene(), |authored| key(meshes, authored))
    }

    /// The tank's scene without its shoe, which the belt draws, at every level of detail: a level
    /// wears its source's material (`geometry_lod`). One mesh of each layout and material.
    pub(crate) fn tank_body(&self, meshes: &Assets<Mesh>) -> Vec<Authored> {
        let shoe = &self.shoe().mesh;
        let tank = self.tank_scene();
        let body = tank.into_iter().filter(|authored| authored.mesh != *shoe);
        let levels = body.flat_map(|authored| {
            let chain = self.chains.of_mesh(authored.mesh.id());
            let rungs = chain.map_or(&[][..], ChainRef::rungs);
            let mut levels = vec![authored.clone()];
            levels.extend(rungs.iter().map(|rung| Authored {
                mesh: rung.clone(),
                ..authored.clone()
            }));
            levels
        });
        one_of_each(levels, |authored| key(meshes, authored))
    }

    /// The rounds' scenes, one mesh of each layout and material.
    pub(crate) fn rounds(&self, meshes: &Assets<Mesh>) -> Vec<Authored> {
        let rounds = self.handles.rounds.iter();
        let rounds = rounds.flat_map(|round| self.scene(round));
        one_of_each(rounds, |authored| key(meshes, authored))
    }

    /// The tank's track shoe, one level of detail of each layout, and the material a belt draws it
    /// in.
    pub(crate) fn shoes(&self, meshes: &Assets<Mesh>) -> (Vec<Mesh>, Handle<StandardMaterial>) {
        let shoe = self.shoe();
        let worn = self
            .tank_scene()
            .into_iter()
            .find(|authored| authored.mesh == shoe.mesh)
            .expect("`require_shoe_template` refuses a view glb whose shoe has no material");
        let shoes = link_view::shoes(&shoe.mesh, &self.chains, meshes);
        (one_of_each(shoes, layout), worn.material)
    }

    fn shoe(&self) -> &GltfPrimitive {
        let tank = self.tank_glb();
        link_view::shoe_primitive(tank, &self.nodes, &self.gltf_meshes)
    }

    fn tank_scene(&self) -> Vec<Authored> {
        let scene = self.tank_glb().scenes.first();
        self.scene(scene.expect("a view glb holds a scene"))
    }

    /// Every mesh of `scene`.
    fn scene(&self, scene: &Handle<WorldAsset>) -> Vec<Authored> {
        let scene = self.scenes.get(scene);
        let world = &scene
            .expect("no rig stands before every view glb has loaded")
            .world;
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
        drawn.iter(world).map(authored).collect()
    }

    fn tank_glb(&self) -> &Gltf {
        self.gltfs
            .get(&self.handles.tank)
            .expect("no rig stands before every view glb has loaded")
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
