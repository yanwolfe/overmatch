//! Battlefield construction and ground queries shared by aiming and the camera.
//! Best practice: simulation comes from map root data; client sky construction belongs to `sky`.
//! See `.agents/docs/design/map-surroundings.md` for map asset ownership.

use avian3d::prelude::{
    Collider, CollisionLayers, LayerMask, RigidBody, ShapeCastConfig, ShapeHitData, SpatialQuery,
    SpatialQueryFilter,
};
use bevy::prelude::*;
use bevy::tasks::{ComputeTaskPool, TaskPool};

mod boundary;
pub(crate) mod relight;
/// Identifies the boundary data as this collider's material source; contact laws use no tag.
#[derive(Component)]
pub(crate) struct BoundaryWall;

use crate::Layer;
use crate::assets::PresentationLoads;
use crate::fill::ShownFill;

/// The world's construction generation. Streamed environment pieces belong to exactly this
/// generation; consumers must not resolve an older piece against a newly constructed map.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct WorldGeneration(pub(crate) u32);

/// The generation selected for local construction. `None` before a client receives its authority
/// Battle or between links. Offline presentation starts at the initial generation; authority
/// publication carries its generation separately in a nonempty type.
#[derive(Resource)]
pub(crate) struct CurrentWorld(pub(crate) Option<WorldGeneration>);

impl Default for CurrentWorld {
    fn default() -> Self {
        Self(Some(WorldGeneration::default()))
    }
}

impl Default for WorldGeneration {
    fn default() -> Self {
        Self(1)
    }
}

/// Replace mutable environment entities with the startup construction. Terrain, its immutable
/// height samples and field, the sky and shared asset handles survive. Map roots and released
/// construction bodies own disjoint entity subtrees.
pub(crate) fn reconstruct(world: &mut World) {
    let roots: Vec<Entity> = world
        .query_filtered::<Entity, Or<(
            With<crate::scatter::MapInstance>,
            With<crate::debris::DebrisPiece>,
        )>>()
        .iter(world)
        .collect();
    for root in roots {
        assert!(
            world.despawn(root),
            "environment roots have disjoint ownership"
        );
    }
    crate::fill::reconstruct(world);
    if let Some(mut record) = world.get_resource_mut::<crate::construction::breakage::Record>() {
        *record = crate::construction::breakage::Record {
            generation: record.generation.wrapping_add(1),
            ..default()
        };
    }
    world
        .run_system_cached(crate::scatter::reconstruct)
        .expect("the startup scatter recipe remains available for world construction");
    crate::track_prints::reconstruct(world);
    crate::vfx::reconstruct_world(world);
}

/// The world's static terrain as DATA (track architecture §5): every terrain block in authoring
/// form — a unit cube posed/scaled by its Transform (the Avian collider idiom). Colliders are
/// spawned FROM this list, and the track module's analytic `BlockField` is built from the SAME
/// list, so the two representations cannot drift. `revision` bumps whenever the set changes
/// (map load; future streaming/destruction) so consumers know to rebuild and reseed.
#[derive(Resource)]
pub struct TerrainMap {
    pub revision: u64,
    pub blocks: Vec<Transform>,
}

/// A rectangle of ground in world XZ, turned about its middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footprint {
    middle: Vec2,
    half: Vec2,
    /// From the world's axes onto the rectangle's own.
    turn: Rot2,
}

impl Footprint {
    /// The box along the world's axes that holds it.
    pub(crate) fn bounds(&self) -> Rect {
        let (sin, cos) = (self.turn.sin.abs(), self.turn.cos.abs());
        let half = Vec2::new(
            cos * self.half.x + sin * self.half.y,
            sin * self.half.x + cos * self.half.y,
        );
        Rect::from_center_half_size(self.middle, half)
    }

    /// How far from `from` along `way` lies its outline grown by `margin` on every side, m; `None`
    /// where the line misses it or has it behind.
    pub(crate) fn met(&self, from: Vec2, way: Dir2, margin: f32) -> Option<f32> {
        let from = self.turn * (from - self.middle);
        bevy::shape::RayCast2d::new(from, self.turn * way, f32::INFINITY)
            .aabb_intersection_at(&bevy::shape::Aabb2d::new(Vec2::ZERO, self.half + margin))
    }
}

impl From<Rect> for Footprint {
    fn from(rect: Rect) -> Self {
        Self {
            middle: rect.center(),
            half: rect.half_size(),
            turn: Rot2::IDENTITY,
        }
    }
}

/// What stands on the map: the footprint of each terrain block and each construction
/// (`crate::construction::footprint`) that stands on it, and the water of its ponds
/// (`crate::ponds::footprints`). Spawn avoidance (`net::server`) keeps a new tank off them, and a
/// scripted hull's run-up ends at them (`net::harness`). [`spawn_environment`] makes them as it
/// builds the map, and nothing changes them after: a construction that comes down keeps its ground,
/// and the next Battle stands it up there again.
#[derive(Resource, Default)]
pub struct SpawnObstacles(pub Vec<Footprint>);

impl SpawnObstacles {
    /// Those of `blocks`, in the [`TerrainMap`] encoding, that stand on the ground of `height`, y = 0
    /// without one.
    pub(crate) fn standing<'a>(
        blocks: impl IntoIterator<Item = &'a Transform>,
        height: Option<&crate::terrain_grid::HeightGrid>,
    ) -> Self {
        Self(
            (blocks.into_iter())
                .filter_map(|block| block_footprint(block, height))
                .collect(),
        )
    }
}

/// The XZ footprint of a terrain block that stands on the map, or `None` for a block that IS ground
/// rather than something standing on it.
///
/// That distinction is the vertical test, taken against the block's OWN ground — the surface under
/// its centre, where `scatter` projected it — so the margin is the construction's own height. A block
/// whose top does not clear that surface is drivable ground (the flat-slab world's 1500 m ground
/// block, a buried course slab) and denies nothing. Against the CANDIDATE's ground the margin
/// would instead be the roof's clearance over `spawn_pos`'s max-over-footprint sample, which the
/// shipped map cuts to 0.08 m on one house.
///
/// The footprint is the [`crate::track::oracle::TerrainBlock`] encoding the analytic track field is
/// built from (`track::terrain::build_track_field`) — the unit cube posed by the Transform — taken
/// as its box along its own heading: exact for an upright block, conservative for a tilted one.
pub(crate) fn block_footprint(
    block: &Transform,
    height: Option<&crate::terrain_grid::HeightGrid>,
) -> Option<Footprint> {
    let (yaw, ..) = block.rotation.to_euler(EulerRot::YXZ);
    let tilt = Quat::from_rotation_y(-yaw) * block.rotation;
    let (min, max) =
        crate::track::oracle::TerrainBlock::new(Vec3::ZERO, tilt, block.scale).world_aabb();
    let ground = height.map_or(0.0, |grid| {
        grid.height_at(block.translation.x, block.translation.z)
    });
    let turn = Rot2::radians(yaw);
    (block.translation.y + max.y > ground).then(|| Footprint {
        middle: block.translation.xz() + turn.inverse() * min.midpoint(max).xz(),
        half: (max - min).xz() / 2.0,
        turn,
    })
}

/// Side length of the (square) ground plane, in metres — the flat fixture world's extent
/// (`terrain_grid::FIXTURE_EXTENT`), which is what the spawn map's UV mapping and the authority's
/// spawn clamp resolve against when no heightmap decoded.
const GROUND_SIZE: f32 = crate::terrain_grid::FIXTURE_EXTENT.world_size_m;
/// Resolution: a nonzero buried thickness keeps the test-course ground a closed collision solid.
const GROUND_THICKNESS: f32 = 1.0;

pub fn plugin(app: &mut App) {
    app.init_resource::<PresentationLoads>()
        .add_systems(Update, crate::assets::report_failed_load);
    // A world with no baked field until `spawn_environment` bakes one (`terrain_shadow`).
    app.init_resource::<crate::terrain_shadow::TerrainShadow>();
    // After the frame's light and transform writes, before the render world extracts them.
    app.add_systems(
        Last,
        crate::terrain_shadow::the_sun_is_the_only_shadow_caster,
    );
    // Refused before play, in every composition that spawns a tank on this world.
    crate::terrain_grid::admit_spawn_rule();
    // Decode the heightmap FIRST (synchronous, ADR-0014), then spawn whichever world it selects:
    // the heightfield when the grid decoded, the flat slab + authored course otherwise.
    app.add_systems(
        Startup,
        (crate::terrain_grid::decode_height_grid, spawn_environment).chain(),
    );
    app.add_plugins(crate::curve::plugin);
    // The ground material `spawn_environment` builds above. Mounted here rather than in a client
    // composition because `spawn_environment` writes its asset collection on every composition:
    // the plugin's render half is behind the render app, which the dedicated server does not have.
    app.add_plugins(crate::terrain_blend::plugin);
    // The scatter constructions' material, which `spawn_environment` takes for the same reason.
    app.add_plugins(crate::construction_surface::plugin);
    app.add_plugins(crate::construction::view::joinery::plugin);
    // The terrain LOD ladder's adaptive half: the levels are generated in `spawn_environment`
    // above, and this keeps their switch distances honest as the optic toggles and the window
    // resizes. Inert until a ladder exists, so the dedicated server pays nothing.
    app.add_plugins(crate::terrain_lod::plugin);
}

/// How a surface map's bytes (a terrain, construction or tank pack's) must be interpreted at LOAD
/// time — the one texture decision that cannot be corrected downstream (the sampler hands the
/// shader whatever the GPU format says). The diffuse carries COLOUR and is authored in sRGB; the
/// normal and ARM maps carry DATA — a tangent-space direction, and three material scalars — and an
/// sRGB transfer applied to those bends every direction and every roughness value.
///
/// Still ours to state even though the maps are KTX2: bevy does NOT read the container's transfer
/// function for a UASTC payload — `is_srgb` is what picks the sRGB variant of the transcode target
/// (`Astc { channel: UnormSrgb }` / `Bc7RgbaUnormSrgb` vs the plain `Unorm` forms).
#[derive(Clone, Copy)]
pub(crate) enum MapEncoding {
    Srgb,
    Linear,
}

/// Resolution: eight taps bound sampling cost while filtering surfaces at grazing angles.
/// Mip chains are required: anisotropy chooses among mip levels rather than adding detail to a
/// single-level texture.
const SURFACE_ANISOTROPY: u16 = 8;

/// How a surface image is addressed outside `0..1`. A surface pack TILES — bevy's default clamps,
/// which would smear the first repeat of the pack across the whole map.
/// An image STRETCHED over its place exactly once (a weight mask over the world square, the Garage's
/// painted yard) must clamp instead: with repeat addressing its opposite edges would bleed into each
/// other.
#[derive(Clone, Copy)]
pub(crate) enum MapTiling {
    Repeat,
    Stretched,
}

/// The sampler a surface image is read through: [`MapTiling`] addressing, trilinear filtering
/// across the mip chain, and [`SURFACE_ANISOTROPY`] taps.
pub(crate) fn surface_sampler(tiling: MapTiling) -> bevy::image::ImageSamplerDescriptor {
    use bevy::image::{ImageAddressMode, ImageSamplerDescriptor};
    let address_mode = match tiling {
        MapTiling::Repeat => ImageAddressMode::Repeat,
        MapTiling::Stretched => ImageAddressMode::ClampToEdge,
    };
    let mut sampler = ImageSamplerDescriptor {
        address_mode_u: address_mode,
        address_mode_v: address_mode,
        // The third direction of the tank surface's noise; a flat map has none.
        address_mode_w: address_mode,
        ..ImageSamplerDescriptor::default()
    };
    // Sets the three filters to Linear as well — wgpu REQUIRES that for anisotropy > 1.
    sampler.set_anisotropic_filter(SURFACE_ANISOTROPY);
    sampler
}

/// GPU view of the one mask decode and of the hollows of `grid`'s land.
fn ground_mask_image(
    field: &crate::ground_field::GroundField,
    grid: &crate::terrain_grid::HeightGrid,
) -> Image {
    use bevy::asset::RenderAssetUsages;
    use bevy::image::ImageSampler;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let hollows = crate::terrain_blend::hollows::Hollows::of(grid);
    let (size, rgba) = field.mask_rgba(|at| hollows.stored(at));
    let mut image = Image::new(
        Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(surface_sampler(MapTiling::Stretched));
    image
}

/// Load a map of a drawn surface, which the loading screen waits for ([`PresentationLoads`]): bevy
/// draws nothing in a material that lacks an image, so without it the ground is not there, or a wall
/// or a tank stands unseen.
pub(crate) fn required_map(
    asset_server: &AssetServer,
    loads: &mut PresentationLoads,
    path: &str,
    encoding: MapEncoding,
    tiling: MapTiling,
) -> Handle<Image> {
    load_map(asset_server, loads, path, encoding, tiling, default())
}

/// [`required_map`], held in the worlds that `kept` names.
pub(crate) fn load_map(
    asset_server: &AssetServer,
    loads: &mut PresentationLoads,
    path: &str,
    encoding: MapEncoding,
    tiling: MapTiling,
    kept: bevy::asset::RenderAssetUsages,
) -> Handle<Image> {
    use bevy::image::{ImageLoaderSettings, ImageSampler};
    let is_srgb = matches!(encoding, MapEncoding::Srgb);
    let sampler = surface_sampler(tiling);
    let map = asset_server
        .load_builder()
        .with_settings(move |settings: &mut ImageLoaderSettings| {
            settings.is_srgb = is_srgb;
            settings.sampler = ImageSampler::Descriptor(sampler.clone());
            settings.asset_usage = kept;
        })
        .load(path.to_owned());
    loads.0.push((path.to_owned(), map.clone().untyped()));
    map
}

#[expect(
    clippy::too_many_arguments,
    reason = "spawns the environment: seven asset stores, terrain, map, window, sky, view profile, \
              loader, what the loading screen waits for and the ablation lever"
)]
pub(crate) fn spawn_environment(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut terrain_materials: ResMut<Assets<crate::terrain_blend::TerrainMaterial>>,
    // The scatter constructions' shared materials (`construction_surface`), and their windows'. One parameter,
    // since a system takes sixteen.
    (mut construction_materials, mut glass): (
        ResMut<Assets<crate::construction_surface::ConstructionMaterial>>,
        ResMut<Assets<crate::construction::view::joinery::GlassMaterial>>,
    ),
    // Their hole tables' store, which the shared materials bind an empty one from: the render
    // plugin's, there without a window too; the dedicated server mounts none.
    mut buffers: Option<ResMut<Assets<bevy::render::storage::ShaderBuffer>>>,
    // The track prints' two stores, which the ground's material reads (`track_prints`).
    mut images: ResMut<Assets<Image>>,
    grid: Option<Res<crate::terrain_grid::HeightGrid>>,
    ground_field: Option<Res<crate::ground_field::GroundField>>,
    // The one parse of the map's manifest (`terrain_grid::decode_height_grid` publishes it), which
    // the scatter's placement is read out of.
    manifest: Option<Res<crate::map::MapManifest>>,
    windows: Query<&Window>,
    // The one over a world that is drawn (`sky::plugin`).
    sky: Option<Res<crate::sky::Sky>>,
    // The tank ladder's own profile, or NONE on the frames before the declared view has been read
    // — which at Startup is always, so the terrain ladder spawns at its finest level and
    // `terrain_lod::adapt_ranges` writes the real thresholds on the first frame with facts.
    view: Option<Res<crate::view::ViewProfile>>,
    asset_server: Res<AssetServer>,
    mut loads: ResMut<PresentationLoads>,
    ablate: Option<Res<crate::render_cost::Ablate>>,
) {
    let mut blocks: Vec<Transform> = Vec::new();
    let sky = (!windows.is_empty())
        .then(|| *sky.expect("every composition with a window mounts `sky::plugin`"));
    if let Some(sky) = sky {
        crate::sky::spawn_sun(&mut commands, sky);
    }

    // The heightmap world: when the grid decoded, the heightfield IS the world — no flat slab,
    // no authored test course. The oracle's ground term comes from the grid; `TerrainMap` carries
    // only what stands ON it (the scatter's constructions, below), on the same revision semantics
    // `TrackField` rebuilds from.
    if let Some(grid) = grid {
        let map = manifest
            .as_deref()
            .expect("a decoded height grid comes from an admitted map");
        boundary::spawn(&mut commands, map);
        // The view layer's parry cap must reach across the map the grid actually is (ADR-0011): a
        // world wider than [`VIEW_CAST_MAX_M`]'s diagonal clips aim and camera picks at the cap
        // instead of at the ground, and the clip is invisible — the miss fallback looks like sky.
        assert!(
            VIEW_CAST_MAX_M >= grid.world_size() * std::f32::consts::SQRT_2,
            "VIEW_CAST_MAX_M ({VIEW_CAST_MAX_M} m) must cover the {} m world's diagonal",
            grid.world_size(),
        );
        commands.spawn((
            Transform::IDENTITY,
            RigidBody::Static,
            crate::terrain_grid::heightfield_collider(&grid, map.play_area.floor_m()),
            crate::track::terrain::FieldSurface,
            CollisionLayers::new([Layer::Terrain], LayerMask::ALL),
            crate::ground_types::GroundTypes::load_shipped().terrain_friction(),
        ));
        // The render mesh is view-only: windowed compositions have a primary window; the
        // dedicated server (and the headless harness) has none and must not pay for it.
        // `view_shadow` is the baked terrain shadow, made exactly where the window is.
        let mut view_shadow = None;
        if let Some(sky) = sky {
            // The ground's packs (`terrain_surface`; Poly Haven, CC0, see each pack folder's
            // `cc.txt`), one 2D array per kind of map, tiled in world space by the mesh's UVs.
            use crate::terrain_blend::PackMap;
            crate::terrain_blend::check_cut(&crate::assets::asset_root());
            let mut load = |map: PackMap, encoding| {
                required_map(
                    &asset_server,
                    &mut loads,
                    &map.asset(),
                    encoding,
                    MapTiling::Repeat,
                )
            };
            let pack_albedo = load(PackMap::Albedo, MapEncoding::Srgb);
            let pack_normal = load(PackMap::Normal, MapEncoding::Linear);
            let pack_arm = load(PackMap::Arm, MapEncoding::Linear);
            let worked = required_map(
                &asset_server,
                &mut loads,
                &crate::terrain_blend::worked_asset(),
                MapEncoding::Linear,
                MapTiling::Stretched,
            );
            // The same heightfield supplies the baked sun shadow every receiver binds, so it is
            // installed before any of their materials is made. Terrain geometry does not also cast
            // into the cascades.
            let pool = ComputeTaskPool::get_or_init(TaskPool::default);
            let shadow = crate::terrain_shadow::Baked::toward(&grid, sky.toward_sun(), pool)
                .bound(&mut images);
            commands.insert_resource(shadow.clone());
            let field = ground_field
                .as_ref()
                .expect("heightmap rendering requires the ground field decoded with its map");
            let masks = images.add(ground_mask_image(field, &grid));
            let straw = images.add(crate::terrain_blend::straw::load(
                &crate::assets::asset_root(),
            ));
            // The ground-type table every pack's print response is read from; the prints keep it
            // as a resource, the one the owner tunes live (`track_prints::tuning`).
            let ground = crate::ground_types::GroundTypes::load_shipped();
            let prints =
                crate::track_prints::lay(&mut images, field.is_the_maps(), map.extent.world_size_m);
            let material = terrain_materials.add(crate::terrain_blend::TerrainMaterial {
                base: StandardMaterial {
                    // The shader multiplies this into every pack's roughness, so 1.0 passes the maps
                    // through. No ground is metal.
                    perceptual_roughness: 1.0,
                    metallic: 0.0,
                    ..default()
                },
                extension: crate::terrain_blend::TerrainBlend {
                    ablate: ablate
                        .as_deref()
                        .map(|ablate| ablate.terrain)
                        .unwrap_or_default(),
                    params: crate::terrain_blend::params(map, &ground, sky.ground_weather()),
                    pack_albedo,
                    pack_normal,
                    pack_arm,
                    masks,
                    prints_near: prints.near.clone(),
                    prints_world: prints.world.clone(),
                    worked,
                    straw,
                    straw_lanes: default(),
                    terrain_shadow_field: shadow.field.clone(),
                    terrain_shadow: shadow.uniform,
                    contact_table: crate::contact_shade::TABLE,
                    contact_blocks: crate::contact_shade::BLOCKS,
                    contact_grid: crate::contact_shade::GRID,
                },
            });
            // The world layer spans the square the material's `print_world` lane maps it over.
            crate::track_prints::install(
                &mut commands,
                prints,
                material.clone(),
                field.as_ref().clone(),
                map.extent.world_size_m,
                ground,
            );
            info!(
                "terrain surface: masks {} at {:?}, packs {}",
                map.masks_asset(),
                map.masks_resolution,
                crate::terrain_blend::pack_census(),
            );
            // The ONE-SURFACE invariant (terrain_grid module doc): the drawn ground is built
            // from the grid's own samples with the collider's own cell diagonal — identical
            // geometry, chunked into world-space tiles (positions are absolute, transforms
            // identity) purely so bevy frustum-culls per tile.
            //
            // Each tile ships as a ladder of levels (`terrain_lod`).
            crate::terrain_lod::spawn(
                &mut commands,
                &mut meshes,
                &material,
                &grid,
                view.as_deref().copied(),
                crate::render_policy::VisualScope::BAKED_CASTER,
            );
            view_shadow = Some(shadow);
        }
        // The map's object scatter (`scatter`): proxies and bodies posed from the shipped level file
        // onto THIS grid, colliders on every composition and meshes only where there is a window.
        // Construction bounds supply spawn obstacles; belts read their solid colliders.
        // The showcase world excludes scenery in front of the item being inspected.
        let mut obstacles = Vec::new();
        if let Some(manifest) = manifest.filter(|_| !crate::lod_showcase::enabled()) {
            obstacles = crate::scatter::spawn(
                &mut commands,
                &mut meshes,
                &manifest,
                &grid,
                buffers.as_deref_mut().zip(view_shadow.as_ref()).map(
                    |(buffers, terrain_shadow)| crate::scatter::ViewAssets {
                        root: crate::assets::asset_root(),
                        server: &asset_server,
                        loads: &mut loads,
                        materials: &mut materials,
                        glass: &mut glass,
                        construction_materials: &mut construction_materials,
                        images: &images,
                        buffers,
                        terrain_shadow,
                    },
                ),
            );
        }
        let mut standing = SpawnObstacles::standing(blocks.iter().chain(&obstacles), Some(&grid));
        if (ground_field.as_deref()).is_some_and(crate::ground_field::GroundField::is_the_maps) {
            (standing.0).extend(
                crate::ponds::footprints(&grid)
                    .into_iter()
                    .map(Footprint::from),
            );
        }
        commands.insert_resource(standing);
        commands.insert_resource(TerrainMap {
            revision: 0,
            blocks,
        });
        return;
    }

    // The ground: a static slab whose top face sits at y=0.
    spawn_block(
        &mut commands,
        &mut blocks,
        meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        materials.add(Color::srgb(0.32, 0.42, 0.28)),
        Transform::from_xyz(0.0, -GROUND_THICKNESS / 2.0, 0.0).with_scale(Vec3::new(
            GROUND_SIZE,
            GROUND_THICKNESS,
            GROUND_SIZE,
        )),
    );

    // The locomotion test course — deliberate, known geometry (not a scenic map) laid out down
    // the −Z lane in front of spawn, so each obstacle isolates one track behaviour and you
    // can tell the *sim* from the *terrain*. All on the Terrain layer, so the wheel rays read it
    // identically to the ground.
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let ramp_mat = materials.add(Color::srgb(0.45, 0.38, 0.28));
    let bump_mat = materials.add(Color::srgb(0.40, 0.33, 0.24));
    spawn_test_course(&mut commands, &mut blocks, &cube, &ramp_mat, &bump_mat);
    // The course stands no constructions: every block is terrain.
    commands.insert_resource(SpawnObstacles::standing(&blocks, None));
    commands.insert_resource(TerrainMap {
        revision: 0,
        blocks,
    });
}

/// Spawn a static, unit-cube collision block scaled/posed by `transform` (the Avian idiom: a
/// `Collider::cuboid(1,1,1)` that the Transform's scale stretches), on the Terrain layer — and
/// record it in the [`TerrainMap`] block list (the single terrain data source). A block is
/// terrain, so it carries the terrain's friction ([`crate::ground_types::GroundTypes::terrain_friction`]).
fn spawn_block(
    commands: &mut Commands,
    blocks: &mut Vec<Transform>,
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    transform: Transform,
) {
    blocks.push(transform);
    commands.spawn((
        Mesh3d(mesh),
        crate::render_cost::CasterClass::Terrain,
        MeshMaterial3d(material),
        transform,
        RigidBody::Static,
        Collider::cuboid(1.0, 1.0, 1.0),
        crate::track::terrain::FieldSurface,
        CollisionLayers::new([Layer::Terrain], LayerMask::ALL),
        crate::ground_types::GroundTypes::load_shipped().terrain_friction(),
    ));
}

/// The four-obstacle locomotion course. Each obstacle is a static cuboid (or row of them) sized
/// to isolate one thing the belt contact model does. Reuses one unit-cube mesh and two
/// materials, cloned per block.
fn spawn_test_course(
    commands: &mut Commands,
    blocks: &mut Vec<Transform>,
    cube: &Handle<Mesh>,
    ramp_mat: &Handle<StandardMaterial>,
    bump_mat: &Handle<StandardMaterial>,
) {
    // 1. Graduated climbs — ramps at 10°/20°/30°, side by side, to compare pitch and find the
    //    climb limit. (With ~200 kN total thrust vs ~456 kN weight, 20° climbs but 30° stalls —
    //    gravity-along-slope exceeds thrust — so this also shows where it gives out.) Each is a
    //    slab tilted about X and sunk so its low edge's top sits ~1 m under the ground slab: the
    //    upslope crosses y=0 flush (step-free entry), the high edge a crest with a drop beyond.
    //    Low-edge top y = center_y + (thickness/2)·cosθ − (run/2)·sinθ; solve for center_y at −1 m.
    let (run, width, thick) = (10.0_f32, 10.0_f32, 2.0_f32);
    for (i, deg) in [10.0_f32, 20.0, 30.0].into_iter().enumerate() {
        let (sin, cos) = deg.to_radians().sin_cos();
        let center_y = -1.0 - (thick / 2.0) * cos + (run / 2.0) * sin;
        let x = (i as f32 - 1.0) * 14.0; // −14, 0, +14
        spawn_block(
            commands,
            blocks,
            cube.clone(),
            ramp_mat.clone(),
            Transform::from_xyz(x, center_y, -40.0)
                .with_rotation(Quat::from_rotation_x(deg.to_radians()))
                .with_scale(Vec3::new(width, thick, run)),
        );
    }

    // 2. Side-slope — a banked lane tilted about Z, driven ALONG Z so the tank is canted sideways:
    //    shows roll, lateral weight transfer, and whether it holds the face or slides off. Centred
    //    at y=0 so the banked top crosses ground near the lane centre (a roughly flush approach).
    spawn_block(
        commands,
        blocks,
        cube.clone(),
        ramp_mat.clone(),
        Transform::from_xyz(38.0, 0.0, -45.0)
            .with_rotation(Quat::from_rotation_z(18.0_f32.to_radians()))
            .with_scale(Vec3::new(16.0, 2.0, 26.0)),
    );

    // 3. Step / curb — a low box driven over: front wheels lift over the hard edge, then the rear.
    //    Single-wheel articulation against a vertical edge (top at y=0.4).
    spawn_block(
        commands,
        blocks,
        cube.clone(),
        bump_mat.clone(),
        Transform::from_xyz(0.0, 0.2, -70.0).with_scale(Vec3::new(14.0, 0.4, 4.0)),
    );

    // 4. Washboard — a row of low bumps; wheels rise and fall independently while the hull stays
    //    composed (the most legible "terrain following works" demo). Boxes approximate rounded bumps
    //    — a round profile is a later refinement.
    for i in 0..6 {
        let z = -82.0 - i as f32 * 1.6;
        spawn_block(
            commands,
            blocks,
            cube.clone(),
            bump_mat.clone(),
            Transform::from_xyz(0.0, 0.12, z).with_scale(Vec3::new(14.0, 0.25, 0.6)),
        );
    }
}

/// Resolution: cap view-only Parry traversal above the map's full horizontal diagonal.
/// `spawn_environment` checks this against the decoded extent. `aim::MAX_RANGE` separately
/// supplies the sky point when a ray meets no surface; simulation does not read this cap.
pub(crate) const VIEW_CAST_MAX_M: f32 = 2_500.0;

/// What of the terrain layer has no far side to come out at: the ground, a test course's blocks in it
/// and the map's edge.
pub(crate) type NoFarSide = Or<(
    With<crate::track::terrain::FieldSurface>,
    With<BoundaryWall>,
)>;

/// Every collider of the terrain layer that a ball of `radius` touches along `ray` within `max`, each
/// where it first does, in no order. Aim rays use `aim::aim_distance` instead, which adds the `Armor`
/// layer so the aim predicts what a shell would actually meet, tanks included. The CAST is clamped to
/// [`VIEW_CAST_MAX_M`]: nothing exists beyond the world diagonal.
pub(crate) fn terrain_met(
    spatial: &SpatialQuery,
    radius: f32,
    ray: Ray3d,
    max: f32,
) -> Vec<ShapeHitData> {
    let cast = ShapeCastConfig {
        // A ball that starts against one face of the ground may still leave it.
        ignore_origin_penetration: true,
        ..ShapeCastConfig::from_max_distance(max.min(VIEW_CAST_MAX_M))
    };
    spatial.shape_hits(
        &Collider::sphere(radius),
        ray.origin,
        Quat::IDENTITY,
        ray.direction,
        u32::MAX,
        &cast,
        &SpatialQueryFilter::from_mask(Layer::Terrain),
    )
}

/// How far a ball of `radius` goes along `ray` before it touches the shown `rubble`, which has no far
/// side either; `None` when it does not within `max`.
pub(crate) fn rubble_met(rubble: &ShownFill, radius: f32, ray: Ray3d, max: f32) -> Option<f32> {
    // The ball's lowest point alone: against rubble that rises 1 in 2 the rest of it dips an eighth
    // of `radius` in (DERIVED).
    let sole = ray.origin - Vec3::Y * radius;
    rubble.0.cast(sole, *ray.direction, max)
}

/// How far a ball of `radius` goes along `ray` before it touches the terrain ([`terrain_met`]) or the
/// shown `rubble` ([`rubble_met`]), and `max` when it touches neither (sky / above the horizon).
pub(crate) fn ground_distance(
    spatial: &SpatialQuery,
    rubble: &ShownFill,
    radius: f32,
    ray: Ray3d,
    max: f32,
) -> f32 {
    (terrain_met(spatial, radius, ray, max).iter())
        .map(|hit| hit.distance)
        .chain(rubble_met(rubble, radius, ray, max))
        .fold(max, f32::min)
}

#[cfg(test)]
pub(crate) mod tests {
    use bevy::camera::CameraProjection;
    use bevy::core_pipeline::tonemapping::TonemappingLuts;
    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::camera::{ORBIT_FAR, eye_ball, orbit_body};

    /// Fixture: how far from the middle each bank of [`banks_and_a_rut`] turns steep (m).
    const STEEP_FROM_M: f32 = 24.0;

    /// Fixture: a flat floor 16 m wide between two banks that rise 1 in 2 and, 16 m on, 3 in 2; across all
    /// of it a rut 2 m wide, its sides 1 in 2.
    pub(crate) fn banks_and_a_rut() -> (App, crate::terrain_grid::HeightGrid) {
        const NODES: u32 = 257;
        let manifest = crate::map::tests::fixture_manifest(64.0, -1.0, 2.0);
        let extent = manifest.extent;
        let place = |node: u32| {
            node as f32 / (NODES - 1) as f32 * extent.world_size_m - extent.half_extent()
        };
        let samples: Vec<f32> = (0..NODES * NODES)
            .map(|index| (place(index % NODES), place(index / NODES)))
            .map(|(x, z)| {
                let bank = 0.5 * (x.abs() - 8.0).max(0.0) + (x.abs() - STEEP_FROM_M).max(0.0);
                let rut = 0.5 * (1.0 - (z - 6.0).abs()).max(0.0);
                bank - rut
            })
            .collect();
        let grid = crate::terrain_grid::HeightGrid::new(samples.into(), NODES, extent);
        let app = boundary::tests::world_on(manifest, grid.clone(), false);
        (app, grid)
    }

    /// The picture begins at the near plane, so ground between it and the eye is not drawn, and the
    /// player sees the sky under it. Pulled in over flat ground, up, down and along banks and across a
    /// rut, the whole near plane stays above the ground, and the eye goes as near the ground as that
    /// allows. A pivot against the floor leaves the camera free to go up. Mutants: the eye cast as a
    /// point; a ball of the near distance alone, or blind to the window's shape, which a wide window
    /// along the steep bank shows; a cast that stops where it starts.
    #[test]
    fn the_eye_pulled_in_by_the_ground_looks_from_above_it() {
        let (mut app, grid) = banks_and_a_rut();

        for aspect_ratio in [16.0 / 9.0, 32.0 / 9.0] {
            let lens = PerspectiveProjection {
                aspect_ratio,
                ..default()
            };
            let radius = eye_ball(&lens);
            let body = |app: &mut App, pivot: Vec3, look: Quat| {
                let forward = Dir3::new(look * Vec3::NEG_Z).unwrap();
                app.world_mut()
                    .run_system_once(move |spatial: SpatialQuery| {
                        orbit_body(pivot, forward, ORBIT_FAR, |ray, max| {
                            ground_distance(&spatial, &ShownFill::default(), radius, ray, max)
                        })
                    })
                    .unwrap()
            };
            let mut pulled_in = 0;
            // Pivots over the floor, on each bank, on the steep and before the rut.
            for (x, z) in [
                (0.0, -8.0),
                (-14.0, -8.0),
                (14.0, -8.0),
                (32.0, -8.0),
                (0.5, 2.0),
            ] {
                let pivot = Vec3::new(x, grid.height_at(x, z) + 1.5, z);
                for turn in 0..24_u8 {
                    for up_deg in [5.0_f32, 20.0, 35.0, 60.0, 85.0] {
                        let yaw = f32::from(turn) * 15_f32.to_radians();
                        let look = Quat::from_euler(EulerRot::YXZ, yaw, up_deg.to_radians(), 0.0);
                        let eye = body(&mut app, pivot, look);
                        let case = format!(
                            "{aspect_ratio}, from ({x}, {z}), turned {yaw}, looking up {up_deg}"
                        );
                        for corner in &lens.get_frustum_corners(-lens.near, -lens.far)[..4] {
                            let corner = eye + look * Vec3::from(*corner);
                            let above = corner.y - grid.height_at(corner.x, corner.z);
                            // Slack: the cast's own tolerance.
                            assert!(above > -1e-3, "{case}: a corner stands at {above}");
                        }
                        if eye.distance(pivot) < ORBIT_FAR {
                            pulled_in += 1;
                            let height = eye.y - grid.height_at(eye.x, eye.z);
                            // Straight down from a ball that touches the rut's side on the bank, the
                            // steepest ground there.
                            let bank = if eye.x.abs() + radius > STEEP_FROM_M {
                                1.5
                            } else {
                                0.5
                            };
                            let most = radius * Vec3::new(bank, 1.0, 0.5).length();
                            assert!(height < 1.02 * most, "{case}: the eye stands at {height}");
                        }
                    }
                }
            }
            assert!(pulled_in > 100, "the ground pulls in {pulled_in} views");

            // Against the floor, looking down.
            let pivot = Vec3::new(0.0, radius / 2.0, -8.0);
            let eye = body(&mut app, pivot, Quat::from_rotation_x(-0.6));
            assert!((eye.distance(pivot) - ORBIT_FAR).abs() < 1e-3, "{eye}");
        }
    }

    /// The dedicated server shares the world installer but must construct no client sky.
    /// Clients with a window still require the sun.
    #[test]
    fn the_sun_is_constructed_only_for_windowed_worlds() {
        for windowed in [false, true] {
            let mut app = crate::headless_test::headless_shell();
            app.insert_resource(crate::terrain_grid::ForceFlatWorld)
                .add_plugins(plugin);
            if windowed {
                app.add_plugins(crate::sky::plugin);
                app.world_mut().spawn(Window {
                    visible: false,
                    ..default()
                });
            }
            crate::headless_test::finish_plugins(&mut app);
            app.world_mut().run_schedule(Startup);
            let world = app.world_mut();
            assert_eq!(
                world.query::<&DirectionalLight>().iter(world).count(),
                usize::from(windowed),
            );
        }
    }

    /// Spawn avoidance (`net::server`) relies on it: whatever the map stands up is an obstacle where it
    /// stands, and a test course's blocks are. A world that left
    /// them out would build a tank into a house.
    #[test]
    fn whatever_the_map_stands_up_is_an_obstacle_to_a_spawn() {
        let build = |world: fn(&mut App)| {
            let mut app = crate::headless_test::headless_shell();
            world(&mut app);
            app.add_plugins(plugin);
            crate::headless_test::finish_plugins(&mut app);
            app.world_mut().run_schedule(Startup);
            app
        };
        let map = build(|app| {
            let manifest = crate::map::tests::construction_fixture_manifest();
            let flat =
                crate::terrain_grid::HeightGrid::new(vec![0.0; 81].into(), 9, manifest.extent);
            app.insert_resource(manifest).insert_resource(flat);
        });
        let obstacles = &map.world().resource::<SpawnObstacles>().0;
        let instances = &map.world().resource::<crate::map::MapManifest>().instances;
        assert_eq!(obstacles.len(), instances.len());
        for instance in instances {
            let at = instance.pose.xz();
            assert!(
                (obstacles.iter()).any(|footprint| footprint.bounds().contains(at)),
                "{} stands at {at}",
                instance.id
            );
        }
        let course = build(|app| {
            app.insert_resource(crate::terrain_grid::ForceFlatWorld);
        });
        let obstacles = &course.world().resource::<SpawnObstacles>().0;
        assert!(
            !obstacles.is_empty(),
            "the course's blocks stand on its slab"
        );
        assert!(
            obstacles
                .iter()
                .all(|footprint| footprint.bounds().size().max_element() < GROUND_SIZE),
            "the slab is the ground itself"
        );
    }

    /// The production world installer with a component-only Window and no winit or GPU, after
    /// `Startup`, and its ground.
    /// FIXTURE: a 2x2 asymmetric mask over a small grid, flat but for a trench under the mask's first
    /// column, without map instances.
    fn installed() -> (App, crate::ground_field::GroundField) {
        let mut app = crate::headless_test::headless_shell();
        let mut manifest = crate::map::load(&crate::assets::asset_root());
        manifest.instances.clear();
        manifest.extent.world_size_m = 64.0;
        let heights: Vec<f32> = (0..81)
            .map(|node| if node % 9 == 2 { -1.0 } else { 0.0 })
            .collect();
        let grid = crate::terrain_grid::HeightGrid::new(heights.into(), 9, manifest.extent);
        let field = crate::ground_field::GroundField::fixture_mask(
            UVec2::splat(2),
            64.0,
            vec![Vec3::X, Vec3::Y, Vec3::Z, Vec3::ZERO],
        );
        let expected = field.clone();
        app.insert_resource(manifest)
            .insert_resource(grid)
            .add_plugins((plugin, crate::sky::plugin))
            .add_systems(
                Startup,
                (move |mut commands: Commands| {
                    commands.insert_resource(field.clone());
                })
                .after(crate::terrain_grid::decode_height_grid)
                .before(spawn_environment),
            );
        app.world_mut().spawn(Window {
            visible: false,
            ..default()
        });
        crate::headless_test::finish_plugins(&mut app);
        app.world_mut().run_schedule(Startup);
        (app, expected)
    }

    /// The loading screen waits for every map the ground and the constructions' shared material wear, and for
    /// the table of the screen's curve ([`PresentationLoads`]). The player relies on it: a map left out is a
    /// match with no ground, or with walls that cannot be seen, until it has loaded, and a table that nobody
    /// lays is a match in Bevy's colours. What a kind brings itself is held by
    /// `construction_surface`'s `a_kind_wears_its_own_bark_and_twigs`.
    #[test]
    fn the_loading_screen_waits_for_every_map_the_world_wears() {
        let (app, _) = installed();
        let world = app.world();
        let grounds = world.resource::<Assets<crate::terrain_blend::TerrainMaterial>>();
        let constructions =
            world.resource::<Assets<crate::construction_surface::ConstructionMaterial>>();
        let (_, ground) = grounds.iter().next().expect("the ground's material");
        let packs = &ground.extension;
        let ground = [
            &packs.pack_albedo,
            &packs.pack_normal,
            &packs.pack_arm,
            &packs.worked,
        ];
        assert!(!constructions.is_empty(), "the walls have a material");
        let walls = (constructions.iter()).flat_map(|(_, wall)| {
            let layers = &wall.extension;
            [&layers.albedo, &layers.normal, &layers.arm]
        });
        let sheets = world.resource::<crate::construction_surface::Sheets>();
        let curve = &world.resource::<TonemappingLuts>().agx;
        let worn = ground
            .into_iter()
            .chain(walls)
            .chain(sheets.read())
            .chain([curve]);
        let loads = &world.resource::<PresentationLoads>().0;
        for map in worn {
            assert!(
                loads.iter().any(|(_, load)| *load == map.clone().untyped()),
                "nothing waits for {:?}",
                map.path()
            );
        }
    }

    /// The rendered material and PrintDepths must receive the exact simulation mask, and the material the
    /// hollows of the land it is laid on with it.
    #[test]
    fn world_installation_shares_the_simulation_mask_with_material_and_prints() {
        let (app, expected) = installed();
        let materials = app
            .world()
            .resource::<Assets<crate::terrain_blend::TerrainMaterial>>();
        let (_, material) = materials
            .iter()
            .next()
            .expect("the world installer builds a terrain material");
        let images = app.world().resource::<Assets<Image>>();
        let image = images
            .get(&material.extension.masks)
            .expect("the material's mask image is installed");
        let grid = app.world().resource::<crate::terrain_grid::HeightGrid>();
        let hollows = crate::terrain_blend::hollows::Hollows::of(grid);
        let trench = hollows.stored(Vec2::splat(-16.0));
        assert_ne!(trench, crate::terrain_blend::hollows::LEVEL);
        let (size, bytes) = expected.mask_rgba(|at| hollows.stored(at));
        assert_eq!(image.texture_descriptor.size.width, size.x);
        assert_eq!(image.texture_descriptor.size.height, size.y);
        assert_eq!(image.data.as_ref().unwrap(), &bytes);
        let depths = app.world().resource::<crate::track_prints::PrintDepths>();
        for at in [
            Vec2::new(-16.0, -16.0),
            Vec2::new(16.0, -16.0),
            Vec2::new(-16.0, 16.0),
            Vec2::new(16.0, 16.0),
        ] {
            assert_eq!(depths.ground_weights(at), expected.weights_at(at));
        }
    }
}
