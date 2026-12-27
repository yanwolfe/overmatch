//! The look laid over every map's ground (`assets/terrain/ground_look.ron`): the patterns that break up
//! the packs' repeat, how water shows and how the last snow lies. View only, so only a client's
//! [`super::params`] reads it. What else the ground is made of: [`crate::terrain_surface`].

use serde::Deserialize;

use crate::checked::{Albedo, Amount, Positive, Share, Span};
use crate::provenance::{Sourced, from_shipped_str};
use crate::terrain_surface::outside;

/// What `terrain_blend.wesl` reads of it through [`super::TerrainBlendParams`].
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GroundLook {
    pub(super) patterns: Patterns,
    /// How strongly loose soil and snow mirror, on the engine's scale: straight on, 0.16 of its square.
    pub(super) soil_reflectance: Sourced<Share>,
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
    /// number outside its domain, of which only what no type says is checked here.
    pub(super) fn parse(file: &str, text: &str) -> Result<Self, String> {
        let look: Self = from_shipped_str(file, text)?;
        let Self {
            patterns,
            water,
            snow,
            ..
        } = &look;
        for (field, span, range, domain) in [
            ("patterns.share", patterns.share, 0.0..=1.0, "0..1"),
            (
                "water.runs_off_deg",
                water.runs_off_deg,
                0.0..=90.0,
                "0..90 degrees",
            ),
            (
                "water.pools_level_deg",
                water.pools_level_deg,
                0.0..=90.0,
                "0..90 degrees",
            ),
            (
                "water.pools_from",
                water.pools_from,
                f32::MIN_POSITIVE..=f32::MAX,
                "the numbers above 0",
            ),
        ] {
            let ends = [span.0.low, span.0.high];
            if !ends.iter().all(|end| range.contains(end)) {
                return Err(outside(file, field, &ends, domain));
            }
        }
        // The gain is 1 less both at its lowest, and an albedo stays above 0.
        let wide_gain = patterns.patches.wide_gain.0.map(|gain| gain.0);
        let room = 1.0 - patterns.patches.narrow_gain.0.0;
        if wide_gain.iter().any(|gain| *gain >= room) {
            return Err(outside(
                file,
                "patterns.patches.wide_gain",
                &wide_gain,
                "0 up to what the narrow gain leaves of 1",
            ));
        }
        if snow.edge.0.0 > 0.5 {
            return Err(outside(file, "snow.edge", &snow.edge.0.0, "0..0.5"));
        }
        Ok(look)
    }
}

/// What breaks up the repeat of the scans.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Patterns {
    /// The share of a ground at which its pattern starts and is whole.
    pub(super) share: Sourced<Span>,
    pub(super) patches: Patches,
    pub(super) furrows: Furrows,
    /// How much a crevice of the ground darkens a place whose tone is far from 1, per unit of occlusion lost
    /// there, and how much it lightens what stands clear.
    pub(super) tone_crevices: Sourced<Amount>,
}

/// Fields of smooth noise over all four grounds. The albedo gain is `1 ± wide ± narrow`, of which straw
/// ([`super::straw`]) leaves the hue; the small ones place water and snow alone, where no straw does.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Patches {
    pub(super) wide_m: Sourced<Positive>,
    /// A channel each: unequal ones shift the hue with the brightness.
    pub(super) wide_gain: Sourced<[Amount; 3]>,
    pub(super) narrow_m: Sourced<Positive>,
    pub(super) narrow_gain: Sourced<Share>,
    pub(super) small_m: Sourced<Positive>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Furrows {
    pub(super) every_m: Sourced<Positive>,
    /// The share of the albedo a trough takes.
    pub(super) dark: Sourced<Share>,
    /// The slope of a furrow's side, rise over run.
    pub(super) slope: Sourced<Amount>,
    /// How far the narrow patches bend the line, in furrows.
    pub(super) bend: Sourced<Amount>,
}

/// How the ground's water shows. A place holds `wetness × holds_water`, 1 being soaked.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Water {
    /// How much more a place holds where a sole pressed it lower, as a fraction of what it held.
    pub(super) track_gain: Sourced<Amount>,
    pub(super) damp_roughness: Sourced<Share>,
    /// How far the narrow patches, the small ones and the packs' crevices raise the water that may stand. In
    /// the straw the gaps between its tufts are the small ones.
    pub(super) narrow_gain: Sourced<Amount>,
    pub(super) small_gain: Sourced<Amount>,
    pub(super) crevice_gain: Sourced<Amount>,
    /// The slopes from which damp runs off, and on which none stays.
    pub(super) runs_off_deg: Sourced<Span>,
    /// The water at which a pool starts, and is whole. Above 0, so dry ground bears none.
    pub(super) pools_from: Sourced<Span>,
    /// The slopes from which a pool runs off, and on which none stands.
    pub(super) pools_level_deg: Sourced<Span>,
    /// What a pool leaves of the damp soil's albedo.
    pub(super) pool_albedo: Sourced<Albedo>,
    pub(super) pool_roughness: Sourced<Share>,
    /// Of all standing water, a pond's too, on `soil_reflectance`'s scale.
    pub(super) reflectance: Sourced<Share>,
}

/// The last snow: its look, and how well each thing keeps it. How they add up is the file's to say, how a
/// hollow is measured [`super::hollows`]'s.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Snow {
    pub(super) albedo: Sourced<Albedo>,
    pub(super) roughness: Sourced<Share>,
    /// Half the width of a patch's edge, in the bar's units, at most 0.5.
    pub(super) edge: Sourced<Positive>,
    /// How far it evens out the ground's relief.
    pub(super) buries: Sourced<Share>,
    pub(super) north: Sourced<Amount>,
    pub(super) hollows: Sourced<Amount>,
    pub(super) hollow_reach_m: Sourced<[Positive; 2]>,
    pub(super) hollow_whole: Sourced<Positive>,
    pub(super) wide: Sourced<Amount>,
    pub(super) narrow: Sourced<Amount>,
    pub(super) fray: Sourced<Amount>,
    pub(super) fray_m: Sourced<Positive>,
    /// How strong each size of the fray is against the one before it.
    pub(super) fray_falls: Sourced<Share>,
    pub(super) small: Sourced<Amount>,
    pub(super) troughs: Sourced<Amount>,
    pub(super) crevices: Sourced<Amount>,
    /// How far the crevices of ploughed ground spread about their mean, and the width of a pixel that
    /// leaves half of their variance to see.
    pub(super) clods: Sourced<Amount>,
    pub(super) clods_m: Sourced<Positive>,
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
            small_m: (0.9, Taste("fixture")),
        ),
        furrows: (
            every_m: (1.0, Taste("fixture")),
            dark: (0.4, Taste("fixture")),
            slope: (0.5, Taste("fixture")),
            bend: (0.1, Taste("fixture")),
        ),
        tone_crevices: (8.0, Taste("fixture")),
    ),
    soil_reflectance: (0.3, Taste("fixture")),
    water: (
        track_gain: (1.0, Taste("fixture")),
        damp_roughness: (0.7, Taste("fixture")),
        narrow_gain: (0.6, Taste("fixture")),
        small_gain: (0.7, Taste("fixture")),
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
        fray_falls: (0.6, Taste("fixture")),
        small: (0.1, Taste("fixture")),
        troughs: (0.4, Taste("fixture")),
        crevices: (1.0, Taste("fixture")),
        clods: (0.15, Taste("fixture")),
        clods_m: (0.005, Taste("fixture")),
    ),
)"#;

    /// The shipped look is admitted: a client that refuses it cannot open a match.
    #[test]
    fn the_shipped_look_is_admitted() {
        GroundLook::shipped();
    }

    /// Each refusal names the field and the fix. Each case breaks one field of [`FIXTURE`]. What a number's
    /// own type refuses is [`crate::checked`]'s.
    #[test]
    fn a_look_outside_its_domain_is_refused_naming_the_field() {
        GroundLook::parse("f.ron", FIXTURE).expect("the fixture is admitted");
        for (field, from, to) in [
            (
                "patterns.patches.wide_gain: ",
                "(0.1, 0.2, 0.3)",
                "(0.1, 0.2, 0.9)",
            ),
            ("patterns.share: ", "(0.3, 0.8)", "(0.3, 1.1)"),
            ("water.runs_off_deg: ", "(8.0, 22.0)", "(8.0, 91.0)"),
            ("water.pools_from: ", "(0.8, 1.0)", "(0.0, 1.0)"),
            ("water.pools_level_deg: ", "(4.0, 8.0)", "(-4.0, 8.0)"),
            ("snow.edge: ", "edge: (0.07", "edge: (0.6"),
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
