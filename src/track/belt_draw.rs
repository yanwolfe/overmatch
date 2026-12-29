//! The belt's GPU DRAW: every shoe of one side drawn by ONE mesh entity from that belt's frame
//! table ([`BeltFrames`]).
//!
//! # The adapter: the shoes repeated, placed in the vertex shader
//!
//! A belt's mesh is its rung's shoes laid link after link, in the order its sheet lists them
//! ([`repeated_shoes`]): the authored geometry untouched, every vertex tagged with the link it
//! belongs to ([`ATTRIBUTE_RECORD`]). The vertex shader (`shaders/track_belt_mesh.wesl`, placing through
//! `shaders/track_belt.wesl`) reads that link's span from the belt's block of the shared table and
//! places the vertex rigidly, as [`BeltFrames::pose`] places the shoe on the CPU: the frame's
//! correction, the swing about the belt's lateral axis onto the chord, the anchor. A shoe is never
//! stretched or bent.
//!
//! The material is the shoes' own `StandardMaterial` extended by [`BeltShoes`], so the belt rides
//! every phase that material rides: opaque, depth prepass and shadow. The extension supplies a
//! prepass vertex shader, which is also what makes bevy bind the material in its depth-only
//! prepass and shadow paths (`prepass_reads_material`); without it those paths would draw the
//! undeformed stack. Its fragment is bevy's own under the terrain shadow
//! (`terrain_shadow::SHADOWED_STANDARD_SHADER`), with the tank's dirt over the shoe (`crate::tank_dirt`).
//!
//! # One material per look, one block per belt
//!
//! Every belt is drawn from a shared table ([`BeltTable`]): pages of 16-byte records, each belt
//! owning one block of [`HEADER_RECORDS`] placement constants followed by one span per material
//! link. The belt's `MeshTag` is its block's first record, which the vertex stage reads through
//! `mesh_functions::get_tag`. Every belt of one look on one page wears ONE material, so belts of
//! the same count, rung and side batch across tanks: bevy keys a batch set on the material's bind
//! group (`Opaque3dBatchSetKey::material_bind_group_index`) and a batch on the mesh, never on the
//! tag. DERIVED: one page holds 81 blocks of a 97-link belt.
//!
//! A page never changes size. A same-size `ShaderBuffer` write lands in the same GPU buffer
//! (`GpuShaderBuffer::prepare_asset`), so a material's bind group stays valid for the session;
//! a resized one is made anew, and bevy then rebuilds the bind group of every material that binds
//! it (`prepare_material_bind_groups`). A belt that fits no page opens a new page, with its own
//! material per look. A block is released when its [`BeltDraw`] leaves the belt (despawn, or a
//! new draw replacing it) and handed to the next belt that fits; pages and their materials live
//! for the session.
//!
//! The rejected adapter is custom instancing (bevy 0.20.1's `custom_shader_instancing` example):
//! it queues its own phase item with its own pipeline, so it would have to rebuild, for the shoe,
//! what the material pipeline already gives every mesh — the bindless `StandardMaterial` bind
//! group, the opaque, prepass and shadow phases, visibility, and the x-ray's look and mask
//! materials. The repeated mesh costs a shoe's vertices once per link in GPU memory instead.
//!
//! # What the repeated meshes cost, and when they are built
//!
//! A rung's repeated mesh holds, for every link, the vertices (60 bytes: position, normal, two
//! UVs, tangent and record) and the indices (4 bytes) of the shoe that link wears. DERIVED from the
//! shipped shoes' MEASURED counts: about 12 MB for every rung of both sides of a 97-link belt, 11 MB
//! of it rung 0. Every belt of one track and count shares them ([`BeltMeshes`]). They are built on
//! the main thread, one rung and side at a time, on the first frame such a belt draws that rung, and
//! dropped with the last such belt.
//!
//! Vertex pulling (the link read as `vertex_index / V` off one copy of the shoe) does not remove
//! the cost on bevy 0.20.1's material path: `DrawMesh` draws exactly the mesh's own index range
//! (`bevy_pbr` `render/mesh.rs`, direct and indirect alike), and the instance range belongs to
//! batching, so a belt still needs a mesh with one index per drawn corner — DERIVED ~3 MB per count
//! at 4 bytes a corner — and every shoe attribute moved to a storage buffer, with the vertex
//! shader defs (`VERTEX_UVS_A`, `VERTEX_TANGENTS`) set by hand in every pass the layout no longer
//! implies. Drawing one shoe `count` times without a count-sized mesh needs a draw command of its
//! own, which is the custom-instancing adapter above.
//!
//! # Upload
//!
//! A changed belt table is written into its block in place; each written page is marked modified
//! once per frame, and reaches the GPU whole (DERIVED 128 KiB a page), in the frame the table
//! changed ([`BeltUpload`] orders before the asset-event flush). A settled belt's table is
//! unchanged and writes nothing.
//!
//! # Bounds
//!
//! The mesh's own bounds are the undeformed stack of shoes about the shoe origin, so the belt
//! carries [`NoAutoAabb`] and an [`Aabb`] written from its table ([`BeltFrames::bounds`]): every
//! anchor grown by the farthest any shoe reaches from it.

use std::ops::Range;

use bevy::asset::{AssetEventSystems, RenderAssetUsages};
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::{NoAutoAabb, VisibilitySystems};
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::system::SystemParam;
use bevy::ecs::world::DeferredWorld;
use bevy::mesh::{
    Indices, MeshTag, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology,
    VertexAttributeValues, VertexFormat,
};
use bevy::pbr::{
    ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;

use super::link_view::{BeltFrames, TrackShoes, worn_by};
use super::side::{PerSide, Side};
use crate::contact_shade;
use crate::render_policy::VisualScope;
use crate::tank_cut::{self, Cuts, IsCut, TankCut};
use crate::tank_slot::Slot;
use crate::tank_surface;
use crate::terrain_shadow::{TerrainShadow, TerrainShadowUniform};
use crate::warm_up;

/// The record that places a vertex, in the table its material binds: a belt's material link, or a
/// crumb of small rubble (`construction::view::crumbs`).
pub(crate) const ATTRIBUTE_RECORD: MeshVertexAttribute =
    MeshVertexAttribute::new("Record", 0x0B31_7172, VertexFormat::Uint32);

/// The vertex shader location [`ATTRIBUTE_RECORD`] is bound at. Above every location bevy's
/// forward (0–7) and prepass (0–7) layouts use, and inside wgpu's default 16 vertex attributes.
pub(crate) const RECORD_LOCATION: u32 = 15;

/// The belt's vertex shader, for the main pass and the prepass alike (`PREPASS_PIPELINE` selects).
const MESH_SHADER: &str = "shaders/track_belt_mesh.wesl";

/// Bytes in one table record: one `vec4<f32>`.
const RECORD_BYTES: usize = 16;

/// Records a belt's block starts with, before its spans: the mesh → canonical rotation's three
/// columns (`xyz`), the slot of the belt's tank in the first one's `w`, then the canonical origin in
/// mesh space (`xyz`) and the shoe's lateral centre in the belt's frame (`w`).
/// `shaders/track_belt.wesl`'s `belt_at` and `belt_slot` read them so.
const HEADER_RECORDS: u32 = 4;
/// DERIVED from the table's u32 record addresses, reserving the placement header.
pub(crate) const MAX_BELT_LINKS: usize = (u32::MAX - HEADER_RECORDS) as usize;

/// Records in one table page: 128 KiB. A page never changes size (module doc).
const PAGE_RECORDS: u32 = 8192;

/// The belt's half of its material: the table page its belts' blocks live in.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
#[bind_group_data(IsCut)]
pub(crate) struct BeltShoes {
    /// Every belt's block on this page, at the record its `MeshTag` names: [`HEADER_RECORDS`]
    /// placement constants, then one span `(a.z, a.y, b.z, b.y)` per material link.
    #[storage(100, read_only)]
    pub(crate) table: Handle<ShaderBuffer>,
    /// The noise the dirt breaks up by ([`tank_surface::NOISE`]), and its own sampler.
    #[texture(107, dimension = "3d")]
    #[sampler(102)]
    pub(crate) noise: Handle<Image>,
    /// The plane that takes a part of the tank away; none on the material a belt is spawned in.
    #[uniform(120)]
    pub(crate) cut: TankCut,
    /// The terrain shadow ([`TerrainShadow`]).
    #[texture(150, sample_type = "float", filterable = false)]
    pub(crate) terrain_shadow_field: Option<Handle<Image>>,
    #[uniform(151)]
    pub(crate) terrain_shadow: TerrainShadowUniform,
    /// What the belt's own tank leaves of the sky's light ([`contact_shade`]), and its dirt.
    #[storage(152, read_only)]
    pub(crate) contact_table: Handle<ShaderBuffer>,
    #[texture(153, dimension = "3d")]
    pub(crate) contact_blocks: Handle<Image>,
}

impl MaterialExtension for BeltShoes {
    fn vertex_shader() -> ShaderRef {
        MESH_SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        crate::terrain_shadow::SHADOWED_STANDARD_SHADER.into()
    }

    fn prepass_vertex_shader() -> ShaderRef {
        MESH_SHADER.into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        tank_cut::PREPASS_SHADER.into()
    }

    fn deferred_vertex_shader() -> ShaderRef {
        MESH_SHADER.into()
    }

    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        key.bind_group_data.specialize(descriptor);
        // The fragment, where a pass has one, is shared with what binds no contact shade.
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.shader_defs.push("BELT_CONTACT".into());
        }
        bind_record_attribute(descriptor, layout)
    }
}

impl From<&BeltShoes> for IsCut {
    fn from(shoes: &BeltShoes) -> Self {
        Self::from(&shoes.cut)
    }
}

impl Cuts for BeltMaterial {
    type Copy = Self;

    fn cut_by(&self, cut: TankCut) -> Self {
        let mut copy = self.clone();
        copy.base = tank_cut::opened(&self.base);
        copy.extension.cut = cut;
        copy
    }
}

/// The belt's material: the shoes' own look, placed by [`BeltShoes`].
pub(crate) type BeltMaterial = ExtendedMaterial<StandardMaterial, BeltShoes>;

/// Add [`ATTRIBUTE_RECORD`] at [`RECORD_LOCATION`] to a pipeline's vertex buffer: every material
/// that places its vertices by record calls this from its `specialize`, after the base layout is
/// built.
pub(crate) fn bind_record_attribute(
    descriptor: &mut RenderPipelineDescriptor,
    layout: &MeshVertexBufferLayoutRef,
) -> Result<(), SpecializedMeshPipelineError> {
    let record = layout
        .0
        .get_layout(&[ATTRIBUTE_RECORD.at_shader_location(RECORD_LOCATION)])?;
    let buffer = descriptor
        .vertex
        .buffers
        .first_mut()
        .expect("the base mesh pipeline supplies the mesh's one vertex buffer");
    buffer.attributes.extend(record.attributes);
    Ok(())
}

/// A belt's block of the shared table, and its bounds' growth.
///
/// Immutable, so the block it names is the one the table lent: the `on_discard` hook gives the
/// block back whenever this component leaves the belt, by despawn or by a new draw replacing it.
#[derive(Component)]
#[component(immutable, on_discard = BeltDraw::release)]
pub(crate) struct BeltDraw {
    /// Whose repeated meshes it draws ([`TrackShoes::id`]).
    track: AssetId<Mesh>,
    page: usize,
    /// Records of `page`: the header, then one span per material link.
    block: Range<u32>,
    /// The farthest any vertex of any rung of this side's shoes stands from the canonical origin, m.
    reach: f32,
}

impl BeltDraw {
    fn release(mut world: DeferredWorld, HookContext { entity, .. }: HookContext) {
        let draw = world
            .entity(entity)
            .get::<Self>()
            .expect("on_discard runs before the immutable BeltDraw value is replaced or removed");
        let (page, block) = (draw.page, draw.block.clone());
        if let Some(mut table) = world.get_resource_mut::<BeltTable>() {
            table.release(page, block);
        } // Resource teardown needs no allocator bookkeeping.
    }
}

/// The shared table every belt is drawn from: pages that never change size, each lent out in
/// blocks (module doc).
#[derive(Resource, Default)]
pub(crate) struct BeltTable {
    pages: Vec<TablePage>,
}

/// One page of the [`BeltTable`].
struct TablePage {
    buffer: Handle<ShaderBuffer>,
    /// The records no belt holds: ascending, never adjacent.
    free: Vec<Range<u32>>,
    /// This page's material per look, keyed by the shoes' own `StandardMaterial`.
    looks: HashMap<AssetId<StandardMaterial>, Handle<BeltMaterial>>,
}

impl TablePage {
    /// The first free block of `records`, taken.
    fn take(&mut self, records: u32) -> Option<Range<u32>> {
        let index = self
            .free
            .iter()
            .position(|free| free.end - free.start >= records)?;
        let free = &mut self.free[index];
        let block = free.start..free.start + records;
        free.start = block.end;
        if free.start == free.end {
            self.free.remove(index);
        }
        Some(block)
    }

    /// `block` given back, merged with the free records beside it.
    fn give(&mut self, block: Range<u32>) {
        let at = self.free.partition_point(|free| free.start < block.start);
        self.free.insert(at, block);
        if at + 1 < self.free.len() && self.free[at].end == self.free[at + 1].start {
            let next = self.free.remove(at + 1);
            self.free[at].end = next.end;
        }
        if at > 0 && self.free[at - 1].end == self.free[at].start {
            let this = self.free.remove(at);
            self.free[at - 1].end = this.end;
        }
    }
}

impl BeltTable {
    /// A block of `records`: the first page with room, or a new page of at least [`PAGE_RECORDS`].
    fn lend(&mut self, records: u32, buffers: &mut Assets<ShaderBuffer>) -> (usize, Range<u32>) {
        for (index, page) in self.pages.iter_mut().enumerate() {
            if let Some(block) = page.take(records) {
                return (index, block);
            }
        }
        let capacity = records.max(PAGE_RECORDS);
        let mut page = TablePage {
            buffer: buffers.add(ShaderBuffer::new(
                vec![0u8; capacity as usize * RECORD_BYTES],
                RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
            )),
            free: vec![Range {
                start: 0,
                end: capacity,
            }],
            looks: HashMap::default(),
        };
        let block = page
            .take(records)
            .expect("a new page holds its first block");
        self.pages.push(page);
        (self.pages.len() - 1, block)
    }

    fn release(&mut self, page: usize, block: Range<u32>) {
        self.pages
            .get_mut(page)
            .expect("table pages live until allocator teardown")
            .give(block);
    }

    /// The material every belt of `look` on `page` wears, made on the first.
    fn material(
        &mut self,
        page: usize,
        look: &Handle<StandardMaterial>,
        base: &StandardMaterial,
        materials: &mut Assets<BeltMaterial>,
        terrain_shadow: &TerrainShadow,
    ) -> Handle<BeltMaterial> {
        let TablePage { buffer, looks, .. } = &mut self.pages[page];
        looks
            .entry(look.id())
            .or_insert_with(|| materials.add(belt_material(base, buffer.clone(), terrain_shadow)))
            .clone()
    }
}

/// The material of belts whose shoes wear `base` and whose blocks live in `table`.
pub(crate) fn belt_material(
    base: &StandardMaterial,
    table: Handle<ShaderBuffer>,
    terrain_shadow: &TerrainShadow,
) -> BeltMaterial {
    BeltMaterial {
        base: base.clone(),
        extension: BeltShoes {
            table,
            noise: tank_surface::NOISE,
            cut: TankCut::default(),
            terrain_shadow_field: terrain_shadow.field.clone(),
            terrain_shadow: terrain_shadow.uniform,
            contact_table: contact_shade::TABLE,
            contact_blocks: contact_shade::BLOCKS,
        },
    }
}

/// `value` written as table record `record` of a page's bytes.
fn write_record(bytes: &mut [u8], record: u32, value: Vec4) {
    let start = record as usize * RECORD_BYTES;
    for (lane, component) in bytes[start..start + RECORD_BYTES]
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(value.to_array())
    {
        *lane = component.to_le_bytes();
    }
}

/// `frames`' header, on the tank in `slot`, written at the start of `block`.
fn write_header(bytes: &mut [u8], block: &Range<u32>, frames: &BeltFrames, slot: &Slot) {
    let (correction, origin) = frames.frame().correction_and_origin();
    let header = [
        correction.x_axis.extend(slot.index() as f32),
        correction.y_axis.extend(0.0),
        correction.z_axis.extend(0.0),
        origin.extend(frames.lateral_x()),
    ];
    for (record, value) in (block.start..).zip(header) {
        write_record(bytes, record, value);
    }
}

/// `frames`' spans written after `block`'s header: one `(a.z, a.y, b.z, b.y)` per material link,
/// as many as the block holds.
fn write_spans(bytes: &mut [u8], block: &Range<u32>, frames: &BeltFrames) {
    for (record, link) in (block.start + HEADER_RECORDS..block.end).zip(0..frames.count()) {
        let [a, b] = frames.span(link).joints();
        write_record(bytes, record, Vec4::new(a.x, a.y, b.x, b.y));
    }
}

/// The repeated meshes per track ([`TrackShoes::id`]) and link count: two kinds may declare one
/// count. Every rung is certified before anything is built, and malformed data refuses. Entries no
/// belt uses are evicted.
#[derive(Resource, Default)]
pub(crate) struct BeltMeshes(HashMap<(AssetId<Mesh>, usize), CountMeshes>);

/// A track certified for one count, and the repeated rungs its belts have drawn.
pub(crate) struct CountMeshes {
    /// Farthest vertex of any shoe from the canonical origin, m, for each side's bounds.
    reach: PerSide<f32>,
    rungs: Vec<PerSide<Option<Handle<Mesh>>>>,
}

impl BeltMeshes {
    /// The mesh a belt of `count` links of `shoes` draws at `rung` on `side`, if it has been built.
    #[cfg(test)]
    pub(crate) fn rung(
        &self,
        count: usize,
        rung: usize,
        side: Side,
        shoes: &TrackShoes,
    ) -> Option<&Handle<Mesh>> {
        let CountMeshes { rungs, .. } = self.0.get(&(shoes.id(), count))?;
        rungs[rung].get(side).as_ref()
    }

    /// The mesh a belt of `count` links of `shoes` draws at `rung` on `side`, built now if no such
    /// belt has drawn it yet.
    pub(crate) fn rung_or_build(
        &mut self,
        count: usize,
        rung: usize,
        side: Side,
        shoes: &TrackShoes,
        meshes: &mut Assets<Mesh>,
    ) -> Handle<Mesh> {
        let CountMeshes { rungs, .. } = self.certified(count, shoes, meshes);
        let slot = rungs[rung].get_mut(side);
        if let Some(built) = slot {
            return built.clone();
        }
        let mesh = repeated_shoes(&rung_shoes(shoes, rung, side, meshes), count)
            .expect("every rung's repeatability is certified before any mesh is built");
        let handle = meshes.add(mesh);
        *slot = Some(handle.clone());
        handle
    }

    /// The entry of belts of `count` links of `shoes`, certified on the first call.
    fn certified(
        &mut self,
        count: usize,
        shoes: &TrackShoes,
        meshes: &Assets<Mesh>,
    ) -> &mut CountMeshes {
        (self.0.entry((shoes.id(), count))).or_insert_with(|| certify(shoes, count, meshes))
    }

    /// A fixture's meshes for belts of `count` links of `shoes`, one per rung, built from no shoe.
    #[cfg(test)]
    pub(crate) fn insert_fixture(
        &mut self,
        count: usize,
        shoes: &TrackShoes,
        rungs: Vec<PerSide<Handle<Mesh>>>,
    ) {
        self.0.insert(
            (shoes.id(), count),
            CountMeshes {
                reach: PerSide::default(),
                rungs: rungs.into_iter().map(|rung| rung.map(Some)).collect(),
            },
        );
    }
}

/// What each of `shoes` draws at `rung` on `side`, in list order.
fn rung_shoes<'a>(
    shoes: &TrackShoes,
    rung: usize,
    side: Side,
    meshes: &'a Assets<Mesh>,
) -> Vec<&'a Mesh> {
    let mesh = |mesh: &Handle<Mesh>| {
        (meshes.get(mesh))
            .expect("a track's shoes are read from a loaded glb, which holds them all")
    };
    shoes.rung_meshes(rung, side).map(mesh).collect()
}

/// Check every rung of `shoes` on both sides for belts of `count` links, before anything is built
/// from them, or refuse the view glb they were read from.
pub(crate) fn certify(shoes: &TrackShoes, count: usize, meshes: &Assets<Mesh>) -> CountMeshes {
    let mut reach = PerSide::new(0.0_f32, 0.0_f32);
    for rung in 0..shoes.rungs() {
        for (side, reach) in Side::ALL.into_iter().zip(reach.values_mut()) {
            let drawn = rung_shoes(shoes, rung, side, meshes);
            let (_, origin) = shoes.frame(side).correction_and_origin();
            let far = repeatable(&drawn, count)
                .and_then(|()| canonical_reach(&drawn, origin))
                .unwrap_or_else(|why| {
                    panic!(
                        "{:?}: rung {rung} {side:?} of the track's shoes cannot be laid over {count} \
                         links: {why}; export CPU-readable triangle lists with the same finite float \
                         attributes, and an addressable link count",
                        shoes.file(),
                    )
                });
            *reach = reach.max(far);
        }
    }
    CountMeshes {
        reach,
        rungs: vec![PerSide::new(None, None); shoes.rungs()],
    }
}

/// Whether [`repeated_shoes`] can lay `count` links of `shoes`, in list order: each whole on its own
/// ([`whole`]), all of one vertex layout, and every vertex and index of the belt addressable by a
/// `u32`.
fn repeatable(shoes: &[&Mesh], count: usize) -> Result<(), String> {
    assert!(
        count.is_multiple_of(shoes.len()),
        "`TrackSpec::check_shoe_repeat` refuses a sheet whose shoes do not divide its links"
    );
    if count > MAX_BELT_LINKS {
        return Err("link count exceeds the table's u32 record range".into());
    }
    let layout = |shoe: &Mesh| -> Vec<(&'static str, VertexFormat)> {
        let attributes = shoe.attributes();
        attributes.map(|(a, v)| (a.name, v.into())).collect()
    };
    for (index, shoe) in shoes.iter().enumerate() {
        whole(shoe).map_err(|why| format!("track.shoes[{index}]: {why}"))?;
        let (own, first) = (layout(shoe), layout(shoes[0]));
        if own != first {
            return Err(format!(
                "track.shoes[{index}] carries {own:?} where track.shoes[0] carries {first:?}, and a \
                 belt is one mesh"
            ));
        }
    }
    let addressable = |of: fn(&Mesh) -> usize| {
        let turn: usize = shoes.iter().map(|shoe| of(shoe)).sum();
        let belt = turn.checked_mul(count / shoes.len());
        belt.is_some_and(|total| total <= u32::MAX as usize)
    };
    if !addressable(corners) {
        return Err("more indices than a GPU draw can address".into());
    }
    if !addressable(Mesh::count_vertices) {
        return Err("more vertices than a u32 index reaches".into());
    }
    Ok(())
}

/// How many triangle corners `shoe` draws.
fn corners(shoe: &Mesh) -> usize {
    shoe.indices().map_or(shoe.count_vertices(), Indices::len)
}

/// Whether `shoe` alone can be laid along a belt: a triangle list of whole triangles over its own
/// vertices, whose data the main world holds, every attribute finite floats, one value per vertex.
fn whole(shoe: &Mesh) -> Result<(), String> {
    if shoe.primitive_topology() != PrimitiveTopology::TriangleList {
        return Err("not a triangle list".into());
    }
    let Ok(attributes) = shoe.try_attributes() else {
        return Err("its data lives in the render world only".into());
    };
    // Every copy's indices are offset by one vertex count while each attribute is copied whole, so
    // one attribute longer than the rest would shift every later link's corners.
    let mut length = None;
    for (attribute, values) in attributes {
        if *length.get_or_insert(values.len()) != values.len() {
            return Err(format!(
                "attribute `{}` has {} values where the others have {}; every vertex attribute \
                 needs one value per vertex",
                attribute.name,
                values.len(),
                length.expect("set by the first attribute"),
            ));
        }
        let finite = match values {
            VertexAttributeValues::Float32(values) => values.iter().all(|v| v.is_finite()),
            VertexAttributeValues::Float32x2(values) => {
                values.iter().flatten().all(|v| v.is_finite())
            }
            VertexAttributeValues::Float32x3(values) => {
                values.iter().flatten().all(|v| v.is_finite())
            }
            VertexAttributeValues::Float32x4(values) => {
                values.iter().flatten().all(|v| v.is_finite())
            }
            _ => {
                return Err(format!(
                    "attribute `{}` is {:?}",
                    attribute.name,
                    VertexFormat::from(values)
                ));
            }
        };
        if !finite {
            return Err(format!(
                "attribute `{}` contains a non-finite value",
                attribute.name
            ));
        }
    }
    let (vertices, corners) = (shoe.count_vertices(), corners(shoe));
    if vertices < 3 || corners < 3 || !corners.is_multiple_of(3) {
        return Err("shoe must contain complete triangles".into());
    }
    if (shoe.indices()).is_some_and(|indices| indices.iter().any(|index| index >= vertices)) {
        return Err("shoe triangle indexes past its vertex attributes".into());
    }
    Ok(())
}

/// The farthest any vertex of `shoes` stands from the canonical origin `origin` (mesh space), m:
/// the correction is a rotation, so mesh-space distance is canonical distance.
fn canonical_reach(shoes: &[&Mesh], origin: Vec3) -> Result<f32, String> {
    let mut reach = 0.0_f32;
    for (index, shoe) in shoes.iter().enumerate() {
        let Ok(VertexAttributeValues::Float32x3(positions)) =
            shoe.try_attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            return Err(format!("track.shoes[{index}]: no f32x3 positions"));
        };
        let distances = positions.iter().map(|&p| Vec3::from(p).distance(origin));
        reach = distances.fold(reach, f32::max);
    }
    if !origin.is_finite() || !reach.is_finite() {
        return Err(
            "canonical shoe bounds must be finite; repair the pin markers and coordinates".into(),
        );
    }
    Ok(reach)
}

/// `count` links wearing `shoes` in turn ([`worn_by`]), each tagged with its link in
/// [`ATTRIBUTE_RECORD`] and, for the fragment stage, which bevy hands no attribute of ours, in the
/// second UV set: every other attribute and index of the sources, link after link, nothing
/// transformed. Render-world only: no CPU reader needs the stack.
fn repeated_shoes(shoes: &[&Mesh], count: usize) -> Result<Mesh, String> {
    repeatable(shoes, count)?;
    // [`Mesh::merge`] joins index buffers only where both meshes have one, and starts from a mesh's
    // attributes: each shoe's own buffers, indexed alike, and nothing else a loaded mesh carries.
    let buffers = |shoe: &&Mesh| {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        for (attribute, values) in shoe.attributes() {
            mesh.insert_attribute(*attribute, values.clone());
        }
        mesh.insert_indices(Indices::U32(match shoe.indices() {
            Some(indices) => indices.iter().map(|index| index as u32).collect(),
            None => (0..shoe.count_vertices() as u32).collect(),
        }));
        mesh
    };
    let shoes: Vec<Mesh> = shoes.iter().map(buffers).collect();
    let worn = |link: usize| &shoes[worn_by(link, shoes.len())];
    let mut belt = worn(0).clone();
    for link in 1..count {
        belt.merge(worn(link)).map_err(|why| why.to_string())?;
    }
    let links: Vec<u32> = (0..count)
        .flat_map(|link| std::iter::repeat_n(link as u32, worn(link).count_vertices()))
        .collect();
    let read_by_fragments: Vec<[f32; 2]> = links.iter().map(|&link| [link as f32, 0.0]).collect();
    belt.insert_attribute(Mesh::ATTRIBUTE_UV_1, read_by_fragments);
    belt.insert_attribute(ATTRIBUTE_RECORD, links);
    belt.asset_usage = RenderAssetUsages::RENDER_WORLD;
    Ok(belt)
}

/// The belts' specimens for the warm-up: every kind's shoes at each rung, casting, as a belt does
/// until its shadow ribbon's first fit ([`super::shadow_proxy::ProxySide::mesh`]).
fn show_specimens(
    add: On<Add<warm_up::Rig>>,
    glbs: warm_up::Glbs,
    mut assets: BeltAssets,
    mut commands: Commands,
) {
    let group = warm_up::group(&mut commands, add.entity, VisualScope::WORLD_SOLID);
    for (shoe, worn) in glbs.shoes(&assets.meshes) {
        let (belt, table) = specimen(&shoe, &mut assets.buffers);
        let base = assets.standard.get(&worn);
        let base = base.expect("a loaded glb's materials load with it");
        let material = belt_material(base, table, &assets.terrain_shadow);
        let (belt, material) = (assets.meshes.add(belt), assets.materials.add(material));
        warm_up::show(&mut commands, group, &belt, &material);
    }
}

/// `shoe` as a belt of one link draws it, and a table page whose zero records place it: what a
/// material that places a belt's shoes is warmed on before any belt exists. The records turn
/// every vertex into the belt's origin, so it covers no pixel.
pub(crate) fn specimen(
    shoe: &Mesh,
    buffers: &mut Assets<ShaderBuffer>,
) -> (Mesh, Handle<ShaderBuffer>) {
    let belt = repeated_shoes(&[shoe], 1).expect("a shoe is certified for its whole belt");
    let table = buffers.add(ShaderBuffer::new(
        vec![0u8; (HEADER_RECORDS as usize + 1) * RECORD_BYTES],
        RenderAssetUsages::RENDER_WORLD,
    ));
    (belt, table)
}

/// The assets a belt's draw is built from.
#[derive(SystemParam)]
pub(crate) struct BeltAssets<'w> {
    pub(crate) meshes: ResMut<'w, Assets<Mesh>>,
    standard: Res<'w, Assets<StandardMaterial>>,
    materials: ResMut<'w, Assets<BeltMaterial>>,
    buffers: ResMut<'w, Assets<ShaderBuffer>>,
    cache: ResMut<'w, BeltMeshes>,
    table: ResMut<'w, BeltTable>,
    terrain_shadow: Res<'w, TerrainShadow>,
}

impl BeltAssets<'_> {
    /// Everything a belt drawing `frames` on `side` of the tank in `slot` carries, at rung 0: its mesh
    /// (built here if no belt of its shoes and count has drawn rung 0 yet), its look's shared material,
    /// its block of the table (`MeshTag` and [`BeltDraw`]) written with its header and spans, and its
    /// bounds.
    ///
    /// The block is lent here and given back when the [`BeltDraw`] leaves an entity, so a caller
    /// spawns or inserts the bundle it is handed.
    pub(crate) fn draw(
        &mut self,
        shoes: &TrackShoes,
        side: Side,
        frames: &BeltFrames,
        slot: &Slot,
    ) -> impl Bundle + use<> {
        let records = HEADER_RECORDS
            .checked_add(
                u32::try_from(frames.count()).expect("admitted link counts fit the table address"),
            )
            .expect("spec and live rig admission reserve the table header");
        let mesh = (self.cache).rung_or_build(frames.count(), 0, side, shoes, &mut self.meshes);
        let certified = (self.cache).certified(frames.count(), shoes, &self.meshes);
        let reach = *certified.reach.get(side);
        let base = self
            .standard
            .get(shoes.material())
            .expect("a track's shoes are read from a loaded glb, which holds their material");
        let (page, block) = self.table.lend(records, &mut self.buffers);
        let material = self.table.material(
            page,
            shoes.material(),
            base,
            &mut self.materials,
            &self.terrain_shadow,
        );
        let bytes = self
            .buffers
            .get_mut(&self.table.pages[page].buffer)
            .expect("lend owns the page's storage buffer")
            .into_inner()
            .cast_slice_mut::<u8>()
            .expect("belt pages retain MAIN_WORLD data for table writes");
        write_header(bytes, &block, frames, slot);
        write_spans(bytes, &block, frames);
        let (low, high) = frames.bounds(reach);
        (
            Mesh3d(mesh),
            MeshMaterial3d(material),
            MeshTag::new(block.start),
            BeltDraw {
                track: shoes.id(),
                page,
                block,
                reach,
            },
            NoAutoAabb,
            Aabb::from_min_max(low, high),
        )
    }
}

/// Where a belt's changed table reaches its page and its bounds: after every table writer (each
/// consumer orders its writer before this set), before visibility reads the bounds, and before
/// `AssetEventSystems` flushes the page's `Modified` event, which is the only way a page reaches
/// the render world (`bevy_render`'s `extract_render_asset`). So a table, its bounds and the GPU's
/// copy of it all belong to the frame that wrote the table.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct BeltUpload;

/// Write every changed table into its block and rewrite its bounds; mark each written page
/// modified once. A settled belt's table is unchanged ([`BeltFrames::fit`] marks nothing), so it
/// writes nothing.
fn upload_belt_frames(
    table: Res<BeltTable>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut belts: Query<(&BeltFrames, &BeltDraw, &mut Aabb), Changed<BeltFrames>>,
    mut written: Local<Vec<bool>>,
) {
    written.clear();
    written.resize(table.pages.len(), false);
    for (frames, draw, mut aabb) in &mut belts {
        let page = table
            .pages
            .get(draw.page)
            .expect("a live draw owns a live table page");
        let buffer = buffers
            .get_mut_untracked(&page.buffer)
            .expect("a page retains its storage buffer");
        let bytes = buffer
            .cast_slice_mut::<u8>()
            .expect("belt pages retain MAIN_WORLD data for frame uploads");
        write_spans(bytes, &draw.block, frames);
        written[draw.page] = true;
        let (low, high) = frames.bounds(draw.reach);
        aabb.set_if_neq(Aabb::from_min_max(low, high));
    }
    for (page, _) in table.pages.iter().zip(written.iter()).filter(|(_, w)| **w) {
        buffers
            .get_mut(&page.buffer)
            .expect("a written page retains its buffer")
            .into_inner();
    }
}

/// Drop the meshes of every track and link count no live belt draws: a despawned tank's, or the
/// count the sandbox's knob left. In `Last`, after every system that spawns or resizes a table this
/// frame, so a count drawn this frame is never dropped under its belt.
fn evict_unused_counts(mut cache: ResMut<BeltMeshes>, belts: Query<(&BeltDraw, &BeltFrames)>) {
    let live = |&(track, count): &(AssetId<Mesh>, usize)| {
        (belts.iter()).any(|(draw, frames)| draw.track == track && frames.count() == count)
    };
    if !cache.0.keys().all(live) {
        cache.0.retain(|key, _| live(key));
    }
}

/// The belt draw's material, mesh cache, table and upload. Mounted by
/// [`super::link_view::plugin`].
pub(crate) fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<BeltMaterial>::default())
        .add_observer(show_specimens);
    schedule(app);
}

/// Everything [`plugin`] mounts but the material's render plugin.
fn schedule(app: &mut App) {
    // A composition with no world (the track sandbox) draws its belts with no field.
    app.init_resource::<TerrainShadow>()
        .init_resource::<BeltMeshes>()
        .init_resource::<BeltTable>()
        .configure_sets(
            PostUpdate,
            BeltUpload
                .before(VisibilitySystems::CheckVisibility)
                .before(AssetEventSystems),
        )
        .add_systems(PostUpdate, upload_belt_frames.in_set(BeltUpload))
        .add_systems(Last, evict_unused_counts);
}

#[cfg(test)]
mod tests {
    use super::super::link_view::{LinkFrame, Stragglers};
    use super::*;
    use crate::tank_slot::Slots;

    /// A two-triangle fixture shoe with every attribute kind the shipped shoe carries.
    fn fixture_shoe() -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_POSITION,
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [1.0, 1.0, 0.0],
            ],
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 4])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; 4])
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, vec![[1.0, 0.0, 0.0, 1.0]; 4])
        .with_inserted_indices(Indices::U16(vec![0, 1, 2, 2, 1, 3]))
    }

    /// One listed shoe of `levels` levels per side, each its own asset of the fixture shoe.
    fn fixture_track(assets: &mut Assets<Mesh>, levels: usize) -> TrackShoes {
        let levels = (0..levels)
            .map(|_| PerSide::new(assets.add(fixture_shoe()), assets.add(fixture_shoe())))
            .collect();
        TrackShoes::fixture(vec![("Shoe", levels)], Handle::default())
    }

    /// A triangle at height `height`, un-indexed, with the fixture shoe's attributes: a listed shoe
    /// of another shape and another vertex count.
    fn fixture_triangle(height: f32) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_POSITION,
            vec![[0.0, height, 0.0], [1.0, height, 0.0], [0.0, height, 1.0]],
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, vec![[1.0, 0.0, 0.0, 1.0]; 3])
    }

    /// GPU MEMORY GOES TO WHAT IS DRAWN. A repeated mesh holds a shoe for every link (DERIVED ~5 MB
    /// per side at rung 0 of a 97-link belt), so a belt's rungs are built one at a time, the first
    /// time a belt of that track and count draws each, and once however many belts draw it.
    #[test]
    fn a_count_builds_only_the_rungs_drawn() {
        const COUNT: usize = 5;
        let mut assets = Assets::<Mesh>::default();
        let track = fixture_track(&mut assets, 3);
        let shoes = assets.len();
        let mut cache = BeltMeshes::default();
        let far = cache.rung_or_build(COUNT, 2, Side::Left, &track, &mut assets);
        assert_eq!(assets.len(), shoes + 1, "one rung on one side is one mesh");
        assert!(cache.rung(COUNT, 0, Side::Left, &track).is_none());
        assert!(cache.rung(COUNT, 2, Side::Right, &track).is_none());
        assert_eq!(
            cache.rung_or_build(COUNT, 2, Side::Left, &track, &mut assets),
            far,
            "a built rung is shared, never rebuilt",
        );
        assert_eq!(assets.len(), shoes + 1);
    }

    /// The track [`spawn_drawn`] hangs a belt of.
    #[derive(Resource)]
    struct Worn(TrackShoes);

    /// Make the next belts wear a new shoe of `levels` levels, its meshes and its `StandardMaterial`
    /// its own, as each kind's view glb gives one.
    fn wear_new_shoe(world: &mut World, levels: usize) {
        let look = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::default());
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let levels = (0..levels)
            .map(|_| PerSide::new(meshes.add(fixture_shoe()), meshes.add(fixture_shoe())))
            .collect();
        let shoes = TrackShoes::fixture(vec![("Shoe", levels)], look);
        world.insert_resource(Worn(shoes));
    }

    /// A world holding every asset store and resource a belt's draw takes, and a shoe of `levels`
    /// levels to wear.
    fn draw_world(levels: usize) -> World {
        let mut world = World::new();
        world.insert_resource(Assets::<Mesh>::default());
        world.insert_resource(Assets::<StandardMaterial>::default());
        world.insert_resource(Assets::<BeltMaterial>::default());
        world.insert_resource(Assets::<ShaderBuffer>::default());
        world.init_resource::<BeltMeshes>();
        world.init_resource::<BeltTable>();
        world.init_resource::<TerrainShadow>();
        world.init_resource::<Slots>();
        wear_new_shoe(&mut world, levels);
        world
    }

    /// Spawn a belt drawing `frames` on `side` of a tank of its own, whose slot it holds itself.
    fn spawn_drawn(world: &mut World, side: Side, frames: BeltFrames) -> Entity {
        use bevy::ecs::system::RunSystemOnce;
        world
            .run_system_once_with(
                |In((side, frames)): In<(Side, BeltFrames)>,
                 worn: Res<Worn>,
                 mut assets: BeltAssets,
                 mut slots: ResMut<Slots>,
                 mut commands: Commands| {
                    let slot = slots.take();
                    let draw = assets.draw(&worn.0, side, &frames, &slot);
                    commands.spawn((frames, draw, slot)).id()
                },
                (side, frames),
            )
            .expect("the draw runs")
    }

    /// Two kinds' shoes at ONE link count share nothing: each belt draws its own shoe in its own
    /// material, and a kind whose last tank has gone lets go of its meshes while the other keeps
    /// its own. Mutants: a cache keyed by the count alone, which draws the first tank's shoes on the
    /// second; an eviction by the count alone, which holds a gone kind's meshes for the match.
    #[test]
    fn two_shoes_of_one_count_share_no_mesh_material_or_eviction() {
        use bevy::ecs::system::RunSystemOnce;
        const COUNT: usize = 5;
        let side = Side::Left;
        let table = || BeltFrames::new(LinkFrame::default(), 0.0, COUNT);
        let mut world = draw_world(1);
        let gone = spawn_drawn(&mut world, side, table());
        let first = world.remove_resource::<Worn>().expect("worn").0;
        wear_new_shoe(&mut world, 1);
        let stays = spawn_drawn(&mut world, side, table());

        let mesh = |world: &World, belt| world.get::<Mesh3d>(belt).expect("drawn").id();
        let material = |world: &World, belt| {
            let material = world.get::<MeshMaterial3d<BeltMaterial>>(belt);
            material.expect("drawn").id()
        };
        assert_ne!(mesh(&world, gone), mesh(&world, stays));
        assert_ne!(material(&world, gone), material(&world, stays));

        let built = |world: &World, shoes: &TrackShoes| {
            let cache = world.resource::<BeltMeshes>();
            cache.rung(COUNT, 0, side, shoes).is_some()
        };
        world.run_system_once(evict_unused_counts).unwrap();
        assert!(built(&world, &first), "a drawn belt keeps its meshes");
        world.despawn(gone);
        world.run_system_once(evict_unused_counts).unwrap();
        assert!(!built(&world, &first), "no belt wears the first shoe");
        assert!(built(&world, &world.resource::<Worn>().0));
    }

    /// Table record `record` of a page's bytes.
    fn record(bytes: &[u8], record: u32) -> Vec4 {
        let start = record as usize * RECORD_BYTES;
        Vec4::from_array(std::array::from_fn(|lane| {
            let at = start + 4 * lane;
            f32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
        }))
    }

    /// ONE MATERIAL PER LOOK, ONE BLOCK PER BELT. Belts of different tanks must wear the same
    /// material and, at one count, rung and side, the same mesh: bevy batches on exactly those two
    /// (`Opaque3dBatchSetKey` keys the material's bind group, the bin the mesh), so a material per
    /// belt costs a batch set per belt. Each belt's records live in its own block, at the record
    /// its `MeshTag` names, which is all the vertex stage has to find them by: blocks that overlap
    /// would draw one belt's shoes on another's spans. A despawned belt's block goes to the next
    /// belt, so a respawn does not grow the table.
    #[test]
    fn belts_share_one_material_and_each_reads_its_own_block() {
        const COUNT: usize = 6;
        const PITCH: f32 = 0.1;
        let mut world = draw_world(2);
        let table = |lateral_x: f32, lift: f32| {
            let stations: Vec<Vec2> = (0..COUNT)
                .map(|i| Vec2::new(i as f32 * PITCH, lift + (i % 2) as f32 * 0.03))
                .collect();
            let mut frames = BeltFrames::new(LinkFrame::default(), lateral_x, COUNT);
            frames.fit(&stations, 0.0, PITCH, Stragglers::Keep);
            frames
        };
        let belts = [
            spawn_drawn(&mut world, Side::Left, table(-1.5, 0.0)),
            spawn_drawn(&mut world, Side::Right, table(1.5, 0.2)),
            spawn_drawn(&mut world, Side::Left, table(-1.5, 0.4)),
        ];

        let material = |belt: Entity| {
            world
                .get::<MeshMaterial3d<BeltMaterial>>(belt)
                .expect("a drawn belt")
                .id()
        };
        assert!(
            belts
                .iter()
                .all(|&belt| material(belt) == material(belts[0])),
            "every belt of one look wears one material",
        );
        let mesh = |belt: Entity| world.get::<Mesh3d>(belt).expect("a drawn belt").id();
        assert_eq!(
            mesh(belts[0]),
            mesh(belts[2]),
            "one count, rung and side, one mesh"
        );

        let tag = |world: &World, belt: Entity| world.get::<MeshTag>(belt).expect("a tag").value;
        let slot = |world: &World, belt| world.get::<Slot>(belt).expect("a slot").index();
        let page = world.resource::<BeltTable>().pages[0].buffer.clone();
        let bytes = world
            .resource::<Assets<ShaderBuffer>>()
            .get(&page)
            .expect("the page")
            .cast_slice::<u8>()
            .map(<[u8]>::to_vec)
            .expect("a main-world page");
        let mut starts: Vec<u32> = belts.iter().map(|&belt| tag(&world, belt)).collect();
        for &belt in &belts {
            let block = tag(&world, belt);
            let frames = world.get::<BeltFrames>(belt).expect("its table");
            let (correction, origin) = frames.frame().correction_and_origin();
            assert_eq!(
                record(&bytes, block),
                correction.x_axis.extend(slot(&world, belt) as f32),
                "the header names this belt's tank",
            );
            assert_eq!(
                record(&bytes, block + 3),
                origin.extend(frames.lateral_x()),
                "the header carries this belt's lateral centre",
            );
            for link in 0..COUNT {
                let [a, b] = frames.span(link).joints();
                assert_eq!(
                    record(&bytes, block + HEADER_RECORDS + link as u32),
                    Vec4::new(a.x, a.y, b.x, b.y),
                    "link {link} reads its own span",
                );
            }
        }
        starts.sort_unstable();
        assert!(
            starts
                .windows(2)
                .all(|pair| pair[1] - pair[0] >= HEADER_RECORDS + COUNT as u32),
            "blocks never overlap: {starts:?}",
        );

        let freed = tag(&world, belts[1]);
        world.despawn(belts[1]);
        let next = spawn_drawn(&mut world, Side::Right, table(1.5, 0.6));
        assert_eq!(
            tag(&world, next),
            freed,
            "a despawned belt's block is lent again"
        );
        assert_eq!(world.resource::<BeltTable>().pages.len(), 1);
    }

    /// A CHANGED TABLE REACHES THE RENDER WORLD IN THE FRAME IT CHANGED. A page reaches the render
    /// world only through its `AssetEvent`, flushed in `AssetEventSystems`; an upload after the
    /// flush would leave the first frame of every change (motion onset, a teleport, a respawn)
    /// drawing last frame's spans under this frame's hull, wheels, bounds and prints. The schedule
    /// must order the upload before the flush (an unordered pair can run either way, frame to
    /// frame), and a reader in `Last`, after this frame's flush, must see the page modified in the
    /// frame its table changed, with the new spans in it, and see nothing in a frame no table
    /// changed.
    #[test]
    fn a_changed_table_reaches_the_render_world_in_the_frame_it_changed() {
        use bevy::ecs::schedule::{NodeId, Schedules};

        /// Whether `PostUpdate` orders set `first` ahead of set `then` by a path of ordering edges.
        fn ordered(app: &App, first: impl SystemSet, then: impl SystemSet) -> bool {
            let graph = app
                .world()
                .resource::<Schedules>()
                .get(PostUpdate)
                .expect("PostUpdate")
                .graph();
            let node = |set| graph.system_sets.get_key(set).map(NodeId::Set);
            let (Some(from), Some(to)) = (node(first.intern()), node(then.intern())) else {
                return false;
            };
            super::super::schedule_path::orders(graph, from, to)
        }

        #[derive(Resource, Default)]
        struct Flushed(Vec<AssetId<ShaderBuffer>>);
        fn flushed(mut events: MessageReader<AssetEvent<ShaderBuffer>>, mut seen: ResMut<Flushed>) {
            seen.0 = events
                .read()
                .filter_map(|event| match event {
                    AssetEvent::Modified { id } => Some(*id),
                    _ => None,
                })
                .collect();
        }

        const COUNT: usize = 5;
        const PITCH: f32 = 0.1;
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<BeltMaterial>()
            .init_asset::<ShaderBuffer>()
            .init_resource::<Flushed>()
            .init_resource::<Slots>()
            .add_systems(Last, flushed);
        schedule(&mut app);
        wear_new_shoe(app.world_mut(), 1);
        let belt = spawn_drawn(
            app.world_mut(),
            Side::Right,
            BeltFrames::new(LinkFrame::default(), 1.5, COUNT),
        );
        let page = app.world().resource::<BeltTable>().pages[0].buffer.id();
        app.update();
        assert!(
            ordered(&app, BeltUpload, AssetEventSystems),
            "the upload is ordered before the asset-event flush",
        );
        app.update();
        assert!(
            app.world().resource::<Flushed>().0.is_empty(),
            "a frame no table changed sends no page",
        );

        let stations: Vec<Vec2> = (0..COUNT)
            .map(|i| Vec2::new(i as f32 * PITCH, 0.3))
            .collect();
        assert!(
            app.world_mut()
                .get_mut::<BeltFrames>(belt)
                .expect("the table")
                .fit(&stations, 0.0, PITCH, Stragglers::Keep)
        );
        app.update();
        assert_eq!(
            app.world().resource::<Flushed>().0,
            vec![page],
            "the page reaches the render world in the frame its table changed, once",
        );
        let block = app.world().get::<MeshTag>(belt).expect("a tag").value;
        let bytes = app
            .world()
            .resource::<Assets<ShaderBuffer>>()
            .get(page)
            .and_then(|page| page.cast_slice::<u8>().map(<[u8]>::to_vec))
            .expect("a main-world page");
        let [a, b] = app
            .world()
            .get::<BeltFrames>(belt)
            .expect("the table")
            .span(0)
            .joints();
        assert_eq!(
            record(&bytes, block + HEADER_RECORDS),
            Vec4::new(a.x, a.y, b.x, b.y)
        );
    }

    /// Certification must reject malformed geometry before repetition allocates any output.
    /// GPU draws rely on finite attributes, complete triangles and representable index counts.
    #[test]
    fn shoe_certification_checks_geometry_and_the_draw_index_count() {
        let source = fixture_shoe();
        let count = u32::MAX as usize / source.count_vertices();
        assert!(
            repeatable(&[&source], count)
                .unwrap_err()
                .contains("indices")
        );
        let bad =
            fixture_shoe().with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[f32::NAN; 3]; 4]);
        assert!(whole(&bad).unwrap_err().contains("non-finite"));
        assert!(canonical_reach(&[&source], Vec3::splat(f32::MAX)).is_err());
        let bad = fixture_shoe().with_inserted_indices(Indices::U32(vec![0, 1, 99]));
        assert!(whole(&bad).unwrap_err().contains("indexes past"));
    }

    /// Repetition offsets each link's indices by the shoe's vertex count while copying every
    /// attribute whole, so each attribute must hold exactly one value per vertex. Bevy's own count
    /// is the shortest attribute's: four positions under three normals would draw every later
    /// link's triangles from its neighbour's positions.
    #[test]
    fn shoe_certification_refuses_attributes_of_unequal_length() {
        let bad = fixture_shoe()
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 3])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; 3])
            .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, vec![[1.0, 0.0, 0.0, 1.0]; 3])
            .with_inserted_indices(Indices::U16(vec![0, 1, 2]));
        let refusal = repeated_shoes(&[&bad], 4).expect_err("unequal attributes cannot repeat");
        assert!(refusal.contains("one value per vertex"), "{refusal}");
    }

    /// A rung a belt cannot repeat refuses the whole track as its file is read, however far the rung
    /// is from what the first belt draws: found at its switch distance, it would stop a match.
    #[test]
    fn a_malformed_rung_refuses_the_whole_track() {
        const COUNT: usize = 4; // FIXTURE DATA: a small repeated mesh.
        let mut assets = Assets::<Mesh>::default();
        let track = fixture_track(&mut assets, 3);
        certify(&track, COUNT, &assets);
        let tagged = fixture_shoe().with_inserted_attribute(
            MeshVertexAttribute::new("FixtureTag", 0x0B31_7173, VertexFormat::Uint32),
            vec![0_u32; 4],
        );
        let last = track.rung_meshes(2, Side::Right).next().expect("a shoe");
        assets.insert(last, tagged).expect("the fixture id");
        let certified = || certify(&track, COUNT, &assets);
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(certified)).is_err());
    }

    /// A belt is one mesh, so a listed shoe that lacks an attribute of the first is refused by its
    /// place in the list: merged, its links would be drawn from the next shoe's vertices.
    #[test]
    fn a_shoe_of_another_vertex_layout_is_refused_by_its_place() {
        let (first, mut second) = (fixture_shoe(), fixture_triangle(0.0));
        assert_eq!(repeatable(&[&first, &second], 4), Ok(()));
        second.remove_attribute(Mesh::ATTRIBUTE_TANGENT);
        let refusal = repeatable(&[&first, &second], 4).expect_err("no tangents");
        assert!(refusal.starts_with("track.shoes[1] "), "{refusal}");
    }

    /// A belt is culled by its bounds, which its reach grows from the links' anchors: the reach is
    /// the farthest vertex of ANY listed shoe. The first's alone would cull a belt whose taller
    /// shoes are still on screen.
    #[test]
    fn a_belts_reach_is_the_farthest_vertex_of_any_shoe() {
        const TALL: f32 = 7.0; // FIXTURE: far past the fixture shoe's own corners.
        let mut assets = Assets::<Mesh>::default();
        let mut shoe = |mesh: Mesh| vec![PerSide::new(assets.add(mesh.clone()), assets.add(mesh))];
        let listed = vec![
            ("Low", shoe(fixture_shoe())),
            ("Tall", shoe(fixture_triangle(TALL))),
        ];
        let track = TrackShoes::fixture(listed, Handle::default());
        let CountMeshes { reach, .. } = certify(&track, 4, &assets);
        assert!(reach.values().all(|&reach| reach >= TALL), "{reach:?}");
    }

    /// The repeated mesh is the draw's geometry: on both sides, at every rung, link `m` must be the
    /// level shoe `m mod n` of the list draws there, tagged `m`, its triangles indexing its own
    /// vertices. The vertex shader relies on the tag to read a vertex's record; a link indexing a
    /// neighbour's vertices would draw torn shoes. FIXTURE: shoes of unlike shape, vertex count and
    /// chain, one of them twice a turn, some meshes without indices, no two meshes alike. At rung 1
    /// the horned shoe is past its last level and the plain one is not.
    #[test]
    fn every_link_is_its_own_shoe_of_the_list_tagged_with_its_number() {
        const COUNT: usize = 6; // FIXTURE: two turns of the list.
        let mut assets = Assets::<Mesh>::default();
        let mut pair = |[left, right]: [Mesh; 2]| PerSide::new(assets.add(left), assets.add(right));
        let plain = pair([0.0, 1.0].map(|z| fixture_shoe().translated_by(Vec3::Z * z)));
        let reduced = pair([1.0, 2.0].map(fixture_triangle));
        let horned = pair([3.0, 4.0].map(fixture_triangle));
        let track = TrackShoes::fixture(
            vec![
                ("Plain", vec![plain.clone(), reduced.clone()]),
                ("Plain", vec![plain.clone(), reduced.clone()]),
                ("Horned", vec![horned.clone()]),
            ],
            Handle::default(),
        );
        let drawn = [[&plain, &plain, &horned], [&reduced, &reduced, &horned]];
        let mut cache = BeltMeshes::default();
        for (rung, listed) in drawn.iter().enumerate() {
            for side in Side::ALL {
                let belt = cache.rung_or_build(COUNT, rung, side, &track, &mut assets);
                let belt = assets.get(&belt).expect("the cache holds what it built");
                let Some(VertexAttributeValues::Uint32(links)) = belt.attribute(ATTRIBUTE_RECORD)
                else {
                    panic!("the link tag is a u32 per vertex");
                };
                let Some(Indices::U32(indices)) = belt.indices() else {
                    panic!("the repeat indexes in u32");
                };
                let Some(VertexAttributeValues::Float32x2(read)) =
                    belt.attribute(Mesh::ATTRIBUTE_UV_1)
                else {
                    panic!("the fragment's copy is an f32x2 per vertex");
                };
                assert!(
                    read.iter()
                        .zip(links)
                        .all(|(uv, &link)| uv[0] == link as f32)
                );
                let (mut vertex, mut corner) = (0, 0);
                for (link, shoe) in listed.iter().chain(listed).enumerate() {
                    let what = format!("rung {rung} {side:?} link {link}");
                    let shoe = assets.get(shoe.get(side)).expect("a fixture mesh");
                    let vertices = vertex..vertex + shoe.count_vertices();
                    let tags = &links[vertices.clone()];
                    assert!(tags.iter().all(|&tag| tag as usize == link), "{what}");
                    for (attribute, values) in shoe.attributes() {
                        let laid = belt.attribute(attribute.id).expect("every attribute");
                        let size = values.get_bytes().len() / values.len();
                        assert_eq!(
                            &laid.get_bytes()[vertices.start * size..vertices.end * size],
                            values.get_bytes(),
                            "{what}: its own shoe's {}",
                            attribute.name
                        );
                    }
                    let own: Vec<usize> = match shoe.indices() {
                        Some(indices) => indices.iter().collect(),
                        None => (0..shoe.count_vertices()).collect(),
                    };
                    let laid = &indices[corner..corner + own.len()];
                    let laid = laid.iter().map(|&index| index as usize - vertices.start);
                    assert_eq!(laid.collect::<Vec<_>>(), own, "{what}");
                    (vertex, corner) = (vertices.end, corner + own.len());
                }
                assert_eq!(vertex, belt.count_vertices());
                assert_eq!(corner, indices.len());
            }
        }
    }
}
