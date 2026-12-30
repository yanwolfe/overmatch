//! What the specimens take from the view glbs: the tanks' and the rounds' own meshes and materials,
//! read from the loaded files, before any view stands to take them from. The tanks are every kind
//! this client can show ([`Looks`]).

use std::collections::HashSet;
use std::hash::Hash;

use bevy::ecs::system::SystemParam;
use bevy::mesh::{MeshVertexAttributeId, PrimitiveTopology, VertexFormat};
use bevy::prelude::*;
use bevy::world_serialization::WorldAsset;

use crate::assets::PresentationLoads;
use crate::kind::{Kind, Look, Looks};
use crate::rounds::BodyModel;
use crate::tank::{Proxy, proxy_of};
use crate::tank_surface::{NAMED, TankSurfaceMaterial};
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
}

/// A mesh of a standing tank, and the surface it wears for the glb's material.
type Dressed = (Authored, Option<Handle<TankSurfaceMaterial>>);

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
    scenes: Res<'w, Assets<WorldAsset>>,
}

/// Whether the node is drawn of a tank as built.
fn is_seen(kind: &Kind, node: &Name) -> bool {
    proxy_of(kind, node) != Some(Proxy::Unseen)
}

impl Glbs<'_> {
    /// One of the tanks' meshes of each layout, as built and as the damage model, their levels of detail
    /// included.
    pub(crate) fn tank_layouts(&self, meshes: &Assets<Mesh>) -> Vec<Handle<Mesh>> {
        let drawn = self.looks.made().flat_map(|(kind, look)| {
            let is_met = |node: &Name| kind.sheet().volumes.contains_key(node.as_str());
            let mut drawn: Vec<_> = self.tank_meshes(look).collect();
            drawn.retain(|(_, node, _)| is_met(node) || is_seen(kind, node));
            (drawn.into_iter()).flat_map(move |(.., authored)| levels(look, authored))
        });
        let drawn = drawn.map(|authored| authored.mesh);
        one_of_each(drawn, |mesh| layout_of(meshes, mesh))
    }

    /// The tanks' scenes, one mesh of each layout and material.
    pub(crate) fn tank(&self, meshes: &Assets<Mesh>) -> Vec<Authored> {
        let tanks = self.looks.made();
        let drawn = tanks.flat_map(|(kind, look)| self.tank_scene(kind, look));
        one_of_each(drawn.map(|(.., authored)| authored), |authored| {
            key(meshes, authored)
        })
    }

    /// The tanks' scenes without their shoes, which the belts draw, at every level of detail: a
    /// level wears its source's material (`geometry_lod`). One mesh of each layout and material, with
    /// the surface it is drawn in instead of the glb's material, where it wears one.
    pub(crate) fn tank_body(&self, meshes: &Assets<Mesh>) -> Vec<Dressed> {
        let tanks = self.looks.made();
        let levels = tanks.flat_map(|(kind, look)| self.body_levels(kind, look));
        one_of_each(levels, |(authored, surface)| {
            (key(meshes, authored), surface.as_ref().map(Handle::id))
        })
    }

    fn body_levels(&self, kind: &Kind, look: &Look) -> Vec<Dressed> {
        let mut dressed = Vec::new();
        let scene = &self.scenes.get(look.scene()).expect(LOADED).world;
        // A bare shoe and all that hangs under it is hidden as the scene lands.
        let bare = |mesh: Entity| {
            let above = |&node: &Entity| scene.get::<ChildOf>(node).map(ChildOf::parent);
            let mut nodes = std::iter::successors(above(&mesh), above);
            nodes.any(|node| (scene.get::<Name>(node)).is_some_and(|name| look.shoes().lists(name)))
        };
        for (mesh, node, authored) in self.tank_scene(kind, look) {
            if bare(mesh) {
                continue;
            }
            let surface = look.surfaces().of(node, authored.material.id());
            let surface = surface.map(|surface| surface.material.clone());
            dressed.extend(levels(look, authored).map(|level| (level, surface.clone())));
        }
        dressed
    }

    /// Every mesh of a tank's scene that is drawn of a tank as built: one that stands in for something no
    /// one sees is hidden as the scene lands.
    fn tank_scene(&self, kind: &Kind, look: &Look) -> Vec<(Entity, &Name, Authored)> {
        (self.tank_meshes(look))
            .filter(|(_, node, _)| is_seen(kind, node))
            .collect()
    }

    /// Every mesh of a tank's scene, with its entity there and its node's name.
    fn tank_meshes(&self, look: &Look) -> impl Iterator<Item = (Entity, &Name, Authored)> {
        let scene = &self.scenes.get(look.scene()).expect(LOADED).world;
        (drawn(scene).into_iter()).map(|(mesh, node, authored)| {
            let node = scene.get::<Name>(node).expect(NAMED);
            (mesh, node, authored)
        })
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
        let drawn = drawn(&self.scenes.get(scene).expect(LOADED).world);
        drawn.into_iter().map(|(.., authored)| authored).collect()
    }
}

/// `source` and its levels of detail.
fn levels(look: &Look, source: Authored) -> impl Iterator<Item = Authored> {
    let chain = look.chains().of_mesh(source.mesh.id());
    let rungs = chain.into_iter().flat_map(|chain| chain.rungs().to_vec());
    let material = source.material.clone();
    let rungs = rungs.map(move |mesh| Authored {
        mesh,
        material: material.clone(),
    });
    std::iter::once(source).chain(rungs)
}

/// Every mesh of a glb's `scene`, with its entity there and its node's.
fn drawn(scene: &World) -> Vec<(Entity, Entity, Authored)> {
    let mut drawn = scene
        .try_query::<(Entity, &ChildOf, &Mesh3d, &MeshMaterial3d<StandardMaterial>)>()
        .expect("a glb's scene draws meshes in its materials");
    let authored = |(entity, node, mesh, material): (_, &ChildOf, &Mesh3d, &MeshMaterial3d<_>)| {
        let (mesh, material) = (mesh.0.clone(), material.0.clone());
        (entity, node.parent(), Authored { mesh, material })
    };
    drawn.iter(scene).map(authored).collect()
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
