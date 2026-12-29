//! Armour the player looks through (`assets/shaders/tank_glass.wesl`), one layer deep: a [`Glass::veil`] over
//! all of it lays its depth first, and the glass itself is drawn where it is the nearest. Ten plates behind each
//! other so stay as clear as one, and a face the section cuts into them is whole.

use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ColorWrites, ShaderType};
use bevy::shader::ShaderRef;

use crate::tank_cut::{Cuts, IsCut, TankCut};
use crate::tank_surface::Srgb;
use crate::tank_viewer::look;

/// Resolution: so much nearer than it is, in metres, it sorts among what is see-through. All else there is drawn
/// before the veil, which would hide what stands behind it, and all of the veil before any glass.
const VEIL: f32 = 1.0e4;
const GLASS: f32 = 2.0e4;

#[derive(Asset, TypePath, AsBindGroup, Clone)]
#[bind_group_data(GlassKey)]
pub(crate) struct Glass {
    #[uniform(0)]
    tint: Tint,
    #[uniform(120)]
    cut: TankCut,
    is_veil: bool,
}

#[derive(ShaderType, Clone, Default)]
struct Tint {
    /// rgb: linear. w: how much of what is behind it it hides, seen square on.
    colour: Vec4,
    /// x: how much more at its edges. y: how narrow they are. z: how bright what stands upright is.
    edge: Vec4,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct GlassKey {
    cut: IsCut,
    is_veil: bool,
}

impl From<&Glass> for GlassKey {
    fn from(glass: &Glass) -> Self {
        Self {
            cut: IsCut::from(&glass.cut),
            is_veil: glass.is_veil,
        }
    }
}

impl Glass {
    pub(super) fn veil() -> Self {
        Self {
            tint: Tint::default(),
            cut: TankCut::default(),
            is_veil: true,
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
            cut: TankCut::default(),
            is_veil: false,
        }
    }
}

impl Cuts for Glass {
    type Copy = Self;

    fn cut_by(&self, cut: TankCut) -> Self {
        Self {
            cut,
            ..self.clone()
        }
    }
}

impl Material for Glass {
    fn fragment_shader() -> ShaderRef {
        "shaders/tank_glass.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn depth_bias(&self) -> f32 {
        if self.is_veil { VEIL } else { GLASS }
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &bevy::pbr::MaterialPipeline,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _layout: &bevy::mesh::MeshVertexBufferLayoutRef,
        key: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        let key = key.bind_group_data;
        key.cut.specialize(descriptor);
        // Through a cut the inside of a body is the face cut there; of a whole one it is never the nearest.
        descriptor.primitive.cull_mode = None;
        if key.is_veil {
            let depth = descriptor.depth_stencil.as_mut();
            depth.expect("a view has its depth").depth_write_enabled = Some(true);
            let fragment = descriptor.fragment.as_mut();
            for target in &mut fragment.expect("a mesh has a fragment stage").targets {
                (target.as_mut().expect("a view has its colour")).write_mask = ColorWrites::empty();
            }
        }
        Ok(())
    }
}
