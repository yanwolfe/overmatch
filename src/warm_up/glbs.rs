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
use crate::battle_mode::Lineup;
use crate::kind::{Kind, Look, Looks};
use crate::tank::{Proxy, proxy_of};
use crate::tank_surface::shoe::ShoeFinish;
use crate::tank_surface::{NAMED, TankSurfaceMaterial};
use crate::track::link_view::TrackShoes;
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

/// The scenes of the rounds the lineup's tanks fire, each asked for as what draws it live asks, so both
/// share one load. They are in [`PresentationLoads`], which [`super::raise`] waits for, so what reads them
/// ([`Glbs`]) finds them whole.
#[derive(Resource)]
pub(super) struct Rounds {
    flying: Vec<Handle<WorldAsset>>,
    /// As the picture of a hit draws them.
    near: Vec<Handle<WorldAsset>>,
}

/// Load what [`Glbs`] reads.
pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<PresentationLoads>()
        .add_systems(PreStartup, request);
}

/// Ask for the [`Rounds`].
fn request(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    lineup: Res<Lineup>,
    mut required: ResMut<PresentationLoads>,
) {
    let root = crate::assets::asset_root();
    let mut ask = |glb: &'static str| {
        crate::assets::require_file(&root, glb, "rounds::BodyModel");
        let scene = asset_server.load(GltfAssetLabel::Scene(0).from_asset(glb));
        (required.0).push((glb.to_owned(), scene.clone().untyped()));
        scene
    };
    let bodies = lineup.round_bodies();
    commands.insert_resource(Rounds {
        flying: bodies.iter().map(|body| ask(body.flight)).collect(),
        near: bodies.iter().map(|body| ask(body.near)).collect(),
    });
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

    /// The scenes of the rounds as they fly, one mesh of each layout and material.
    pub(crate) fn flying_rounds(&self, meshes: &Assets<Mesh>) -> Vec<Authored> {
        self.scenes(&self.rounds.flying, meshes)
    }

    /// The same of the rounds seen from close by.
    pub(crate) fn near_rounds(&self, meshes: &Assets<Mesh>) -> Vec<Authored> {
        self.scenes(&self.rounds.near, meshes)
    }

    /// One of the tanks' track shoes for each finish a belt draws them in: it lays them all out alike.
    pub(crate) fn shoes(&self, meshes: &Assets<Mesh>) -> Vec<(Mesh, ShoeFinish)> {
        let tracks = (self.looks.made()).map(|(_, look)| look.shoes());
        let shoe = |track: &TrackShoes| {
            let mesh = track.rung_meshes(0, Side::Right).next();
            let mesh = mesh.and_then(|mesh| meshes.get(mesh));
            (
                mesh.expect("a look holds its shoes").clone(),
                track.finish().clone(),
            )
        };
        let tracks = one_of_each(tracks, |track| track.finish().visual);
        tracks.into_iter().map(shoe).collect()
    }

    /// One mesh of `scenes` of each layout and material.
    fn scenes(&self, scenes: &[Handle<WorldAsset>], meshes: &Assets<Mesh>) -> Vec<Authored> {
        let drawn = (scenes.iter())
            .flat_map(|scene| drawn(&self.scenes.get(scene).expect(LOADED).world))
            .map(|(.., authored)| authored);
        one_of_each(drawn, |authored| key(meshes, authored))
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
