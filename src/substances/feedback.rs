//! The game's damage-model view: the surface facts an impact, a burst and a persistent mark carry.
//!
//! These compact values travel with the resolved surface, so a delayed client effect and a late
//! joiner's decal use the same substance response as the authority. Every hard substance authors
//! them with provenance. Quantisation is DERIVED: linear colour and metallic in units of 1/255,
//! roughness gain in units of 1/64, a chip's length in units of 1/16. No substance name or body kind
//! selects a response in logic.

use crate::provenance::Sourced;
use serde::{Deserialize, Serialize};
use std::num::NonZeroU8;

#[derive(
    bevy::prelude::Component,
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
)]
pub struct SurfaceFeedback {
    pub exposed: [u8; 3],
    pub powder: [u8; 3],
    pub metallic: u8,
    pub roughness_gain: NonZeroU8,
    pub sparks: bool,
    /// What a burst throws off a face of it beside the flash; `None` where it throws nothing.
    pub thrown: Option<ThrownOff>,
}

/// A substance's part in the cloud of a burst on its face; the cloud's own law and look are
/// `vfx::blast`'s.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ThrownOff {
    dust: u8,
    chips: u8,
    chip_length: NonZeroU8,
}

impl ThrownOff {
    /// FIXTURE DATA: shares of 255, and a chip's length in sixteenths of its width.
    #[cfg(test)]
    pub(crate) fn fixture(dust: u8, chips: u8, chip_length: u8) -> Self {
        Self {
            dust,
            chips,
            chip_length: NonZeroU8::new(chip_length).expect("positive fixture length"),
        }
    }

    /// How much of the dust the cloud has room for, in the substance's powder colour, 0..=1.
    pub(crate) fn dust(self) -> f32 {
        f32::from(self.dust) / 255.0
    }
    /// How many of the chips a burst can throw, 0..=1, in its exposed colour.
    pub(crate) fn chips(self) -> f32 {
        f32::from(self.chips) / 255.0
    }
    /// How many times as long as it is wide a chip is, 1..16.
    pub(crate) fn chip_length(self) -> f32 {
        f32::from(self.chip_length.get()) / 16.0
    }
}

impl SurfaceFeedback {
    #[cfg(test)]
    pub(crate) const fn fixture() -> Self {
        // FIXTURE DATA: a sparking metallic surface; no shipped substance reads it.
        Self {
            exposed: [128, 130, 135],
            powder: [120, 120, 120],
            metallic: 255,
            roughness_gain: NonZeroU8::new(64).expect("positive fixture gain"),
            sparks: true,
            thrown: None,
        }
    }

    pub(crate) fn exposed_linear(self) -> [f32; 3] {
        self.exposed.map(|c| f32::from(c) / 255.0)
    }
    pub(crate) fn powder_linear(self) -> [f32; 3] {
        self.powder.map(|c| f32::from(c) / 255.0)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct File {
    exposed_linear_rgb: Sourced<(f32, f32, f32)>,
    powder_linear_rgb: Sourced<(f32, f32, f32)>,
    metallic: Sourced<f32>,
    roughness_gain: Sourced<f32>,
    sparks: Sourced<bool>,
    thrown: Option<ThrownFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ThrownFile {
    dust: Sourced<f32>,
    chips: Sourced<f32>,
    chip_length: Sourced<f32>,
}

impl File {
    pub(super) fn resolve(self, name: &str) -> Result<SurfaceFeedback, String> {
        let unit = |field: &str, value: f32| {
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(format!(
                    "substance {name:?}: feedback.{field} must be finite in 0..=1 (got {value}) — author a linear surface response"
                ));
            }
            Ok((value * 255.0).round() as u8)
        };
        let rgb = |field: &str, (r, g, b)| -> Result<[u8; 3], String> {
            Ok([unit(field, r)?, unit(field, g)?, unit(field, b)?])
        };
        let gain = self.roughness_gain.0;
        if !gain.is_finite() || gain < 1.0 / 64.0 || gain > 255.0 / 64.0 {
            return Err(format!(
                "substance {name:?}: feedback.roughness_gain must be in 1/64..=255/64 — author a representable surface response"
            ));
        }
        let thrown = self.thrown.map(|thrown| {
            let length = thrown.chip_length.0;
            if !(1.0..=255.0 / 16.0).contains(&length) {
                return Err(format!(
                    "substance {name:?}: feedback.thrown.chip_length must be in 1..=255/16 (got {length}) — author a chip at least as long as it is wide"
                ));
            }
            Ok(ThrownOff {
                dust: unit("thrown.dust", thrown.dust.0)?,
                chips: unit("thrown.chips", thrown.chips.0)?,
                chip_length: NonZeroU8::new((length * 16.0).round() as u8)
                    .expect("a chip's length is bounded to positive quantized units"),
            })
        });
        Ok(SurfaceFeedback {
            exposed: rgb("exposed_linear_rgb", self.exposed_linear_rgb.0)?,
            powder: rgb("powder_linear_rgb", self.powder_linear_rgb.0)?,
            metallic: unit("metallic", self.metallic.0)?,
            roughness_gain: NonZeroU8::new((gain * 64.0).round() as u8)
                .expect("the authored gain is bounded to positive quantized units"),
            sparks: self.sparks.0,
            thrown: thrown.transpose()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A late-join mark's shading requires a positive roughness multiplier. The wire decoder must
    /// refuse a zero gain at its edge, just as the authored-file gate does.
    #[test]
    fn a_wire_surface_cannot_construct_a_zero_roughness_gain() {
        let mut wire = serde_json::to_value(SurfaceFeedback::fixture()).unwrap();
        wire["roughness_gain"] = 0.into();
        assert!(serde_json::from_value::<SurfaceFeedback>(wire).is_err());
    }
}
