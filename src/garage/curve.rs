//! How the Garage's light becomes the screen's colours: Blender's AgX, which the owner approved the
//! room and the yard through. A battlefield view has its map's curve (`sky`).
//!
//! Bevy's `Tonemapping::AgX` is another AgX. It reads its curve from a table, so the Garage puts
//! Blender's there, laid out as Bevy looks it up (`scripts/garage/curve.py`). In a client that has
//! the Garage, a map that names AgX is drawn through the same table.

use bevy::camera::{Hdr, RenderTarget};
use bevy::core_pipeline::tonemapping::{Tonemapping, TonemappingLuts};
use bevy::prelude::*;

use crate::assets::PresentationLoads;
use crate::render_policy::CameraProfile;
use crate::render_scale::NativeResolution;
use crate::warm_up;
use crate::world::{MapEncoding, MapTiling, required_map};

const TABLE: &str = "garage/curve.ktx2";

/// The Garage's eye's own.
pub(super) const CURVE: Tonemapping = Tonemapping::AgX;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, lay_in)
        .add_observer(warm_the_last_pass);
}

fn lay_in(
    server: Res<AssetServer>,
    mut loads: ResMut<PresentationLoads>,
    mut tables: ResMut<TonemappingLuts>,
) {
    let (encoding, tiling) = (MapEncoding::Linear, MapTiling::Stretched);
    tables.agx = required_map(&server, &mut loads, TABLE, encoding, tiling);
}

/// The pass that lays a curve on is a pipeline of its own for each, and no specimen in the player's
/// view asks for this one. So a camera of the Garage does, under the map where nothing of it stands,
/// and draws nowhere.
fn warm_the_last_pass(add: On<Add<warm_up::Rig>>, mut commands: Commands) {
    commands.spawn((
        Name::new("Garage curve specimen"),
        Camera3d::default(),
        Hdr,
        CURVE,
        CameraProfile::Garage,
        RenderTarget::None { size: UVec2::ONE },
        NativeResolution,
        // Bevy skips a camera that clears and has nowhere to draw.
        Camera {
            clear_color: ClearColorConfig::None,
            ..default()
        },
        ChildOf(add.entity),
    ));
}

#[cfg(test)]
mod tests {
    use bevy::asset::RenderAssetUsages;
    use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};

    use super::*;
    use crate::headless_test::headless_shell;

    /// The Garage's table is as large as Bevy's own, whose size the shader has by heart
    /// (`tonemapping.wesl`, `applyLUT3D(color, 32.0)`). Whoever moves Bevy on relies on it: a table of
    /// another size is read askew, and every colour of the start screen is off with no error. Mutant:
    /// another side in `scripts/garage/curve.py`.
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
}
