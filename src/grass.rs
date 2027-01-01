//! Last year's straw, standing on the map's grass, tall tufts and short ones, each as far off as its
//! `ends_m` in `assets/terrain/tufts.ron`. Farther off, and through the sight, whose narrow picture shows a
//! field from far away, the ground paints it (`shaders/far_straw.wesl`).
//!
//! View only (ADR-0014): the client's roots mount [`plugin`], and nothing of the game reads a tuft. Where it
//! stands is the map's picture of it ([`crate::terrain_blend::straw`]) and what that stands for
//! (`derived/straw.ron`), and only on ground that grows straw; how it looks is one for every map ([`look`]).
//!
//! The map's tufts are made once, as it loads ([`table`]): a record of 16 bytes each, in piles of one sort on
//! one tile. The vertex shader does the rest ([`draw`]): it thins them out with distance, tuft by tuft, by
//! one law ([`look::Thinning`]), leans and colours them, and lays flat what stands where a track has been, by
//! the prints' world layer. That layer forgets nothing, so what a track pressed stays down until the next
//! Battle. [`follow_eye`] only decides which piles may hold a tuft that stands.

use std::collections::HashMap;
use std::time::Instant;

use bevy::asset::{AssetEventSystems, RenderAssetUsages};
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::{NoAutoAabb, VisibilitySystems};
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use bevy::render::storage::ShaderBuffer;
use bevy::tasks::{ComputeTaskPool, TaskPool};

use crate::camera::GunnerCameraPlaced;
use crate::ground_field::GroundField;
use crate::ground_types::GroundTypes;
use crate::map::MapManifest;
use crate::near_blur::Pupil;
use crate::render_policy::{ScopeResolution, VisualScope};
use crate::sky::{GroundWeather, Sky};
use crate::terrain_blend::{GroundFromAfar, TerrainMaterial};
use crate::terrain_grid::HeightGrid;
use crate::terrain_shadow::TerrainShadow;
use crate::view::PlayerView;
use crate::warm_up;

mod draw;
mod look;
mod table;
pub(crate) use draw::TuftMaterial;
use draw::{Cut, TuftLanes, Tufts};
pub(crate) use look::StrawLanes;
use look::{Look, Says};
use table::{Land, Pile, Piles, Sort, Table};

/// Resolution: the eye's way, m, between two looks at which piles may hold a tuft that stands. A longer one
/// looks less often and draws more that have shrunk to nothing.
const STEP_M: f32 = 1.0;

pub(crate) fn plugin(app: &mut App) {
    // The tufts bind the terrain shadow and the prints, so they are made after the world's.
    app.add_plugins(MaterialPlugin::<TuftMaterial>::default())
        .add_systems(
            Startup,
            read.pipe(stand).after(crate::world::spawn_environment),
        )
        .add_systems(
            PostUpdate,
            // It reads the eye this frame is drawn from, and what it changes is drawn in this frame.
            follow_eye
                .run_if(resource_exists::<Grass>)
                .run_if(any_with_component::<PlayerView>)
                .after(TransformSystems::Propagate)
                .after(GunnerCameraPlaced)
                .before(VisibilitySystems::VisibilityPropagate)
                .before(ScopeResolution)
                .before(AssetEventSystems),
        )
        .add_observer(show_specimen);
}

/// The straw of the world that is drawn. There is none where the map grows none.
#[derive(Resource)]
struct Grass {
    look: Look,
    /// What all piles hang under.
    root: Entity,
    material: Handle<TuftMaterial>,
    /// The ground that paints what does not stand.
    ground: Handle<TerrainMaterial>,
    piles: Piles,
    /// What draws each pile that may hold a tuft that stands, by its place among them, which is its `MeshTag`.
    shown: HashMap<usize, (Entity, Cut)>,
    batches: HashMap<Cut, Handle<Mesh>>,
    /// Whether the player's view draws tufts, once that is known.
    drawn: Option<bool>,
    /// Where the eye was at the last look.
    looked_from: Option<Vec3>,
}

/// The map's straw before it stands.
struct Grown {
    table: Table,
    look: Look,
    lanes: StrawLanes,
    /// The ground it stands on.
    ground: Handle<TerrainMaterial>,
}

/// The played map's straw, where the world stands on that map's own land; no other land has any, nor has a
/// map whose picture shows none. A picture that shows some on ground that grows none is refused.
#[expect(
    clippy::too_many_arguments,
    reason = "the last of them is the pricing lever, which goes when it has reported"
)]
fn read(
    painted: Res<GroundField>,
    grid: Option<Res<HeightGrid>>,
    manifest: Option<Res<MapManifest>>,
    sky: Res<Sky>,
    tiles: Query<&MeshMaterial3d<TerrainMaterial>>,
    grounds: Res<Assets<TerrainMaterial>>,
    images: Res<Assets<Image>>,
    ablate: Option<Res<crate::render_cost::Ablate>>,
) -> Option<Grown> {
    let ablate = ablate.as_deref().copied().unwrap_or_default();
    if !painted.is_the_maps() || ablate.terrain.grass {
        return None;
    }
    let (grid, manifest) = grid
        .zip(manifest)
        .expect("the map's ground is read beside its heights and its manifest");
    let ground = tiles
        .iter()
        .next()
        .expect("whoever mounts the straw draws the map's ground");
    let blend = &grounds
        .get(&ground.0)
        .expect("a tile that stands holds its material")
        .extension;
    let picture = images
        .get(&blend.straw)
        .expect("the ground holds its picture of the straw");
    let started = Instant::now();
    let look = Look::shipped();
    let mut says = Says::load(&crate::assets::asset_root(), &look);
    if ablate.grass_fourfold {
        says.fourfold();
    }
    let land = Land {
        grid: &grid,
        ground: &painted,
        lanes: &blend.params,
        picture: (picture.data.as_deref())
            .expect("the renderer takes the picture's spots at the first frame's end"),
        spots: picture.width() as usize,
        says: &says,
        look: &look,
    };
    let table = land.table(ComputeTaskPool::get_or_init(TaskPool::default));
    let count = |sort| -> u32 {
        let piles = table.piles.all.iter().filter(|pile| pile.sort == sort);
        piles.map(|pile| pile.count).sum()
    };
    info!(
        "straw: {} tall tufts and {} short ones in {} piles, placed in {:.1} ms MEASURED",
        count(Sort::Tall),
        count(Sort::Short),
        table.piles.all.len(),
        started.elapsed().as_secs_f64() * 1000.0,
    );
    if table.piles.all.is_empty() {
        let (spots, _) = land.picture.as_chunks::<4>();
        assert!(
            spots.iter().all(|spot| matches!(spot, [0, _, _, 0])),
            "straw: the map's picture of its straw shows tufts, and its ground grows none; give the pack they \
             stand on the `pattern` `Tufts` in {}",
            crate::terrain_surface::surface_path(&crate::assets::asset_root()).display(),
        );
        return None;
    }
    let lanes = look.lanes(&says, soil(&manifest, sky.ground_weather()));
    Some(Grown {
        table,
        look,
        lanes,
        ground: ground.0.clone(),
    })
}

/// The albedo of the ground that grows straw on `map`, as `weather` leaves it.
fn soil(map: &MapManifest, weather: GroundWeather) -> Vec3 {
    GroundFromAfar::new(map, &GroundTypes::load_shipped(), weather).under_straw()
}

fn stand(
    In(grown): In<Option<Grown>>,
    terrain_shadow: Res<TerrainShadow>,
    mut grounds: ResMut<Assets<TerrainMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut materials: ResMut<Assets<TuftMaterial>>,
    mut commands: Commands,
) {
    let Some(grown) = grown else {
        return; // `read` says where there is none.
    };
    let Table { tufts, piles } = grown.table;
    let mut ground = grounds
        .get_mut(&grown.ground)
        .expect("the straw holds its ground's material");
    let blend = &mut ground.extension;
    blend.straw_lanes = grown.lanes;

    let records: Vec<[u32; 2]> = piles.all.iter().map(Pile::record).collect();
    let material = materials.add(TuftMaterial {
        base: StandardMaterial {
            // A strip is seen from both sides, and lit on both as the ground under it is.
            cull_mode: None,
            perceptual_roughness: 1.0,
            reflectance: crate::terrain_blend::soil_reflectance(),
            ..default()
        },
        extension: Tufts {
            table: buffers.add(ShaderBuffer::new(tufts, RenderAssetUsages::RENDER_WORLD)),
            piles: buffers.add(ShaderBuffer::new(records, RenderAssetUsages::RENDER_WORLD)),
            lanes: TuftLanes {
                straw: grown.lanes,
                print_world: blend.params.print_world,
            },
            prints: blend.prints_world.clone(),
            terrain_shadow_field: terrain_shadow.field.clone(),
            terrain_shadow: terrain_shadow.uniform,
        },
    });
    let mut batches = HashMap::new();
    for pile in &piles.all {
        for cut in Cut::every(pile.sort, pile.count) {
            batches.entry(cut).or_insert_with(|| meshes.add(cut.mesh()));
        }
    }
    let root = commands
        .spawn((
            Name::new("Straw"),
            Transform::IDENTITY,
            Visibility::Hidden,
            VisualScope::BAKED_CASTER,
        ))
        .id();
    commands.insert_resource(Grass {
        look: grown.look,
        root,
        material,
        ground: grown.ground,
        piles,
        shown: HashMap::new(),
        batches,
        drawn: None,
        looked_from: None,
    });
}

/// Draw the piles that may hold a tuft that stands for the eye where it is now, each in the batch its
/// distance asks for. The sight draws none, and the ground is told to paint them all.
fn follow_eye(
    mut grass: ResMut<Grass>,
    eyes: Query<(&GlobalTransform, &Pupil), With<PlayerView>>,
    mut roots: Query<&mut Visibility>,
    mut grounds: ResMut<Assets<TerrainMaterial>>,
    mut commands: Commands,
) -> Result {
    let (pose, pupil) = eyes.single()?;
    let grass = &mut *grass;
    let drawn = *pupil == Pupil::PINHOLE;
    if grass.drawn != Some(drawn) {
        grass.drawn = Some(drawn);
        *roots.get_mut(grass.root)? = if drawn {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        grounds
            .get_mut(&grass.ground)
            .expect("the straw holds its ground's material")
            .extension
            .straw_lanes
            .set_drawn(drawn);
    }
    if !drawn {
        return Ok(()); // The next look waits for a view that draws them.
    }
    let eye = pose.translation();
    if (grass.looked_from).is_some_and(|from| from.distance(eye) < STEP_M) {
        return Ok(());
    }
    grass.looked_from = Some(eye);
    let cut = |at: usize| {
        let pile = &grass.piles.all[at];
        // As near as any of its tufts may come before the next look.
        let near_m = pile.distance_m(eye) - STEP_M;
        let standing = grass.look.thinning(pile.sort).count(pile.count, near_m);
        (standing > 0).then(|| Cut::of(pile.sort, standing, near_m))
    };
    grass.shown.retain(|at, (entity, _)| {
        let stands = cut(*at).is_some();
        if !stands {
            commands.entity(*entity).despawn();
        }
        stands
    });
    let batch = |cut: Cut| Mesh3d(grass.batches[&cut].clone());
    let reach_m = grass.look.farthest_m() + STEP_M;
    for at in grass.piles.near(eye, reach_m) {
        let Some(cut) = cut(at) else {
            continue; // None of its tufts stands from here.
        };
        if let Some((entity, worn)) = grass.shown.get_mut(&at) {
            if *worn != cut {
                *worn = cut;
                commands.entity(*entity).insert(batch(cut));
            }
            continue;
        }
        let pile = &grass.piles.all[at];
        let tile = Vec3::new(pile.tile.x, 0.0, pile.tile.y);
        let transform = Transform::from_translation(tile);
        let entity = commands
            .spawn((
                batch(cut),
                MeshMaterial3d(grass.material.clone()),
                MeshTag::new(at as u32),
                transform,
                // This frame's propagation is over.
                GlobalTransform::from(transform),
                NoAutoAabb,
                Aabb::from_min_max(pile.low - tile, pile.high - tile),
                ChildOf(grass.root),
            ))
            .id();
        grass.shown.insert(at, (entity, cut));
    }
    Ok(())
}

/// Colour the straw as another sky's `weather` leaves the ground it grows on.
pub(crate) fn set_weather(world: &mut World, weather: GroundWeather) {
    if !world.contains_resource::<Grass>() {
        return; // This world has no straw.
    }
    let soil = soil(world.resource::<MapManifest>(), weather);
    world.resource_scope(|world, grass: Mut<Grass>| {
        grass.look.colour(
            &mut (world.resource_mut::<Assets<TerrainMaterial>>())
                .get_mut(&grass.ground)
                .expect("the straw holds its ground's material")
                .extension
                .straw_lanes,
            soil,
        );
        grass.look.colour(
            &mut (world.resource_mut::<Assets<TuftMaterial>>())
                .get_mut(&grass.material)
                .expect("the straw holds its material")
                .extension
                .lanes
                .straw,
            soil,
        );
    });
}

/// Stand every tuft up again but those in the ruts that `prints`, a new world's world layer, begins with.
pub(crate) fn take_prints(world: &mut World, prints: &Handle<Image>) {
    let Some(grass) = world.get_resource::<Grass>() else {
        return; // This world has no straw.
    };
    let material = grass.material.clone();
    world
        .resource_mut::<Assets<TuftMaterial>>()
        .get_mut(&material)
        .expect("the straw holds its material")
        .extension
        .prints = prints.clone();
}

/// The straw's specimen for the warm-up: a batch in its own material. A map with none draws none all match.
fn show_specimen(add: On<Add<warm_up::Rig>>, grass: Option<Res<Grass>>, mut commands: Commands) {
    if let Some(grass) = grass {
        let mesh = (grass.batches.values().next()).expect("straw that stands has its batches");
        let group = warm_up::group(&mut commands, add.entity, VisualScope::BAKED_CASTER);
        warm_up::show(&mut commands, group, mesh, &grass.material);
    }
}

#[cfg(test)]
pub(crate) mod tests;
