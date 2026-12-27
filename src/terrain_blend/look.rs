//! The look laid over every map's ground (`assets/terrain/ground_look.ron`): the patterns that break up
//! the packs' repeat, how water shows and how the last snow lies. View only, so only a client's
//! [`super::params`] reads it. What a soil is, how much water it holds and snow it keeps among the rest,
//! is its map's ([`crate::terrain_surface::Pack`]); how wet the match is and how much snow is left is its
//! light's ([`crate::sky::GroundWeather`]).

use serde::Deserialize;

use crate::provenance::{Sourced, from_shipped_str};
use crate::terrain_surface::outside;

/// What `terrain_blend.wesl` reads of it through [`super::TerrainBlendParams`].
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GroundLook {
    pub(super) patterns: Patterns,
    /// How strongly loose soil and snow mirror, on the engine's scale of 0..=1: straight on, 0.16 of its
    /// square.
    pub(super) soil_reflectance: Sourced<f32>,
    pub(super) water: Water,
    pub(super) snow: Snow,
}

impl GroundLook {
    pub(super) fn shipped() -> Self {
        let text = include_str!("../../assets/terrain/ground_look.ron");
        Self::parse("assets/terrain/ground_look.ron", text)
            .unwrap_or_else(|error| panic!("{error}"))
    }

    /// The look `text` holds, or why `file` is refused: a malformed file, a field missing or unknown, or a
    /// taste outside its law's domain.
    pub(super) fn parse(file: &str, text: &str) -> Result<Self, String> {
        let look: Self = from_shipped_str(file, text)?;
        look.patterns.admit(file)?;
        within(
            file,
            SHARE,
            "0..1",
            &[("soil_reflectance", &[look.soil_reflectance.0])],
        )?;
        look.water.admit(file)?;
        look.snow.admit(file)?;
        Ok(look)
    }
}

/// What breaks up the repeat of the scans.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Patterns {
    /// The share of a ploughed or tufted ground at which its pattern starts and is whole.
    pub(super) share: Sourced<[f32; 2]>,
    pub(super) patches: Patches,
    pub(super) furrows: Furrows,
    pub(super) tufts: Tufts,
}

/// Two fields of smooth noise over all four grounds. The albedo gain is `1 ± wide ± narrow`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Patches {
    pub(super) wide_m: Sourced<f32>,
    /// A channel each: unequal ones shift the hue with the brightness.
    pub(super) wide_gain: Sourced<[f32; 3]>,
    pub(super) narrow_m: Sourced<f32>,
    pub(super) narrow_gain: Sourced<f32>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Furrows {
    pub(super) every_m: Sourced<f32>,
    /// The share of the albedo a trough takes.
    pub(super) dark: Sourced<f32>,
    /// The slope of a furrow's side, rise over run.
    pub(super) slope: Sourced<f32>,
    /// How far the narrow patches bend the line, in furrows.
    pub(super) bend: Sourced<f32>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Tufts {
    pub(super) every_m: Sourced<f32>,
    /// The albedo gain between tufts, and on them.
    pub(super) between: Sourced<f32>,
    pub(super) on_top: Sourced<f32>,
    /// Half the width of a tuft's edge, in the noise's units of -1 to 1.
    pub(super) edge: Sourced<f32>,
    /// How far the pack's crevices raise the noise, so an edge follows the soil.
    pub(super) crevices: Sourced<f32>,
}

/// How the ground's water shows. A place holds `wetness × holds_water`, 1 being soaked.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Water {
    /// How much more a place holds where a sole pressed it lower, as a fraction of what it held.
    pub(super) track_gain: Sourced<f32>,
    pub(super) damp_roughness: Sourced<f32>,
    /// How far the narrow patches, the tuft patches and the packs' crevices raise the water that may stand.
    pub(super) narrow_gain: Sourced<f32>,
    pub(super) tuft_gain: Sourced<f32>,
    pub(super) crevice_gain: Sourced<f32>,
    /// The slopes from which damp runs off, and on which none stays.
    pub(super) runs_off_deg: Sourced<[f32; 2]>,
    /// The water at which a pool starts, and is whole. Above 0, so dry ground bears none.
    pub(super) pools_from: Sourced<[f32; 2]>,
    /// The slopes from which a pool runs off, and on which none stands.
    pub(super) pools_level_deg: Sourced<[f32; 2]>,
    /// What a pool leaves of the damp soil's albedo, a channel each.
    pub(super) pool_albedo: Sourced<[f32; 3]>,
    pub(super) pool_roughness: Sourced<f32>,
    /// Of all standing water, a pond's too, on `soil_reflectance`'s scale.
    pub(super) reflectance: Sourced<f32>,
}

/// The last snow. It lies where what keeps it adds up to more than a bar, which the file explains.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Snow {
    pub(super) albedo: Sourced<[f32; 3]>,
    pub(super) roughness: Sourced<f32>,
    /// Half the width of a patch's edge, in the bar's units.
    pub(super) edge: Sourced<f32>,
    /// How far it evens out the ground's relief, 0..=1.
    pub(super) buries: Sourced<f32>,
    /// What keeps it: the sine of a slope to the north, the land's hollows, the wide and the narrow
    /// patches, a finer one that frays its edge, the gaps of the tuft patches, a furrow's trough, and the
    /// packs' crevices, each times its factor.
    pub(super) north: Sourced<f32>,
    pub(super) hollows: Sourced<f32>,
    /// Half the sides of the two squares a hollow is measured against, and the share of that at which it is
    /// whole ([`super::hollows`]).
    pub(super) hollow_reach_m: Sourced<[f32; 2]>,
    pub(super) hollow_whole: Sourced<f32>,
    pub(super) wide: Sourced<f32>,
    pub(super) narrow: Sourced<f32>,
    pub(super) fray: Sourced<f32>,
    pub(super) fray_m: Sourced<f32>,
    pub(super) gaps: Sourced<f32>,
    pub(super) troughs: Sourced<f32>,
    pub(super) crevices: Sourced<f32>,
}

/// Refuse the first of `fields` with a value outside `range`, which `domain` says in words. A
/// value that is not a number is outside every range.
fn within(
    file: &str,
    range: std::ops::RangeInclusive<f32>,
    domain: &str,
    fields: &[(&str, &[f32])],
) -> Result<(), String> {
    match fields
        .iter()
        .find(|(_, values)| !values.iter().all(|value| range.contains(value)))
    {
        Some((field, values)) => Err(outside(file, field, values, domain)),
        None => Ok(()),
    }
}

/// Refuse the first of `fields` that does not rise: a pattern starts before it is whole.
fn rising(file: &str, fields: &[(&str, [f32; 2])]) -> Result<(), String> {
    match fields.iter().find(|(_, [start, whole])| start >= whole) {
        Some((field, pair)) => Err(outside(file, field, pair, "the rising pairs")),
        None => Ok(()),
    }
}

const SHARE: std::ops::RangeInclusive<f32> = 0.0..=1.0;
/// Finite, and 0 or more.
const MAGNITUDE: std::ops::RangeInclusive<f32> = 0.0..=f32::MAX;
/// Finite, and above 0.
const POSITIVE: std::ops::RangeInclusive<f32> = f32::MIN_POSITIVE..=f32::MAX;

impl Patterns {
    fn admit(&self, file: &str) -> Result<(), String> {
        let Self {
            share,
            patches,
            furrows,
            tufts,
        } = self;
        within(
            file,
            POSITIVE,
            "the finite lengths above 0 m",
            &[
                ("patterns.patches.wide_m", &[patches.wide_m.0]),
                ("patterns.patches.narrow_m", &[patches.narrow_m.0]),
                ("patterns.furrows.every_m", &[furrows.every_m.0]),
                ("patterns.tufts.every_m", &[tufts.every_m.0]),
            ],
        )?;
        within(
            file,
            SHARE,
            "0..1",
            &[
                ("patterns.share", &share.0),
                ("patterns.patches.narrow_gain", &[patches.narrow_gain.0]),
                ("patterns.furrows.dark", &[furrows.dark.0]),
            ],
        )?;
        // The gain is 1 less both at its lowest, and an albedo stays above 0.
        let room = 0.0..=(1.0 - patches.narrow_gain.0).next_down();
        within(
            file,
            room,
            "0 up to what the narrow gain leaves of 1",
            &[("patterns.patches.wide_gain", &patches.wide_gain.0)],
        )?;
        within(
            file,
            MAGNITUDE,
            "the finite numbers from 0",
            &[
                ("patterns.furrows.slope", &[furrows.slope.0]),
                ("patterns.furrows.bend", &[furrows.bend.0]),
                ("patterns.tufts.between", &[tufts.between.0]),
                ("patterns.tufts.on_top", &[tufts.on_top.0]),
                ("patterns.tufts.crevices", &[tufts.crevices.0]),
            ],
        )?;
        within(
            file,
            POSITIVE,
            "the finite numbers above 0",
            &[("patterns.tufts.edge", &[tufts.edge.0])],
        )?;
        rising(file, &[("patterns.share", share.0)])
    }
}

impl Water {
    fn admit(&self, file: &str) -> Result<(), String> {
        within(
            file,
            SHARE,
            "0..1",
            &[
                ("water.damp_roughness", &[self.damp_roughness.0]),
                ("water.pool_albedo", &self.pool_albedo.0),
                ("water.pool_roughness", &[self.pool_roughness.0]),
                ("water.reflectance", &[self.reflectance.0]),
            ],
        )?;
        within(
            file,
            MAGNITUDE,
            "the finite numbers from 0",
            &[
                ("water.track_gain", &[self.track_gain.0]),
                ("water.narrow_gain", &[self.narrow_gain.0]),
                ("water.tuft_gain", &[self.tuft_gain.0]),
                ("water.crevice_gain", &[self.crevice_gain.0]),
            ],
        )?;
        within(
            file,
            0.0..=90.0,
            "0..90 degrees",
            &[
                ("water.runs_off_deg", &self.runs_off_deg.0),
                ("water.pools_level_deg", &self.pools_level_deg.0),
            ],
        )?;
        within(
            file,
            POSITIVE,
            "the finite numbers above 0",
            &[("water.pools_from", &self.pools_from.0)],
        )?;
        rising(
            file,
            &[
                ("water.runs_off_deg", self.runs_off_deg.0),
                ("water.pools_from", self.pools_from.0),
                ("water.pools_level_deg", self.pools_level_deg.0),
            ],
        )
    }
}

impl Snow {
    fn admit(&self, file: &str) -> Result<(), String> {
        within(
            file,
            SHARE,
            "0..1",
            &[
                ("snow.albedo", &self.albedo.0),
                ("snow.roughness", &[self.roughness.0]),
                ("snow.buries", &[self.buries.0]),
            ],
        )?;
        within(
            file,
            f32::MIN_POSITIVE..=0.5,
            "0 (not included) to 0.5",
            &[("snow.edge", &[self.edge.0])],
        )?;
        within(
            file,
            MAGNITUDE,
            "the finite numbers from 0",
            &[
                ("snow.north", &[self.north.0]),
                ("snow.hollows", &[self.hollows.0]),
                ("snow.wide", &[self.wide.0]),
                ("snow.narrow", &[self.narrow.0]),
                ("snow.fray", &[self.fray.0]),
                ("snow.gaps", &[self.gaps.0]),
                ("snow.troughs", &[self.troughs.0]),
                ("snow.crevices", &[self.crevices.0]),
            ],
        )?;
        within(
            file,
            POSITIVE,
            "the finite numbers above 0",
            &[
                ("snow.hollow_reach_m", &self.hollow_reach_m.0),
                ("snow.hollow_whole", &[self.hollow_whole.0]),
                ("snow.fray_m", &[self.fray_m.0]),
            ],
        )?;
        rising(file, &[("snow.hollow_reach_m", self.hollow_reach_m.0)])
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// FIXTURE DATA: a look the shipped policy admits.
    pub(in crate::terrain_blend) const FIXTURE: &str = r#"(
    patterns: (
        share: ((0.3, 0.8), Taste("fixture")),
        patches: (
            wide_m: (60.0, Taste("fixture")),
            wide_gain: ((0.1, 0.2, 0.3), Taste("fixture")),
            narrow_m: (7.0, Taste("fixture")),
            narrow_gain: (0.1, Taste("fixture")),
        ),
        furrows: (
            every_m: (1.0, Taste("fixture")),
            dark: (0.4, Taste("fixture")),
            slope: (0.5, Taste("fixture")),
            bend: (0.1, Taste("fixture")),
        ),
        tufts: (
            every_m: (0.9, Taste("fixture")),
            between: (0.5, Taste("fixture")),
            on_top: (1.2, Taste("fixture")),
            edge: (0.5, Taste("fixture")),
            crevices: (2.0, Taste("fixture")),
        ),
    ),
    soil_reflectance: (0.3, Taste("fixture")),
    water: (
        track_gain: (1.0, Taste("fixture")),
        damp_roughness: (0.7, Taste("fixture")),
        narrow_gain: (0.6, Taste("fixture")),
        tuft_gain: (0.7, Taste("fixture")),
        crevice_gain: (0.8, Taste("fixture")),
        runs_off_deg: ((8.0, 22.0), Taste("fixture")),
        pools_from: ((0.8, 1.0), Taste("fixture")),
        pools_level_deg: ((4.0, 8.0), Taste("fixture")),
        pool_albedo: ((0.5, 0.4, 0.3), Taste("fixture")),
        pool_roughness: (0.1, Taste("fixture")),
        reflectance: (0.4, Taste("fixture")),
    ),
    snow: (
        albedo: ((0.6, 0.7, 0.8), Taste("fixture")),
        roughness: (0.85, Taste("fixture")),
        edge: (0.07, Taste("fixture")),
        buries: (0.6, Taste("fixture")),
        north: (3.0, Taste("fixture")),
        hollows: (0.4, Taste("fixture")),
        hollow_reach_m: ((6.0, 25.0), Taste("fixture")),
        hollow_whole: (0.1, Taste("fixture")),
        wide: (0.3, Taste("fixture")),
        narrow: (0.4, Taste("fixture")),
        fray: (0.2, Taste("fixture")),
        fray_m: (2.0, Taste("fixture")),
        gaps: (0.1, Taste("fixture")),
        troughs: (0.4, Taste("fixture")),
        crevices: (1.0, Taste("fixture")),
    ),
)"#;

    /// The shipped look is admitted: a client that refuses it cannot open a match.
    #[test]
    fn the_shipped_look_is_admitted() {
        GroundLook::shipped();
    }

    /// Each refusal names the field and the fix. Each case breaks one field of [`FIXTURE`].
    #[test]
    fn a_look_outside_its_domain_is_refused_naming_the_field() {
        GroundLook::parse("f.ron", FIXTURE).expect("the fixture is admitted");
        for (field, from, to) in [
            ("patterns.patches.wide_m: ", "(60.0,", "(0.0,"),
            (
                "patterns.patches.wide_gain: ",
                "(0.1, 0.2, 0.3)",
                "(0.1, 0.2, 0.9)",
            ),
            ("patterns.furrows.dark: ", "dark: (0.4", "dark: (1.4"),
            ("patterns.furrows.slope: ", "slope: (0.5", "slope: (inf"),
            ("patterns.tufts.edge: ", "edge: (0.5", "edge: (0.0"),
            ("patterns.share: ", "(0.3, 0.8)", "(0.8, 0.8)"),
            ("soil_reflectance: ", "(0.3, Taste", "(1.3, Taste"),
            (
                "water.pool_roughness: ",
                "pool_roughness: (0.1",
                "pool_roughness: (-0.1",
            ),
            (
                "water.track_gain: ",
                "track_gain: (1.0",
                "track_gain: (-1.0",
            ),
            ("water.runs_off_deg: ", "(8.0, 22.0)", "(8.0, 91.0)"),
            ("water.pools_from: ", "(0.8, 1.0)", "(0.0, 1.0)"),
            ("water.pools_level_deg: ", "(4.0, 8.0)", "(8.0, 4.0)"),
            ("snow.albedo: ", "(0.6, 0.7, 0.8)", "(0.6, 0.7, 1.8)"),
            ("snow.edge: ", "edge: (0.07", "edge: (0.0"),
            ("snow.north: ", "north: (3.0", "north: (-3.0"),
            ("snow.hollows: ", "hollows: (0.4", "hollows: (-0.4"),
            ("snow.hollow_reach_m: ", "(6.0, 25.0)", "(25.0, 6.0)"),
            ("snow.hollow_whole: ", "whole: (0.1", "whole: (0.0"),
            ("snow.wide: ", "wide: (0.3", "wide: (-0.3"),
            ("snow.fray: ", "fray: (0.2", "fray: (-0.2"),
            ("snow.fray_m: ", "fray_m: (2.0", "fray_m: (0.0"),
        ] {
            let text = FIXTURE.replacen(from, to, 1);
            assert_ne!(text, FIXTURE, "{field}: the fixture holds {from}");
            let refusal = GroundLook::parse("f.ron", &text).expect_err(field);
            assert!(
                refusal.starts_with(&format!("f.ron: {field}")),
                "{field}: {refusal}"
            );
        }
    }
}
