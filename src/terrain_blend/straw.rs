//! Last year's straw on the map's grass: where it stands in tufts and how light or dark its mat lies, near
//! by and from afar. It is a picture that the map's generator writes, laid over the map's square in the
//! mask's row order. View only: it is one of the map's derived files, so no peer has to hold the same one.
//!
//! A spot's red is the share of it under tall tufts and its alpha the share under short ones, together 255
//! at most; its green is the tall ones' height, which the ground does not read; its blue is the tone that the albedo of the grass and of bare
//! loess is multiplied by, 128 being 1. Only a spot with grass has tufts, and only one with grass or on a bare
//! slope a tone of its own: a road, a yard, a field or mud has 128. [`crate::grass`] stands the tufts, and
//! reads beside the picture how many and how tall a full channel says.

use std::path::Path;
use std::time::Instant;

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// Resolution: spots a side, 1.46 m each on a map of 1,500 m, as the mask has them. What is finer the
/// shader takes from the crevices of the grass's own picture.
const SIDE: u32 = 1024;

/// The played map's picture under the asset root `root`, with every coarser level. A picture that is missing
/// or not in this form is refused, naming it.
pub(crate) fn load(root: &Path) -> Image {
    let started = Instant::now();
    let path = root.join(crate::map::derived_asset("terrain_straw.png"));
    let picture = std::fs::read(&path)
        .map_err(|error| error.to_string())
        .and_then(|png| picture(&png))
        .unwrap_or_else(|error| {
            panic!(
                "map: {}: {error}; write it with `scripts/map/build_map.py`",
                path.display()
            )
        });
    info!(
        "terrain straw: {SIDE}x{SIDE} read in {:.1} ms MEASURED",
        started.elapsed().as_secs_f64() * 1000.0
    );
    picture
}

fn picture(png: &[u8]) -> Result<Image, String> {
    let picture = image::load_from_memory(png).map_err(|error| error.to_string())?;
    let (width, height) = (picture.width(), picture.height());
    if (width, height) != (SIDE, SIDE) {
        return Err(format!(
            "the straw's picture is {width}x{height}, not {SIDE}x{SIDE}"
        ));
    }
    let colour = picture.color();
    let image::DynamicImage::ImageRgba8(picture) = picture else {
        return Err(format!(
            "the straw's picture holds {colour:?}, not four channels of 8 bits"
        ));
    };
    let (levels, count) = crate::mips::chain(picture.into_raw(), SIDE as usize, 4);
    let mut image = Image::new_uninit(
        Extent3d {
            width: SIDE,
            height: SIDE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(levels);
    image.texture_descriptor.mip_level_count = count;
    Ok(image)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, ImageFormat, RgbImage, RgbaImage};

    fn png(picture: impl Into<DynamicImage>) -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        picture
            .into()
            .write_to(&mut bytes, ImageFormat::Png)
            .expect("encodes");
        bytes.into_inner()
    }

    /// THE STRAW IS DRAWN WHERE THE PICTURE HAS IT, at the lightness it has: its rows and channels as they
    /// are in the file, which is how the shader finds a place in it, and the whole map's mean in its last
    /// level, which is what a far slope wears. Mutants: the levels left out, and far slopes glitter; two
    /// channels swapped.
    /// FIXTURE DATA: tall straw of tone 88 on the south half of the map, no grass and tone 128 on the rest.
    #[test]
    fn a_picture_keeps_its_rows_and_its_mean() {
        let (tall, bare) = ([200, 90, 88, 20], [0, 0, 128, 0]);
        let half = SIDE / 2;
        let fixture = RgbaImage::from_fn(SIDE, SIDE, |_, row| {
            image::Rgba(if row < half { bare } else { tall })
        });
        let image = picture(&png(fixture.clone())).expect("a picture in the form");
        assert_eq!(
            image.texture_descriptor.mip_level_count,
            SIDE.ilog2() + 1,
            "every level down to one texel"
        );
        let levels = image.data.expect("the texels");
        assert!(levels.starts_with(&fixture), "the file's own texels first");
        assert!(levels.ends_with(&[100, 45, 108, 10]), "the mean of all");
    }

    /// A PICTURE THAT IS MISSING OR OF ANOTHER FORM IS REFUSED BEFORE PLAY, never drawn as it comes: a map
    /// without one would have a bare meadow that nobody can explain, and one of another size or without its
    /// fourth channel is not what the generator writes today.
    #[test]
    fn a_picture_of_another_form_is_refused() {
        for (wrong, why) in [
            (png(RgbaImage::new(SIDE, SIDE / 2)), "1024x512"),
            (png(RgbImage::new(SIDE, SIDE)), "Rgb8"),
            (b"version https://git-lfs".to_vec(), "format"),
        ] {
            let refusal = picture(&wrong).expect_err(why);
            assert!(refusal.contains(why), "{refusal}, not {why}");
        }
    }

    #[test]
    #[should_panic(expected = "derived/terrain_straw.png: ")]
    fn a_missing_picture_is_refused_by_its_name() {
        load(Path::new("no such asset root"));
    }
}
