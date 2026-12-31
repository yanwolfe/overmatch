//! The game's damage-model view: the painted ground under an effect, one seam for everything that
//! lifts soil ([`super::impact`], [`super::blast`]).

use std::collections::BTreeMap;

use bevy::camera::Exposure;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::billboard::gradient_lut;
use crate::ground_types::GroundTypes;
use crate::track_prints::PrintDepths;

/// The ground-type table and its painted mask.
#[derive(SystemParam)]
pub(super) struct PaintedGround<'w> {
    table: Option<Res<'w, GroundTypes>>,
    mask: Option<Res<'w, PrintDepths>>,
}

impl PaintedGround<'_> {
    /// Both halves, or `None` in a world with no painted terrain: a headless harness, the flat
    /// fixture slab. `track_prints::install` inserts them together, so one alone is a bug.
    pub(super) fn resolved(&self) -> Option<(&GroundTypes, &PrintDepths)> {
        match (self.table.as_deref(), self.mask.as_deref()) {
            (Some(table), Some(mask)) => Some((table, mask)),
            (None, None) => None,
            _ => panic!("drawn terrain installs its ground table and painted mask together"),
        }
    }
}

/// One palette per lifted-soil colour ([`crate::ground_types::DustResponse::colour_srgb`]), made
/// the first time that colour's ground lifts dust and kept for the session: the ground table is
/// the colours' one home, and a tuned table makes its new colour's palette on its next strike.
#[derive(Resource, Default)]
pub(super) struct DustPalettes(BTreeMap<[u32; 3], Handle<Image>>);

impl DustPalettes {
    /// The palette of soil of albedo `colour_srgb`: the albedo where the sprite signal is strong
    /// (the sunlit face), tinted by the key light's linear colour, as Bevy lights the terrain. The
    /// gain lane is one: the light's brightness and exposure ride the material.
    pub(super) fn palette(
        &mut self,
        images: &mut Assets<Image>,
        colour_srgb: [f32; 3],
    ) -> Handle<Image> {
        let of_sheet = super::look::impact().soil_shade;
        self.0
            .entry(colour_srgb.map(f32::to_bits))
            .or_insert_with(|| {
                let albedo = LinearRgba::from(Color::srgb_from_array(colour_srgb));
                // The world key's colour is constant for the session; only its elevation varies.
                let sun = crate::sky::sun_light().color.to_linear();
                gradient_lut(images, |x, y| {
                    let shade =
                        (of_sheet.x + of_sheet.y * x) * (of_sheet.z + of_sheet.w * (1.0 - y));
                    (
                        LinearRgba::rgb(
                            albedo.red * sun.red * shade,
                            albedo.green * sun.green * shade,
                            albedo.blue * sun.blue * shade,
                        ),
                        1.0,
                    )
                })
            })
            .clone()
    }
}

/// The key light's radiance per unit albedo on level ground: what lit soil of albedo one draws at
/// under this camera.
pub(super) fn soil_light(exposure: Exposure) -> f32 {
    crate::sky::level_ground_irradiance_lux() / std::f32::consts::PI * exposure.exposure()
}

/// The source whose share interval holds `draw`, a point in `[0, Σ share)`: the sources laid end
/// to end in slot order. A draw at or past the total (float rounding at the top end) is the last
/// source with a positive share.
pub(super) fn soil_of<T: Copy>(sources: &[(f32, T); 4], mut draw: f32) -> T {
    for (share, soil) in sources {
        if *share > 0.0 && draw < *share {
            return *soil;
        }
        draw -= share;
    }
    sources
        .iter()
        .rev()
        .find(|(share, _)| *share > 0.0)
        .expect("a ground that lifts soil has a source with a positive share")
        .1
}
