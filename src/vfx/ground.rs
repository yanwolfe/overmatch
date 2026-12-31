//! The game's damage-model view: the painted ground under an effect, one seam for everything that
//! lifts soil ([`super::impact`], [`super::blast`]).

use std::collections::BTreeMap;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::billboard::{gradient_lut, lit};
use crate::ground_types::GroundTypes;
use crate::sky::{GroundLight, Sky};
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

/// One palette per soil's albedo ([`crate::ground_types::BareSoil::albedo`]), made the first time a ground
/// of it gives up dust and kept while its sky lasts.
#[derive(Resource)]
pub(super) struct DustPalettes {
    pub(super) light: GroundLight,
    of: BTreeMap<[u32; 3], Handle<Image>>,
}

impl FromWorld for DustPalettes {
    fn from_world(world: &mut World) -> Self {
        Self {
            light: world.get_resource_or_init::<Sky>().level_ground_light(),
            of: BTreeMap::new(),
        }
    }
}

impl DustPalettes {
    /// The palette of soil of linear `albedo`: the albedo where the sprite signal is strong
    /// (the sunlit face), in the colour of the light on level ground, as Bevy lights the terrain. The
    /// light's brightness rides the material.
    pub(super) fn palette(&mut self, images: &mut Assets<Image>, albedo: Vec3) -> Handle<Image> {
        let (light, of_sheet) = (self.light, super::look::impact().soil_shade);
        self.of
            .entry(albedo.to_array().map(f32::to_bits))
            .or_insert_with(|| {
                gradient_lut(images, |x, y| {
                    let shade =
                        (of_sheet.x + of_sheet.y * x) * (of_sheet.z + of_sheet.w * (1.0 - y));
                    (lit(light, albedo * shade), 0.0)
                })
            })
            .clone()
    }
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
