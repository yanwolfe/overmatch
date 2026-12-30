//! The ground's SURFACE as the map's data (`surface.ron` in its folder): which pack the base and
//! each blended layer is, the metres each was authored at, the ground type each is, how it takes water and
//! snow, and how the four blend. [`read`] admits the file, for [`surface`] on first use
//! and for the map's digest, so a bad one is refused before play naming the field and the fix. Every
//! build reads it, the server for the grounds.
//!
//! What else the ground is made of. `assets/terrain/ground_types.ron` ([`crate::ground_types`]): how each
//! type of ground bears a track and gives up prints, dust and thrown soil, and the colour of its bare soil,
//! which a pack is drawn in unless straw covers it. `assets/terrain/ground_look.ron`
//! (`terrain_blend::look`): how patterns, water and snow look on every map, the client's alone. The match's
//! sky ([`crate::sky::GroundWeather`]): how wet it is and how much snow is left.
//!
//! Its readers: [`crate::terrain_grid`] and [`crate::terrain_lod`] cut the mesh UV at the base
//! pack's authored metres; [`crate::terrain_blend`] scales each pack's UV and packs the rest into the
//! material's lanes; the ground field and the ground-type table read [`TerrainSurface::grounds`];
//! `scripts/encode-terrain-ktx2.sh` cuts the packs' pictures.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use bevy::math::Vec3;
use serde::Deserialize;

use crate::assets::require_text;
use crate::checked::{Albedo, Amount, Part, Positive, Share, Span};
use crate::ground_types::{BareSoil, GROUND_TYPES_PATH, GroundTypes};
use crate::provenance::{Sourced, from_shipped_str};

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
    let text = require_text(&path, "restore the map's surface");
    let grounds = GroundTypes::load_from(root);
    let soil = |ground: &str| Some(grounds.types.get(ground)?.dust.soil());
    let surface = TerrainSurface::parse(&path.display().to_string(), &text, soil)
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
    pub(crate) scan: Scan,
    /// The mean of its picture of ambient occlusion, 0..=1. View only: the soil's crevices are what is
    /// darker than this, so on the mean, and from afar, there is none.
    pub(crate) occlusion: f32,
    /// The ground type the pack is: a key into `assets/terrain/ground_types.ron`.
    pub(crate) ground: String,
    /// The mean albedo of what lies on top when dry, linear: on the ground, in its straw and in a pond that
    /// mirrors it. Its ground's bare soil, or the straw over it.
    pub(crate) albedo: Vec3,
    /// What the picture's linear albedo is multiplied by, so that its mean is [`Self::albedo`]: a scan
    /// brings its detail, the map says what colour its earth is.
    pub(crate) tint: Vec3,
    /// The share of the match's wetness (`view/sky/`) this ground takes up, 0..=1. Looks only: how
    /// slow a ground is stands in its ground type.
    pub(crate) holds_water: f32,
    /// How wet its soil lies under that top in the map's season, 0 dry and 1 full, whatever the match's weather:
    /// what a track digs up and throws on its tank.
    pub(crate) lies_wet: f32,
    /// What is left of [`Self::albedo`] when it is soaked, 0..=1 ([`crate::terrain_blend::damp_gain`]).
    pub(crate) damp_albedo: f32,
    pub(crate) pattern: Pattern,
    /// The share of the match's snow (`view/sky/`) that is left on this ground, 0..=1.
    pub(crate) keeps_snow: f32,
}

/// What is done to a pack's scan before the ground's pictures are cut from it
/// (`scripts/encode-terrain-ktx2.sh`).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) enum Scan {
    AsTaken,
    /// The spots that stand out in it come off, for they would lie in rows, one a repeat
    /// (`scripts/visuals/even_scan.py`). The mean of the whole stays.
    Evened {
        /// The standard deviation of the mean that is held even, metres. What is finer is not touched.
        over_m: Sourced<Positive>,
        /// How far that mean may still lie from the whole's in the albedo, as a share of it.
        within: Sourced<Part>,
    },
}

/// What a scan a few metres wide cannot show of a ground.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) enum Pattern {
    Plain,
    /// Ploughed, the way the map says ([`crate::terrain_blend::worked_asset`]); one pack at most is. The crevices
    /// in its picture break up the snow's edge near by; from afar their spread stands in for them.
    Furrows {
        /// How far the picture of ambient occlusion spreads about [`Pack::occlusion`].
        crevices: Sourced<Amount>,
        /// The width of a pixel, m, that leaves half of that spread's square to see.
        crevices_m: Sourced<Positive>,
        clods: Clods,
    },
    /// Grown over: last year's grass stands in tufts and lies light or dark, where the map's picture of its
    /// straw says.
    Tufts {
        /// The straw's, as [`Pack::albedo`] and [`Pack::damp_albedo`]: the soil under it is not seen.
        albedo: Sourced<Albedo>,
        damp_albedo: Sourced<Share>,
    },
    /// Bare, but dry or damp as the grass beside it is: light or dark where the same picture says. Wheels and
    /// feet have churned it where the map says ([`crate::terrain_blend::worked_asset`]).
    Toned,
}

/// What the plough turned up, drawn from two sizes of noise that never repeats: high in the middle of a clod
/// and low in the gaps round it. A place STANDS as high as the two say by their shares, on the noise's scale of 0
/// to 1, less the mean.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Clods {
    pub(crate) wide_m: Sourced<Positive>,
    /// Under `wide_m`.
    pub(crate) small_m: Sourced<Positive>,
    pub(crate) small_share: Sourced<Share>,
    /// At most [`MAX_ROUNDING`]. Above 0, for a sharp fold has no slope at its bottom.
    pub(crate) rounding: Sourced<Positive>,
    /// Metres of height to 1 of the noise's scale: the slope the light falls on. The ground itself is level.
    pub(crate) height_m: Sourced<Amount>,
    /// How low a place stands that is wholly dark, and one that is clear, within -1..=1.
    pub(crate) gaps: Sourced<Span>,
    pub(crate) gaps_dark: Sourced<Share>,
    pub(crate) light: FieldLight,
}

/// How light and dark the places of a ploughed field are, whose mean is [`Pack::albedo`].
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FieldLight {
    /// Under 1, so no place is black.
    pub(crate) swing: Sourced<Part>,
    pub(crate) clods: Sourced<Amount>,
    pub(crate) crevices: Sourced<Amount>,
    pub(crate) furrows: Sourced<Amount>,
}

/// Resolution: the most a clod's gap may be rounded. Rounder than half of the noise's scale there is no gap left
/// to see, and the mean height that the ground's look works out is fitted no further.
const MAX_ROUNDING: f32 = 0.5;

impl Clods {
    /// Refuse, in `file` under the field `at`, what no number's own type can.
    fn admit(&self, file: &str, at: &str) -> Result<(), String> {
        let (wide_m, small_m, rounding) = (self.wide_m.0.0, self.small_m.0.0, self.rounding.0.0);
        let Span { low, high, .. } = self.gaps.0;
        if small_m >= wide_m {
            let domain = "0 to `wide_m`, neither included";
            return Err(outside(file, &format!("{at}.small_m"), &small_m, domain));
        }
        if rounding > MAX_ROUNDING {
            let domain = format!("0 (not included) to {MAX_ROUNDING}");
            return Err(outside(file, &format!("{at}.rounding"), &rounding, &domain));
        }
        if low < -1.0 || high > 1.0 {
            return Err(outside(file, &format!("{at}.gaps"), &[low, high], "-1..1"));
        }
        Ok(())
    }
}

/// The blend's tastes, which `terrain_blend.wesl` reads through `TerrainBlendParams`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BlendLook {
    /// How far a layer's own ambient occlusion may raise its weight, as a fraction of that weight.
    /// The bias is MULTIPLICATIVE (`w · (1 + this · ao)`), so a zero weight stays zero however
    /// bright the layer's AO is, which is what makes the shader's skip of a zero weight exact.
    pub(crate) ao_bias: Sourced<Amount>,
    /// The gap, in biased-weight units, behind the leading weight at which a layer stops
    /// contributing: one level with the leader keeps its full weight. The transition width, and
    /// the only reason a 1024² mask can read as a sharp boundary: the crossing moves with the AO
    /// bias, so the edge follows the material's detail instead of the mask's texel grid.
    pub(crate) window: Sourced<Positive>,
    /// What the tufts that lie flat on a pack that grows straw add to its weight, per unit of their picture:
    /// -0.5 in the deepest hole between them to 0.5 on the clearest tuft.
    pub(crate) tufts_hold: Sourced<Amount>,
    /// The most that a noise adds to such a pack's weight besides, or takes from it, and how wide its patches
    /// are, metres.
    pub(crate) frays: Sourced<Amount>,
    pub(crate) fray_m: Sourced<Positive>,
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

    /// The clods of the pack that is ploughed; none on a map that ploughs nothing.
    pub(crate) fn clods(&self) -> Option<Clods> {
        self.packs()
            .into_iter()
            .find_map(|pack| match pack.pattern {
                Pattern::Furrows { clods, .. } => Some(clods),
                Pattern::Plain | Pattern::Tufts { .. } | Pattern::Toned => None,
            })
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

    /// The surface `text` holds, or why `file` is refused: a malformed file, a field missing or unknown,
    /// a number outside its domain, a pack that is not a plain folder name or whose ground has no `soil`, a
    /// picture that would be lightened too far, a layer count other than the mask's three channels, or a
    /// second ploughed pack.
    pub(crate) fn parse(
        file: &str,
        text: &str,
        soil: impl Fn(&str) -> Option<BareSoil>,
    ) -> Result<Self, String> {
        let raw: RawSurface = from_shipped_str(file, text)?;
        let base = raw.base.admit(file, "base", &soil)?;
        let layers: [Pack; 3] = raw
            .layers
            .into_iter()
            .enumerate()
            .map(|(index, layer)| layer.admit(file, &format!("layers[{index}]"), &soil))
            .collect::<Result<Vec<_>, _>>()?
            .try_into()
            .map_err(|layers: Vec<Pack>| {
                format!(
                    "{file}: layers: {} declared; declare exactly 3, one per mask channel \
                     (R, G, B)",
                    layers.len()
                )
            })?;
        let surface = Self {
            base,
            layers,
            blend: raw.blend,
        };
        let ploughed = (surface.packs().iter())
            .filter(|pack| matches!(pack.pattern, Pattern::Furrows { .. }))
            .count();
        if ploughed > 1 {
            return Err(format!(
                "{file}: pattern: {ploughed} packs have `Furrows`, and the ground is drawn with the clods of \
                 one; leave it to one"
            ));
        }
        Ok(surface)
    }
}

/// Why `file` is refused over a `field` whose `value` is outside `domain`.
pub(crate) fn outside(
    file: &str,
    field: &str,
    value: &impl std::fmt::Debug,
    domain: &str,
) -> String {
    format!("{file}: {field}: {value:?} is outside {domain}; author a value inside it")
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSurface {
    base: RawPack,
    layers: Vec<RawPack>,
    blend: BlendLook,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPack {
    pack: String,
    authored_m: Sourced<Positive>,
    scan: Sourced<Scan>,
    occlusion: Sourced<Share>,
    ground: String,
    /// The mean of the pack's picture of albedo, linear.
    mean: Sourced<Albedo>,
    holds_water: Sourced<Share>,
    lies_wet: Sourced<Share>,
    pattern: Sourced<Pattern>,
    keeps_snow: Sourced<Share>,
}

impl RawPack {
    fn admit(
        self,
        file: &str,
        at: &str,
        soil: &impl Fn(&str) -> Option<BareSoil>,
    ) -> Result<Pack, String> {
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
        let bare = soil(&self.ground).ok_or_else(|| {
            format!(
                "{file}: {at}.ground: {:?} is no ground type; name one of assets/{GROUND_TYPES_PATH}, or \
                 add it there",
                self.ground
            )
        })?;
        let BareSoil {
            albedo,
            damp_albedo,
        } = match &self.pattern.0 {
            Pattern::Tufts {
                albedo,
                damp_albedo,
            } => BareSoil {
                albedo: albedo.0.0,
                damp_albedo: damp_albedo.0.0,
            },
            Pattern::Plain | Pattern::Furrows { .. } | Pattern::Toned => bare,
        };
        let tint = albedo / self.mean.0.0;
        // No NaN passes: a black channel of a picture has no tint.
        if !(tint.to_array().iter()).all(|gain| *gain > 0.0 && *gain <= MAX_TINT) {
            return Err(outside(
                file,
                &format!("{at}.mean"),
                &self.mean.0.0,
                &format!(
                    "what {albedo}, the colour it is drawn in, is 0 (not included) to {MAX_TINT} times of, past \
                     which a lighter scan is the answer"
                ),
            ));
        }
        if let Pattern::Furrows { clods, .. } = &self.pattern.0 {
            clods.admit(file, &format!("{at}.pattern.clods"))?;
        }
        Ok(Pack {
            pack: self.pack,
            authored_m: self.authored_m.0.0,
            scan: self.scan.0,
            occlusion: self.occlusion.0.0,
            ground: self.ground,
            albedo,
            tint,
            holds_water: self.holds_water.0.0,
            lies_wet: self.lies_wet.0.0,
            damp_albedo,
            pattern: self.pattern.0,
            keeps_snow: self.keeps_snow.0.0,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// FIXTURE DATA: every ground's soil in a surface that a test parses itself.
    pub(crate) const SOIL: BareSoil = BareSoil {
        albedo: Vec3::splat(0.5),
        damp_albedo: 0.6,
    };

    /// FIXTURE DATA: `text` on grounds that are all of [`SOIL`].
    pub(crate) fn parsed(text: &str) -> Result<TerrainSurface, String> {
        TerrainSurface::parse("f.ron", text, |_| Some(SOIL))
    }

    /// One pack of [`fixture_text`], its folder named `name`, of a `ground` the shipped table has.
    fn fixture_pack([name, ground]: [&str; 2]) -> String {
        format!(
            r#"(pack: "{name}", authored_m: (10.0, Measured("fixture")), scan: (AsTaken, Taste("fixture")), occlusion: (0.8, Measured("fixture")), ground: "{ground}", mean: ((0.5, 0.5, 0.5), Measured("fixture")), holds_water: (0.5, Taste("fixture")), lies_wet: (0.8, Derived("fixture")), pattern: (Plain, Taste("fixture")), keeps_snow: (0.7, Taste("fixture")))"#
        )
    }

    const BASE: [&str; 2] = ["base", "turf"];
    const RED: [&str; 2] = ["red", "black earth"];
    const GREEN: [&str; 2] = ["green", "loess"];
    const BLUE: [&str; 2] = ["blue", "mud"];

    /// FIXTURE DATA: a surface the shipped policy admits, for maps written by tests.
    pub(crate) fn fixture_text() -> String {
        let [base, red, green, blue] = [BASE, RED, GREEN, BLUE].map(fixture_pack);
        let look = r#"
    blend: (
        ao_bias: (0.5, Taste("fixture")),
        window: (0.4, Taste("fixture")),
        tufts_hold: (3.0, Taste("fixture")),
        frays: (0.5, Taste("fixture")),
        fray_m: (0.8, Taste("fixture")),
    ),
"#;
        format!("(base: {base}, layers: [{red}, {green}, {blue}],{look})")
    }

    /// FIXTURE DATA: a pattern of [`ploughed_text`].
    const PLOUGHED: &str = r#"Furrows(
        crevices: (0.15, Measured("fixture")),
        crevices_m: (0.005, Measured("fixture")),
        clods: (
            wide_m: (0.4, Taste("fixture")),
            small_m: (0.2, Taste("fixture")),
            small_share: (0.4, Taste("fixture")),
            rounding: (0.15, Taste("fixture")),
            height_m: (0.1, Taste("fixture")),
            gaps: ((-0.5, 0.1), Taste("fixture")),
            gaps_dark: (0.6, Taste("fixture")),
            light: (
                swing: (0.5, Taste("fixture")),
                clods: (2.4, Taste("fixture")),
                crevices: (2.0, Taste("fixture")),
                furrows: (0.4, Taste("fixture")),
            ),
        ),
    )"#;

    /// FIXTURE DATA: [`fixture_text`], its red layer ploughed.
    pub(crate) fn ploughed_text() -> String {
        let red = fixture_pack(RED);
        fixture_text().replacen(&red, &red.replacen("Plain", PLOUGHED, 1), 1)
    }

    /// FIXTURE DATA: [`fixture_text`], its base grown over with straw of albedo (0.1, 0.2, 0.3) that keeps 0.4
    /// of it when soaked.
    pub(crate) fn grown_over_text() -> String {
        let grass = r#"(Tufts(albedo: ((0.1, 0.2, 0.3), Taste("fixture")), damp_albedo: (0.4, Taste("fixture"))),"#;
        fixture_text().replacen("(Plain,", grass, 1)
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

    /// GRASS COVERS EARTH: a grown-over ground is drawn in its straw, any other in its bare soil, which is what
    /// a shot throws from both. Mutant: straw the colour of the soil. FIXTURE DATA.
    #[test]
    fn a_ground_is_drawn_in_its_soil_or_in_the_straw_over_it() {
        let surface = parsed(&grown_over_text()).expect("the fixture");
        let drawn = |pack: &Pack| (pack.albedo, pack.damp_albedo);
        assert_eq!(drawn(&surface.base), (Vec3::new(0.1, 0.2, 0.3), 0.4));
        assert_eq!(drawn(&surface.layers[0]), (SOIL.albedo, SOIL.damp_albedo));
    }

    /// A PICTURE COMES OUT AT ITS GROUND'S COLOUR, whatever the scan's own: dust and thrown soil wear that
    /// colour beside it. FIXTURE DATA: a scan half and twice as bright as the ground, and as bright.
    #[test]
    fn a_picture_is_drawn_at_its_grounds_albedo() {
        let text = fixture_text().replacen("mean: ((0.5, 0.5, 0.5)", "mean: ((0.25, 1.0, 0.5)", 1);
        let base = parsed(&text).expect("the fixture").base;
        assert_eq!(base.tint, Vec3::new(2.0, 0.5, 1.0));
    }

    /// Each refusal names the field and the fix. Each case breaks one field of [`ploughed_text`],
    /// the first it finds, so a pack's field is the base's. What a number's own type refuses is
    /// [`crate::checked`]'s.
    #[test]
    fn a_surface_outside_its_domain_is_refused_naming_the_field() {
        let valid = ploughed_text();
        // FIXTURE DATA: one name no ground has, and one whose soil is black.
        let admit = |text: &str| {
            TerrainSurface::parse("f.ron", text, |ground| {
                let albedo = if ground == "soot" {
                    Vec3::ZERO
                } else {
                    SOIL.albedo
                };
                (ground != "nowhere").then_some(BareSoil { albedo, ..SOIL })
            })
        };
        admit(&valid).expect("the fixture is admitted");
        let clods = "layers[0].pattern.clods";
        let [small, rounding, gaps] =
            ["small_m", "rounding", "gaps"].map(|field| format!("{clods}.{field}: "));
        let blue = format!(", {}", fixture_pack(BLUE));
        for (field, from, to) in [
            ("base.pack: ", r#"pack: "base""#, r#"pack: "../x""#),
            ("base.ground: ", r#"ground: "turf""#, r#"ground: "nowhere""#),
            ("base.mean: ", r#"ground: "turf""#, r#"ground: "soot""#),
            ("base.mean: ", "mean: ((0.5,", "mean: ((0.2,"),
            ("base.mean: ", "mean: ((0.5,", "mean: ((0.0,"),
            ("layers: 2 declared", blue.as_str(), ""),
            ("pattern: 2 packs", "Plain", PLOUGHED),
            (small.as_str(), "small_m: (0.2,", "small_m: (0.4,"),
            (rounding.as_str(), "rounding: (0.15,", "rounding: (0.6,"),
            (gaps.as_str(), "gaps: ((-0.5,", "gaps: ((-1.5,"),
        ] {
            let text = valid.replacen(from, to, 1);
            assert_ne!(text, valid, "{field}: the fixture holds {from}");
            let refusal = admit(&text).expect_err(field);
            assert!(
                refusal.starts_with(&format!("f.ron: {field}")),
                "{field}: {refusal}"
            );
        }
    }
}
