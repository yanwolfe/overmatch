//! The look laid over every map's ground (`assets/terrain/ground_look.ron`): the patterns that break up
//! the packs' repeat, how water shows and how the last snow lies. View only, so only a client's
//! [`super::params`] reads it. The file says what each number means. What else the ground is made of:
//! [`crate::terrain_surface`].

use serde::Deserialize;

use crate::checked::{Albedo, Amount, Positive, Share, Span};
use crate::provenance::{Sourced, from_shipped_str};
use crate::terrain_surface::outside;

/// Resolution: how many times finer each size of the snow's fray is than the one before it. Under 3, so that
/// no scale between the first tongue of the rim and a tuft of straw goes without one, and no whole number, so
/// that their lattices never line up.
pub(super) const FRAY_FINER: f32 = 2.9;

/// What `terrain_blend.wesl` reads of it through [`super::TerrainBlendParams`].
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GroundLook {
    pub(super) patterns: Patterns,
    pub(super) soil_reflectance: Sourced<Share>,
    pub(super) churned: Churned,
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
            churned,
            water,
            snow,
            ..
        } = &look;
        for (field, span, range, domain) in [
            ("patterns.share", patterns.share, 0.0..=1.0, "0..1"),
            ("churned.lumps_gone", churned.lumps_gone, 0.0..=1.0, "0..1"),
            (
                "churned.water.shines_from",
                churned.water.shines_from,
                f32::MIN_POSITIVE..=f32::MAX,
                "the numbers above 0",
            ),
            (
                "churned.light.gaps",
                churned.light.gaps,
                -1.0..=1.0,
                "-1..1",
            ),
            (
                "churned.banks_deg",
                churned.banks_deg,
                0.0..=90.0,
                "0..90 degrees",
            ),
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
        for (field, half) in [("snow.edge", &snow.edge), ("snow.slush", &snow.slush)] {
            if half.0.0 > 0.5 {
                return Err(outside(file, field, &half.0.0, "0..0.5"));
            }
        }
        Ok(look)
    }
}

/// What breaks up the repeat of the scans.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Patterns {
    pub(super) share: Sourced<Span>,
    pub(super) patches: Patches,
    pub(super) furrows: Furrows,
    pub(super) tone_crevices: Sourced<Amount>,
}

/// Fields of smooth noise over all four grounds. The albedo gain is `1 ± wide ± narrow`, of which straw
/// ([`super::straw`]) leaves the hue.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Patches {
    pub(super) wide_m: Sourced<Positive>,
    pub(super) wide_gain: Sourced<[Amount; 3]>,
    pub(super) narrow_m: Sourced<Positive>,
    pub(super) narrow_gain: Sourced<Share>,
    pub(super) small_m: Sourced<Positive>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Furrows {
    pub(super) every_m: Sourced<Positive>,
    pub(super) slope: Sourced<Amount>,
    pub(super) bend: Sourced<Amount>,
}

/// The mud that wheels and feet have churned, as far as the map says a place is ([`super::worked_asset`]).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Churned {
    pub(super) spots_m: Sourced<Positive>,
    pub(super) heaps_m: Sourced<Positive>,
    pub(super) lumps_m: Sourced<Positive>,
    pub(super) crumbs_m: Sourced<Positive>,
    pub(super) lump_height_m: Sourced<Amount>,
    pub(super) heap_height_m: Sourced<Amount>,
    pub(super) crumbs: Sourced<Amount>,
    pub(super) heaps: Sourced<Amount>,
    pub(super) bends_m: Sourced<[Amount; 2]>,
    pub(super) fallen: Sourced<Share>,
    /// Shares of the deepest a rut goes.
    pub(super) lumps_gone: Sourced<Span>,
    pub(super) fresh_kpa: Sourced<Positive>,
    pub(super) least_lumps: Sourced<Share>,
    pub(super) far: FarRuts,
    pub(super) light: ChurnedLight,
    pub(super) water: ChurnedWater,
    pub(super) banks_deg: Sourced<Span>,
    pub(super) edge_m: Sourced<[Positive; 2]>,
    pub(super) frays: Sourced<Amount>,
}

/// How deep a rut lies where the prints' near store does not reach and only what share of the ground is trodden
/// is known.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FarRuts {
    pub(super) trodden: Sourced<Share>,
    pub(super) ruts: Sourced<Amount>,
    pub(super) most: Sourced<Share>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ChurnedLight {
    pub(super) swing: Sourced<Share>,
    pub(super) by_height: Sourced<Amount>,
    pub(super) by_crevice: Sourced<Amount>,
    pub(super) lumps_dark: Sourced<Share>,
    /// On the lumps' own scale, 0 their mean.
    pub(super) gaps: Sourced<Span>,
    pub(super) gaps_dark: Sourced<Share>,
    pub(super) smears: Sourced<Share>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ChurnedWater {
    pub(super) rut_gain: Sourced<Amount>,
    pub(super) rut_level: Sourced<Share>,
    pub(super) lump_gain: Sourced<Amount>,
    pub(super) patches: Sourced<Share>,
    pub(super) shines_from: Sourced<Span>,
    pub(super) shine_roughness: Sourced<Share>,
}

/// How the ground's water shows.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Water {
    pub(super) track_gain: Sourced<Amount>,
    pub(super) damp_roughness: Sourced<Share>,
    pub(super) narrow_gain: Sourced<Amount>,
    pub(super) small_gain: Sourced<Amount>,
    pub(super) crevice_gain: Sourced<Amount>,
    pub(super) trough_gain: Sourced<Amount>,
    pub(super) clod_gain: Sourced<Amount>,
    pub(super) runs_off_deg: Sourced<Span>,
    /// Above 0, so dry ground bears none.
    pub(super) pools_from: Sourced<Span>,
    pub(super) pools_level_deg: Sourced<Span>,
    pub(super) pool_albedo: Sourced<Albedo>,
    pub(super) pool_roughness: Sourced<Share>,
    /// A pond's too.
    pub(super) reflectance: Sourced<Share>,
}

/// The last snow: its look, and how well each thing keeps it. How they add up is the file's to say, how a
/// hollow is measured [`super::hollows`]'s.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Snow {
    pub(super) albedo: Sourced<Albedo>,
    pub(super) roughness: Sourced<Share>,
    /// At most 0.5, and `slush` too.
    pub(super) edge: Sourced<Positive>,
    pub(super) slush: Sourced<Positive>,
    pub(super) buries: Sourced<Share>,
    pub(super) trodden: Sourced<Positive>,
    pub(super) north: Sourced<Amount>,
    pub(super) hollows: Sourced<Amount>,
    pub(super) hollow_reach_m: Sourced<[Positive; 2]>,
    pub(super) hollow_whole: Sourced<Positive>,
    pub(super) wide: Sourced<Amount>,
    pub(super) narrow: Sourced<Amount>,
    pub(super) fray: Sourced<Amount>,
    pub(super) fray_m: Sourced<Positive>,
    pub(super) fray_roughness: Sourced<Share>,
    pub(super) small: Sourced<Amount>,
    pub(super) troughs: Sourced<Amount>,
    pub(super) furrow_north: Sourced<Amount>,
    pub(super) crevices: Sourced<Amount>,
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
            slope: (0.5, Taste("fixture")),
            bend: (0.1, Taste("fixture")),
        ),
        tone_crevices: (8.0, Taste("fixture")),
    ),
    soil_reflectance: (0.3, Taste("fixture")),
    churned: (
        spots_m: (1.7, Taste("fixture")),
        heaps_m: (0.6, Taste("fixture")),
        lumps_m: (0.3, Taste("fixture")),
        crumbs_m: (0.14, Taste("fixture")),
        lump_height_m: (0.03, Taste("fixture")),
        heap_height_m: (0.08, Taste("fixture")),
        crumbs: (0.7, Taste("fixture")),
        heaps: (0.35, Taste("fixture")),
        bends_m: ((0.05, 0.025), Taste("fixture")),
        fallen: (0.4, Taste("fixture")),
        lumps_gone: ((0.2, 0.65), Taste("fixture")),
        fresh_kpa: (200.0, StandIn("fixture")),
        least_lumps: (0.15, Taste("fixture")),
        far: (trodden: (0.3, Taste("fixture")), ruts: (1.2, Taste("fixture")), most: (0.6, Taste("fixture"))),
        light: (
            swing: (0.12, Taste("fixture")),
            by_height: (2.4, Taste("fixture")),
            by_crevice: (2.0, Taste("fixture")),
            lumps_dark: (0.2, Taste("fixture")),
            gaps: ((-0.35, -0.02), Taste("fixture")),
            gaps_dark: (0.22, Taste("fixture")),
            smears: (0.25, Taste("fixture")),
        ),
        water: (
            rut_gain: (1.9, Taste("fixture")),
            rut_level: (0.28, Taste("fixture")),
            lump_gain: (1.3, Taste("fixture")),
            patches: (0.5, Taste("fixture")),
            shines_from: ((0.35, 1.1), Taste("fixture")),
            shine_roughness: (0.4, Taste("fixture")),
        ),
        banks_deg: ((9.0, 21.0), Taste("fixture")),
        edge_m: ((3.1, 0.8), Taste("fixture")),
        frays: (2.4, Taste("fixture")),
    ),
    water: (
        track_gain: (1.0, Taste("fixture")),
        damp_roughness: (0.7, Taste("fixture")),
        narrow_gain: (0.6, Taste("fixture")),
        small_gain: (0.7, Taste("fixture")),
        crevice_gain: (0.8, Taste("fixture")),
        trough_gain: (0.9, Taste("fixture")),
        clod_gain: (0.6, Taste("fixture")),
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
        slush: (0.2, Taste("fixture")),
        buries: (0.6, Taste("fixture")),
        trodden: (0.4, Taste("fixture")),
        north: (3.0, Taste("fixture")),
        hollows: (0.4, Taste("fixture")),
        hollow_reach_m: ((6.0, 25.0), Taste("fixture")),
        hollow_whole: (0.1, Taste("fixture")),
        wide: (0.3, Taste("fixture")),
        narrow: (0.4, Taste("fixture")),
        fray: (0.2, Taste("fixture")),
        fray_m: (2.0, Taste("fixture")),
        fray_roughness: (0.48, Taste("fixture")),
        small: (0.1, Taste("fixture")),
        troughs: (0.4, Taste("fixture")),
        furrow_north: (0.6, Taste("fixture")),
        crevices: (1.0, Taste("fixture")),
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
            ("snow.slush: ", "slush: (0.2", "slush: (0.6"),
            ("churned.lumps_gone: ", "(0.2, 0.65)", "(0.2, 1.1)"),
            ("churned.light.gaps: ", "(-0.35, -0.02)", "(-1.35, -0.02)"),
            ("churned.banks_deg: ", "(9.0, 21.0)", "(9.0, 91.0)"),
            ("churned.water.shines_from: ", "(0.35, 1.1)", "(0.0, 1.1)"),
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
