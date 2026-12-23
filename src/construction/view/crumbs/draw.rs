//! Small rubble on the GPU: one mesh of [`BATCH`] chipped boxes, drawn once per batch, each box
//! placed by its record in one table (`shaders/crumb_mesh.wesl`), as the belts' shoes are
//! ([`crate::track::belt_draw`]).
//!
//! Crumb `i` is record `i`, counted through the batches. The engine uploads a changed
//! [`ShaderBuffer`] whole, so each batch has its own, and with it its own material: a frame writes
//! only the batches that hold a crumb drawn differently (DERIVED 16 KiB each), a still one nothing.

use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::NoAutoAabb;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{
    ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError, encase,
};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;

use super::beds::Crumbs;
use super::{CAPACITY, Crumb, Place, Rubble, matter};
use crate::terrain_shadow::{TerrainShadow, TerrainShadowUniform};
use crate::track::belt_draw::{ATTRIBUTE_RECORD, bind_record_attribute};
use crate::vfx::ViewRng;

/// Resolution: crumbs one draw holds. Fewer upload less for a crumb that moves and cull tighter;
/// more make fewer draws: [`BATCHES`] a pass at the most.
pub(super) const BATCH: usize = 512;
pub(super) const BATCHES: usize = CAPACITY.div_ceil(BATCH);

const MESH_SHADER: &str = "shaders/crumb_mesh.wesl";

/// One crumb as `crumb_mesh.wesl` reads it; all zero draws nothing.
#[derive(ShaderType, Clone, Copy, Default)]
struct Drawn {
    /// Its centre, m.
    at: Vec3,
    /// Its turn, a quaternion as `pack4x8snorm`.
    turn: u32,
    half_size: Vec3,
    /// Linear, as `pack4x8unorm`.
    colour: u32,
}

/// Bytes of one record: `Drawn` fills its two 16-byte lanes, so the shader's array stride is it.
fn record_bytes() -> usize {
    Drawn::min_size().get() as usize
}

impl Drawn {
    fn of(crumb: &Crumb) -> Self {
        let turn = crumb.turn.normalize().to_array();
        let [r, g, b] = crumb.colour;
        Self {
            at: crumb.at,
            turn: u32::from_le_bytes(turn.map(|c| ((c * 127.0).round() as i8).to_le_bytes()[0])),
            half_size: crumb.half,
            colour: u32::from_le_bytes([r, g, b, 1.0].map(|c| (c * 255.0).round() as u8)),
        }
    }
}

/// The crumbs' half of their material.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct CrumbTable {
    #[storage(100, read_only)]
    table: Handle<ShaderBuffer>,
    /// The terrain shadow ([`TerrainShadow`]).
    #[texture(150, sample_type = "float", filterable = false)]
    terrain_shadow_field: Option<Handle<Image>>,
    #[uniform(151)]
    terrain_shadow: TerrainShadowUniform,
}

impl MaterialExtension for CrumbTable {
    fn vertex_shader() -> ShaderRef {
        MESH_SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        crate::terrain_shadow::SHADOWED_STANDARD_SHADER.into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        MESH_SHADER.into()
    }

    fn deferred_vertex_shader() -> ShaderRef {
        MESH_SHADER.into()
    }

    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        bind_record_attribute(descriptor, layout)
    }
}

type CrumbMaterial = ExtendedMaterial<StandardMaterial, CrumbTable>;

/// What the crumbs are drawn with.
#[derive(Resource)]
pub(crate) struct Kit {
    mesh: Handle<Mesh>,
    batches: Vec<Batch>,
}

/// One draw: its entity, and what places its crumbs.
struct Batch {
    entity: Entity,
    material: Handle<CrumbMaterial>,
    table: Handle<ShaderBuffer>,
}

impl Kit {
    /// Under `rig`, unculled: a batch of empty records, so that the first crumbs seen find their
    /// pipelines compiled.
    pub(crate) fn specimen(&self, commands: &mut Commands, rig: Entity) {
        commands.spawn((
            ChildOf(rig),
            Transform::IDENTITY,
            Mesh3d(self.mesh.clone()),
            MeshMaterial3d(self.batches[0].material.clone()),
            crate::render_policy::VisualScope::WORLD_SOLID,
            bevy::camera::visibility::NoFrustumCulling,
        ));
    }
}

/// The hidden batches, their records empty, that hold [`CAPACITY`] crumbs between them.
pub(crate) fn setup(
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<CrumbMaterial>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    terrain_shadow: Res<TerrainShadow>,
    mut commands: Commands,
) {
    let mesh = meshes.add(batch_mesh());
    let batches = (0..BATCHES)
        .map(|_| {
            let table = buffers.add(ShaderBuffer::new(
                vec![0u8; BATCH * record_bytes()],
                RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
            ));
            let material = materials.add(CrumbMaterial {
                base: StandardMaterial {
                    perceptual_roughness: matter::look().roughness,
                    ..default()
                },
                extension: CrumbTable {
                    table: table.clone(),
                    terrain_shadow_field: terrain_shadow.field.clone(),
                    terrain_shadow: terrain_shadow.uniform,
                },
            });
            let entity = commands
                .spawn((
                    Transform::IDENTITY,
                    Visibility::Hidden,
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    NoAutoAabb,
                    Aabb::default(),
                    crate::render_policy::VisualScope::WORLD_SOLID,
                ))
                .id();
            Batch {
                entity,
                material,
                table,
            }
        })
        .collect();
    commands.insert_resource(Kit { mesh, batches });
}

/// [`BATCH`] boxes of unit half sides, each corner chipped its own way, flat faced.
fn batch_mesh() -> Mesh {
    // Corner bits: 1 is +x, 2 is +y, 4 is +z. Each face counter-clockwise from outside.
    const FACES: [[usize; 4]; 6] = [
        [1, 3, 7, 5],
        [0, 4, 6, 2],
        [2, 6, 7, 3],
        [0, 1, 5, 4],
        [4, 5, 7, 6],
        [0, 2, 3, 1],
    ];
    let chipped = matter::look().chipped;
    // Any fixed seed: the shapes are the same on every machine, and nothing reads them.
    let mut rng = ViewRng::seeded(0);
    let (mut positions, mut normals) = (Vec::<Vec3>::new(), Vec::<Vec3>::new());
    let (mut crumbs, mut indices) = (Vec::new(), Vec::new());
    for crumb in 0..BATCH as u32 {
        let corners: [Vec3; 8] = std::array::from_fn(|corner| {
            let mut side = |bit: usize| {
                let sign = if corner & bit == 0 { -1.0 } else { 1.0 };
                sign * (1.0 - chipped * rng.next_f32())
            };
            Vec3::new(side(1), side(2), side(4))
        });
        for face in FACES {
            let first = positions.len() as u32;
            let [a, b, c, d] = face.map(|corner| corners[corner]);
            positions.extend([a, b, c, d]);
            normals.extend([(c - a).cross(d - b).normalize(); 4]);
            crumbs.extend([crumb; 4]);
            indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
        }
    }
    // White: `crumb_mesh.wesl` multiplies each crumb's colour in.
    let white = vec![[1.0_f32; 4]; positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, white)
    .with_inserted_attribute(ATTRIBUTE_RECORD, crumbs)
    .with_inserted_indices(Indices::U32(indices))
}

/// Write the records of every batch that holds a crumb drawn differently, and refit it.
pub(super) fn upload(
    mut rubble: ResMut<Rubble>,
    kit: Res<Kit>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut entities: Query<(&mut Aabb, &mut Visibility)>,
) {
    if !rubble.crumbs.stale.contains(&true) {
        return;
    }
    let Crumbs { all, stale, .. } = &mut rubble.crumbs;
    for (b, (batch, stale)) in kit.batches.iter().zip(stale).enumerate() {
        if !std::mem::take(stale) {
            continue;
        }
        let crumbs = (all.iter().skip(b * BATCH).take(BATCH))
            .filter(|crumb| !matches!(crumb.place, Place::Lost));
        let mut table = buffers
            .get_mut(&batch.table)
            .expect("the kit holds its tables' handles");
        let bytes = table
            .cast_slice_mut::<u8>()
            .expect("a table keeps its main-world copy to be rewritten");
        // Past the last crumb a record draws nothing.
        let records = (crumbs.clone())
            .map(Drawn::of)
            .chain(std::iter::repeat(Drawn::default()));
        for (bytes, drawn) in bytes.chunks_exact_mut(record_bytes()).zip(records) {
            encase::StorageBuffer::new(bytes)
                .write(&drawn)
                .expect("a record fills its own stride");
        }
        let bounds = crumbs
            .map(|crumb| {
                let reach = crumb.half.length();
                (crumb.at - reach, crumb.at + reach)
            })
            .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
        let (mut aabb, mut visibility) = entities
            .get_mut(batch.entity)
            .expect("the batches live as long as their kit");
        match bounds {
            Some((low, high)) => {
                aabb.set_if_neq(Aabb::from_min_max(low, high));
                visibility.set_if_neq(Visibility::Inherited);
            }
            None => {
                visibility.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<CrumbMaterial>::default())
        .add_systems(Startup, setup.after(crate::world::spawn_environment));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// THE SHADER READS THE RECORD THE CPU WRITES: same fields, same order, two whole 16-byte lanes.
    /// Encase lays the bytes out by the Rust struct and nothing checks the WESL one against it, so a
    /// field moved on one side alone draws every crumb from another field's bytes.
    #[test]
    fn a_record_is_laid_out_as_the_shader_reads_it() {
        let shader = include_str!("../../../../assets/shaders/crumb_mesh.wesl");
        let fields: Vec<&str> = shader
            .split_once("struct Crumb {")
            .and_then(|(_, rest)| rest.split_once('}'))
            .expect("crumb_mesh.wesl declares `struct Crumb`")
            .0
            .lines()
            .map(|line| line.trim().trim_end_matches(','))
            .filter(|line| !line.is_empty())
            .collect();
        // As literals, so a field added to `Drawn` stops the build here.
        let Drawn {
            at: _,
            turn: _,
            half_size: _,
            colour: _,
        } = Drawn::default();
        assert_eq!(
            fields,
            [
                "at: vec3<f32>",
                "turn: u32",
                "half_size: vec3<f32>",
                "colour: u32"
            ]
        );
        assert_eq!(record_bytes(), 32);
    }
}
