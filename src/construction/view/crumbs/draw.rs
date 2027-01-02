//! Small rubble on the GPU: a mesh of [`BATCH`] empty slots, drawn once per batch, each slot placed and
//! shaped by its record in the batch's table (`shaders/crumb_mesh.wesl`), as the belts' shoes are
//! ([`crate::track::belt_draw`]). A slot has the corners of any form there is ([`forms`]): of its near
//! triangles in the first batches, of its far ones in the rest. [`Records`] says which crumb has which.
//!
//! The engine uploads a changed [`ShaderBuffer`] whole, so each batch has its own, and with it its own
//! material: a frame writes only the batches that hold a crumb drawn differently (DERIVED 24 KiB each),
//! a still one nothing.

use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::NoAutoAabb;
use bevy::mesh::{MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{
    ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError, encase,
};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;

use super::forms::{self, CORNERS, NEAR};
use super::{Crumb, Rubble, matter};
use crate::render_policy::VisualScope;
use crate::settings::RubbleDetail;
use crate::terrain_shadow::{TerrainShadow, TerrainShadowUniform};
use crate::track::belt_draw::{ATTRIBUTE_RECORD, bind_record_attribute};
use crate::warm_up;

/// Resolution: crumbs one draw holds. Fewer upload less for a crumb that moves and cull tighter;
/// more make fewer draws: 32 a pass at the most (DERIVED, by the largest budget).
pub(super) const BATCH: usize = 512;

const MESH_SHADER: &str = "shaders/crumb_mesh.wesl";

/// Which record draws which crumb, counted through the batches: the near ones first.
pub(super) struct Records {
    of: Vec<Option<usize>>,
    /// How many are near ones.
    near: usize,
    free: Free,
    /// The batches holding a record that draws differently than it did.
    pub(super) stale: Vec<bool>,
}

#[derive(Default)]
struct Free {
    near: Vec<usize>,
    far: Vec<usize>,
}

impl Default for Records {
    /// As many as any setting asks for.
    fn default() -> Self {
        let budgets = RubbleDetail::ORDER.map(matter::budget);
        let near = (budgets.iter().map(|budget| budget.near).max()).expect("a budget a setting");
        let far = budgets.iter().map(|budget| budget.bits - budget.near);
        let all = near + far.max().expect("a budget a setting");
        Self {
            of: vec![None; all],
            near,
            // The first is taken first, so few crumbs fill few batches.
            free: Free {
                near: (0..near).rev().collect(),
                far: (near..all).rev().collect(),
            },
            // A new one draws nothing of what the last left in the tables.
            stale: vec![true; all.div_ceil(BATCH)],
        }
    }
}

impl Records {
    pub(super) fn near(&self, record: usize) -> bool {
        record < self.near
    }

    /// How many near ones are taken.
    pub(super) fn taken_near(&self) -> usize {
        self.near - self.free.near.len()
    }

    /// A record for crumb `i`: of the kind asked for, or else of the other; `None` once all are taken.
    pub(super) fn take(&mut self, i: usize, near: bool) -> Option<usize> {
        let Free { near: close, far } = &mut self.free;
        let record = if near {
            close.pop().or_else(|| far.pop())
        } else {
            far.pop().or_else(|| close.pop())
        }?;
        self.of[record] = Some(i);
        self.redraw(record);
        Some(record)
    }

    pub(super) fn give(&mut self, record: usize) {
        self.of[record] = None;
        self.redraw(record);
        if self.near(record) {
            self.free.near.push(record);
        } else {
            self.free.far.push(record);
        }
    }

    pub(super) fn redraw(&mut self, record: usize) {
        self.stale[record / BATCH] = true;
    }
}

/// One crumb as `crumb_table.wesl` has it; all zero draws nothing.
#[derive(ShaderType, Clone, Copy, Default)]
struct Drawn {
    /// Its centre, m.
    at: Vec3,
    /// Its turn, a quaternion as `pack4x8snorm`.
    turn: u32,
    half_size: Vec3,
    form: u32,
    /// Linear, as `pack4x8unorm`: its skin, with the share of that old mortar covers; where it is
    /// broken; its mortar.
    skin: u32,
    core: u32,
    mortar: u32,
    /// What its grain is read by.
    seed: u32,
}

/// Bytes of one record: `Drawn` fills its three 16-byte lanes, so the shader's array stride is it.
fn record_bytes() -> usize {
    Drawn::min_size().get() as usize
}

impl Drawn {
    fn of(crumb: &Crumb) -> Self {
        let turn = crumb.turn.normalize().to_array();
        let light = |colour: Vec3, a: f32| {
            let light = colour.extend(a).to_array();
            u32::from_le_bytes(light.map(|c| (c * 255.0).round() as u8))
        };
        let coat = &crumb.coat;
        Self {
            at: crumb.at,
            turn: u32::from_le_bytes(turn.map(|c| ((c * 127.0).round() as i8).to_le_bytes()[0])),
            half_size: crumb.half,
            form: crumb.form,
            skin: light(coat.skin, coat.covered),
            core: light(coat.core, 0.0),
            mortar: light(coat.mortar, 0.0),
            seed: crumb.seed,
        }
    }
}

/// How the faces of every crumb look, as `crumb_table.wesl` has it.
#[derive(ShaderType, Reflect, Debug, Clone)]
struct CrumbLook {
    grains_per_m: Vec3,
    grains: Vec3,
    dust: f32,
}

/// The crumbs' half of their material.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct CrumbTable {
    #[storage(100, read_only)]
    table: Handle<ShaderBuffer>,
    /// Every form there is ([`forms::table`]).
    #[storage(101, read_only)]
    forms: Handle<ShaderBuffer>,
    #[uniform(103)]
    look: CrumbLook,
    /// The terrain shadow ([`TerrainShadow`]).
    #[texture(150, sample_type = "float", filterable = false)]
    pub(crate) terrain_shadow_field: Option<Handle<Image>>,
    #[uniform(151)]
    pub(crate) terrain_shadow: TerrainShadowUniform,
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
        // The fragment, where a pass has one, is shared with what shows no broken brick.
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.shader_defs.push("LOOSE_BRICK".into());
        }
        bind_record_attribute(descriptor, layout)
    }
}

pub(crate) type CrumbMaterial = ExtendedMaterial<StandardMaterial, CrumbTable>;

/// What the crumbs are drawn with.
#[derive(Resource)]
pub(super) struct Kit {
    /// The near slots, and the far ones.
    meshes: [Handle<Mesh>; 2],
    /// As [`Records`] counts them.
    batches: Vec<Batch>,
}

/// One draw: its entity, and what places its crumbs.
struct Batch {
    entity: Entity,
    material: Handle<CrumbMaterial>,
    table: Handle<ShaderBuffer>,
}

/// The hidden batches, their records empty, that hold as many crumbs as any setting asks for.
fn setup(
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<CrumbMaterial>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    terrain_shadow: Res<TerrainShadow>,
    mut commands: Commands,
) {
    let slots = [0..3 * NEAR, 3 * NEAR..CORNERS].map(|corners| meshes.add(batch_mesh(corners)));
    let forms = buffers.add(ShaderBuffer::new(
        forms::table().to_vec(),
        RenderAssetUsages::RENDER_WORLD,
    ));
    let records = Records::default();
    let look = matter::look();
    let batches = (0..records.stale.len())
        .map(|batch| {
            let table = buffers.add(ShaderBuffer::new(
                vec![0u8; BATCH * record_bytes()],
                RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
            ));
            let material = materials.add(CrumbMaterial {
                base: StandardMaterial {
                    perceptual_roughness: look.roughness,
                    ..default()
                },
                extension: CrumbTable {
                    table: table.clone(),
                    forms: forms.clone(),
                    look: CrumbLook {
                        grains_per_m: look.grains_per_m,
                        grains: look.grains,
                        dust: look.dust,
                    },
                    terrain_shadow_field: terrain_shadow.field.clone(),
                    terrain_shadow: terrain_shadow.uniform,
                },
            });
            let slots = &slots[usize::from(!records.near(batch * BATCH))];
            let entity = commands
                .spawn((
                    Transform::IDENTITY,
                    Visibility::Hidden,
                    Mesh3d(slots.clone()),
                    MeshMaterial3d(material.clone()),
                    NoAutoAabb,
                    Aabb::default(),
                    VisualScope::WORLD_SOLID,
                ))
                .id();
            Batch {
                entity,
                material,
                table,
            }
        })
        .collect();
    commands.insert_resource(Kit {
        meshes: slots,
        batches,
    });
}

/// [`BATCH`] slots of these of a form's corners. Every vertex is its slot and its corner; the rest of it
/// only declares what the shader writes.
fn batch_mesh(corners: std::ops::Range<usize>) -> Mesh {
    let slots: Vec<u32> = (0..BATCH as u32)
        .flat_map(|slot| {
            corners
                .clone()
                .map(move |corner| (corner as u32) << 16 | slot)
        })
        .collect();
    let bare = vec![[0.0_f32; 2]; slots.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0_f32; 3]; slots.len()])
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        vec![[0.0_f32, 1.0, 0.0]; slots.len()],
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, bare.clone())
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, bare)
    .with_inserted_attribute(ATTRIBUTE_RECORD, slots)
}

/// Write the records of every batch that holds a crumb drawn differently, and refit it.
pub(super) fn upload(
    mut rubble: ResMut<Rubble>,
    kit: Res<Kit>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut entities: Query<(&mut Aabb, &mut Visibility)>,
) {
    if !rubble.crumbs.records.stale.contains(&true) {
        return;
    }
    let crumbs = &mut rubble.crumbs;
    let all = &crumbs.all;
    let Records { of, stale, .. } = &mut crumbs.records;
    for ((batch, stale), of) in kit.batches.iter().zip(stale).zip(of.chunks(BATCH)) {
        if !std::mem::take(stale) {
            continue;
        }
        let mut table = buffers
            .get_mut(&batch.table)
            .expect("the kit holds its tables' handles");
        let bytes = table
            .cast_slice_mut::<u8>()
            .expect("a table keeps its main-world copy to be rewritten");
        let mut bounds: Option<(Vec3, Vec3)> = None;
        for (bytes, drawn) in bytes.chunks_exact_mut(record_bytes()).zip(of) {
            let drawn = drawn.map_or_else(Drawn::default, |i| {
                let crumb = &all[i];
                let reach = crumb.half.length();
                let (low, high) = bounds.unwrap_or((Vec3::INFINITY, Vec3::NEG_INFINITY));
                bounds = Some((low.min(crumb.at - reach), high.max(crumb.at + reach)));
                Drawn::of(crumb)
            });
            encase::StorageBuffer::new(bytes)
                .write(&drawn)
                .expect("a record fills its own stride");
        }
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
        .add_systems(Startup, setup.after(crate::world::spawn_environment))
        .add_observer(show_specimen);
}

/// The crumbs' specimen for the warm-up: a batch of empty records, of each kind of slot.
fn show_specimen(add: On<Add<warm_up::Rig>>, kit: Res<Kit>, mut commands: Commands) {
    let group = warm_up::group(&mut commands, add.entity, VisualScope::WORLD_SOLID);
    for slots in &kit.meshes {
        warm_up::show(&mut commands, group, slots, &kit.batches[0].material);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// THE SHADER READS THE RECORD THE CPU WRITES: same fields, same order, three whole 16-byte lanes, and
    /// forms of as many corners. Encase lays the bytes out by the Rust struct and nothing checks the WESL
    /// one against it, so a field moved on one side alone draws every crumb from another field's bytes.
    #[test]
    fn a_record_is_laid_out_as_the_shader_reads_it() {
        let shader = include_str!("../../../../assets/shaders/crumb_table.wesl");
        let fields: Vec<&str> = shader
            .split_once("struct Crumb {")
            .and_then(|(_, rest)| rest.split_once('}'))
            .expect("crumb_table.wesl declares `struct Crumb`")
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
            form: _,
            skin: _,
            core: _,
            mortar: _,
            seed: _,
        } = Drawn::default();
        assert_eq!(
            fields,
            [
                "at: vec3<f32>",
                "turn: u32",
                "half_size: vec3<f32>",
                "form: u32",
                "skin: u32",
                "core: u32",
                "mortar: u32",
                "seed: u32",
            ]
        );
        assert_eq!(record_bytes(), 48);
        assert!(shader.contains(&format!("FORM_CORNERS: u32 = {CORNERS}u;")));
    }
}
