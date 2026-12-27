//! The ground's SURFACE as the map's data (`surface.ron` in its folder): which pack the base and
//! each blended layer is, the metres each was authored at, the ground type each is, its tint, how it
//! takes water and snow, and the look laid over all four. [`read`] admits the file, for [`surface`] on
//! first use and for the map's digest, so a bad one is refused before play naming the field and the
//! fix. Every build reads it, the server for the grounds.
//!
//! Its readers: [`crate::terrain_grid`] and [`crate::terrain_lod`] cut the mesh UV at the base
//! pack's authored metres; [`crate::terrain_blend`] scales each pack's UV and packs the rest into the
//! material's lanes; the ground field and the ground-type table read [`TerrainSurface::grounds`];
//! `scripts/encode-terrain-ktx2.sh` cuts the packs' pictures.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use bevy::math::Vec3;
use serde::Deserialize;

use crate::provenance::{Labelled, Provenance, Sourced};

static SURFACE: LazyLock<TerrainSurface> = LazyLock::new(|| read(&crate::assets::asset_root()).1);

/// The selected map's surface.
pub(crate) fn surface() -> &'static TerrainSurface {
    &SURFACE
}

/// The selected map's surface file.
pub(crate) fn surface_path(root: &Path) -> PathBuf {
    crate::map::map_dir(root).join("surface.ron")
}

/// The selected map's surface under `root`, its text and what that holds; a file that is missing or
/// refused panics naming itself. The map's digest folds the text this returns, so no peer states a
/// digest for a surface that play refuses.
pub(crate) fn read(root: &Path) -> (String, TerrainSurface) {
    let path = surface_path(root);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!(
            "map: {}: {error} — restore the required surface.ron",
            path.display()
        )
    });
    let surface = crate::provenance::with_shipped_policy(|| {
        TerrainSurface::parse(&path.display().to_string(), &text)
    })
    .unwrap_or_else(|error| panic!("map: {error}"));
    (text, surface)
}

/// The base pack, then the layers in the mask's channel order: a layer's index is its mask channel
/// (R, G, B).
#[derive(Debug)]
pub(crate) struct TerrainSurface {
    pub(crate) base: Pack,
    pub(crate) layers: [Pack; 3],
    pub(crate) blend: BlendLook,
    pub(crate) patterns: Patterns,
    pub(crate) water: Water,
    pub(crate) snow: Snow,
}

/// One pack's contract.
#[derive(Debug)]
pub(crate) struct Pack {
    /// The folder under `assets/terrain/` whose `cc.txt` carries the attribution and the authored
    /// size.
    pub(crate) pack: String,
    /// Metres per texture repeat, as the scan declares (Poly Haven `dimensions`, mm). A fact, not a
    /// taste: mapping a scan onto any other repeat resizes every feature in it. View only: texturing
    /// never changes the grid, the oracle or the collider.
    pub(crate) authored_m: f32,
    /// The ground type the pack is: a key into `assets/terrain/ground_types.ron`, whose
    /// `GroundTypes::parse` refuses a table lacking it.
    pub(crate) ground: String,
    /// What the picture's linear albedo is multiplied by, a channel each: a scan brings its detail,
    /// the map says what colour its earth is.
    pub(crate) tint: Vec3,
    /// The share of the match's wetness (`view/sky.ron`) this ground takes up, 0..=1. Looks only: how
    /// slow a ground is stands in its ground type.
    pub(crate) holds_water: f32,
    /// What is left of the pack's albedo when it is soaked, 0..=1: the one statement of how far damp
    /// darkens this soil, on the ground and off it ([`crate::terrain_blend::damp_gain`]).
    pub(crate) damp_albedo: f32,
    pub(crate) pattern: Pattern,
    /// The share of the match's snow (`view/sky.ron`) that is left on this ground, 0..=1.
    pub(crate) keeps_snow: f32,
}

/// What a scan a few metres wide cannot show of a ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum Pattern {
    Plain,
    /// Ploughed: [`Furrows`], the way the map's ploughing picture says.
    Furrows,
    /// Grown over: [`Tufts`].
    Tufts,
}

/// The blend's tastes, which `terrain_blend.wesl` reads through `TerrainBlendParams`, as it does those
/// of [`Patterns`], [`Water`] and [`Snow`].
#[derive(Debug)]
pub(crate) struct BlendLook {
    /// How far a layer's own ambient occlusion may raise its weight, as a fraction of that weight.
    /// The bias is MULTIPLICATIVE (`w · (1 + this · ao)`), so a zero weight stays zero however
    /// bright the layer's AO is, which is what makes the shader's skip of a zero weight exact.
    pub(crate) ao_bias: f32,
    /// The gap, in biased-weight units, behind the leading weight at which a layer stops
    /// contributing: one level with the leader keeps its full weight. The transition width, and
    /// the only reason a 1024² mask can read as a sharp boundary: the crossing moves with the AO
    /// bias, so the edge follows the material's detail instead of the mask's texel grid.
    pub(crate) window: f32,
}

/// What breaks up the repeat of the scans.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Patterns {
    /// The share of a ploughed or tufted ground at which its pattern starts and is whole.
    pub(crate) share: Sourced<[f32; 2]>,
    pub(crate) patches: Patches,
    pub(crate) furrows: Furrows,
    pub(crate) tufts: Tufts,
}

/// Two fields of smooth noise over all four grounds. The albedo gain is `1 ± wide ± narrow`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Patches {
    pub(crate) wide_m: Sourced<f32>,
    /// A channel each: unequal ones shift the hue with the brightness.
    pub(crate) wide_gain: Sourced<[f32; 3]>,
    pub(crate) narrow_m: Sourced<f32>,
    pub(crate) narrow_gain: Sourced<f32>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Furrows {
    pub(crate) every_m: Sourced<f32>,
    /// The share of the albedo a trough takes.
    pub(crate) dark: Sourced<f32>,
    /// The slope of a furrow's side, rise over run.
    pub(crate) slope: Sourced<f32>,
    /// How far the narrow patches bend the line, in furrows.
    pub(crate) bend: Sourced<f32>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Tufts {
    pub(crate) every_m: Sourced<f32>,
    /// The albedo gain between tufts, and on them.
    pub(crate) between: Sourced<f32>,
    pub(crate) on_top: Sourced<f32>,
}

/// How the ground's water shows. A place holds `wetness × holds_water`, 1 being soaked.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Water {
    /// How much more a place holds where a sole pressed it lower, as a fraction of what it held.
    pub(crate) track_gain: Sourced<f32>,
    pub(crate) damp_roughness: Sourced<f32>,
    /// How far the narrow patches, and the packs' crevices, raise the water that may stand.
    pub(crate) narrow_gain: Sourced<f32>,
    pub(crate) crevice_gain: Sourced<f32>,
    /// The slopes from which damp runs off, and on which none stays.
    pub(crate) runs_off_deg: Sourced<[f32; 2]>,
    /// The water at which a pool starts, and is whole. Above 0, so dry ground bears none.
    pub(crate) pools_from: Sourced<[f32; 2]>,
    /// The slopes from which a pool runs off, and on which none stands.
    pub(crate) pools_level_deg: Sourced<[f32; 2]>,
    /// What a pool leaves of the damp soil's albedo, a channel each.
    pub(crate) pool_albedo: Sourced<[f32; 3]>,
    pub(crate) pool_roughness: Sourced<f32>,
}

/// The last snow. It lies where what keeps it adds up to more than a bar, which stands at 1 where no
/// snow is left and sinks to 0.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Snow {
    pub(crate) albedo: Sourced<[f32; 3]>,
    pub(crate) roughness: Sourced<f32>,
    /// Half the width of a patch's edge, in the bar's units.
    pub(crate) edge: Sourced<f32>,
    /// How far it evens out the ground's relief, 0..=1.
    pub(crate) buries: Sourced<f32>,
    /// What keeps it: the sine of a slope to the north, the narrow patches, the gaps of the tuft
    /// patches, and a furrow's trough, each times its factor.
    pub(crate) north: Sourced<f32>,
    pub(crate) narrow: Sourced<f32>,
    pub(crate) gaps: Sourced<f32>,
    pub(crate) troughs: Sourced<f32>,
}

/// Resolution: the most a tint may multiply a channel by. A picture holds 8 bits a channel, sRGB: a
/// dark one lightened further shows its steps as bands.
const MAX_TINT: f32 = 2.0;

impl TerrainSurface {
    /// Every pack in the shader's slot order, which is the slice order of the ground's pictures: the
    /// base, then the layers.
    pub(crate) fn packs(&self) -> [&Pack; 4] {
        let [red, green, blue] = &self.layers;
        [&self.base, red, green, blue]
    }

    /// Every pack's ground, in slot order.
    pub(crate) fn grounds(&self) -> [&str; 4] {
        self.packs().map(|pack| pack.ground.as_str())
    }

    /// The multiplier `pack` applies to the mesh's UV, which repeats at the base pack's metres:
    /// the ratio of authored sizes, so every pack renders at life size off one UV set.
    pub(crate) fn uv_scale(&self, pack: &Pack) -> f32 {
        self.base.authored_m / pack.authored_m
    }

    /// The surface `text` holds, or why `file` is refused: a malformed file, a field missing or
    /// unknown, a pack that is not a plain folder name, an authored size that is not a positive
    /// sourced fact, a layer count other than the mask's three channels, or a taste outside its law's
    /// domain.
    pub(crate) fn parse(file: &str, text: &str) -> Result<Self, String> {
        let raw: RawSurface =
            ron::de::from_str(text).map_err(|error| format!("{file}: {error}"))?;
        let base = raw.base.admit(file, "base")?;
        let layers: [Pack; 3] = raw
            .layers
            .into_iter()
            .enumerate()
            .map(|(index, layer)| layer.admit(file, &format!("layers[{index}]")))
            .collect::<Result<Vec<_>, _>>()?
            .try_into()
            .map_err(|layers: Vec<Pack>| {
                format!(
                    "{file}: layers: {} declared; declare exactly 3, one per mask channel \
                     (R, G, B)",
                    layers.len()
                )
            })?;
        let blend = BlendLook {
            ao_bias: taste(
                file,
                "blend.ao_bias",
                raw.blend.ao_bias,
                |bias| bias.is_finite() && *bias >= 0.0,
                "0 or more",
            )?,
            window: taste(
                file,
                "blend.window",
                raw.blend.window,
                |window| window.is_finite() && *window > 0.0,
                "above 0",
            )?,
        };
        raw.patterns.admit(file)?;
        raw.water.admit(file)?;
        raw.snow.admit(file)?;
        Ok(Self {
            base,
            layers,
            blend,
            patterns: raw.patterns,
            water: raw.water,
            snow: raw.snow,
        })
    }
}

/// `value` if `admits` holds of it and it is labelled a taste, or why `file` is refused.
fn taste<T: std::fmt::Debug>(
    file: &str,
    field: &str,
    value: Labelled<T>,
    admits: impl FnOnce(&T) -> bool,
    domain: &str,
) -> Result<T, String> {
    if !admits(&value.value) {
        return Err(outside(file, field, &value.value, domain));
    }
    labelled_taste(file, field, value)
}

fn labelled_taste<T>(file: &str, field: &str, value: Labelled<T>) -> Result<T, String> {
    match value.label {
        Provenance::Taste(_) | Provenance::Fixture(_) => Ok(value.value),
        _ => Err(format!(
            "{file}: {field}: label it Taste, naming its effect family"
        )),
    }
}

fn outside(file: &str, field: &str, value: &impl std::fmt::Debug, domain: &str) -> String {
    format!("{file}: {field}: {value:?} is outside {domain}; author a value inside it")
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
            ],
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
            ],
        )?;
        within(
            file,
            MAGNITUDE,
            "the finite numbers from 0",
            &[
                ("water.track_gain", &[self.track_gain.0]),
                ("water.narrow_gain", &[self.narrow_gain.0]),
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
                ("snow.narrow", &[self.narrow.0]),
                ("snow.gaps", &[self.gaps.0]),
                ("snow.troughs", &[self.troughs.0]),
            ],
        )
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSurface {
    base: RawPack,
    layers: Vec<RawPack>,
    blend: RawBlend,
    patterns: Patterns,
    water: Water,
    snow: Snow,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPack {
    pack: String,
    authored_m: Labelled<f32>,
    ground: String,
    tint: Labelled<[f32; 3]>,
    holds_water: Labelled<f32>,
    damp_albedo: Labelled<f32>,
    pattern: Labelled<Pattern>,
    keeps_snow: Labelled<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBlend {
    ao_bias: Labelled<f32>,
    window: Labelled<f32>,
}

impl RawPack {
    fn admit(self, file: &str, at: &str) -> Result<Pack, String> {
        if self.pack.is_empty()
            || !self
                .pack
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            return Err(format!(
                "{file}: {at}.pack: {:?} is not a pack folder; name the folder under assets/terrain/ \
                 (letters, digits and underscores)",
                self.pack
            ));
        }
        let authored_m = self.authored_m.value;
        if !authored_m.is_finite() || authored_m <= 0.0 {
            return Err(format!(
                "{file}: {at}.authored_m: {authored_m} is not a size; author the scan's metres per repeat"
            ));
        }
        if !matches!(
            self.authored_m.label,
            Provenance::Measured(_) | Provenance::Derived(_) | Provenance::Fixture(_)
        ) {
            return Err(format!(
                "{file}: {at}.authored_m: label it Measured or Derived, naming the scan's declared dimensions"
            ));
        }
        if self.ground.is_empty() {
            return Err(format!(
                "{file}: {at}.ground: name the pack's ground type from assets/terrain/ground_types.ron"
            ));
        }
        let tint = taste(
            file,
            &format!("{at}.tint"),
            self.tint,
            |tint| tint.iter().all(|gain| *gain > 0.0 && *gain <= MAX_TINT),
            &format!("0 (not included) to {MAX_TINT}, past which a lighter scan is the answer"),
        )?;
        let share = |field: &str, value: Labelled<f32>| {
            taste(
                file,
                &format!("{at}.{field}"),
                value,
                |value| SHARE.contains(value),
                "0..1",
            )
        };
        Ok(Pack {
            pack: self.pack,
            authored_m,
            ground: self.ground,
            tint: Vec3::from_array(tint),
            holds_water: share("holds_water", self.holds_water)?,
            damp_albedo: share("damp_albedo", self.damp_albedo)?,
            pattern: labelled_taste(file, &format!("{at}.pattern"), self.pattern)?,
            keeps_snow: share("keeps_snow", self.keeps_snow)?,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// One pack of [`fixture_text`], its folder and its ground both named `name`.
    fn fixture_pack(name: &str) -> String {
        format!(
            r#"(pack: "{name}", authored_m: (10.0, Measured("fixture")), ground: "{name}", tint: ((1.0, 1.0, 1.0), Taste("fixture")), holds_water: (0.5, Taste("fixture")), damp_albedo: (0.6, Taste("fixture")), pattern: (Plain, Taste("fixture")), keeps_snow: (0.7, Taste("fixture")))"#
        )
    }

    /// FIXTURE DATA: a surface the shipped policy admits, for maps written by tests.
    pub(crate) fn fixture_text() -> String {
        let [base, red, green, blue] = ["base", "red", "green", "blue"].map(fixture_pack);
        let look = r#"
    blend: (ao_bias: (0.5, Taste("fixture")), window: (0.4, Taste("fixture"))),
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
        ),
    ),
    water: (
        track_gain: (1.0, Taste("fixture")),
        damp_roughness: (0.7, Taste("fixture")),
        narrow_gain: (0.6, Taste("fixture")),
        crevice_gain: (0.8, Taste("fixture")),
        runs_off_deg: ((8.0, 22.0), Taste("fixture")),
        pools_from: ((0.8, 1.0), Taste("fixture")),
        pools_level_deg: ((4.0, 8.0), Taste("fixture")),
        pool_albedo: ((0.5, 0.4, 0.3), Taste("fixture")),
        pool_roughness: (0.1, Taste("fixture")),
    ),
    snow: (
        albedo: ((0.6, 0.7, 0.8), Taste("fixture")),
        roughness: (0.85, Taste("fixture")),
        edge: (0.07, Taste("fixture")),
        buries: (0.6, Taste("fixture")),
        north: (3.0, Taste("fixture")),
        narrow: (0.4, Taste("fixture")),
        gaps: (0.1, Taste("fixture")),
        troughs: (0.4, Taste("fixture")),
    ),
"#;
        format!("(base: {base}, layers: [{red}, {green}, {blue}],{look})")
    }

    /// THE SHIPPED SURFACE IS ADMITTED, and every pack it names has the folder whose `cc.txt`
    /// carries the pack's attribution and authored size.
    #[test]
    fn the_shipped_surface_is_admitted_with_its_packs_attributed() {
        for pack in surface().packs() {
            let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("assets/terrain")
                .join(&pack.pack);
            assert!(
                folder.join("cc.txt").is_file(),
                "pack {:?} has no cc.txt carrying its attribution and authored size",
                pack.pack
            );
        }
    }

    /// POOLS SAY SLOW GROUND. A driver reads standing water as the place to go round, so the pack that
    /// holds the most, the first to stand under water, is the one a track rolls hardest on.
    #[test]
    fn the_wettest_shipped_ground_is_the_slowest() {
        let table = crate::ground_types::GroundTypes::load_shipped();
        let rolling = |pack: &Pack| table.get(&pack.ground).rolling_resistance.value;
        let packs = surface().packs();
        let wettest = packs
            .into_iter()
            .max_by(|a, b| a.holds_water.total_cmp(&b.holds_water))
            .expect("four packs");
        for pack in packs {
            assert!(
                rolling(pack) <= rolling(wettest),
                "{} holds less water than {} and is slower",
                pack.pack,
                wettest.pack
            );
        }
    }

    /// Each refusal names the field and the fix. Each case breaks one field of [`fixture_text`],
    /// the first it finds, so a pack's field is the base's.
    #[test]
    fn a_surface_outside_its_domain_is_refused_naming_the_field() {
        let valid = fixture_text();
        TerrainSurface::parse("f.ron", &valid).expect("the fixture is admitted");
        let blue = format!(", {}", fixture_pack("blue"));
        let white = "(1.0, 1.0, 1.0)";
        for (field, from, to) in [
            ("base.pack: ", r#"pack: "base""#, r#"pack: "../x""#),
            ("base.authored_m: ", "(10.0,", "(0.0,"),
            ("base.tint: ", white, "(0.0, 1.0, 1.0)"),
            ("base.tint: ", white, "(1.0, NaN, 1.0)"),
            ("base.tint: ", white, "(1.0, inf, 1.0)"),
            ("base.tint: ", white, "(1.0, 1.0, 2.1)"),
            (
                "base.tint: label it Taste",
                r#"Taste("fixture")"#,
                r#"Measured("fixture")"#,
            ),
            ("layers: 2 declared", blue.as_str(), ""),
            (
                "blend.window: label it Taste",
                r#"(0.4, Taste("fixture"))"#,
                r#"(0.4, Measured("fixture"))"#,
            ),
            (
                "base.holds_water: ",
                "holds_water: (0.5",
                "holds_water: (1.1",
            ),
            (
                "base.damp_albedo: ",
                "damp_albedo: (0.6",
                "damp_albedo: (NaN",
            ),
            ("base.keeps_snow: ", "keeps_snow: (0.7", "keeps_snow: (-0.1"),
            (
                "base.pattern: label it Taste",
                r#"(Plain, Taste("fixture"))"#,
                r#"(Plain, Measured("fixture"))"#,
            ),
            ("patterns.patches.wide_m: ", "(60.0,", "(0.0,"),
            (
                "patterns.patches.wide_gain: ",
                "(0.1, 0.2, 0.3)",
                "(0.1, 0.2, 0.9)",
            ),
            ("patterns.furrows.dark: ", "dark: (0.4", "dark: (1.4"),
            ("patterns.furrows.slope: ", "slope: (0.5", "slope: (inf"),
            ("patterns.share: ", "(0.3, 0.8)", "(0.8, 0.8)"),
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
        ] {
            let text = valid.replacen(from, to, 1);
            assert_ne!(text, valid, "{field}: the fixture holds {from}");
            let refusal = TerrainSurface::parse("f.ron", &text).expect_err(field);
            assert!(
                refusal.starts_with(&format!("f.ron: {field}")),
                "{field}: {refusal}"
            );
        }
    }
}
