//! Small pictures the UI paints for itself, for one size of pixel, so that none is ever stretched.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// A picture of `size` pixels, from its first row down, each from the left.
pub(crate) fn image(size: UVec2, inks: impl Iterator<Item = Ink>) -> Image {
    Image::new(
        Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        inks.flat_map(Ink::bytes).collect(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// One pixel's colour, its channels multiplied by its opacity.
#[derive(Clone, Copy)]
pub(crate) struct Ink(Vec4);

impl Ink {
    pub(crate) const CLEAR: Self = Self(Vec4::ZERO);

    pub(crate) fn cleared(self, share: f32) -> Self {
        Self(self.0 * (1.0 - share))
    }

    /// This with `over` laid on it.
    pub(crate) fn beneath(self, over: Self) -> Self {
        Self(over.0 + self.0 * (1.0 - over.0.w))
    }

    /// This with `srgb` laid on it, as opaque as `share`.
    pub(crate) fn under(self, srgb: Vec3, share: f32) -> Self {
        self.beneath(Self(srgb.extend(1.0) * share))
    }

    fn bytes(self) -> [u8; 4] {
        let Vec4 { w: opacity, .. } = self.0;
        // A clear pixel has no colour to tell.
        let colour = self.0.truncate() / opacity.max(f32::MIN_POSITIVE);
        colour
            .extend(opacity)
            .to_array()
            .map(|channel| (channel * 255.0).round() as u8)
    }
}

/// How much of a pixel lies in a shape whose edge is `off` pixels away, negative within it.
pub(crate) fn cover(off: f32) -> f32 {
    (0.5 - off).clamp(0.0, 1.0)
}
