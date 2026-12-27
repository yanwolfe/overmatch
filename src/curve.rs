//! The curve the last pass lays the light a view gathers on the screen through: Blender's AgX, for the
//! battlefield and the Garage alike, so what was approved in Blender's pictures is what the game draws.
//!
//! Bevy's `Tonemapping::AgX` is another AgX. It reads its curve from a table, and Blender's takes that
//! table's place, laid out as Bevy looks it up (`scripts/garage/curve.py`, by the Garage's export).
//!
//! A map lays its [`contrast`] on before it (`sky`); the Garage has none. Bevy grades in the last pass alone,
//! so a view without `Hdr`, which has none, is drawn through the curve with no contrast: the sandbox's.

use bevy::core_pipeline::tonemapping::{Tonemapping, TonemappingLuts};
use bevy::prelude::*;
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};

use crate::assets::PresentationLoads;
use crate::checked::Positive;
use crate::world::{MapEncoding, MapTiling, required_map};

const TABLE: &str = "garage/curve.ktx2";

pub(crate) const CURVE: Tonemapping = Tonemapping::AgX;

/// Middle grey, the light AgX and an exposure turn about.
const GREY: f32 = 0.18;

/// Mounted by the world, for every client with a window; the dedicated server has none.
pub(crate) fn plugin(app: &mut App) {
    app.add_systems(Startup, lay_in.run_if(any_with_component::<Window>));
}

fn lay_in(
    server: Res<AssetServer>,
    mut loads: ResMut<PresentationLoads>,
    mut tables: ResMut<TonemappingLuts>,
) {
    let (encoding, tiling) = (MapEncoding::Linear, MapTiling::Stretched);
    tables.agx = required_map(&server, &mut loads, TABLE, encoding, tiling);
}

/// Every stop a channel lies from middle grey becomes `by` stops: `GREY (light / GREY)^by`, which Bevy
/// writes `(light gain)^(1 / gamma)`, the same for the dark, the middle and the bright.
///
/// Blender's looks do this before its AgX. MEASURED through OpenColorIO on seven colours: 1.35 is its High
/// Contrast to within 0.02 of the screen's range.
pub(crate) fn contrast(by: Positive) -> ColorGrading {
    let section = ColorGradingSection {
        gamma: 1.0 / by.0,
        gain: GREY.powf((1.0 - by.0) / by.0),
        ..default()
    };
    ColorGrading::with_identical_sections(ColorGradingGlobal::default(), section)
}

#[cfg(test)]
mod tests {
    use bevy::asset::RenderAssetUsages;
    use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};

    use super::*;
    use crate::headless_test::headless_shell;

    /// Blender's table is as large as Bevy's own, whose size the shader has by heart
    /// (`tonemapping.wesl`, `applyLUT3D(color, 32.0)`). Whoever moves Bevy on relies on it: a table of
    /// another size is read askew, and every colour of the game is off with no error. Mutant: another side
    /// in `scripts/garage/curve.py`.
    #[test]
    fn the_table_is_as_large_as_bevys_own() {
        let app = headless_shell();
        let bevys = &app.world().resource::<TonemappingLuts>().agx;
        let bevys = (app.world().resource::<Assets<Image>>().get(bevys)).expect("Bevy's own table");
        let ours = std::fs::read(crate::assets::asset_root().join(TABLE)).expect(TABLE);
        let ours = Image::from_buffer(
            &ours,
            ImageType::Extension("ktx2"),
            CompressedImageFormats::NONE,
            false,
            ImageSampler::Default,
            RenderAssetUsages::MAIN_WORLD,
        )
        .expect(TABLE);
        let size = |table: &Image| {
            (
                table.texture_descriptor.dimension,
                table.texture_descriptor.size,
            )
        };
        assert_eq!(size(&ours), size(bevys));
    }

    /// CONTRAST TURNS ABOUT MIDDLE GREY, so a map's exposure stays what its picture was chosen at whatever
    /// its contrast. Mutants: the gain's exponent the wrong way up, which darkens the whole map; the gamma
    /// for its inverse; a section left as it was.
    #[test]
    fn contrast_spreads_the_stops_about_middle_grey() {
        let by = 1.5; // Fixture.
        for section in contrast(crate::checked::of(by)).all_sections() {
            // As Bevy grades: `tonemapping.wesl`, `sectional_color_grading`.
            let graded = |light: f32| (light * section.gain).powf(1.0 / section.gamma);
            for stops in [-4.0_f32, 0.0, 3.0] {
                let drawn = (graded(GREY * stops.exp2()) / GREY).log2();
                assert!((drawn - by * stops).abs() < 1e-4, "{stops} became {drawn}");
            }
        }
    }
}
