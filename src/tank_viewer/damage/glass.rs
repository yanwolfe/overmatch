//! Armour the player looks through (`assets/shaders/tank_glass.wesl`), one layer deep, drawn three times over:
//!
//! * [`Glass::backing`] darkens what is behind the tank and not what is in it, once however many plates lie there, so that
//!   both stand out before sunlit ground as in a dark room. A pixel's alpha says whether it is done: 1 in the world, and
//!   [`Glass::keeps`] where a plate has darkened it or a component of the tank is drawn (`super::PartLook`).
//! * [`Glass::veil`] lays the depth of all of it.
//! * The glass itself is drawn where it is the nearest. Ten plates behind each other so stay as clear as one.
//!
//! A track that runs wears the same three over its belt's own shoes ([`BeltGlass`]).

use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{
    ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, BlendComponent, BlendFactor, BlendOperation, BlendState, ColorWrites,
    RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;

use crate::tank_surface::Srgb;
use crate::tank_viewer::look;
use crate::track::belt_draw;

/// Resolution: so much nearer than it is, in metres, it sorts among what is see-through, by more than the middles of any
/// two pieces of a tank lie apart: the backing is drawn before what is see-through in the tank, that before the veil, which
/// would hide it, all of the veil before any glass, and what is well before the tank after all of them.
const BACKING: f32 = -8.0;
const VEIL: f32 = 8.0;
const GLASS: f32 = 16.0;

#[derive(Asset, TypePath, AsBindGroup, Clone)]
#[bind_group_data(GlassKey)]
pub(crate) struct Glass {
    #[uniform(0)]
    tint: Tint,
    layer: Layer,
}

/// Which of the three it is.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Layer {
    Backing,
    Veil,
    Glass,
}

#[derive(ShaderType, Clone, Default)]
struct Tint {
    /// rgb: linear. w: how much of what is behind it it hides, seen square on.
    colour: Vec4,
    /// x: how much more at its edges. y: how narrow they are. z: how bright what stands upright is.
    edge: Vec4,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct GlassKey(Layer);

impl From<&Glass> for GlassKey {
    fn from(glass: &Glass) -> Self {
        Self(glass.layer)
    }
}

impl Glass {
    /// How much of its light what is behind the tank keeps.
    pub(super) fn keeps() -> f32 {
        1.0 - look::get().damage.behind.0.0
    }

    pub(super) fn backing() -> Self {
        // The shader's output is `keeps` in all four channels, whichever way the plate faces.
        Self {
            tint: Tint {
                colour: Vec4::splat(Self::keeps()),
                edge: vec4(0.0, 1.0, 1.0, 0.0),
            },
            layer: Layer::Backing,
        }
    }

    pub(super) fn veil() -> Self {
        Self {
            tint: Tint::default(),
            layer: Layer::Veil,
        }
    }

    pub(super) fn of(tint: Srgb) -> Self {
        let look = &look::get().damage;
        let colour = look::colour(tint, 1.0).to_linear().to_vec3();
        let (edges, narrow, upright) = (look.edges.0.0, look.edges_narrow.0.0, look.upright.0.0);
        Self {
            tint: Tint {
                colour: colour.extend(look.square_on.0.0),
                edge: vec4(edges, narrow, upright, 0.0),
            },
            layer: Layer::Glass,
        }
    }
}

/// Of `keeps` in all channels over a pixel: times `keeps + (1 - alpha)`, which is `keeps` where the alpha is 1 and 1 where
/// it is `keeps`, as this leaves it.
const ONCE: BlendState = BlendState {
    color: BlendComponent {
        src_factor: BlendFactor::Dst,
        dst_factor: BlendFactor::OneMinusDstAlpha,
        operation: BlendOperation::Add,
    },
    alpha: BlendComponent {
        src_factor: BlendFactor::One,
        dst_factor: BlendFactor::One,
        operation: BlendOperation::Min,
    },
};

impl Material for Glass {
    fn fragment_shader() -> ShaderRef {
        "shaders/tank_glass.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn depth_bias(&self) -> f32 {
        match self.layer {
            Layer::Backing => BACKING,
            Layer::Veil => VEIL,
            Layer::Glass => GLASS,
        }
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &bevy::pbr::MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let GlassKey(layer) = key.bind_group_data;
        let fragment = descriptor.fragment.as_mut();
        let targets = &mut fragment.expect("a mesh has a fragment stage").targets;
        let targets =
            (targets.iter_mut()).map(|target| target.as_mut().expect("a view has its colour"));
        match layer {
            Layer::Backing => targets.for_each(|target| target.blend = Some(ONCE)),
            Layer::Veil => {
                let depth = descriptor.depth_stencil.as_mut();
                depth.expect("a view has its depth").depth_write_enabled = Some(true);
                targets.for_each(|target| target.write_mask = ColorWrites::empty());
            }
            Layer::Glass => {}
        }
        Ok(())
    }
}

/// [`Glass`] over a belt's mesh, each shoe where the belt places it.
pub(crate) type BeltGlass = ExtendedMaterial<Glass, Placed>;

/// The belt's half: the page of [`belt_draw::BeltTable`] that its block lies on.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub(crate) struct Placed {
    #[storage(100, read_only)]
    pub(crate) table: Handle<ShaderBuffer>,
}

impl MaterialExtension for Placed {
    fn vertex_shader() -> ShaderRef {
        belt_draw::MESH_SHADER.into()
    }

    fn enable_prepass() -> bool {
        Glass::enable_prepass()
    }

    fn enable_shadows() -> bool {
        Glass::enable_shadows()
    }

    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        belt_draw::bind_record_attribute(descriptor, layout)
    }
}
