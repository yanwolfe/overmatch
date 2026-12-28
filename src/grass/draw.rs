//! The tufts on the GPU: batches of strips that are all alike, each strip stood on the ground by its tuft's
//! record (`shaders/tuft_mesh.wesl`), as small rubble is by its crumb's (`construction::view::crumbs`).
//!
//! A pile is one draw, of the batch that holds as many tufts as may stand at its distance, or a few more; its
//! `MeshTag` is its place among the table's piles. All of them share one material and a few meshes, so the
//! engine draws a whole field in as many draw calls as there are batches.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{
    ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::{ShaderDefVal, ShaderRef};

use super::look::{BENT_M, FEW_STRIPS, FULL_M, StrawLanes, TALLEST_M};
use super::table::{STEEPEST, Sort, TILE_M};
use crate::terrain_shadow::TerrainShadowUniform;
use crate::track::belt_draw::{ATTRIBUTE_RECORD, bind_record_attribute};

/// Resolution: the strips of a tuft near by, as few as still make a bunch: one more of them is five vertices to
/// every tuft there.
const TALL_STRIPS: u32 = 6;
const SHORT_STRIPS: u32 = 4;
/// Resolution: how far up a bent strip its one joint is. A second would add two vertices to every strip near
/// by.
const JOINT: f32 = 0.55;
/// Resolution: the fewest tufts of a batch. Smaller ones would save few vertices and add draw calls.
const LEAST_BATCH: u32 = 16;

/// What the tufts add to the material that lights them.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct Tufts {
    /// [`super::table::Table::tufts`].
    #[storage(100, read_only, visibility(vertex))]
    pub(super) table: Handle<ShaderBuffer>,
    /// [`super::table::Pile::record`] of each pile.
    #[storage(101, read_only, visibility(vertex))]
    pub(super) piles: Handle<ShaderBuffer>,
    #[uniform(102)]
    pub(super) lanes: TuftLanes,
    /// The track prints' world layer ([`crate::track_prints`]).
    #[texture(103, visibility(vertex))]
    #[sampler(104, visibility(vertex))]
    pub(super) prints: Handle<Image>,
    /// The terrain shadow ([`crate::terrain_shadow::TerrainShadow`]).
    #[texture(150, sample_type = "float", filterable = false)]
    pub(crate) terrain_shadow_field: Option<Handle<Image>>,
    #[uniform(151)]
    pub(crate) terrain_shadow: TerrainShadowUniform,
}

#[derive(ShaderType, Reflect, Debug, Clone, Copy, Default)]
pub(super) struct TuftLanes {
    pub(super) straw: StrawLanes,
    /// World XZ to the UV of [`Tufts::prints`].
    pub(super) print_world: Vec4,
}

impl MaterialExtension for Tufts {
    fn vertex_shader() -> ShaderRef {
        "shaders/tuft_mesh.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        crate::terrain_shadow::SHADOWED_STANDARD_SHADER.into()
    }

    /// The main pass writes the depth that is read after it (`scene_depth`).
    fn enable_prepass() -> bool {
        false
    }

    /// A tuft's shadow would be a smudge about its foot, which is dark already.
    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.vertex.shader_defs.extend([
            ShaderDefVal::UInt("TUFT_TILE_M".into(), TILE_M.into()),
            ShaderDefVal::UInt("TUFT_TALLEST_M".into(), TALLEST_M.into()),
            ShaderDefVal::UInt("TUFT_STEEPEST".into(), STEEPEST.into()),
            ShaderDefVal::UInt("TUFT_FEW_STRIPS".into(), FEW_STRIPS),
        ]);
        bind_record_attribute(descriptor, layout)
    }
}

pub(crate) type TuftMaterial = ExtendedMaterial<StandardMaterial, Tufts>;

/// How a batch is cut: so many tufts, of so many strips each, bent or straight.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) struct Cut {
    strips: u32,
    bent: bool,
    pub(super) tufts: u32,
}

impl Cut {
    /// The cut for `standing` tufts of `sort`, the nearest of them `near_m` from the eye or farther.
    pub(super) fn of(sort: Sort, standing: u32, near_m: f32) -> Self {
        let all = match sort {
            Sort::Tall => TALL_STRIPS,
            Sort::Short => SHORT_STRIPS,
        };
        Self {
            strips: if near_m < FULL_M[1] { all } else { FEW_STRIPS },
            bent: near_m < BENT_M[1],
            tufts: standing.next_power_of_two().max(LEAST_BATCH),
        }
    }

    /// Every cut that [`Self::of`] may give a pile of `sort` with `count` tufts, at any distance.
    pub(super) fn every(sort: Sort, count: u32) -> impl Iterator<Item = Self> {
        let sizes = std::iter::successors(Some(1_u32), |size| size.checked_mul(2))
            .take_while(move |size| *size < 2 * count.max(1));
        sizes.flat_map(move |size| {
            // At the eye, where the strips are straight, and where they are few.
            [0.0, BENT_M[1], FULL_M[1]].map(|near_m| Self::of(sort, size, near_m))
        })
    }

    pub(super) fn mesh(self) -> Mesh {
        let (corners, faces): (&[[f32; 2]], &[u32]) = if self.bent {
            (
                &[
                    [-1.0, 0.0],
                    [1.0, 0.0],
                    [-1.0, JOINT],
                    [1.0, JOINT],
                    [0.0, 1.0],
                ],
                &[0, 1, 2, 2, 1, 3, 2, 3, 4],
            )
        } else {
            (&[[-1.0, 0.0], [1.0, 0.0], [0.0, 1.0]], &[0, 1, 2])
        };
        let (mut positions, mut tufts, mut indices) = (Vec::new(), Vec::new(), Vec::new());
        for tuft in 0..self.tufts {
            for strip in 0..self.strips {
                let first = positions.len() as u32;
                positions.extend(corners.iter().map(|[side, up]| [*side, *up, strip as f32]));
                tufts.extend(corners.iter().map(|_| tuft));
                indices.extend(faces.iter().map(|corner| first + corner));
            }
        }
        // The shader writes both; the engine's vertex layout has them only where the mesh does.
        let up = vec![[0.0_f32, 1.0, 0.0]; positions.len()];
        let white = vec![[1.0_f32; 4]; positions.len()];
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, white)
        .with_inserted_attribute(ATTRIBUTE_RECORD, tufts)
        .with_inserted_indices(Indices::U32(indices))
    }
}
