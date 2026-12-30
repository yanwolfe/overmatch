//! [`GlowMaterial`], the unlit diagram material the lines, marks and rings of a record wear
//! (`pen_cam_glow.wesl`).

use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

/// The uniform block `pen_cam_glow.wesl` reads; its lanes are documented there.
#[derive(ShaderType, Debug, Clone, Copy, Default)]
pub struct GlowParams {
    pub color: Vec4,
    pub rim: Vec4,
}

/// One flat colour added to what lies behind it, optionally rim-lit by view angle; both faces
/// drawn. Additive is commutative, so it needs no sort order.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct GlowMaterial {
    #[uniform(0)]
    pub params: GlowParams,
}

impl GlowMaterial {
    /// An additive glow of `color` (linear) at `intensity`, without rim.
    pub fn additive(color: LinearRgba, intensity: f32) -> Self {
        Self {
            params: GlowParams {
                color: Vec4::new(color.red, color.green, color.blue, 1.0),
                rim: Vec4::new(intensity, 0.0, 1.0, 0.0),
            },
        }
    }

    pub fn set_fade(&mut self, fade: f32) {
        self.params.color.w = fade;
    }

    pub fn set_intensity(&mut self, intensity: f32) {
        self.params.rim.x = intensity;
    }
}

impl Material for GlowMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/pen_cam_glow.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/pen_cam_glow.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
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
        _key: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        // Toward the eye under bevy's reverse Z: a glow wins a depth tie with the surface it lies
        // on.
        if let Some(depth) = descriptor.depth_stencil.as_mut() {
            depth.bias.constant = 8;
            depth.bias.slope_scale = 1.0;
        }
        Ok(())
    }
}
