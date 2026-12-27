//! The ponds' material: muddy water under a mirror that ripples (`assets/shaders/pond.wesl`). The mirror
//! shows the match's sky, and in front of it the land round the pond ([`super::bank`]).

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat,
};
use bevy::shader::ShaderRef;
use serde::Deserialize;

use super::Look;
use super::bank::{Bank, DIRECTIONS, Land};
use crate::checked::{Positive, Positives, Share};
use crate::physical_laws::gravity_mps2;
use crate::provenance::Sourced;
use crate::terrain_shadow::{TerrainShadow, TerrainShadowUniform};

/// A pond's water: Bevy's standard material, for its lighting, under [`PondWater`].
pub(crate) type PondMaterial = ExtendedMaterial<StandardMaterial, PondWater>;

/// How a pond's water moves.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Ripple {
    /// The water's slope along any line, root mean square, between the calm places and the ruffled ones.
    slope: Sourced<Positive>,
    /// The shortest and the longest wave, m.
    waves_m: Sourced<Positives>,
    /// How far a wave's crest runs before it lies half a wave out of line, m.
    crest_m: Sourced<Positive>,
    /// Across a calm place and a ruffled one, m.
    patch_m: Sourced<Positive>,
    /// How much of the slope the ruffled places gain and the calm ones lose.
    patchy: Sourced<Share>,
}

/// Resolution: how many waves make the ripple, each its own way and length. Each costs every pixel of
/// water a sine.
const WAVES: usize = 5;

/// Resolution: from one wave's heading to the next, rad: the golden angle, which spreads any number of
/// them evenly.
const HEADINGS_APART: f32 = 2.399_963;

impl Ripple {
    /// The waves as [`PondUniform::waves`] has them, their lengths in even steps from the shortest to the
    /// longest, each as fast as water deeper than half its length lets it run.
    fn waves(&self) -> [Vec4; WAVES] {
        let Vec2 {
            x: shortest,
            y: longest,
        } = self.waves_m.0.0;
        std::array::from_fn(|k| {
            let step = k as f32 / (WAVES - 1) as f32;
            let number = TAU / (shortest * (longest / shortest).powf(step));
            let heading = Vec2::from_angle(k as f32 * HEADINGS_APART);
            Vec4::new(
                heading.x,
                heading.y,
                number,
                (gravity_mps2() * number).sqrt(),
            )
        })
    }
}

/// What the shader reads besides the pictures, lane for lane its `PondParams`.
#[derive(ShaderType, Reflect, Clone, Copy, Debug, Default)]
pub(crate) struct PondUniform {
    /// World XZ to the bank's two level coordinates: `xz * xy + zw`.
    pub(super) to_bank: Vec4,
    /// `x` how many directions the bank holds; `y` a wave's steepest slope; `z` `Ripple::patchy`.
    mirror: Vec4,
    /// `x` one over `Ripple::patch_m`, `y` one over `Ripple::crest_m`.
    patches: Vec4,
    /// Each wave: `xy` its heading, `z` its wave number, rad/m, `w` how fast it passes, rad/s.
    waves: [Vec4; WAVES],
}

/// The water's half of [`PondMaterial`]. Bindings start at 100, Bevy's convention for an extension.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct PondWater {
    #[uniform(100)]
    params: PondUniform,
    /// `r` the crest's height over the water and `g` its distance, m ([`Land`]): along X and Z by place,
    /// and in depth by direction.
    #[texture(101, dimension = "3d")]
    #[sampler(102)]
    bank: Handle<Image>,
    /// `rgb` the light of the same land, cd/m².
    #[texture(103, dimension = "3d")]
    bank_light: Handle<Image>,
    /// The terrain shadow ([`TerrainShadow`]).
    #[texture(150, sample_type = "float", filterable = false)]
    terrain_shadow_field: Option<Handle<Image>>,
    #[uniform(151)]
    terrain_shadow: TerrainShadowUniform,
}

impl MaterialExtension for PondWater {
    fn fragment_shader() -> ShaderRef {
        "shaders/pond.wesl".into()
    }
}

/// A pond's water before it is bound to a terrain shadow, its pictures filled.
pub(super) struct Water {
    base: StandardMaterial,
    pub(super) params: PondUniform,
    pub(super) bank: Image,
    pub(super) bank_light: Image,
}

impl Water {
    /// The water of the pond `bank` lies round, under a sun `toward_sun`.
    pub(super) fn new(look: &Look, bank: &Bank, toward_sun: Vec3) -> Self {
        let reflectance = crate::terrain_blend::water_reflectance();
        let mud = Color::srgb_from_array(look.srgb.0.map(|share| share.0))
            .to_linear()
            .to_vec3();
        // The sun lights the mud with what the surface does not mirror of it. Bevy leaves that share in: it
        // takes a colour for one that is already seen through the surface.
        let lit = mud * (1.0 - mirrored(reflectance, toward_sun.y));
        let ripple = &look.ripple;
        let size = bank.places.as_vec2() * bank.step_m;
        // The first place is at the middle of the first texel.
        let start = Vec2::splat(0.5) / bank.places.as_vec2() - bank.origin / size;
        Self {
            base: StandardMaterial {
                base_color: LinearRgba::from_vec3(lit).into(),
                reflectance,
                ..default()
            },
            params: PondUniform {
                to_bank: Vec4::new(1.0 / size.x, 1.0 / size.y, start.x, start.y),
                mirror: Vec4::new(
                    DIRECTIONS as f32,
                    // The mean square of all the waves' slopes, along any one line, is a quarter of this
                    // squared for each of them.
                    2.0 * ripple.slope.0.0 / (WAVES as f32).sqrt(),
                    ripple.patchy.0.0,
                    0.0,
                ),
                patches: Vec4::new(1.0 / ripple.patch_m.0.0, 1.0 / ripple.crest_m.0.0, 0.0, 0.0),
                waves: ripple.waves(),
            },
            bank: picture(bank, |land| Vec3::new(land.over_m, land.off_m, 0.0)),
            bank_light: picture(bank, |land| land.light),
        }
    }

    /// What a pond in the world of `terrain_shadow` is drawn with.
    pub(super) fn bound(
        self,
        terrain_shadow: &TerrainShadow,
        images: &mut Assets<Image>,
    ) -> PondMaterial {
        PondMaterial {
            base: self.base,
            extension: PondWater {
                params: self.params,
                bank: images.add(self.bank),
                bank_light: images.add(self.bank_light),
                terrain_shadow_field: terrain_shadow.field.clone(),
                terrain_shadow: terrain_shadow.uniform,
            },
        }
    }
}

/// The share a surface of `reflectance`, on Bevy's scale, mirrors of the light that meets it at an angle
/// of cosine `cos` to its normal: Schlick's law, as `pbr_lighting.wesl` has it.
fn mirrored(reflectance: f32, cos: f32) -> f32 {
    let straight_on = 0.16 * reflectance * reflectance;
    straight_on + (1.0 - straight_on) * (1.0 - cos).powi(5)
}

/// A picture of `bank` in three dimensions, `of` each piece of its land: blended between places and
/// directions, and past the last direction comes the first.
fn picture(bank: &Bank, of: impl Fn(&Land) -> Vec3) -> Image {
    let UVec2 { x: along, y: rows } = bank.places;
    let mut image = Image::new_fill(
        Extent3d {
            width: along,
            height: rows,
            depth_or_array_layers: DIRECTIONS,
        },
        TextureDimension::D3,
        &[0; 8],
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    for (k, land) in (0u32..).zip(&bank.land) {
        let [r, g, b] = of(land).to_array();
        image
            .set_color_at_3d(
                k % along,
                k / along % rows,
                k / (along * rows),
                Color::linear_rgb(r, g, b),
            )
            .expect("an Rgba16Float image in three dimensions takes a colour at every texel");
    }
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_w: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vfx::gpu_layout_tests::{rust_lanes, shader, wgsl_lanes};

    /// The shader reads the lanes the game writes, and as many waves. Nothing else holds the two
    /// declarations together: a lane added, dropped or moved on one side alone turns every later one into
    /// another. Mutants: two lanes swapped in the shader; a wave more in the game.
    #[test]
    fn the_shader_reads_the_lanes_the_game_writes() {
        let source = shader("pond.wesl");
        let read = wgsl_lanes(&source, "PondParams");
        let (names, types): (Vec<String>, Vec<String>) = read.into_iter().unzip();
        assert_eq!(rust_lanes(&PondUniform::default()), names);
        let lane = "vec4<f32>";
        assert_eq!(types, [lane, lane, lane, "array<vec4<f32>, WAVES>"]);
        assert!(source.contains(&format!("const WAVES: u32 = {WAVES}u;")));
    }
}
