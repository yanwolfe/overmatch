//! What a belt draws its shoes in ([`ShoeFinish`]): the visual of the substance the tank file says its track
//! is of, as every part wears its own, so nothing of the model's own material is drawn
//! (`assets/shaders/track_shoe.wesl`).

use bevy::prelude::*;
use bevy::render::render_resource::ShaderType;

use super::{Grain, Polish, Visual, VisualLibrary};
use crate::kind::Kind;
use crate::substances::SubstanceRegistry;

/// The shader's half (`ShoeLook` there).
#[derive(ShaderType, Reflect, Debug, Clone, Copy, Default)]
pub(crate) struct ShoeLook {
    /// rgb: the grain's second colour, linear. a: the share of the shoe it holds.
    second: Vec4,
    polish: Polish,
    /// The grain's relief, `0..=1`.
    relief: f32,
}

/// The finish of a track's shoes.
#[derive(Clone)]
#[cfg_attr(test, derive(Default))]
pub(crate) struct ShoeFinish {
    /// The key of its visual: two belts of one share a material.
    pub(crate) visual: &'static str,
    pub(crate) base: StandardMaterial,
    pub(crate) look: ShoeLook,
}

impl ShoeFinish {
    /// Of the track of `kind`. Panics on a visual a belt cannot draw: required, in-repo data (ADR-0011).
    pub(crate) fn of(kind: &Kind, library: &VisualLibrary) -> Self {
        let substance = &kind.sheet().track.substance;
        let refuse = |why: &str| -> ! {
            panic!(
                "{}: track.substance {substance:?} {why}; a belt draws a `Finish` of `visuals.ron` with a \
                 grain in patches, so name one for the substance in `materials.ron`",
                kind.id()
            )
        };
        let Some(visual) = SubstanceRegistry::shipped_static().visual(substance) else {
            refuse("names no visual")
        };
        let Some(Visual::Finish {
            colour,
            roughness,
            metallic,
            grain:
                Some(Grain {
                    second,
                    share,
                    relief,
                    ring: None,
                }),
        }) = library.get(visual)
        else {
            refuse("has another kind of visual")
        };
        let [r, g, b] = colour.0.0;
        Self {
            visual,
            base: StandardMaterial {
                base_color: Color::srgb_u8(r, g, b),
                perceptual_roughness: roughness.0,
                metallic: metallic.0,
                ..default()
            },
            look: ShoeLook {
                second: second.0.linear().extend(share.0),
                polish: library.polish(),
                relief: relief.0,
            },
        }
    }
}
