//! The shown rubble's surface ([`ShownFill`]), in the game's environment destruction (game state
//! only): one mesh a tile of its nodes, built anew while rubble runs out over it, in the colours of the
//! bricks and the mortar it is made of. The loose bricks on it are [`super::Rubble`]'s.
//!
//! Its sides are drawn on into the ground, so it ends where they meet and not at a node. In that last
//! quarter of a metre it lies up to 3 cm under what the belts meet (DERIVED, for sides of 1 in 2).

use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{
    ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
};
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;

use super::matter;
use super::{BreakShown, Broke};
use crate::construction::breakage::{Breakage, Piece, Record};
use crate::contact_shade;
use crate::fill::{NODE, Runs, ShownFill, Surface, TILE, run_out};
use crate::render_policy::VisualScope;
use crate::terrain_shadow::{SHADOWED_STANDARD_SHADER, TerrainShadow, TerrainShadowUniform};
use crate::vfx::ViewRng;
use crate::warm_up;

/// The surface's half of its material: it lies in the terrain shadow, and it is ground to the tanks near
/// it, whose contact shade it takes as the painted ground does.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct MoundShade {
    #[texture(150, sample_type = "float", filterable = false)]
    pub(crate) terrain_shadow_field: Option<Handle<Image>>,
    #[uniform(151)]
    pub(crate) terrain_shadow: TerrainShadowUniform,
    #[storage(152, read_only)]
    contact_table: Handle<ShaderBuffer>,
    #[texture(153, dimension = "3d")]
    contact_blocks: Handle<Image>,
    #[storage(155, read_only)]
    contact_grid: Handle<ShaderBuffer>,
}

impl MaterialExtension for MoundShade {
    fn fragment_shader() -> ShaderRef {
        SHADOWED_STANDARD_SHADER.into()
    }

    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // The fragment, where a pass has one, is shared with what binds no grid.
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.shader_defs.push("GROUND_CONTACT".into());
        }
        Ok(())
    }
}

pub(crate) type MoundMaterial = ExtendedMaterial<StandardMaterial, MoundShade>;

/// The tiles drawn, of the record of `generation`.
#[derive(Resource)]
struct Heaps {
    material: Handle<MoundMaterial>,
    generation: u32,
    /// The linear colour of each node that rose: of what was crushed there last.
    colours: HashMap<IVec2, [f32; 4]>,
    tiles: HashMap<IVec2, Entity>,
}

fn setup(
    mut materials: ResMut<Assets<MoundMaterial>>,
    terrain_shadow: Res<TerrainShadow>,
    mut commands: Commands,
) {
    commands.insert_resource(Heaps {
        material: materials.add(MoundMaterial {
            base: StandardMaterial {
                perceptual_roughness: matter::look().roughness,
                ..default()
            },
            extension: MoundShade {
                terrain_shadow_field: terrain_shadow.field.clone(),
                terrain_shadow: terrain_shadow.uniform,
                contact_table: contact_shade::TABLE,
                contact_blocks: contact_shade::BLOCKS,
                contact_grid: contact_shade::GRID,
            },
        }),
        generation: 0,
        colours: HashMap::default(),
        tiles: HashMap::default(),
    });
}

/// Draws anew each tile that rose in this frame.
fn draw(
    mut heaps: ResMut<Heaps>,
    record: Res<Record>,
    (shown, runs): (Res<ShownFill>, Res<Runs>),
    mut breaks: MessageReader<BreakShown>,
    constructions: Query<&Breakage, Without<Piece>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    if heaps.generation != record.generation {
        // A new world, or the next ledger, whose crushes are presented again from its start.
        for (_, tile) in heaps.tiles.drain() {
            commands.entity(tile).despawn();
        }
        heaps.colours.clear();
        heaps.generation = record.generation;
    }
    for shown in breaks.read() {
        let Broke::Chunk(.., heaped) = &shown.broke else {
            continue;
        };
        let Ok(breakage) = constructions.get(shown.construction) else {
            continue; // Despawned with its world since the break was presented.
        };
        let matter = (shown.broke.matter(&breakage.kind))
            .expect("every substance a press crushes has a row in crumbs.ron");
        for rise in &heaped.rises {
            let at = rise.node;
            let mut rng = ViewRng::seeded(u64::from(at.x as u32) << 32 | u64::from(at.y as u32));
            let shade = matter::look().between;
            let [r, g, b] = matter.skin(rng.next_f32()).map(|light| shade * light);
            heaps.colours.insert(at, [r, g, b, 1.0]);
        }
    }
    let mut stale = HashSet::new();
    for &at in runs.rose() {
        // A node is drawn in the four cells about it, and leans the ones beside them.
        let tile = |by: i32| (at + by).div_euclid(IVec2::splat(TILE));
        let (low, high) = (tile(-2), tile(1));
        for x in low.x..=high.x {
            stale.extend((low.y..=high.y).map(|z| IVec2::new(x, z)));
        }
    }
    for tile in stale {
        let Some((mesh, bounds)) = tile_mesh(&shown.0, tile, &heaps.colours) else {
            continue; // Nothing rose in it.
        };
        let mesh = Mesh3d(meshes.add(mesh));
        if let Some(&drawn) = heaps.tiles.get(&tile) {
            commands.entity(drawn).insert((mesh, bounds));
            continue;
        }
        let drawn = commands.spawn((
            Transform::IDENTITY,
            mesh,
            MeshMaterial3d(heaps.material.clone()),
            bounds,
            VisualScope::WORLD_SOLID,
        ));
        let drawn = drawn.id();
        heaps.tiles.insert(tile, drawn);
    }
}

/// The cells of `tile` that rubble stands in, in the world's frame, and their bounds.
fn tile_mesh(
    surface: &Surface,
    tile: IVec2,
    colours: &HashMap<IVec2, [f32; 4]>,
) -> Option<(Mesh, Aabb)> {
    let mut index = HashMap::new();
    let (mut positions, mut normals, mut tints) = (Vec::new(), Vec::new(), Vec::new());
    let mut indices = Vec::new();
    for k in 0..TILE * TILE {
        let cell = tile * TILE + IVec2::new(k % TILE, k / TILE);
        let Some(stands) = surface.raised(cell) else {
            continue;
        };
        let corners = [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE];
        let [a, b, c, d] = std::array::from_fn(|corner| {
            let node = cell + corners[corner];
            *index.entry(node).or_insert_with(|| {
                // Its rise along an axis, between the neighbours a pour read.
                let rise = |by: IVec2| {
                    let side = |by| surface.node(node + by).unwrap_or(stands[corner]).rubble;
                    side(by) - side(-by)
                };
                let normal = Vec3::new(-rise(IVec2::X), 2.0 * NODE, -rise(IVec2::Y));
                positions.push((node.as_vec2() * NODE).extend(stands[corner].rubble).xzy());
                normals.push(normal.normalize());
                // One at the edge, that no crush raised, is the colour of its cell.
                let tint = std::iter::once(node)
                    .chain(corners.map(|by| cell + by))
                    .find_map(|node| colours.get(&node));
                tints.push(*tint.expect("a cell rubble stands in has a corner that rose"));
                positions.len() as u32 - 1
            })
        });
        // The two planes its facets are ([`Surface::facet`]), seen from above.
        indices.extend([a, c, b, b, c, d]);
    }
    let bounds = Aabb::enclosing(&positions)?;
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, tints)
    .with_inserted_indices(Indices::U32(indices));
    Some((mesh, bounds))
}

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<MoundMaterial>::default())
        .add_systems(Startup, setup.after(crate::world::spawn_environment))
        .add_systems(Update, draw.after(run_out))
        .add_observer(show_specimen);
}

/// The surface's specimen for the warm-up: one cell, as [`tile_mesh`] lays them.
fn show_specimen(
    add: On<Add<warm_up::Rig>>,
    heaps: Res<Heaps>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    let colours = HashMap::from_iter([(IVec2::ZERO, [1.0; 4])]);
    let (mesh, _) = tile_mesh(&Surface::specimen(), IVec2::ZERO, &colours)
        .expect("the specimen's one cell stands");
    let group = warm_up::group(&mut commands, add.entity, VisualScope::WORLD_SOLID);
    warm_up::show(&mut commands, group, &meshes.add(mesh), &heaps.material);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// THE DRAWN RUBBLE ENDS IN THE GROUND, along its own slope: cut off at the nodes it would end in
    /// teeth a quarter of a metre long. Mutant: the surface's height drawn where no rubble stands.
    #[test]
    fn its_sides_go_on_into_the_ground() {
        let colours = HashMap::from_iter([(IVec2::ZERO, [1.0; 4])]);
        let (_, bounds) = tile_mesh(&Surface::specimen(), IVec2::ZERO, &colours)
            .expect("the specimen's one cell stands");
        assert!(bounds.max().y > 0.0 && bounds.min().y < 0.0, "{bounds:?}");
    }
}
