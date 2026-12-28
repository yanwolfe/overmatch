//! The mean colour of the played map's ground under a match's weather: what it sends up of the light that
//! falls on it ([`crate::sky`]).
//!
//! How much of the map each ground covers is the map's `derived/grounds.ron`, which `scripts/map/build_map.py`
//! sums from the masks it paints. What the weather makes of each is worked out as the match loads.

use std::path::Path;

use bevy::prelude::*;
use serde::Deserialize;

use super::look::GroundLook;
use super::{TerrainBlendParams, pattern_share, set_look, set_weather, soil_from_afar};
use crate::assets::require_text;
use crate::checked::{Amount, Share};
use crate::map::{DRAW_AGAIN, derived_asset};
use crate::provenance::{Sourced, from_shipped_str};
use crate::sky::GroundWeather;
use crate::terrain_surface::surface;
use crate::vfx::billboard::smoothstep;

/// Resolution: how far the shares may be from adding up to one: they are written with four decimals.
const ROUNDED: f32 = 1e-3;

/// `derived/grounds.ron`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cover {
    /// In slot order.
    shares: Sourced<[Share; 4]>,
    /// The mean of the straw picture's tone on each.
    tones: Sourced<[Amount; 4]>,
}

impl Cover {
    fn parse(file: &str, text: &str) -> Result<Self, String> {
        let cover: Self = from_shipped_str(file, text)?;
        let whole: f32 = cover.shares.0.iter().map(|share| share.0).sum();
        if (whole - 1.0).abs() > ROUNDED {
            return Err(format!(
                "{file}: shares: the grounds cover {whole} of the map, not all of it"
            ));
        }
        Ok(cover)
    }
}

/// The mean linear albedo of the played map's ground, under the asset root `root`, as `weather` leaves it:
/// each of its grounds by how much of the map it covers, in the straw picture's tone and as damp as it lies, with
/// the last snow on it. What stands on the ground is not in it.
pub(crate) fn albedo(root: &Path, weather: GroundWeather) -> Vec3 {
    let path = root.join(derived_asset("grounds.ron"));
    let cover = Cover::parse(
        &path.display().to_string(),
        &require_text(&path, DRAW_AGAIN),
    )
    .unwrap_or_else(|error| panic!("{error}; {DRAW_AGAIN}"));
    let mut params = TerrainBlendParams::default();
    set_look(&mut params, surface(), &GroundLook::shipped());
    set_weather(&mut params, surface(), weather);
    (Vec4::AXES
        .into_iter()
        .zip(cover.shares.0)
        .zip(cover.tones.0))
    .map(|((ground, share), tone)| {
        let snow = snow_from_afar(&params, ground);
        let toned = 1.0 + pattern_share(&params, ground.dot(params.toned)) * (tone.0 - 1.0);
        (soil_from_afar(&params, ground) * toned).lerp(params.snow.truncate(), snow) * share.0
    })
    .sum()
}

/// How far a patch of noise spreads about its mean: `terrain_blend.wesl`'s `PATCH_VARIANCE`, DERIVED there.
const PATCH_VARIANCE: f32 = 0.184;

/// The share of level ground of print weights `weights` under the last snow, where nothing has passed:
/// what `terrain_blend.wesl`'s `snowy_ground` comes to where every patch, furrow and crevice is too fine to
/// draw. Its furrows lie all ways alike, and straw counts as the small patches it stands in for.
pub(super) fn snow_from_afar(params: &TerrainBlendParams, weights: Vec4) -> f32 {
    let left = weights.dot(params.snow_left);
    if left <= 0.0 {
        return 0.0;
    }
    let ploughed = weights.dot(params.ploughed);
    let trough = 0.5 * params.snow_keeps.z * ploughed;
    let shade = params.snow_edge.w * params.furrow.y * ploughed;
    let noise = params.snow_patches.truncate().length_squared()
        + params.snow_fray.truncate().length_squared();
    // Over all the ways a furrow may lie, the square of a sine is a half on the mean.
    let lost = PATCH_VARIANCE * noise
        + 0.5 * (trough * trough + 0.5 * shade * shade)
        + weights.dot(params.crevices);
    let edge = params.snow_edge.x;
    let half = (edge * edge + 5.0 * lost).sqrt();
    let bar = 1.0 - left + edge;
    smoothstep(bar - half, bar + half, trough) * (left / (2.0 * edge)).min(1.0)
}
