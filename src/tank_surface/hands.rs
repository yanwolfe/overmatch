//! Where hands and boots wear a tank's paint (`assets/<tank>/<tank>.wear.ron`): how often each of its
//! parts is handled. How much of that shows is how worn the tank is (`kind::livery`).

use std::collections::HashMap;

use serde::Deserialize;

use super::share;
use crate::provenance::Sourced;

/// How often a hand or a boot is on each part of a tank, `0..=1`.
pub(super) struct Hands {
    of: HashMap<String, f32>,
    elsewhere: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    elsewhere: Sourced<f32>,
    hands: Vec<Handled>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Handled {
    parts: Vec<String>,
    often: Sourced<f32>,
}

impl Hands {
    /// Those of the tank `tank`. Panics on a file that does not load: required, in-repo data (ADR-0011).
    pub(super) fn shipped(tank: &str) -> Self {
        let file = crate::kind::folder_file(tank, ".wear.ron");
        crate::provenance::shipped(&file, || Self::parse(&super::shipped_text(&file)))
            .unwrap_or_else(|error| panic!("{error}"))
    }

    fn parse(text: &str) -> Result<Self, String> {
        let file: File = ron::de::from_str(text).map_err(|error| error.to_string())?;
        let mut of = HashMap::new();
        for handled in file.hands {
            for part in handled.parts {
                let often = share(&format!("{part}: often"), handled.often.0)?;
                if of.insert(part.clone(), often).is_some() {
                    return Err(format!("{part:?} is listed twice"));
                }
            }
        }
        Ok(Self {
            of,
            elsewhere: share("elsewhere", file.elsewhere.0)?,
        })
    }

    /// Every part it names.
    pub(super) fn named(&self) -> impl Iterator<Item = &str> {
        self.of.keys().map(String::as_str)
    }

    /// How often the part `node` is handled.
    pub(super) fn on(&self, node: &str) -> f32 {
        self.of.get(node).copied().unwrap_or(self.elsewhere)
    }
}

#[cfg(test)]
impl Hands {
    /// No part handled.
    pub(super) fn none() -> Self {
        Self {
            of: HashMap::new(),
            elsewhere: 0.0,
        }
    }
}
