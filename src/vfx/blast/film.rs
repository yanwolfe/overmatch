//! The film of a cloud: a fluid simulation baked into small 3D pictures by `scripts/vfx/cloud/make.py`,
//! and the stamp beside them that says how it lies there. The files are one set: a picture the stamp was
//! not written with stops the game at start (ADR-0011).

use std::collections::BTreeMap;
use std::path::Path;

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageLoaderSettings;
use bevy::prelude::*;
use bevy::render::RenderApp;
use bevy::render::extract_resource::ExtractResource;
use serde::Deserialize;

use crate::assets::PresentationLoads;
use crate::geometry_lod::certificate::sha256_file;

/// Under the asset root.
const FOLDER: &str = "vfx/clouds";
const STAMP: &str = "assets/vfx/clouds/earth.ron";
const MAKE: &str = "scripts/vfx/cloud/make.py";
/// The pictures a film is read from, in [`FOLDER`].
const PICTURES: [&str; 6] = [
    "earth.filled.ktx2",
    "earth.glow.ktx2",
    "earth.high.ktx2",
    "earth.low.ktx2",
    "earth.thickness.ktx2",
    "heaps.ktx2",
];

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Film {
    /// The sha256 of all that makes the film, by its name beside [`MAKE`].
    #[cfg_attr(not(test), expect(dead_code, reason = "a player has no such files"))]
    made_from: BTreeMap<String, String>,
    /// The sha256 of each of [`PICTURES`].
    shipped: BTreeMap<String, String>,
    pub(super) voxels: (u32, u32, u32),
    /// Frames in a row, and rows.
    pub(super) across: u32,
    pub(super) down: u32,
    /// Voxels a side of a block that is stepped over whole when it is empty.
    pub(super) block: u32,
    /// Frames that glow, and the rows of them in the picture of the glow.
    pub(super) burning: u32,
    pub(super) burning_down: u32,
    /// The box at its largest, and the place in it, 0..1, that stays still.
    pub(super) size_m: Vec3,
    pub(super) foot: Vec3,
    /// Per metre at the largest size, at a voxel's full value: of smoke and soil, and of fire.
    pub(super) thickest: f32,
    pub(super) brightest: f32,
    pub(super) frames: Vec<Frame>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Frame {
    pub(super) at_s: f32,
    /// Its box as a share of the largest.
    pub(super) grown: f32,
    /// The part of its box, 0..1, that holds anything.
    pub(super) holds: (Vec3, Vec3),
}

impl Film {
    pub(super) fn shipped() -> Self {
        Self::parse(include_str!("../../../assets/vfx/clouds/earth.ron"))
            .unwrap_or_else(|error| panic!("{STAMP}: {error}; make the film anew with {MAKE}"))
    }

    fn parse(text: &str) -> Result<Self, String> {
        let film: Self = ron::de::from_str(text).map_err(|error| error.to_string())?;
        if !film.shipped.keys().map(String::as_str).eq(PICTURES) {
            return Err(format!(
                "shipped: the game reads {PICTURES:?}, no fewer and no others"
            ));
        }
        let frames = &film.frames;
        if frames.len() < 2 || frames.len() != (film.across * film.down) as usize {
            return Err(format!("frames: {} do not fill its rows", frames.len()));
        }
        if !frames.windows(2).all(|two| two[0].at_s < two[1].at_s) {
            return Err("frames: not in the order of time".into());
        }
        let mut values = (frames.iter().map(|frame| frame.grown))
            .chain(film.size_m.to_array())
            .chain([film.thickest, film.brightest]);
        if !values.all(|value| value.is_finite() && value > 0.0) {
            return Err("a size or a full value is not a positive number".into());
        }
        Ok(film)
    }

    /// The frame shown `age` seconds in, and how far on the way to the next, 0..1. A frame's picture
    /// holds the next one's thickness too, so the last frame is never shown by itself.
    pub(super) fn at(&self, age: f32) -> (usize, f32) {
        let next = self.frames.partition_point(|frame| frame.at_s <= age);
        let frame = next.saturating_sub(1).min(self.frames.len() - 2);
        let (from, to) = (self.frames[frame].at_s, self.frames[frame + 1].at_s);
        (frame, ((age - from) / (to - from)).clamp(0.0, 1.0))
    }

    /// Refuse a picture under `assets` that the stamp was not written with.
    pub(super) fn verify(&self, assets: &Path) {
        for (name, written) in &self.shipped {
            let file = assets.join(FOLDER).join(name);
            let found = sha256_file(&file)
                .unwrap_or_else(|error| panic!("{}: cannot be read: {error}", file.display()));
            assert!(
                found == *written,
                "{}: not the file {STAMP} was written with; hydrate it with git lfs pull, or make the \
                 film anew with {MAKE}",
                file.display()
            );
        }
    }
}

/// The film's pictures, on their way to the graphics card.
#[derive(Resource, Clone, ExtractResource)]
#[extract_app(RenderApp)]
pub(super) struct Pictures {
    pub(super) thickness: Handle<Image>,
    pub(super) glow: Handle<Image>,
    pub(super) light_high: Handle<Image>,
    pub(super) light_low: Handle<Image>,
    pub(super) filled: Handle<Image>,
    pub(super) heaps: Handle<Image>,
}

impl Pictures {
    /// Ask for them, and make the warm-up wait.
    pub(super) fn load(assets: &AssetServer, required: &mut PresentationLoads) -> Self {
        let [filled, glow, light_high, light_low, thickness, heaps] = PICTURES.map(|name| {
            let path = format!("{FOLDER}/{name}");
            let picture: Handle<Image> = assets
                .load_builder()
                .with_settings(|settings: &mut ImageLoaderSettings| {
                    settings.is_srgb = false;
                    settings.asset_usage = RenderAssetUsages::RENDER_WORLD;
                })
                .load(path.clone());
            required.0.push((path, picture.clone().untyped()));
            picture
        });
        Self {
            thickness,
            glow,
            light_high,
            light_low,
            filled,
            heaps,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The film shown is the one its stamp names, made by the scripts as they stand: a picture or a script
    /// changed alone is found here, before a player's game stops over it.
    #[test]
    fn the_film_is_the_one_its_stamp_was_written_with() {
        let film = Film::shipped();
        film.verify(&crate::assets::asset_root());
        let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join(MAKE);
        for (name, written) in &film.made_from {
            let found = sha256_file(&scripts.with_file_name(name)).unwrap();
            assert_eq!(found, *written, "{name}: run {MAKE} earth");
        }
    }

    /// A cloud's looks run on through its whole film without a jump: each moment lies between the two
    /// frames whose thickness one picture holds, and past the end it rests on the last pair.
    #[test]
    fn every_moment_lies_between_two_frames() {
        let film = Film::shipped();
        let last = film.frames.len() - 1;
        for (i, two) in film.frames.windows(2).enumerate() {
            assert_eq!(film.at(two[0].at_s), (i, 0.0));
            let (frame, on) = film.at(0.5 * (two[0].at_s + two[1].at_s));
            assert_eq!(frame, i);
            assert!((on - 0.5).abs() < 1e-3);
        }
        assert_eq!(film.at(film.frames[last].at_s * 2.0), (last - 1, 1.0));
    }
}
