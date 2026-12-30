//! Where a tank's crew and its work have marked its paint (`assets/<tank>/<tank>.wear.ron`): how often each
//! of its parts is handled, and the places boots, soot, fuel and rust have stained. How much of it shows is
//! how worn and how weathered the tank is (`kind::livery`).

use std::collections::HashMap;

use bevy::math::Vec3;
use serde::Deserialize;

use super::{positive, share};
use crate::provenance::Sourced;

pub(super) struct Wear {
    /// How often a hand or a boot is on each part, `0..=1`.
    hands: HashMap<String, f32>,
    elsewhere: f32,
    pub(super) stains: Vec<Stain>,
}

/// A place something has marked again and again.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Stain {
    /// The part it lies on.
    pub(super) on: String,
    /// In the frame of the hull, every part at rest, m.
    pub(super) at: Sourced<Vec3>,
    pub(super) by: Sourced<By>,
}

/// What has marked a place, and how far round or down it shows, m.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) enum By {
    /// Boots or knees; `worn` is on the scale of the hands.
    Boots { reach: f32, worn: f32 },
    /// Soot over an exhaust's mouth.
    Soot { reach: f32 },
    /// Fuel spilled at a filler: a pool so `wide`, and a run that thins to a third over `long`.
    Fuel { wide: f32, long: f32 },
    /// A run of rust.
    Rust { wide: f32, long: f32 },
    /// Rain off a fitting `half` as wide, down the wall that faces `faces`. The tank build finds these
    /// (`scripts/tank/seams.py`); no file names one.
    #[serde(skip_deserializing)]
    Drip {
        half: f32,
        long: f32,
        faces: Vec3,
        pale: bool,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    elsewhere: Sourced<f32>,
    hands: Vec<Handled>,
    stains: Vec<Stain>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Handled {
    parts: Vec<String>,
    often: Sourced<f32>,
}

impl Wear {
    /// That of the tank `tank`. Panics on a file that does not load: required, in-repo data (ADR-0011).
    pub(super) fn shipped(tank: &str) -> Self {
        let file = crate::kind::folder_file(tank, ".wear.ron");
        crate::provenance::shipped(&file, || Self::parse(&super::shipped_text(&file)))
            .unwrap_or_else(|error| panic!("{error}"))
    }

    pub(super) fn parse(text: &str) -> Result<Self, String> {
        let file: File = ron::de::from_str(text).map_err(|error| error.to_string())?;
        let mut hands = HashMap::new();
        for handled in file.hands {
            for part in handled.parts {
                let often = share(&format!("{part}: often"), handled.often.0)?;
                if hands.insert(part.clone(), often).is_some() {
                    return Err(format!("{part:?} is listed twice"));
                }
            }
        }
        for Stain { on, at, by } in &file.stains {
            let what = format!("the stain {:?} on {on:?}", by.0);
            if !at.0.is_finite() {
                return Err(format!("{what} lies at {}", at.0));
            }
            match by.0 {
                By::Boots { reach, worn } => {
                    share(&what, worn)?;
                    positive(&what, reach)?;
                }
                By::Soot { reach } => positive(&what, reach)?,
                By::Fuel { wide, long } | By::Rust { wide, long } => {
                    positive(&what, wide)?;
                    positive(&what, long)?;
                }
                By::Drip { .. } => unreachable!("no file names one"),
            }
        }
        Ok(Self {
            hands,
            elsewhere: share("elsewhere", file.elsewhere.0)?,
            stains: file.stains,
        })
    }

    /// Every part it names.
    pub(super) fn named(&self) -> impl Iterator<Item = &str> {
        let stained = self.stains.iter().map(|stain| &stain.on);
        self.hands.keys().chain(stained).map(String::as_str)
    }

    /// How often the part `node` is handled.
    pub(super) fn on(&self, node: &str) -> f32 {
        self.hands.get(node).copied().unwrap_or(self.elsewhere)
    }
}

#[cfg(test)]
impl Wear {
    /// No part handled and none stained.
    pub(super) fn none() -> Self {
        Self {
            hands: HashMap::new(),
            elsewhere: 0.0,
            stains: Vec::new(),
        }
    }
}
