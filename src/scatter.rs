//! The map's object scatter: the authored placement of constructions, out of the map's own
//! manifest ([`crate::map`]), spawned with static colliders on every composition, the dedicated
//! server included — a graybox construction as a box proxy, or a construction of the game's
//! destruction model as its own body
//! (below). A graybox construction's box is drawn in brick under a timber roof
//! ([`crate::construction_surface`]), its shape still the collider's.
//!
//! SHARED DATA, NOT REPLICATION — the same stance the terrain takes: both binaries read the same
//! shipped file and derive the same entities, so no scatter entity crosses the wire. The
//! derivation is order-fixed (instances sorted by their own `id` before placement) and pure f32,
//! so client and server land on identical transforms.
//!
//! THE LIBRARY IS THE MAP'S DATA ([`crate::map`] module doc): each instance's prototype id resolves
//! through the manifest's [`Prototype`] library, checked complete at parse, so nothing here can
//! meet an id it does not know.
//!
//! EVERY INSTANCE KEEPS ITS IDENTITY: the file's own id and its ordinal in the id-sorted order ride
//! on the spawned entity as [`MapInstance`], so anything that must name one instance to a peer —
//! a construction's state on the wire — names it by a number both peers derived from the same bytes.
//!
//! THE FILE'S Y IS STALE (authored against an older sculpt): every instance is re-projected onto
//! the live [`HeightGrid`] at its own XZ. Yaw is taken as authored; every prototype keeps its authored size.
//!
//! Graybox blocks and constructions of the destruction model are colliders outside
//! the immutable terrain field; construction bounds also supply spawn obstacles. No two instances'
//! solids interpenetrate ([`clearance`]).

pub(crate) mod clearance;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use avian3d::prelude::{Collider, CollisionLayers, LayerMask, RigidBody};
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use bevy::tasks::{ComputeTaskPool, ParallelSlice};

use crate::Layer;
use crate::construction::breakage::{Site, Sited};
use crate::construction::view::{Shapes, joinery};
use crate::construction_surface::{ConstructionMaterial, OwnSurface, Sheets};
use crate::map::{InstanceRecord, MapManifest, Prototype};
use crate::terrain_grid::HeightGrid;

/// One placed instance's identity, as the map gave it (module doc).
#[derive(Component, Debug, Clone, PartialEq, Eq)]
#[component(immutable)]
pub(crate) struct MapInstance {
    /// The file's own instance id.
    pub(crate) id: String,
    /// The instance's position in the id-sorted placement — the same number on every peer that
    /// loaded the same manifest, which the map's content digest guarantees.
    pub(crate) ordinal: u16,
}

/// Marks a graybox construction's static collider. Spawned in every composition,
/// server included, so the tag rides with the shape rather than with a window; the client's
/// scatter-hit read ([`crate::vfx`]) filters its casts to entities carrying it.
#[derive(Component)]
pub(crate) struct ScatterProxy;

/// One resolved instance; its pose was admitted by the map loader.
struct Instance<'a> {
    prototype: &'a str,
    shape: &'a Prototype,
    pose: crate::map::PlacementPose,
    id: &'a str,
    ordinal: u16,
}

/// One placed instance: its prototype, its identity and its GROUND pose — the authored XZ and
/// rotation, the Y re-sampled from the grid, at the prototype's authored size.
#[derive(Debug, Clone, PartialEq)]
struct Placement<'a> {
    prototype: &'a str,
    shape: &'a Prototype,
    identity: MapInstance,
    pose: Isometry3d,
}

/// The friction a graybox prototype's collider carries: its `substance` row's, which
/// `map::parse` certified when it read the library.
fn graybox_friction(substance: &str) -> avian3d::prelude::Friction {
    crate::substances::SubstanceRegistry::shipped_static()
        .contact_friction(substance)
        .unwrap_or_else(|err| {
            panic!("scatter: map::parse refuses a graybox substance with no friction: {err}")
        })
}

/// Resolve admitted records against the library, retaining their admitted identity.
fn resolve<'a>(
    records: &'a [InstanceRecord],
    library: &'a BTreeMap<String, Prototype>,
) -> Vec<Instance<'a>> {
    records
        .iter()
        .map(|raw| {
            // `map::parse` already refused any id outside the library.
            Instance {
                prototype: &raw.prototype,
                shape: &library[&raw.prototype],
                pose: raw.pose,
                id: &raw.id,
                ordinal: raw.ordinal,
            }
        })
        .collect()
}

/// Project every instance onto `grid`: the authored XZ and rotation kept, the Y taken from the
/// surface under it, the ordinal its position in the sorted list. Pure and order-preserving, so
/// two runs over the same file and grid produce the same list.
fn place<'a>(instances: &[Instance<'a>], grid: &HeightGrid) -> Vec<Placement<'a>> {
    instances
        .iter()
        .map(|instance| Placement {
            prototype: instance.prototype,
            shape: instance.shape,
            identity: MapInstance {
                id: instance.id.to_owned(),
                ordinal: instance.ordinal,
            },
            pose: instance
                .pose
                .at_height(grid.height_at(instance.pose.xz().x, instance.pose.xz().y)),
        })
        .collect()
}

/// The asset server and stores for the constructions' materials.
pub(crate) struct ViewAssets<'a> {
    /// The folder `server` reads, for what is stated beside a picture.
    pub(crate) root: PathBuf,
    pub(crate) server: &'a AssetServer,
    pub(crate) loads: &'a mut crate::assets::PresentationLoads,
    pub(crate) materials: &'a mut Assets<StandardMaterial>,
    pub(crate) glass: &'a mut Assets<joinery::GlassMaterial>,
    pub(crate) construction_materials: &'a mut Assets<ConstructionMaterial>,
    pub(crate) images: &'a Assets<Image>,
    pub(crate) buffers: &'a mut Assets<bevy::render::storage::ShaderBuffer>,
    pub(crate) terrain_shadow: &'a crate::terrain_shadow::TerrainShadow,
}

/// The view-side handles, built ONCE per world: one mesh per prototype, cloned per instance, and
/// the materials of its [`Look`](crate::construction::view::Look). Only built where there is a window
/// to draw into.
struct ScatterView {
    /// The unit cube per construction prototype, keyed by its id: the cube the block transform scales,
    /// its faces framed for the construction surface
    /// ([`crate::construction_surface::unit_box`]).
    construction: BTreeMap<String, Handle<Mesh>>,
    /// Per construction asset of the destruction model, keyed by its id: the mesh every whole instance
    /// shares, in the construction frame ([`crate::construction::view::mesh`]), the shapes of one
    /// that draws another from far, and the windows and doors of one that has any.
    structure: BTreeMap<String, (Handle<Mesh>, Option<Shapes>, Option<joinery::Sets>)>,
    /// The one material every construction wears, graybox or not, and one for each surface the kinds
    /// bring (no instance gets its own, so the constructions batch), and what the breaks' view
    /// adds.
    look: crate::construction::view::Look,
}

/// Parsed construction data, each construction's state on its ground and shared view handles for a
/// fresh scatter. The initial world and every subsequent world use this same recipe; mutable bodies
/// never supply construction data.
#[derive(Resource)]
pub(crate) struct ScatterScene {
    manifest: MapManifest,
    grid: HeightGrid,
    /// Each construction as it starts every Battle, by its instance's ordinal. Its kind, pose and
    /// ground are the map's, so its rest state is solved while the map loads and never at a Battle's
    /// start, which players wait for.
    sited: BTreeMap<u16, Sited>,
    view: Option<ScatterView>,
}

impl ScatterView {
    fn new(
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        assets: &mut ViewAssets<'_>,
        manifest: &MapManifest,
    ) -> Self {
        manifest.constructions.dress(&assets.root);
        let library = &manifest.prototypes;
        let sheets = Sheets::load(assets.server, assets.loads, assets.images);
        let surface = crate::construction_surface::material(
            assets.server,
            assets.loads,
            assets.buffers,
            assets.terrain_shadow,
            &sheets,
        );
        commands.insert_resource(sheets);
        let brought: BTreeSet<&OwnSurface> = (manifest.constructions.kinds())
            .filter_map(|kind| kind.dressing().brings())
            .collect();
        let own = (brought.into_iter())
            .map(|brings| {
                let (server, loads) = (assets.server, &mut *assets.loads);
                let worn =
                    crate::construction_surface::own(&surface, brings, &assets.root, server, loads);
                (brings.clone(), assets.construction_materials.add(worn))
            })
            .collect();
        Self {
            construction: library
                .iter()
                .filter_map(|(id, shape)| match *shape {
                    Prototype::Block { ref surface, .. } => Some((
                        id.clone(),
                        meshes.add(crate::construction_surface::unit_box(
                            surface.top_tangent,
                            &surface.faces,
                        )),
                    )),
                    Prototype::Construction { .. } => None,
                })
                .collect(),
            structure: library
                .values()
                .filter_map(|shape| match shape {
                    Prototype::Construction { asset } => Some(asset),
                    Prototype::Block { .. } => None,
                })
                .map(|asset| {
                    let kind = manifest
                        .constructions
                        .get(asset)
                        .expect("map::load loaded every construction asset the library names");
                    let mesh = meshes.add(crate::construction::view::mesh(kind));
                    let shapes = Shapes::of(kind, &mesh, meshes);
                    let joinery = joinery::Sets::of(kind, meshes);
                    (asset.clone(), (mesh, shapes, joinery))
                })
                .collect(),
            look: crate::construction::view::Look {
                surface: assets.construction_materials.add(surface),
                own,
                cracks: assets
                    .materials
                    .add(crate::construction::view::crack_material()),
                glass: assets.glass.add(joinery::glass(assets.terrain_shadow)),
            },
        }
    }
}

/// Spawn the scatter into the world the grid describes, returning construction bounds for the spawn
/// obstacles ([`crate::world::SpawnObstacles`]), never as analytic terrain. Colliders spawn in every
/// composition; meshes only where `view_assets` offers a server to draw
/// with — the dedicated server draws nothing, exactly as it skips the terrain's render tiles.
/// Refuses a placement whose solids interpenetrate on this grid ([`clearance::check`]).
pub(crate) fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    manifest: &MapManifest,
    grid: &HeightGrid,
    mut view_assets: Option<ViewAssets<'_>>,
) -> Vec<Transform> {
    clearance::check(manifest, grid);
    let view = view_assets
        .as_mut()
        .map(|assets| ScatterView::new(commands, meshes, assets, manifest));
    let instances = resolve(&manifest.instances, &manifest.prototypes);
    let site = |placement: &Placement| {
        let Placement {
            shape,
            identity,
            pose,
            ..
        } = placement;
        let Prototype::Construction { asset } = shape else {
            return None; // A graybox block has no state.
        };
        let kind = (manifest.constructions.get(asset))
            .expect("map::load loaded every construction asset the library names");
        let site = Site::Terrain(grid, *pose);
        let start = crate::construction::sited(kind, identity, *pose, site);
        Some((identity.ordinal, start))
    };
    // A run of placements a task, so that few sitings stand on one stack: a siting opens a scope of
    // its own, and a thread that waits in one takes up the pool's next task on top of it. MEASURED on
    // two cores, dev build, 719 placements: with a task a placement the server's start overflows a
    // worker's stack of 1.75 MiB and passes at 2 MiB, the default; with a run a task it passes at 1 MiB,
    // the smallest tried.
    let sited = place(&instances, grid)
        .par_splat_map(ComputeTaskPool::get(), None, |_, placements| {
            placements.iter().filter_map(site).collect::<Vec<_>>()
        })
        .into_iter()
        .flatten()
        .collect();
    let scene = ScatterScene {
        manifest: manifest.clone(),
        grid: grid.clone(),
        sited,
        view,
    };
    let obstacles = scene.construct(commands);
    commands.insert_resource(scene);
    obstacles
}

/// Run the startup construction again, from what loading sited. No scatter in the immutable test-course
/// world.
pub(crate) fn reconstruct(mut commands: Commands, scene: Option<Res<ScatterScene>>) {
    if let Some(scene) = scene {
        scene.construct(&mut commands);
    }
}

impl ScatterScene {
    fn construct(&self, commands: &mut Commands) -> Vec<Transform> {
        let manifest = &self.manifest;
        let placements = place(
            &resolve(&manifest.instances, &manifest.prototypes),
            &self.grid,
        );
        let view = &self.view;
        if let Some(view) = view {
            // The breaks' view draws a construction's new meshes in the same materials.
            commands.insert_resource(view.look.clone());
        }
        let statics = CollisionLayers::new([Layer::Terrain], LayerMask::ALL);
        let (mut constructions, mut structures) = (0usize, 0usize);
        let mut obstacles = Vec::new();
        for placement in &placements {
            match placement.shape {
                Prototype::Construction { asset } => {
                    let start = (self.sited.get(&placement.identity.ordinal))
                        .expect("loading sited every construction the map places");
                    let kind = &start.kind;
                    let root = crate::construction::stand(
                        commands,
                        placement.identity.clone(),
                        placement.pose,
                        start,
                    );
                    obstacles.push(crate::construction::footprint(kind, placement.pose));
                    if let Some(view) = view {
                        let (mesh, shapes, joinery) = &view.structure[asset];
                        let mut drawn = commands.spawn((
                            ChildOf(root),
                            Transform::IDENTITY,
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(view.look.worn_by(kind).clone()),
                            // What tells it from another of its kind (`construction_coat.wesl`).
                            MeshTag::new(placement.identity.ordinal.into()),
                            crate::render_cost::CasterClass::Construction,
                            crate::construction::view::View,
                        ));
                        if let Some(shapes) = shapes {
                            drawn.insert(shapes.clone());
                        }
                        if let Some(joinery) = joinery {
                            joinery.hang(commands, root, placement.identity.ordinal, &view.look);
                        }
                    }
                    structures += 1;
                }
                Prototype::Block { substance, .. } => {
                    let block = placement
                        .shape
                        .block(placement.pose)
                        .expect("a construction placement carries a block transform");
                    obstacles.push(block);
                    let mut entity = commands.spawn((
                        block,
                        RigidBody::Static,
                        Collider::cuboid(1.0, 1.0, 1.0),
                        statics,
                        graybox_friction(substance),
                        crate::substances::SubstanceRegistry::shipped_static()
                            .hard(substance)
                            .expect("map::parse certifies every graybox substance")
                            .feedback,
                        ScatterProxy,
                        placement.identity.clone(),
                    ));
                    if let Some(view) = view {
                        entity.insert((
                            Mesh3d(view.construction[placement.prototype].clone()),
                            MeshMaterial3d(view.look.surface.clone()),
                            crate::render_cost::CasterClass::Construction,
                        ));
                    }
                    constructions += 1;
                }
            }
        }
        info!(
            "scatter: {} instances placed on the live surface — {constructions} graybox constructions, {structures} constructions (a collider per element)",
            placements.len(),
        );
        obstacles
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::construction::breakage::Breakage;
    use crate::map::tests::construction_fixture_manifest;

    /// A tilted fixture surface: height rises with x and z, so a re-projection lands on a different
    /// Y at every XZ (a flat fixture would pass whatever the placement did with the file's Y).
    fn sloped_grid() -> HeightGrid {
        let size = 9u32;
        let n = size as usize;
        let samples: Vec<f32> = (0..n * n)
            .map(|k| (k % n) as f32 * 0.5 + (k / n) as f32 * 0.25)
            .collect();
        HeightGrid::new(samples.into(), size, crate::terrain_grid::FIXTURE_EXTENT)
    }

    /// A one-construction library (fixture data).
    fn library() -> BTreeMap<String, Prototype> {
        BTreeMap::from([("house_proxy".to_owned(), house())])
    }

    fn house() -> Prototype {
        Prototype::Block {
            min: [-2.0, -0.5, -3.0],
            max: [2.0, 2.5, 3.0],
            substance: "Brick".to_owned(),
            surface: crate::map::tests::fixture_box_surface(),
        }
    }

    /// One instance record of `prototype`, posed with a deliberately WRONG Y.
    fn record(id: &str, xz: Vec2, stale_y: f32) -> InstanceRecord {
        crate::map::tests::fixture_records(serde_json::json!([{
            "prototype":"house_proxy", "id":id,
            "translation":[xz.x,stale_y,xz.y], "rotation":[0,0,0,1]
        }]))
        .pop()
        .unwrap()
    }

    /// EVERY CONSTRUCTION OF THE SHIPPED MAP STANDS ON ITS OWN GROUND, UNTOUCHED (the game's environment
    /// destruction model): its site holds it otherwise than the level ground its bake asked about, and
    /// one its joints cannot hold there would lose blocks as each match starts, which the server can
    /// only log.
    #[test]
    fn every_shipped_construction_stands_on_its_own_ground() {
        let manifest = crate::map::tests::shipped_manifest();
        let grid = crate::terrain_grid::tests::shipped_grid();
        let placements = place(&resolve(&manifest.instances, &manifest.prototypes), &grid);
        let (placements, grid) = (&placements, &grid);
        let falls = bevy::tasks::ComputeTaskPool::get().scope(|scope| {
            for placement in placements {
                let Prototype::Construction { asset } = placement.shape else {
                    continue;
                };
                let kind = manifest.constructions.get(asset).unwrap().clone();
                let site = Site::Terrain(grid, placement.pose);
                scope.spawn(async move {
                    let placed = Breakage::sited(kind, placement.identity.ordinal, site);
                    let falls = placed.unwrap().falls_untouched().await;
                    (asset.clone(), placement.identity.id.clone(), falls)
                });
            }
        });
        assert!(!falls.is_empty(), "the shipped map places constructions");
        let falls: Vec<_> = falls
            .iter()
            .filter(|(_, _, falls)| !falls.is_empty())
            .collect();
        assert!(
            falls.is_empty(),
            "on their own ground these lose the listed chunks, untouched: {falls:?}"
        );
    }

    /// THE stale-Y law: the placed Y is the grid's height under the instance's XZ, and the file's
    /// own Y reaches nothing.
    #[test]
    fn placement_reprojects_onto_the_grid_and_ignores_the_authored_y() {
        let (grid, library) = (sloped_grid(), library());
        let xz = Vec2::new(37.5, -112.25);
        let placed =
            |stale_y: f32| place(&resolve(&[record("a", xz, stale_y)], &library), &grid)[0].pose;
        let pose = placed(-500.0);
        assert_eq!(pose.translation.x, xz.x);
        assert_eq!(pose.translation.z, xz.y);
        assert_eq!(pose.translation.y, grid.height_at(xz.x, xz.y));
        assert_eq!(placed(900.0), pose, "the authored Y must change nothing");
    }

    /// IDENTITY IS THE SORTED ORDER, NOT THE FILE'S: the ordinal an instance carries is its position
    /// among the ids, whatever order the author exported them in, so two peers reading the same
    /// bytes name the same instance by the same number. A mutant that numbered in file order would
    /// hand `b` ordinal 0 here.
    #[test]
    fn ordinals_follow_the_id_order_whatever_the_file_order() {
        let records = crate::map::tests::fixture_records(serde_json::json!(["b", "c", "a"].map(
            |id| serde_json::json!({
                "prototype":"house_proxy", "id":id,
                "translation":[0,0,0], "rotation":[0,0,0,1]
            })
        )));
        let library = library();
        let placed = place(&resolve(&records, &library), &sloped_grid());
        let identities: Vec<(&str, u16)> = placed
            .iter()
            .map(|placement| (placement.identity.id.as_str(), placement.identity.ordinal))
            .collect();
        assert_eq!(identities, [("a", 0), ("b", 1), ("c", 2)]);
    }

    /// Spawn on the sloped fixture grid. Physics registers collider requirements before spawning;
    /// drawing supplies the asset server and shared material stores.
    fn spawned(manifest: &MapManifest, draw: bool, physics: bool) -> (App, Vec<Transform>) {
        spawned_from(crate::assets::asset_root(), manifest, draw, physics)
    }

    /// [`spawned`], what is stated beside a picture read under `root`.
    fn spawned_from(
        root: PathBuf,
        manifest: &MapManifest,
        draw: bool,
        physics: bool,
    ) -> (App, Vec<Transform>) {
        let mut app = App::new();
        app.add_plugins((
            TaskPoolPlugin::default(),
            bevy::asset::AssetPlugin::default(),
        ))
        .init_asset::<Mesh>()
        .init_asset::<Image>()
        .init_asset::<StandardMaterial>()
        .init_asset::<ConstructionMaterial>()
        .init_asset::<bevy::render::storage::ShaderBuffer>()
        .init_asset::<bevy::world_serialization::WorldAsset>();
        if physics {
            app.add_plugins((
                bevy::time::TimePlugin,
                bevy::transform::TransformPlugin,
                crate::offline_physics(),
            ))
            .insert_resource(bevy::time::TimeUpdateStrategy::FixedTimesteps(1));
        }
        let grid = sloped_grid();
        let mut obstacles: Vec<Transform> = Vec::new();
        let server = draw.then(|| app.world().resource::<AssetServer>().clone());
        let terrain_shadow = crate::terrain_shadow::TerrainShadow::default();
        let mut materials = Assets::<StandardMaterial>::default();
        let mut glass = Assets::<joinery::GlassMaterial>::default();
        let mut loads = crate::assets::PresentationLoads::default();
        let images = Assets::<Image>::default();
        let world = app.world_mut();
        world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| {
            world.resource_scope(
                |world, mut constructions: Mut<Assets<ConstructionMaterial>>| {
                    world.resource_scope(
                        |world, mut buffers: Mut<Assets<bevy::render::storage::ShaderBuffer>>| {
                            let mut queue = bevy::ecs::world::CommandQueue::default();
                            let mut commands = Commands::new(&mut queue, world);
                            obstacles = spawn(
                                &mut commands,
                                &mut meshes,
                                manifest,
                                &grid,
                                server.as_ref().map(|server| ViewAssets {
                                    root,
                                    server,
                                    loads: &mut loads,
                                    materials: &mut materials,
                                    glass: &mut glass,
                                    construction_materials: &mut constructions,
                                    images: &images,
                                    buffers: &mut buffers,
                                    terrain_shadow: &terrain_shadow,
                                }),
                            );
                            queue.apply(world);
                        },
                    );
                },
            );
        });
        (app, obstacles)
    }

    /// Spawn is the gate every map passes before play, preset or decoded terrain alike: a placement
    /// whose solids interpenetrate ([`clearance`]) never spawns. A spawn without the check would
    /// stand two firs in one trunk, and their pieces would never come to rest once they break.
    #[test]
    fn spawn_refuses_a_placement_whose_solids_interpenetrate() {
        let mut manifest = construction_fixture_manifest();
        let mut twin = manifest
            .instances
            .iter()
            .find(|instance| instance.id == "fir_0001")
            .expect("the fixture places a fir")
            .clone();
        twin.id = "fir_0002".to_owned();
        manifest.instances.push(twin);
        let refusal = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            spawned(&manifest, false, false).1
        }))
        .expect_err("a spawn must refuse interpenetrating solids");
        let reason = refusal.downcast_ref::<String>().unwrap();
        assert!(reason.contains("fir_0001 and fir_0002"), "{reason}");
    }

    /// EVERY CONSTRUCTION WEARS ONE MATERIAL, the draw-count invariant the brick-and-timber
    /// surface rides on: a second house — another id and position (fixture data) — draws with the
    /// first one's mesh and material handles, and a world whose kinds bring no surface of their own
    /// holds one construction material. A view that minted either per instance would split the
    /// constructions into a draw each.
    #[test]
    fn every_construction_draws_with_one_mesh_and_one_material() {
        let mut manifest = construction_fixture_manifest();
        let mut second = manifest
            .instances
            .iter()
            .find(|instance| {
                matches!(
                    manifest.prototypes[&instance.prototype],
                    Prototype::Block { .. }
                )
            })
            .expect("the fixture places a house")
            .clone();
        second.id = "house_0002".to_owned();
        second.pose = record("copy", second.pose.xz() + Vec2::X * 30.0, 0.0).pose;
        manifest.instances.push(second);
        let (mut app, _) = spawned(&manifest, true, false);
        let world = app.world_mut();
        let drawn: Vec<(AssetId<Mesh>, AssetId<ConstructionMaterial>)> = world
            .query_filtered::<(&Mesh3d, &MeshMaterial3d<ConstructionMaterial>), Without<ChildOf>>()
            .iter(world)
            .map(|(mesh, material)| (mesh.id(), material.id()))
            .collect();
        assert_eq!(drawn.len(), 2, "both graybox houses draw");
        assert_eq!(drawn[0], drawn[1], "one mesh and one material for both");
        assert_eq!(
            world.resource::<Assets<ConstructionMaterial>>().len(),
            1,
            "one construction material in the world",
        );
    }

    /// A HOUSE STANDS WITH ITS WINDOWS, AND ALL THAT IS DRAWN OF IT KNOWS ITS NUMBER: by that its walls are
    /// washed and worn as no neighbour's are (`construction_coat.wesl`). Mutants: nothing hung; a tag left out,
    /// or every house the first.
    #[test]
    fn a_house_stands_with_its_windows_and_its_number() {
        let manifest = crate::map::tests::construction_fixture_with("town_house");
        let (mut app, _) = spawned(&manifest, true, false);
        let world = app.world_mut();
        let mut panes =
            world.query_filtered::<&ChildOf, With<MeshMaterial3d<joinery::GlassMaterial>>>();
        let glazed = panes.single(world).expect("one house has windows").parent();
        let mut surfaces = world
            .query_filtered::<(&ChildOf, Option<&MeshTag>), With<MeshMaterial3d<ConstructionMaterial>>>();
        let mut drawn = 0;
        for (root, tag) in surfaces.iter(world) {
            let instance =
                (world.get::<MapInstance>(root.parent())).expect("a construction's root");
            assert_eq!(
                tag.map(|tag| tag.value),
                Some(instance.ordinal.into()),
                "{}",
                instance.id
            );
            drawn += usize::from(root.parent() == glazed);
        }
        assert_eq!(drawn, 2, "the house and its windows' wood");
    }

    /// EACH CONSTRUCTION STANDS IN WHAT ITS KIND WEARS ([`crate::construction::view::Look::worn_by`]): a
    /// kind that brings nothing in the shared surface, two that bring the same in one material, so they
    /// batch, and two that differ in two. The player relies on it: in the shared surface every kite of a
    /// crown is a solid leaf, and in another kind's it wears that kind's bark. Each drawn in limbs, and no
    /// other, has a far shape to draw. The crowns are fixture data.
    #[test]
    fn a_construction_stands_in_what_its_kind_wears() {
        use crate::construction::view::tests::grow_twigs;
        use crate::construction::view::{Look, View};
        use crate::construction_surface::tests::brought;
        let root = std::env::temp_dir().join(format!("overmatch-twigs-{}", std::process::id()));
        let one = brought(&root, "one", (1.0, 1.0), Some(0.5));
        let other = brought(&root, "other", (1.0, 2.0), Some(0.5));
        for (house, fir, own) in [
            (Some(&one), None, 1),
            (Some(&one), Some(&one), 1),
            (Some(&one), Some(&other), 2),
        ] {
            let mut manifest = construction_fixture_manifest();
            for (id, brings) in [("house_1", house), ("fir_1", fir)] {
                if let Some(brings) = brings {
                    grow_twigs(&mut manifest.constructions, id, brings);
                }
            }
            let (mut app, _) = spawned_from(root.clone(), &manifest, true, false);
            let mut views = app
                .world_mut()
                .query_filtered::<&MeshMaterial3d<ConstructionMaterial>, With<View>>();
            let world = app.world();
            let shared = &world.resource::<Look>().surface;
            let worn: Vec<_> = views.iter(world).map(|material| &material.0).collect();
            assert_eq!(worn.len(), 2, "the fixture map places a house and a fir");
            assert_eq!(worn[0] == worn[1], house == fir);
            let bare = worn.iter().filter(|material| **material == shared);
            assert_eq!(bare.count(), usize::from(fir.is_none()));
            let materials = world.resource::<Assets<ConstructionMaterial>>();
            assert_eq!(
                materials.len(),
                1 + own,
                "the shared one, and a kind's each"
            );
            let world = app.world_mut();
            let mut shaped = world.query_filtered::<&Shapes, With<View>>();
            assert_eq!(
                shaped.iter(world).count(),
                [house, fir].iter().flatten().count(),
                "a far shape for each drawn in limbs"
            );
        }
        std::fs::remove_dir_all(&root).expect("the fixture folder");
    }

    /// Belt contacts read a graybox's authored material pair and rigid rolling law, independently
    /// of the soil below it. Testing only Avian's coefficient would miss FieldSurface exclusion.
    #[test]
    fn a_graybox_belt_contact_reads_its_substance_instead_of_underlying_soil() {
        use crate::track::contact::forces::{
            ForceParams, GripElements, GripParams, SideInput, SideState, TravelField, read,
            rigid_rolling_resistance, rolling_reference_kpa,
        };
        use crate::track::contact::rubble::{PieceData, RubbleBodies, RubbleQuery};
        use bevy::ecs::system::RunSystemOnce;
        use bevy::math::Affine3A;
        let manifest = construction_fixture_manifest();
        let (mut app, _) = spawned(&manifest, false, true);
        app.finish();
        app.cleanup();
        app.update();
        app.update();
        let (entity, block) = app
            .world_mut()
            .query_filtered::<(Entity, &Transform), With<ScatterProxy>>()
            .single(app.world())
            .map(|(e, t)| (e, *t))
            .unwrap();
        let expected = manifest
            .prototypes
            .values()
            .find_map(|prototype| match prototype {
                Prototype::Block { substance, .. } => Some(
                    crate::substances::SubstanceRegistry::shipped_static()
                        .contact_friction(substance)
                        .unwrap(),
                ),
                _ => None,
            })
            .expect("the fixture declares the graybox's substance");
        let top = block.translation + block.rotation * Vec3::Y * (block.scale.y / 2.0);
        let grid = sloped_grid();
        app.world_mut()
            .run_system_once(move |rubble: RubbleQuery, bodies: Query<PieceData>| {
                let near = rubble.near(top, 2.0); // Fixture: encloses the pad and its box top.
                assert!(
                    near.contains(&entity),
                    "graybox colliders must enter belt support queries"
                );
                let pieces = RubbleBodies::gather(&rubble, &near, &bodies);
                // Fixture pad: 0.4 m long, 0.2 m wide, resting 5 mm inside the support envelope.
                let loop_pts = [
                    Vec2::new(-0.2, 0.02),
                    Vec2::new(0.2, 0.02),
                    Vec2::new(0.2, 1.02),
                    Vec2::new(-0.2, 1.02),
                    Vec2::new(-0.2, 0.02),
                ];
                let input = SideInput {
                    loop_pts: &loop_pts,
                    count: 24,
                    plane_x: 0.0,
                    columns: [(-0.1, 0.25), (0.0, 0.5), (0.1, 0.25)].into(),
                    // Fixture: a sprung pad; a zero-travel face leaves contact to its rigid collider.
                    travel: TravelField {
                        knots: &[(0.0, 0.1)],
                    },
                };
                let track = crate::substances::contact_friction(0.7); // Fixture material coefficient.
                let params = ForceParams {
                    face_offset: 0.025,
                    free_travel: 0.0,
                    support_stiffness_per_m: 2.0e6,
                    support_damping_per_m: 1.0e5,
                    engage_depth: 0.002,
                    probe_reach: crate::track::contact::forces::PROBE_REACH,
                    grip: Some(GripParams {
                        track,
                        nominal_pressure_kpa: rolling_reference_kpa(),
                        side_weight: 100_000.0,
                        belt_weight: 10_000.0,
                        hull_coupling: 1.0, // Fixture point-mass hull.
                    }),
                };
                let pair = track.combine(expected).dynamic_coefficient;
                for soil in [0.01, 0.99] {
                    // Fixture: two soils that differ from the solid pair.
                    let field = crate::track::oracle::BlockField::default()
                        .with_height(Some(grid.clone()))
                        .with_ground(Some(crate::ground_field::GroundField::uniform(
                            crate::ground_field::ContactGround {
                                grip: soil,
                                rolling_resistance: soil,
                                elastic_length_m: 0.010,
                            },
                        )));
                    let report = read(
                        &input,
                        SideState::default(),
                        Affine3A::from_rotation_translation(block.rotation, top),
                        &params,
                        &field,
                        &pieces,
                    )
                    .settle(
                        crate::sim_tick::SIM_STEP.dt(),
                        |_| block.rotation * Vec3::Z,
                        &mut GripElements::for_stations(24, 3),
                    );
                    assert!(
                        !report.contacts.is_empty(),
                        "the fixture pad bears on the graybox"
                    );
                    for contact in report.contacts {
                        assert_eq!(contact.collider, Some(entity));
                        assert_eq!(contact.mu, pair);
                        let rolling = contact.rolling_force.length() / contact.load;
                        assert!((rolling - rigid_rolling_resistance()).abs() < 1e-6);
                    }
                }
            })
            .unwrap();
    }

    /// The game's environment destruction model must build complete simulation state without a
    /// renderer. Map spawning and the contact laws rely on one common body per construction,
    /// one collider per source element, and no construction in the immutable terrain field.
    #[test]
    fn spawn_builds_complete_constructions_without_view_assets() {
        let manifest = construction_fixture_manifest();
        let (mut app, obstacles) = spawned(&manifest, false, false);
        let world = app.world_mut();
        let mut expected_elements = 0;
        let mut expected_bodies = 0;
        for instance in &manifest.instances {
            if let Prototype::Construction { asset } = &manifest.prototypes[&instance.prototype] {
                let kind = manifest.constructions.get(asset).unwrap();
                expected_elements += kind.asset.elements.len();
                expected_bodies += 1;
            }
        }
        let proxies = manifest.instances.len() - expected_bodies;
        assert_eq!(obstacles.len(), manifest.instances.len());
        assert_eq!(
            world.query::<&RigidBody>().iter(world).count(),
            manifest.instances.len()
        );
        let mut identities: Vec<_> = world
            .query::<&MapInstance>()
            .iter(world)
            .map(|instance| (instance.id.clone(), instance.ordinal))
            .collect();
        identities.sort();
        assert_eq!(identities.len(), manifest.instances.len());
        assert!(
            identities
                .iter()
                .enumerate()
                .all(|(k, (_, ordinal))| usize::from(*ordinal) == k)
        );
        let roots: Vec<_> = world
            .query::<(&MapInstance, &Breakage)>()
            .iter(world)
            .collect();
        assert_eq!(roots.len(), expected_bodies);
        for (identity, body) in roots {
            assert_eq!(body.construction, identity.ordinal);
            assert_eq!(
                body.live.state.pool,
                body.live
                    .structure
                    .chunks
                    .iter()
                    .map(crate::construction::fracture::full_pool)
                    .collect::<Vec<_>>()
            );
        }
        assert_eq!(
            world
                .query_filtered::<Entity, (With<crate::construction::Element>, With<Collider>)>()
                .iter(world)
                .count(),
            expected_elements
        );
        assert_eq!(
            world.query::<&Collider>().iter(world).count(),
            expected_elements + proxies
        );
        assert_eq!(
            world
                .query_filtered::<Entity, (With<ScatterProxy>, With<Collider>)>()
                .iter(world)
                .count(),
            proxies,
            "the surface-evidence cast sees every graybox proxy",
        );
        assert_eq!(world.query::<&Mesh3d>().iter(world).count(), 0);
    }

    /// A LATER BATTLE SOLVES NO REST STATE: what stands on the map again is what loading sited, so
    /// players wait for no construction's law at a Battle's start. Fixture: a tree on ground rising one in
    /// five, which no kind's level state fits. A mutant that sites at the boundary holds a structure of
    /// its own.
    #[test]
    fn a_later_battle_stands_the_constructions_that_loading_sited() {
        let mut manifest = construction_fixture_manifest();
        manifest
            .instances
            .retain(|record| record.prototype == "fir");
        let samples: Vec<f32> = (0..81).map(|k| (k % 9) as f32 * 25.0).collect();
        let steep = HeightGrid::new(samples.into(), 9, crate::terrain_grid::FIXTURE_EXTENT);
        let mut world = World::new();
        let mut meshes = Assets::<Mesh>::default();
        spawn(&mut world.commands(), &mut meshes, &manifest, &steep, None);
        world.flush();
        world.run_system_cached(reconstruct).unwrap();
        let standing: Vec<&Breakage> = world.query::<&Breakage>().iter(&world).collect();
        let [first, later] = standing[..] else {
            panic!("one tree a Battle, not {}", standing.len());
        };
        let same =
            |a: &Breakage, b: &std::sync::Arc<_>| std::sync::Arc::ptr_eq(&a.live.structure, b);
        assert!(!same(first, &first.kind.structure), "fixture: a slope");
        assert!(same(later, &first.live.structure));
    }

    /// The fixture map with a second instance of each construction it places.
    fn doubled_manifest() -> MapManifest {
        let mut manifest = construction_fixture_manifest();
        let originals = manifest.instances.clone();
        for mut second in originals {
            if matches!(
                &manifest.prototypes[&second.prototype],
                Prototype::Construction { .. }
            ) {
                second.id.push_str("_copy");
                second.pose = record("copy", second.pose.xz() + Vec2::X * 30.0, 0.0).pose; // Fixture separation.
                manifest.instances.push(second);
            }
        }
        manifest
    }

    /// ONE COMPUTED HULL PER ELEMENT OF A KIND, however many instances stand. A joining player and the
    /// server at every Battle wait for this spawn: a hull computed per instance is computed again for
    /// every tree and house on the map. The copy a turned instance scales from it is Avian's
    /// (`hulls::posed`), and no part of this.
    #[test]
    fn instances_of_a_kind_share_its_element_hulls() {
        let (mut app, _) = spawned(&doubled_manifest(), false, false);
        let world = app.world_mut();
        let mut query = world.query::<(&ChildOf, &crate::construction::Element, &Collider)>();
        let mut hulls: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (parent, element, collider) in query.iter(world) {
            let body = world
                .get::<Breakage>(parent.parent())
                .expect("an element's parent is its construction");
            hulls
                .entry((&body.kind.asset.id, element.0))
                .or_default()
                .push(&collider.shape().0);
        }
        assert!(!hulls.is_empty());
        for (element, hulls) in hulls {
            assert!(hulls.len() > 1, "{element:?} stands once");
            assert!(
                hulls
                    .windows(2)
                    .all(|pair| std::sync::Arc::ptr_eq(pair[0], pair[1])),
                "{element:?} has a hull of its own per instance"
            );
        }
    }

    /// The game's environment destruction view shares a mesh per admitted kind, its crown included, and
    /// one surface material among the kinds that bring none and among those that bring the same. Each view
    /// and physical root keeps the authored geometry.
    #[test]
    fn drawing_shares_each_constructions_authored_mesh() {
        let manifest = doubled_manifest();
        let (mut app, _) = spawned(&manifest, true, false);
        let world = app.world_mut();
        let views: Vec<_> = world
            .query_filtered::<(
                &ChildOf,
                &Transform,
                &Mesh3d,
                &MeshMaterial3d<ConstructionMaterial>,
            ), With<crate::construction::view::View>>()
            .iter(world)
            .map(|(parent, transform, mesh, material)| {
                (parent.parent(), transform.scale, mesh.id(), material.id())
            })
            .collect();
        let mut by_kind: BTreeMap<String, Vec<_>> = BTreeMap::new();
        for (root, scale, mesh, material) in views {
            let body = world.get::<Breakage>(root).unwrap();
            assert_eq!(scale, Vec3::ONE);
            assert_eq!(world.get::<Transform>(root).unwrap().scale, Vec3::ONE);
            by_kind
                .entry(body.kind.asset.id.clone())
                .or_default()
                .push((scale.x, mesh, material));
        }
        let expected_kinds: std::collections::BTreeSet<_> = manifest
            .prototypes
            .values()
            .filter_map(|prototype| match prototype {
                Prototype::Construction { asset } => Some(asset),
                _ => None,
            })
            .collect();
        assert_eq!(by_kind.len(), expected_kinds.len());
        for views in by_kind.values_mut() {
            views.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert_eq!(views.len(), 2);
            assert!(views.iter().all(|view| view.0 == 1.0));
            assert_eq!(views[0].1, views[1].1);
            assert_eq!(views[0].2, views[1].2);
        }
        let brought: BTreeSet<_> = (manifest.constructions.kinds())
            .filter_map(|kind| kind.dressing().brings())
            .collect();
        assert_eq!(
            world.resource::<Assets<ConstructionMaterial>>().len(),
            1 + brought.len(),
            "the shared surface, and one for each brought"
        );
    }
}
