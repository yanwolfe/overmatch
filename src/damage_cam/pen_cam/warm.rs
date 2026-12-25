//! The game's damage-model view, game state only.
//!
//! The damage camera's part of the startup warm-up (`crate::vfx`, `prewarm`): a specimen of every
//! pipeline the x-ray, the corner and the kill cam's lesson draw with, so that none of them
//! compiles during a match. Three things choose a mesh's pipeline, and each is the live draw's:
//!
//! - its camera's view key: the player's camera draws its own specimens, and the inset's and the
//!   masks' cameras are built by the functions that build the live ones ([`stage::inset_camera`],
//!   [`look::mask_camera`]), in each projection a frame gives them ([`View`]);
//! - its vertex layout: a mesh of each layout in the tank's view glb, the shoe as a belt repeats
//!   it at each level of detail, the rounds' meshes, and the shapes the stage makes itself;
//! - its material's type, blend and key: materials made by the functions that dress the live views.

use std::collections::HashSet;
use std::hash::Hash;

use bevy::asset::LoadState;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::ecs::system::SystemParam;
use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::mesh::{MeshVertexAttributeId, PrimitiveTopology, VertexFormat};
use bevy::prelude::*;
use bevy::render::storage::ShaderBuffer;
use bevy::world_serialization::WorldAsset;

use super::look::{self, BeltLook, BeltLookMaterial, LookMaterial, MaskSet};
use super::material::{GlowMaterial, OutlineMaterial, SliceMaterial, SliceParams};
use super::potency::Potency;
use super::stage;
use super::timeline::CornerKind;
use crate::geometry_lod::GeometryLodChains;
use crate::render_policy::{CameraProfile, VisualScope};
use crate::rounds::BodyModel;
use crate::track::{belt_draw, link_view};

/// Resolution: the specimens' scale. The largest is a tank's mesh, metres across; at this scale it
/// is under a millimetre, so from the player's camera it covers no pixel.
const SPECIMEN_SCALE: f32 = 1.0e-4;

/// The cameras the damage camera draws with, each compiling pipelines of its own.
#[derive(Component, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum View {
    /// The player's camera: the x-ray and the kill cam's lesson.
    Player,
    /// The corner's inset camera in perspective: every frame but the slice.
    Corner,
    /// The corner's inset camera in the slice frame, orthographic.
    Slice,
    /// The mask cameras, in either projection.
    Mask,
}

impl View {
    /// The views that show a picture.
    const PICTURES: [Self; 3] = [Self::Player, Self::Corner, Self::Slice];

    /// The channel its specimens are drawn on, and the profile that draws it where the warm-up
    /// spawns the camera. The slice's borrows a mask's channel, so that neither inset camera
    /// compiles what the other alone draws.
    fn channel(self) -> (VisualScope, Option<CameraProfile>) {
        match self {
            Self::Player => (VisualScope::WORLD_EFFECT, None),
            Self::Corner => (VisualScope::PEN_CAM_STAGE, Some(CameraProfile::PenCamInset)),
            Self::Slice => (
                VisualScope::PEN_CAM_PART_MASK,
                Some(CameraProfile::PenCamPartMask),
            ),
            Self::Mask => (
                VisualScope::PEN_CAM_HULL_MASK,
                Some(CameraProfile::PenCamHullMask),
            ),
        }
    }
}

/// A mesh's share of the choice of its pipeline: its topology and vertex attributes.
type Layout = (
    PrimitiveTopology,
    Vec<(MeshVertexAttributeId, VertexFormat)>,
);

fn layout(mesh: &Mesh) -> Layout {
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

/// A mesh and the material its glb gives it.
type Authored = (Handle<Mesh>, Handle<StandardMaterial>);

/// What the damage camera draws that it does not make itself.
struct Sources {
    /// One of the tank's meshes of each layout, its LOD rungs included.
    tank: Vec<Handle<Mesh>>,
    /// The tank's scene, one mesh of each layout and material.
    authored: Vec<Authored>,
    /// The rounds' scenes, likewise.
    rounds: Vec<Authored>,
    /// The tank's track shoe, one level of detail of each layout.
    shoes: Vec<Mesh>,
}

/// The stores the specimens are made in.
#[derive(SystemParam)]
struct Stores<'w> {
    images: ResMut<'w, Assets<Image>>,
    meshes: ResMut<'w, Assets<Mesh>>,
    buffers: ResMut<'w, Assets<ShaderBuffer>>,
    standard: Res<'w, Assets<StandardMaterial>>,
    glows: ResMut<'w, Assets<GlowMaterial>>,
    outlines: ResMut<'w, Assets<OutlineMaterial>>,
    slices: ResMut<'w, Assets<SliceMaterial>>,
    looks: ResMut<'w, Assets<LookMaterial>>,
    belts: ResMut<'w, Assets<BeltLookMaterial>>,
}

/// The view glbs the specimens are taken from.
#[derive(Resource)]
pub(crate) struct Glbs {
    tank: Handle<Gltf>,
    rounds: Vec<Handle<Gltf>>,
}

/// Ask for the [`Glbs`].
pub(crate) fn request(mut commands: Commands, asset_server: Res<AssetServer>) {
    let rounds = BodyModel::shipped().iter();
    commands.insert_resource(Glbs {
        tank: asset_server.load(crate::tank::TANK_GLB_PATH),
        rounds: rounds.map(|model| asset_server.load(model.scene)).collect(),
    });
}

/// Whether [`Specimens`] can spawn: every one of the [`Glbs`] has loaded, and the tank's levels of
/// detail are known. A glb that cannot load refuses here.
pub(crate) fn loaded(
    glbs: Res<Glbs>,
    asset_server: Res<AssetServer>,
    chains: Option<Res<GeometryLodChains>>,
) -> bool {
    let mut glbs = glbs.rounds.iter().chain([&glbs.tank]);
    let loaded = glbs.all(|glb| match asset_server.load_state(glb) {
        LoadState::Loaded => true,
        LoadState::NotLoaded | LoadState::Loading => false,
        LoadState::Failed(error) => {
            let path = glb.path().expect("`request` loads each glb by its path");
            panic!(
                "{path}: the damage camera draws this view model and it failed to load: {error}; \
                 export it again as a glTF 2.0 binary (an LFS pointer needs `git lfs pull`)"
            )
        }
    });
    loaded && chains.is_some()
}

/// What the startup warm-up draws of the damage camera, once [`loaded`].
#[derive(SystemParam)]
pub(crate) struct Specimens<'w> {
    glbs: Res<'w, Glbs>,
    gltfs: Res<'w, Assets<Gltf>>,
    gltf_nodes: Res<'w, Assets<GltfNode>>,
    gltf_meshes: Res<'w, Assets<GltfMesh>>,
    scenes: Res<'w, Assets<WorldAsset>>,
    chains: Res<'w, GeometryLodChains>,
    stores: Stores<'w>,
}

impl Specimens<'_> {
    /// Every specimen under `rig`, and the cameras that draw those the player's does not.
    pub(crate) fn spawn(&mut self, commands: &mut Commands, rig: Entity) {
        let sources = self.sources();
        draw(commands, rig, &sources, &mut self.stores);
    }

    fn sources(&self) -> Sources {
        let glb = |glb: &Handle<Gltf>| self.gltfs.get(glb).expect("`loaded` saw every glb");
        let tank = glb(&self.glbs.tank);
        let primitives = |mesh: &Handle<GltfMesh>| {
            let mesh = self.gltf_meshes.get(mesh);
            let mesh = mesh.expect("a loaded glb's meshes load with it");
            mesh.primitives
                .iter()
                .map(|primitive| primitive.mesh.clone())
        };
        let shoes = link_view::shoes(
            tank,
            &self.gltf_nodes,
            &self.gltf_meshes,
            &self.chains,
            &self.stores.meshes,
        );
        Sources {
            tank: one_of_each(tank.meshes.iter().flat_map(primitives), |mesh| {
                self.layout(mesh)
            }),
            authored: self.authored(tank),
            rounds: self
                .glbs
                .rounds
                .iter()
                .flat_map(|round| self.authored(glb(round)))
                .collect(),
            shoes: one_of_each(shoes, layout),
        }
    }

    /// `glb`'s scene as authored, one mesh of each layout and material.
    fn authored(&self, glb: &Gltf) -> Vec<Authored> {
        let scene = glb.scenes.first().and_then(|scene| self.scenes.get(scene));
        let world = &scene.expect("a view glb's scene loads with it").world;
        let mut meshes = world
            .try_query::<(&Mesh3d, &MeshMaterial3d<StandardMaterial>)>()
            .expect("a view glb's scene draws meshes in its materials");
        let drawn = meshes
            .iter(world)
            .map(|(mesh, material)| (mesh.0.clone(), material.0.clone()));
        one_of_each(drawn, |(mesh, material)| (self.layout(mesh), material.id()))
    }

    fn layout(&self, mesh: &Handle<Mesh>) -> Layout {
        let mesh = self.stores.meshes.get(mesh);
        layout(mesh.expect("a loaded glb's meshes load with it"))
    }
}

/// Spawn under `rig` a specimen of every pipeline the damage camera draws `sources` and its own
/// shapes with, in each [`View`], and a camera for each view and projection but the player's.
fn draw(commands: &mut Commands, rig: Entity, sources: &Sources, stores: &mut Stores) {
    let perspective = || Projection::Perspective(default());
    let orthographic = || Projection::Orthographic(OrthographicProjection::default_3d());
    let mut group = |view: View, lenses: &[Projection]| {
        let (scope, profile) = view.channel();
        for lens in lenses {
            let profile = profile.expect("the warm-up spawns every camera but the player's");
            let mut camera = commands.spawn((view, ChildOf(rig)));
            if view == View::Mask {
                let image = look::mask_image(&mut stores.images, UVec2::splat(16));
                camera.insert(look::mask_camera(image.into(), profile, -2, lens.clone()));
            } else {
                let images = &mut stores.images;
                camera.insert(stage::inset_camera(images, profile, true, lens.clone()));
            }
        }
        let scale = Transform::from_scale(Vec3::splat(SPECIMEN_SCALE));
        let group = commands.spawn((view, scope, scale, Visibility::default(), ChildOf(rig)));
        (view, group.id())
    };
    let groups = [
        group(View::Player, &[]),
        group(View::Corner, &[perspective()]),
        group(View::Slice, &[orthographic()]),
        group(View::Mask, &[perspective(), orthographic()]),
    ];
    let mut bench = Bench { commands, groups };

    // Bevy's shared white image stands in for the masks, as for a viewer that has none yet.
    let masks = MaskSet::default();
    let mask = stores.looks.add(look::hull_mask(&masks));
    let surfaces = look::surfaces(&masks).map(|look| stores.looks.add(look));
    let outline = OutlineMaterial::new(LinearRgba::BLACK, 0.0, Vec3::ZERO);
    let outline = stores.outlines.add(outline);
    for mesh in &sources.tank {
        for look in &surfaces {
            bench.show(&[View::Player, View::Corner], mesh, look);
        }
        bench.show(&[View::Player, View::Corner], mesh, &outline);
        bench.show(&[View::Mask], mesh, &mask);
    }
    for (mesh, material) in &sources.authored {
        bench.show(&[View::Corner], mesh, material);
        let original = stores.standard.get(material);
        let original = original.expect("a loaded glb's materials load with it");
        let slice = stage::slice_material(original, SliceParams::default());
        bench.show(&[View::Slice], mesh, &stores.slices.add(slice));
    }

    // The round, and the pieces of its burst in its material.
    let piece = stores.meshes.add(Tetrahedron::default());
    for (mesh, material) in &sources.rounds {
        for mesh in [mesh, &piece] {
            bench.show(&View::PICTURES, mesh, material);
            bench.show(&[View::Mask], mesh, &mask);
        }
    }

    // The trail, the rings and the fields' volume. No field is drawn, so any crew face serves.
    let glow = stores
        .glows
        .add(GlowMaterial::additive(LinearRgba::BLACK, 0.0));
    for mesh in [
        stores.meshes.add(Cylinder::default()),
        stores.meshes.add(Torus::default()),
    ] {
        bench.show(&View::PICTURES, &mesh, &glow);
    }
    let potency = Potency::of_crew_face(1.0);
    let volume = look::volume(&potency, &masks, CornerKind::Victim, None);
    let volume = stores.looks.add(volume);
    let bounds = stores.meshes.add(Cuboid::default());
    bench.show(&View::PICTURES, &bounds, &volume);

    // A live belt, a body mesh of the x-ray's.
    for shoe in &sources.shoes {
        let (belt, table) = belt_draw::specimen(shoe, &mut stores.buffers);
        let belt = stores.meshes.add(belt);
        let [body, ..] = look::surfaces(&masks);
        for (view, base) in [(View::Player, body), (View::Mask, look::hull_mask(&masks))] {
            let material = stores.belts.add(BeltLookMaterial {
                base,
                extension: BeltLook {
                    table: table.clone(),
                },
            });
            bench.show(&[view], &belt, &material);
        }
    }
}

/// Where the specimens are laid out: a group for each view.
struct Bench<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    groups: [(View, Entity); 4],
}

impl Bench<'_, '_, '_> {
    /// `mesh` in `material`, unculled, in each of `views`.
    fn show<M: Material>(&mut self, views: &[View], mesh: &Handle<Mesh>, material: &Handle<M>) {
        for (_, group) in self.groups.iter().filter(|(view, _)| views.contains(view)) {
            self.commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::IDENTITY,
                NoFrustumCulling,
                ChildOf(*group),
            ));
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::any::type_name;
    use std::hash::{DefaultHasher, Hasher};
    use std::mem::{Discriminant, discriminant};

    use bevy::ecs::query::QueryFilter;
    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::render_policy;

    /// What chooses a mesh's pipeline, its camera's view key apart.
    #[derive(Clone, PartialEq, Eq, Hash, Debug)]
    pub struct Pipeline {
        layout: Layout,
        /// The material's type.
        pub material: &'static str,
        blend: String,
        key: u64,
    }

    /// A pipeline as a camera compiles it: the camera's view, its lens's kind and the mesh's share.
    pub type Drawn = (View, Discriminant<Projection>, Pipeline);

    /// Every mesh `F` admits in a live `world`, as its cameras draw it: `view` through `lens`, and
    /// the masks' copies by the mask cameras, which take their viewer's lens.
    pub fn drawn<F: QueryFilter>(
        world: &mut World,
        view: View,
        lens: &Projection,
    ) -> HashSet<Drawn> {
        let masks = [
            VisualScope::PEN_CAM_HULL_MASK,
            VisualScope::PEN_CAM_PART_MASK,
        ];
        let mut meshes =
            world.query_filtered::<(Entity, Option<&VisualScope>), (With<Mesh3d>, F)>();
        meshes
            .iter(world)
            .map(|(mesh, scope)| {
                let masked = scope.is_some_and(|scope| masks.contains(scope));
                let view = if masked { View::Mask } else { view };
                (view, discriminant(lens), pipeline(world, mesh))
            })
            .collect()
    }

    /// The pipeline of the drawn mesh `entity`. A material the warm-up does not know fails here.
    fn pipeline(world: &World, entity: Entity) -> Pipeline {
        fn of<M: Material>(world: &World, entity: Entity) -> Option<(&'static str, String, u64)>
        where
            M::Data: Hash,
        {
            let handle = world.get::<MeshMaterial3d<M>>(entity)?;
            let material = world.resource::<Assets<M>>().get(&handle.0);
            let material = material.expect("a drawn mesh's material");
            let mut key = DefaultHasher::new();
            material.bind_group_data().hash(&mut key);
            let blend = format!("{:?}", material.alpha_mode());
            Some((type_name::<M>(), blend, key.finish()))
        }
        let (material, blend, key) = of::<GlowMaterial>(world, entity)
            .or_else(|| of::<OutlineMaterial>(world, entity))
            .or_else(|| of::<SliceMaterial>(world, entity))
            .or_else(|| of::<LookMaterial>(world, entity))
            .or_else(|| of::<BeltLookMaterial>(world, entity))
            .or_else(|| of::<StandardMaterial>(world, entity))
            .expect("the damage camera draws a material with no specimen: add it to `warm::draw`");
        let mesh = world.get::<Mesh3d>(entity).expect("a drawn mesh");
        let mesh = world.resource::<Assets<Mesh>>().get(&mesh.0);
        Pipeline {
            layout: layout(mesh.expect("a drawn mesh's asset")),
            material,
            blend,
            key,
        }
    }

    /// The real [`draw`] over a tank and a shoe that are each `tank`, and a `round`, all in a default
    /// material, its scopes and profiles resolved; the player's camera stands beside it.
    fn bench(tank: &Mesh, round: &Mesh) -> App {
        let mut app = App::new();
        app.add_plugins((
            TaskPoolPlugin::default(),
            AssetPlugin::default(),
            render_policy::plugin,
        ))
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<ShaderBuffer>()
        .init_asset::<StandardMaterial>()
        .init_asset::<GlowMaterial>()
        .init_asset::<OutlineMaterial>()
        .init_asset::<SliceMaterial>()
        .init_asset::<LookMaterial>()
        .init_asset::<BeltLookMaterial>();
        let world = app.world_mut();
        let shoes = vec![tank.clone()];
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let (tank, round) = (meshes.add(tank.clone()), meshes.add(round.clone()));
        let material = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::default());
        let sources = Sources {
            tank: vec![tank.clone()],
            authored: vec![(tank, material.clone())],
            rounds: vec![(round, material)],
            shoes,
        };
        world
            .run_system_once(move |mut commands: Commands, mut stores: Stores| {
                let rig = commands.spawn(Transform::IDENTITY).id();
                draw(&mut commands, rig, &sources, &mut stores);
            })
            .unwrap();
        app.world_mut().spawn((
            View::Player,
            CameraProfile::BattlefieldThirdPerson,
            Camera::default(),
            Projection::default(),
        ));
        app.update();
        app
    }

    /// Every specimen, with the view of its group.
    fn specimens(world: &mut World) -> Vec<(View, Entity)> {
        let mut meshes = world.query_filtered::<(Entity, &ChildOf), With<Mesh3d>>();
        meshes
            .iter(world)
            .map(|(mesh, group)| (*world.get::<View>(group.parent()).unwrap(), mesh))
            .collect()
    }

    /// Every camera that draws, with its view and its lens's kind.
    fn cameras(world: &mut World) -> Vec<(Entity, View, Discriminant<Projection>)> {
        let mut cameras = world.query::<(Entity, &View, &Camera, &Projection)>();
        cameras
            .iter(world)
            .filter(|(_, _, camera, _)| camera.is_active)
            .map(|(entity, view, _, lens)| (entity, *view, discriminant(lens)))
            .collect()
    }

    /// Everything [`draw`]'s cameras draw of its specimens when every mesh of the tank and its shoe
    /// is `tank` and the round's is `round`, in a default material.
    pub fn warmed(tank: &Mesh, round: &Mesh) -> HashSet<Drawn> {
        let mut app = bench(tank, round);
        let world = app.world_mut();
        let specimens = specimens(world);
        let mut warmed = HashSet::new();
        for (camera, view, lens) in cameras(world) {
            for &(_, mesh) in &specimens {
                if render_policy::reaches(world, camera, mesh) {
                    warmed.insert((view, lens, pipeline(world, mesh)));
                }
            }
        }
        warmed
    }

    /// Each specimen is drawn by its own view's cameras and by no other, and each view has one that
    /// draws. The warm-up relies on it: a specimen no camera draws compiles nothing, in silence, and
    /// one that another view draws compiles a pipeline no frame uses.
    #[test]
    fn each_specimen_is_drawn_by_its_own_view() {
        let mesh = Mesh::from(Cuboid::default());
        let mut app = bench(&mesh, &mesh);
        let world = app.world_mut();
        let specimens = specimens(world);
        let cameras = cameras(world);
        for (view, mesh) in specimens {
            assert!(cameras.iter().any(|(_, of, _)| *of == view), "{view:?}");
            for &(camera, of, _) in &cameras {
                let drawn = render_policy::reaches(world, camera, mesh);
                assert_eq!(drawn, of == view, "a {view:?} specimen by a {of:?} camera");
            }
        }
    }
}
