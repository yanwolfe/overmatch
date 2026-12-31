//! The sheets: pictures made for props, colour and normals, that a part wears where its UVs lie on them and as
//! many props as like share. Each is a file of its own, so a new one leaves the others as they are; the card
//! holds them as the slices of two arrays, since a prop may wear several and has one material.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDataOrder, TextureDimension};
use bevy::render::render_resource::{TextureViewDescriptor, TextureViewDimension};

use super::{ConstructionMaterial, map_file, palette};
use crate::assets::PresentationLoads;
use crate::checked::{Fraction, Positive};
use crate::provenance::Sourced;
use crate::view::ViewProfile;
use crate::world::{MapEncoding, MapTiling, load_map};

/// A sheet as `visuals.ron` states it.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SheetSpec {
    /// Its colour and normals, `<maps>_diff.ktx2` and `<maps>_nor_gl.ktx2` under the asset root.
    pub(super) maps: String,
    /// How much of a prop one side of it covers.
    pub(super) side_m: Sourced<Positive>,
    /// Of all that is on it: it brings no picture of that, and none is metal.
    pub(super) roughness: Sourced<Fraction>,
}

/// The sheets as they are read, and as the card holds them.
#[derive(Resource)]
pub(crate) struct Sheets {
    /// The colours, then the normals, each in the palette's order.
    read: [Vec<Handle<Image>>; 2],
    /// What the materials bind of the two, empty until all of `read` is there.
    pub(super) arrays: [Handle<Image>; 2],
    /// How many of their finest levels `arrays` leave out; `None` while they are empty.
    dropped: Option<u32>,
}

impl Sheets {
    /// Read every sheet the visuals state, which the loading screen waits for.
    pub(crate) fn load(
        server: &AssetServer,
        loads: &mut PresentationLoads,
        images: &Assets<Image>,
    ) -> Self {
        let mut read = |map: &str, encoding: MapEncoding| {
            let sheets = palette().sheets.iter().map(|(_, sheet)| {
                let file = map_file(&sheet.maps, map);
                // Kept for the next change of detail: the card gets the arrays alone.
                let kept = RenderAssetUsages::MAIN_WORLD;
                load_map(server, loads, &file, encoding, MapTiling::Repeat, kept)
            });
            sheets.collect()
        };
        Self {
            read: [
                read("diff", MapEncoding::Srgb),
                read("nor_gl", MapEncoding::Linear),
            ],
            arrays: [images.reserve_handle(), images.reserve_handle()],
            dropped: None,
        }
    }

    /// Every picture it is read from.
    #[cfg(test)]
    pub(crate) fn read(&self) -> impl Iterator<Item = &Handle<Image>> {
        self.read.iter().flatten()
    }
}

/// How many of a sheet's finest levels stay off the card at `budget_px`, how many pixels wide an error on
/// screen may be ([`crate::settings::PixelBudget`]): a texel may be as wide. The files are as fine as one
/// pixel asks for.
fn dropped(budget_px: f32) -> u32 {
    budget_px.max(1.0).log2() as u32
}

/// Lay the arrays, as soon as every sheet is read and again when the detail the player asks for changes.
pub(super) fn lay(
    mut sheets: ResMut<Sheets>,
    view: Res<ViewProfile>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<ConstructionMaterial>>,
) {
    let dropped = dropped(view.budget_px);
    if sheets.dropped == Some(dropped) {
        return;
    }
    let read = |sheets: &Vec<Handle<Image>>| {
        let sheets = sheets.iter().map(|sheet| images.get(sheet));
        Some(array_of(&sheets.collect::<Option<Vec<_>>>()?, dropped))
    };
    let [Some(colours), Some(normals)] = sheets.read.each_ref().map(read) else {
        return; // Still loading; one that fails stops the game (`assets::report_failed_load`).
    };
    for (handle, array) in sheets.arrays.iter().zip([colours, normals]) {
        (images.insert(handle, array)).expect("a handle that is held keeps its place");
    }
    // A material that stands goes on drawing the array it was bound with: each is bound again.
    for _ in materials.iter_mut() {}
    sheets.dropped = Some(dropped);
}

/// One array of `sheets`, a slice each in their order, without the `dropped` finest levels of any.
fn array_of(sheets: &[&Image], dropped: u32) -> Image {
    let one = &sheets[0].texture_descriptor;
    let unlike = sheets.iter().position(|sheet| {
        let other = &sheet.texture_descriptor;
        (other.size, other.format, other.mip_level_count)
            != (one.size, one.format, one.mip_level_count)
    });
    if let Some(k) = unlike {
        let maps = |k: usize| &palette().sheets[k].1.maps;
        panic!(
            "{} is not as wide and as deep as {}: cut every sheet with \
             `scripts/encode-terrain-ktx2.sh <name>_sheet`",
            maps(k),
            maps(0)
        );
    }
    // A picture of one slice holds its levels one after another, the finest first.
    let (across, up) = one.format.block_dimensions();
    let block = (one.format.block_copy_size(None)).expect("a colour's blocks have one size");
    let level = |k| one.size.mip_level_size(k, TextureDimension::D2);
    let bytes = |k| {
        let whole = level(k).physical_size(one.format);
        (whole.width / across * (whole.height / up) * block) as usize
    };
    let left_out: usize = (0..dropped).map(bytes).sum();
    let mut array = sheets[0].clone();
    let texels = sheets.iter().flat_map(|sheet| {
        let texels = sheet.data.as_ref().expect("a sheet keeps its texels");
        &texels[left_out..]
    });
    array.data = Some(texels.copied().collect());
    array.data_order = TextureDataOrder::LayerMajor;
    array.asset_usage = RenderAssetUsages::RENDER_WORLD;
    array.texture_descriptor.size = Extent3d {
        depth_or_array_layers: sheets.len() as u32,
        ..level(dropped)
    };
    array.texture_descriptor.mip_level_count -= dropped;
    array.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..default()
    });
    array
}

#[cfg(test)]
mod tests {
    use bevy::render::render_resource::{TextureDescriptor, TextureFormat};

    use super::super::Layer;
    use super::*;
    use crate::view::ViewFacts;

    /// Fixture: a sheet 8 texels a side in blocks of 16 bytes, each byte of a level `sheet` tens and the level.
    fn picture(sheet: u8) -> Image {
        let blocks = [4, 1, 1, 1];
        let levels = blocks.into_iter().zip(10 * sheet..);
        let texels = levels.flat_map(|(blocks, byte)| vec![byte; 16 * blocks]);
        Image {
            data: Some(texels.collect()),
            texture_descriptor: TextureDescriptor {
                format: TextureFormat::Bc7RgbaUnorm,
                size: Extent3d {
                    width: 8,
                    height: 8,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 4,
                ..Image::default().texture_descriptor
            },
            asset_usage: RenderAssetUsages::MAIN_WORLD,
            ..default()
        }
    }

    /// EACH SLICE IS ITS OWN SHEET, AS FINE AS THE PLAYER ASKS FOR. Nothing is laid while one is still read; then
    /// a budget of one pixel lays the files whole, and one of two pixels, LOW's, all but their finest level, over
    /// the same handles, with every material bound anew. Else a chest wears a cart's wood, LOW saves nothing, or a
    /// change of detail shows only after a restart. Mutants: the levels of all sheets one after another; the
    /// finest level kept in the texels and gone from the size; the materials left alone; the sheets named from
    /// the first layer on.
    #[test]
    fn the_arrays_hold_every_sheet_at_the_detail_asked_for() {
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<ConstructionMaterial>()
            .add_systems(Update, lay);
        let server = app.world().resource::<AssetServer>().clone();
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        let late = images.reserve_handle();
        let sheets = Sheets {
            read: [
                vec![images.add(picture(1)), late.clone()],
                vec![images.add(picture(3)), images.add(picture(4))],
            ],
            arrays: [images.reserve_handle(), images.reserve_handle()],
            dropped: None,
        };
        let arrays = sheets.arrays.clone();
        let (mut loads, shadow) = (default(), default());
        let worn = crate::construction_surface::material(
            &server,
            &mut loads,
            &mut Assets::default(),
            &shadow,
            &sheets,
        );
        assert_eq!(
            [&worn.extension.sheet_albedo, &worn.extension.sheet_normal],
            arrays.each_ref()
        );
        for (slice, (visual, _)) in (0..).zip(&palette().sheets) {
            let named = Layer::of_visual(visual).expect("a sheet is worn by its name");
            assert_eq!(
                u32::from(named.0) - worn.extension.params.sheets_from,
                slice
            );
        }
        let worn = (app
            .world_mut()
            .resource_mut::<Assets<ConstructionMaterial>>())
        .add(worn);
        app.insert_resource(sheets);
        let lay_at = |app: &mut App, budget_px| {
            app.insert_resource(ViewProfile::of(ViewFacts::corpus(), budget_px));
            app.world_mut()
                .resource_mut::<Messages<AssetEvent<ConstructionMaterial>>>()
                .clear();
            app.update();
            let bound = app
                .world()
                .resource::<Messages<AssetEvent<ConstructionMaterial>>>();
            let anew = AssetEvent::Modified { id: worn.id() };
            let anew = bound
                .iter_current_update_messages()
                .any(|event| *event == anew);
            let images = app.world().resource::<Assets<Image>>();
            (
                anew,
                arrays.each_ref().map(|array| images.get(array).cloned()),
            )
        };
        let (anew, laid) = lay_at(&mut app, 1.0);
        assert!(
            !anew && laid.iter().all(Option::is_none),
            "one is still read"
        );
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        images.insert(&late, picture(2)).expect("a held handle");
        for (budget_px, side, first) in [(1.0, 8, 0), (2.0, 4, 1), (0.5, 8, 0)] {
            let (anew, laid) = lay_at(&mut app, budget_px);
            assert!(anew, "{budget_px} px: every material is bound anew");
            for (array, sheets) in laid.into_iter().zip([[1, 2], [3, 4]]) {
                let array = array.expect("every sheet is read");
                let whole = sheets.map(|sheet| picture(sheet).data.expect("its texels"));
                let held: Vec<u8> = (whole.iter().flatten().copied())
                    .filter(|byte| byte % 10 >= first)
                    .collect();
                assert_eq!(array.data, Some(held), "{budget_px} px");
                assert_eq!(array.data_order, TextureDataOrder::LayerMajor);
                let told = array.texture_descriptor;
                let size = [
                    told.size.width,
                    told.size.height,
                    told.size.depth_or_array_layers,
                ];
                assert_eq!(size, [side, side, 2], "{budget_px} px");
                assert_eq!(told.mip_level_count, 4 - u32::from(first), "{budget_px} px");
            }
        }
    }
}
