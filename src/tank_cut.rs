//! A plane that takes a part of a tank away and shows the faces it cuts (`assets/shaders/tank_cut.wesl`).
//!
//! All a tank is drawn in can be cut ([`Cuts`]): its surfaces (`tank_surface`), its belts
//! (`track::belt_draw`) and plain standard materials ([`CutMaterial`]). What is cut wears a copy of its
//! material: the material itself compiles nothing of this. VIEW ONLY.

use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{
    ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::terrain_shadow::{SHADOWED_STANDARD_SHADER, TerrainShadowUniform};

/// The fragment of the shadow pass for a material that is cut.
pub(crate) const PREPASS_SHADER: &str = "shaders/tank_cut_prepass.wesl";

/// The plane and the look of the faces it cuts, as the shader reads them; the default cuts nothing.
#[derive(ShaderType, Reflect, Clone, Copy, PartialEq, Debug, Default)]
pub(crate) struct TankCut {
    /// xyz: the way out, a unit in the world. w: how far along it the plane lies (m). What is farther is away.
    pub(crate) plane: Vec4,
    /// rgb: a cut face, linear. w: how wide a line on it is, as a share of the way from one to the next.
    pub(crate) face: Vec4,
    /// xyz: across the lines drawn on it, as long as there are lines to a metre. w: how much darker they are.
    pub(crate) lines: Vec4,
}

impl TankCut {
    /// Takes nothing away, and is compiled in like one that does.
    pub(crate) const SPECIMEN: Self = Self {
        plane: Vec4::W,
        face: Vec4::ZERO,
        lines: Vec4::ZERO,
    };

    /// From where to where along `line` it leaves what is there; `None` where it takes the whole line away.
    pub(crate) fn leaves(&self, line: Ray3d) -> Option<(f32, f32)> {
        let out = self.plane.truncate();
        let depth = self.plane.w - out.dot(line.origin);
        let to_plane = depth / out.dot(*line.direction);
        match (depth >= 0.0, to_plane > 0.0) {
            (true, true) => Some((0.0, to_plane)),
            (true, false) => Some((0.0, f32::INFINITY)),
            (false, true) => Some((to_plane, f32::INFINITY)),
            (false, false) => None,
        }
    }
}

/// The pipeline key of a material that can be cut: whether it is.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct IsCut(bool);

impl From<&TankCut> for IsCut {
    fn from(cut: &TankCut) -> Self {
        Self(*cut != TankCut::default())
    }
}

impl IsCut {
    /// Compile the cut into the fragment of a material that is cut.
    pub(crate) fn specialize(self, descriptor: &mut RenderPipelineDescriptor) {
        if let Some(fragment) = descriptor.fragment.as_mut().filter(|_| self.0) {
            fragment.shader_defs.push("TANK_CUT".into());
        }
    }
}

/// A material a tank is drawn in.
pub(crate) trait Cuts: Material {
    /// What a cut copy of it is.
    type Copy: Material;

    fn cut_by(&self, cut: TankCut) -> Self::Copy;
}

/// The standard half of a cut copy of `whole`. Alpha-masked at a cutoff of 0, which no alpha falls below: the
/// mask only makes bevy build the variant that may discard, in the shadow pass too. Its back faces are drawn,
/// as the cut shows them.
pub(crate) fn opened(whole: &StandardMaterial) -> StandardMaterial {
    let alpha_mode = match whole.alpha_mode {
        AlphaMode::Opaque => AlphaMode::Mask(0.0),
        other => other,
    };
    StandardMaterial {
        alpha_mode,
        cull_mode: None,
        ..whole.clone()
    }
}

/// A `StandardMaterial` that is cut.
pub(crate) type CutMaterial = ExtendedMaterial<StandardMaterial, CutLook>;

/// The other half of [`CutMaterial`]. The terrain's shadow stays unbound: no terrain lies where a tank is
/// looked at.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
#[bind_group_data(IsCut)]
pub(crate) struct CutLook {
    #[uniform(120)]
    pub(crate) cut: TankCut,
    #[texture(150, sample_type = "float", filterable = false)]
    terrain_shadow_field: Option<Handle<Image>>,
    #[uniform(151)]
    terrain_shadow: TerrainShadowUniform,
}

impl From<&CutLook> for IsCut {
    fn from(look: &CutLook) -> Self {
        Self::from(&look.cut)
    }
}

impl MaterialExtension for CutLook {
    fn fragment_shader() -> ShaderRef {
        SHADOWED_STANDARD_SHADER.into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        PREPASS_SHADER.into()
    }

    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        key.bind_group_data.specialize(descriptor);
        Ok(())
    }
}

impl Cuts for StandardMaterial {
    type Copy = CutMaterial;

    fn cut_by(&self, cut: TankCut) -> CutMaterial {
        CutMaterial {
            base: opened(self),
            extension: CutLook { cut, ..default() },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mouse finds only what a player sees of a cut tank: a line of sight counts from where it comes in
    /// through the plane, and up to where it goes out. Without it a card opens for a plate that was taken
    /// away. Mutants: a line kept whole, one cut off on the wrong side, one that never reaches the plane kept.
    #[test]
    fn a_line_of_sight_is_left_where_the_plane_leaves_the_tank() {
        // Fixture: all past one metre to the right is away.
        let cut = TankCut {
            plane: Vec3::X.extend(1.0),
            ..TankCut::SPECIMEN
        };
        let left = |from: f32, towards: Dir3| cut.leaves(Ray3d::new(Vec3::X * from, towards));
        assert_eq!(left(3.0, Dir3::NEG_X), Some((2.0, f32::INFINITY)), "in");
        assert_eq!(left(-1.0, Dir3::X), Some((0.0, 2.0)), "out");
        assert_eq!(
            left(-1.0, Dir3::Y),
            Some((0.0, f32::INFINITY)),
            "along, left"
        );
        assert_eq!(left(3.0, Dir3::X), None, "away from it");
        assert_eq!(left(3.0, Dir3::Y), None, "along, away");
    }
}
