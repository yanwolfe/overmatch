//! What sun, rain and use have left on a tank (`assets/shaders/tank_weather.wesl` and `tank_polish.wesl`):
//! how much of each, from one file for all tanks (`assets/materials/weather.ron`) and how weathered the
//! tank's livery says it is.

use bevy::prelude::*;
use bevy::render::render_resource::ShaderType;
use serde::Deserialize;

use super::{positive, share};
use crate::provenance::Sourced;

/// How much of each a tank has, `0..=1` (`Weather` in the shader).
#[derive(ShaderType, Reflect, Clone, Copy, Debug, PartialEq)]
pub(super) struct Weather {
    /// The colour of the soil in its grime, linear.
    soil: Vec3,
    fading: f32,
    grime: f32,
    streaks: f32,
    pale_edges: f32,
    plate_tones: f32,
    wash: f32,
    stains: f32,
}

impl Weather {
    /// Paint fresh from the works.
    pub(super) const NONE: Self = Self {
        soil: Vec3::ZERO,
        fading: 0.0,
        grime: 0.0,
        streaks: 0.0,
        pale_edges: 0.0,
        plate_tones: 0.0,
        wash: 0.0,
        stains: 0.0,
    };
}

/// How much of each the most weathered tank has, `0..=1`, and how deep its shoes are rubbed.
#[derive(Resource, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Strengths {
    fading: Sourced<f32>,
    grime: Sourced<f32>,
    streaks: Sourced<f32>,
    pale_edges: Sourced<f32>,
    plate_tones: Sourced<f32>,
    wash: Sourced<f32>,
    stains: Sourced<f32>,
    /// [`super::Polish::share`], whatever a tank's age: what rubs its steel does so every day.
    pub(super) polish: Sourced<f32>,
    /// [`rubbed_to_m`].
    rubbed_to_mm: Sourced<f32>,
}

impl Strengths {
    /// The shipped file. Panics on one that does not load: required, in-repo data (ADR-0011).
    pub(super) fn shipped() -> Self {
        const PATH: &str = "assets/materials/weather.ron";
        let text = include_str!("../../assets/materials/weather.ron");
        crate::provenance::shipped(PATH, || Self::parse(text))
            .unwrap_or_else(|error| panic!("{error}"))
    }

    fn parse(text: &str) -> Result<Self, String> {
        let read: Self = ron::de::from_str(text).map_err(|error| error.to_string())?;
        share("fading", read.fading.0)?;
        share("grime", read.grime.0)?;
        share("streaks", read.streaks.0)?;
        share("pale_edges", read.pale_edges.0)?;
        share("plate_tones", read.plate_tones.0)?;
        share("wash", read.wash.0)?;
        share("stains", read.stains.0)?;
        share("polish", read.polish.0)?;
        positive("rubbed_to_mm", read.rubbed_to_mm.0)?;
        Ok(read)
    }

    /// What a tank `weathered` so much has, 0 new .. 1 all there is, that has lived in `soil`. Its edges are
    /// pale and no two plates alike whatever its age: both come from the spray gun.
    pub(super) fn on(&self, weathered: f32, soil: Vec3) -> Weather {
        Weather {
            soil,
            fading: self.fading.0 * weathered,
            grime: self.grime.0 * weathered,
            streaks: self.streaks.0 * weathered,
            pale_edges: self.pale_edges.0,
            plate_tones: self.plate_tones.0,
            wash: self.wash.0 * weathered,
            stains: self.stains.0 * weathered,
        }
    }
}

/// How far under its farthest face a track's shoe is still rubbed bright, m (`track::shoe_rub`).
pub(crate) fn rubbed_to_m() -> f32 {
    Strengths::shipped().rubbed_to_mm.0 / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A TANK FRESH FROM THE WORKS HAS WHAT THE SPRAY GUN LEFT AND NOTHING ELSE. How weathered a tank is
    /// stands in one number of its livery; paint is thin at an edge and no two plates are of one tone from
    /// the first day. Mutants: a layer that leaves the number out, edges or tones that go with it.
    #[test]
    fn a_new_tank_has_pale_edges_and_plate_tones_alone() {
        let all = Strengths::parse(
            r#"(fading: (0.2, Fixture("fixture")), grime: (0.4, Fixture("fixture")),
                streaks: (0.6, Fixture("fixture")), pale_edges: (0.8, Fixture("fixture")),
                plate_tones: (0.9, Fixture("fixture")), wash: (0.5, Fixture("fixture")),
                stains: (1.0, Fixture("fixture")), polish: (0.7, Fixture("fixture")),
                rubbed_to_mm: (5.0, Fixture("fixture")))"#,
        )
        .expect("the fixture reads");
        let on = |weathered| {
            let has = all.on(weathered, Vec3::ONE);
            let worked = [has.pale_edges, has.plate_tones];
            let aged = [has.fading, has.grime, has.streaks, has.wash, has.stains];
            (aged, worked)
        };
        assert_eq!(on(0.0), ([0.0; 5], [0.8, 0.9]));
        assert_eq!(on(0.5), ([0.1, 0.2, 0.3, 0.25, 0.5], [0.8, 0.9]));
    }
}
