//! The ground's surface BLEND: four material packs mixed per fragment by the map's author-painted
//! weight masks, drawn through one [`TerrainMaterial`].
//!
//! Material construction is view only (ADR-0014); pack membership and painted weights also
//! supply simulation ground facts through [`crate::ground_field`]. The height grid and collider
//! remain one geometric surface. The dedicated server reads those facts without constructing a material.
//!
//! # The four packs
//!
//! Which packs, their authored metres, their grounds and the blend's tastes are the map's data
//! ([`crate::terrain_surface`]). The BASE pack is the surface everywhere the masks are silent. The
//! three LAYERS are in the mask's channel order: R weighs the first, G the second, B the third. A
//! pack's slot, base first, is its slice in the three 2D-ARRAY textures the encode script cuts
//! ([`PackMap`]), because texture slots are the binding constraint: twelve separate maps do not fit
//! beside bevy's PBR bind group, three arrays do. A pack is sampled only where it lies, the base too.
//!
//! # Per-pack UV scale lives HERE, not on the mesh
//!
//! The mesh bakes ONE UV set, `world_xz /` the base pack's authored metres. Every pack multiplies
//! that by [`crate::terrain_surface::TerrainSurface::uv_scale`], so a pack swap is a data edit,
//! never a mesh regeneration.
//!
//! # Each pack's tint
//!
//! A scan is chosen for its detail; the colour of the map's earth is the map's
//! ([`crate::terrain_surface::Pack::tint`]). The shader multiplies each pack's albedo by its tint
//! before the blend.
//!
//! # The ground's look
//!
//! Every pack repeats at its authored size, a few metres, and that grid is visible across a map. Over
//! the BLENDED packs the shader therefore lays patches of noise and, by what a pack is, straw ([`straw`]) or
//! furrows and clods; then what the weather left there: damp, pools and the last snow ([`look`]); and over it
//! the straw that no tuft stands for ([`crate::grass`]). Its laws are the shader's.
//!
//! # Track prints
//!
//! Each pack names its ground type ([`crate::terrain_surface::Pack::ground`]), and the ground-type
//! table ([`crate::ground_types`]) says how that ground takes a track print
//! ([`crate::track_prints`], cosmetic terrain marks): its softness and depth cap, and how its albedo
//! and roughness change where a sole lay. The shader blends the four depths by the map's PAINTED
//! weights ([`print_weights`]), so the CPU can reproduce the sole's sinkage it draws ([`sinkage_m`]):
//! the drawn belt sinks by that depth (`track::view`), and nothing senses the ground per stamp. All
//! else of the ground's look, a print's albedo and roughness included, goes by what shows of the packs
//! once they have met by their height, which only a pixel knows.

use std::path::Path;

use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{
    ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::checked::Span;
use crate::grass::StrawLanes;
use crate::ground_types::{GroundTypes, PrintResponse};
use crate::map::MapManifest;
use crate::render_policy::VisualScope;
use crate::sky::GroundWeather;
use crate::terrain_grid::{RowOrder, TerrainExtent};
use crate::terrain_surface::{Pack, Pattern, TerrainSurface, surface};
use crate::warm_up;

pub(crate) mod hollows;
mod look;
pub(crate) mod straw;
use look::GroundLook;

/// The ground material: bevy's `StandardMaterial`, for its lighting parameters and no maps, extended
/// with [`TerrainBlend`] (the packs' three arrays, the mask, and the blend law's constants).
pub(crate) type TerrainMaterial = ExtendedMaterial<StandardMaterial, TerrainBlend>;

/// Every pack's ground type in the shader's slot order
/// ([`crate::terrain_surface::TerrainSurface::grounds`]).
fn slot_grounds(table: &GroundTypes) -> [&crate::ground_types::GroundType; 4] {
    surface().grounds().map(|ground| table.get(ground))
}

/// What `ground` gives a muzzle blast, per slot: its share of a dry, fully erodible ground's cloud (the
/// slot's painted weight times its [`crate::ground_types::DustResponse::erodibility`], less the share
/// that water binds) and its soil ([`Pack::soil`]). The shares sum to 0..=1, and to 0 on soaked
/// ground.
pub(crate) fn dust_sources(
    table: &GroundTypes,
    ground: &crate::track_prints::WetGround,
) -> [(f32, Vec3); 4] {
    let (packs, grounds) = (surface().packs(), slot_grounds(table));
    std::array::from_fn(|slot| {
        let dry = ground.weights[slot] * grounds[slot].dust.erodibility.value;
        (dry * ground.loose(), packs[slot].soil())
    })
}

/// The material's print lanes for `table`, per slot (`x` the base pack, `yzw` the layers):
/// softness (m per kPa), depth cap (m), albedo gain and roughness gain.
pub(crate) fn print_lanes(table: &GroundTypes) -> [Vec4; 4] {
    let grounds = slot_grounds(table);
    let lane = |of: fn(&PrintResponse) -> f32| Vec4::from_array(grounds.map(|g| of(&g.print)));
    [
        lane(|p| p.softness_mm_per_kpa.value / 1000.0),
        lane(|p| p.depth_cap_mm.value / 1000.0),
        lane(PrintResponse::albedo_gain),
        lane(|p| p.roughness_gain.value),
    ]
}

/// Write `table`'s print lanes into `params`.
pub(crate) fn set_print_lanes(params: &mut TerrainBlendParams, table: &GroundTypes) {
    let [softness, cap, albedo, roughness] = print_lanes(table);
    params.print_softness = softness;
    params.print_cap = cap;
    params.print_albedo = albedo;
    params.print_roughness = roughness;
}

/// The print's ground weights from the mask's painted weights `mask`, in slot order: the base pack
/// where the mask is silent, each layer by its painted weight, normalised. `terrain_blend.wesl`'s
/// `print_weights` is this law, line for line.
pub(crate) fn print_weights(mask: Vec3) -> Vec4 {
    let base = 1.0 - (mask.x + mask.y + mask.z).clamp(0.0, 1.0);
    let weights = Vec4::new(base, mask.x, mask.y, mask.z).max(Vec4::ZERO);
    weights / weights.element_sum().max(1e-6)
}

/// How wet ground of print weights `weights` ([`print_weights`]) is, 0..=1, from the material's own
/// lanes: what each slot holds, blended, before any slope drains it or track presses it lower.
/// `terrain_blend.wesl`'s `wetness_of` is this law.
pub(crate) fn wetness_of(params: &TerrainBlendParams, weights: Vec4) -> f32 {
    weights.dot(params.wetness)
}

/// What damp leaves of the albedo of ground of print weights `weights`, `damp` 0 dry and 1 soaked,
/// from the material's own lanes. `terrain_blend.wesl`'s `damp_gain` is this law.
pub(crate) fn damp_gain(params: &TerrainBlendParams, weights: Vec4, damp: f32) -> f32 {
    1.0 - damp * (1.0 - weights.dot(params.damp_albedo))
}

/// The match's ground as it looks from far off: each place in the mean colour of its soils, as damp as
/// they hold the water. It has no snow on it, no tracks and nothing else the shader adds a pixel.
pub(crate) struct GroundFromAfar {
    params: TerrainBlendParams,
}

impl GroundFromAfar {
    pub(crate) fn new(manifest: &MapManifest, table: &GroundTypes, weather: GroundWeather) -> Self {
        Self {
            params: params(manifest, table, weather),
        }
    }

    /// The linear albedo of ground of print weights `weights`.
    pub(crate) fn albedo(&self, weights: Vec4) -> Vec3 {
        let dry: Vec3 = (surface().packs().iter().zip(weights.to_array()))
            .map(|(pack, weight)| pack.albedo * weight)
            .sum();
        dry * damp_gain(&self.params, weights, wetness_of(&self.params, weights))
    }

    /// The linear albedo of the ground that grows straw. Asked where some stands, so a pack grows it.
    pub(crate) fn under_straw(&self) -> Vec3 {
        let growing = self.params.tufted;
        self.albedo(growing / growing.element_sum())
    }
}

/// How much of ground of print weights `weights` grows straw, 0..=1, from the material's own lanes.
/// `terrain_blend.wesl`'s `pattern_share` is this law, on what shows of the packs.
pub(crate) fn grown(params: &TerrainBlendParams, weights: Vec4) -> f32 {
    let [start, whole] = params.pattern.xy().to_array();
    let along = ((weights.dot(params.tufted) - start) / (whole - start)).clamp(0.0, 1.0);
    along * along * (3.0 - 2.0 * along)
}

/// The depth (m) a shoe's sole, its lowest face, sinks to under a ground pressure of `kpa` (kPa),
/// on ground of print weights `weights` ([`print_weights`]), from the material's own lanes: each
/// slot's `softness × pressure`, capped, blended. `terrain_blend.wesl`'s `sinkage` is this law.
pub(crate) fn sinkage_m(params: &TerrainBlendParams, weights: Vec4, kpa: f32) -> f32 {
    weights.dot(params.print_cap.min(params.print_softness * kpa))
}

/// The print's depth (m) where a point of the shoe `clearance_m` above its sole bore `kpa`: the
/// sole's sinkage less that clearance, none where the point stays above the ground.
/// `terrain_blend.wesl`'s `texel_sunk` is this law on a near-store texel, and its `sunk_at` filters
/// those depths, never the channels.
pub(crate) fn print_depth_m(
    params: &TerrainBlendParams,
    weights: Vec4,
    kpa: f32,
    clearance_m: f32,
) -> f32 {
    (sinkage_m(params, weights, kpa) - clearance_m).max(0.0)
}

/// The three kinds of map a pack brings, each a 2D array holding every pack's, in slot order
/// ([`crate::terrain_surface::TerrainSurface::packs`]). `scripts/encode-terrain-ktx2.sh ground` cuts
/// them for the played map from masters kept outside the repo; a slice's attribution is its pack's
/// `cc.txt`. KTX2 (UASTC 4x4, zstd, full mip chain) is the frame budget, not a packaging detail: a PNG
/// gives bevy one mip level, and a picture tiled to the horizon then misses the texture cache on
/// nearly every fetch (MEASURED 30 fps).
#[derive(Clone, Copy, Debug)]
pub(crate) enum PackMap {
    /// sRGB albedo.
    Albedo,
    /// Tangent-space normals in the OpenGL convention (+Y green points UP), which bevy and glTF
    /// expect. Poly Haven's `nor_dx` beside it would turn every bump into a dent.
    Normal,
    /// R = ambient occlusion, G = roughness, as glTF packs them. No ground is metal, so B, which would say how
    /// much is, holds the tufts that lie flat on a pack that grows straw (`scripts/visuals/flattened_tufts.py`),
    /// and is read on no other.
    Arm,
}

impl PackMap {
    /// The played map's array, as the asset server names it.
    pub(crate) fn asset(self) -> String {
        crate::map::derived_asset(match self {
            Self::Albedo => "ground_diff.ktx2",
            Self::Normal => "ground_nor_gl.ktx2",
            Self::Arm => "ground_arm.ktx2",
        })
    }
}

/// What the arrays are cut from, a line a slice ([`slices`]). The script that cuts them writes it.
const CUT_PACKS: &str = "ground_packs.txt";

/// What each slice of `surface`'s arrays is cut from, in slot order: a pack, and its metres a side if it
/// grows straw, as its scan is evened out over them first.
fn slices(surface: &TerrainSurface) -> [String; 4] {
    surface.packs().map(|pack| {
        if matches!(pack.pattern, Pattern::Tufts { .. }) {
            format!("{}:{:?}", pack.pack, pack.authored_m)
        } else {
            pack.pack.clone()
        }
    })
}

/// Refuse the played map's arrays under the asset root `root` unless they are cut from what its surface
/// states. The arrays hold no names: the old picture would be drawn, unseen, at the new pack's size,
/// under its tint and on its ground.
pub(crate) fn check_cut(root: &Path) {
    let path = root.join(crate::map::derived_asset(CUT_PACKS));
    std::fs::read_to_string(&path)
        .map_err(|error| error.to_string())
        .and_then(|cut| cut_from(&cut, &slices(surface())))
        .unwrap_or_else(|error| {
            panic!(
                "map: {}: {error}; run `scripts/encode-terrain-ktx2.sh ground`",
                path.display()
            )
        });
}

fn cut_from(cut: &str, slices: &[String; 4]) -> Result<(), String> {
    let cut: Vec<&str> = cut.lines().collect();
    if cut == slices {
        return Ok(());
    }
    Err(format!(
        "the ground's pictures are cut from {cut:?}, and surface.ron states {slices:?}"
    ))
}

/// Resolution: weight at or below which a pack is not sampled at all. HALF A MASK QUANTISATION STEP:
/// the mask is 8-bit, so a layer's stored weight is a multiple of 1/255, and so is the base's, which
/// is worked out as what the layers leave of 1. On a texel the skip therefore fires exactly where a
/// weight is zero; between two it drops half a step at most, which no eye tells.
const SKIP_WEIGHT: f32 = 0.5 / 255.0;

/// The uniform block `terrain_blend.wesl` reads — the whole CPU→shader contract, and the single
/// home of every number the blend law uses.
#[derive(ShaderType, Reflect, Debug, Clone, Default)]
pub(crate) struct TerrainBlendParams {
    /// Per slot (`x` the base pack, `yzw` the layers): the pack's
    /// [`crate::terrain_surface::TerrainSurface::uv_scale`] over the mesh's own UV.
    pub pack_uv_scale: Vec4,
    /// World XZ to mask UV: `uv = world.xz * xy + zw`. Carries the map's extent AND the row order
    /// its mask image was exported in (a `-Z` image has a negative `y`), so the mask lands on the
    /// terrain the author painted it for.
    pub mask_map: Vec4,
    /// `x`: [`crate::terrain_surface::BlendLook::ao_bias`], `y`: its `window`, `z`:
    /// [`SKIP_WEIGHT`], `w`: the mesh's UV per world metre (1 / the base pack's authored metres),
    /// which moves the UV with a parallax offset.
    pub blend_law: Vec4,
    /// `x`: [`crate::terrain_surface::BlendLook::tufts_hold`], `y`: its `frays`, `z`: 1 over its `fray_m`, `w`:
    /// unused.
    pub blend_tufts: Vec4,
    /// Patches of noise per metre: `xyz` the wide, the narrow and the small ones ([`look::Patches`]), `w`:
    /// unused. World-space, so they ride no UV set and no pack's authored size.
    pub patches: Vec4,
    /// [`look::Patches`]: `xyz` `wide_gain`, `w` `narrow_gain`.
    pub wide_tint: Vec4,
    /// Per slot, `xyz`: [`crate::terrain_surface::Pack::tint`]; `w`: unused.
    pub pack_tint: [Vec4; 4],
    /// Per slot: [`Pack::occlusion`].
    pub pack_occlusion: Vec4,
    /// Per slot (`x` the base pack, `yzw` the layers), from the ground type the pack names: the
    /// sole's sinkage per kPa of ground pressure, m ([`PrintResponse::softness_mm_per_kpa`]); zero
    /// is hard ground.
    pub print_softness: Vec4,
    /// Per slot: the deepest the sole sinks, m ([`PrintResponse::depth_cap_mm`]).
    pub print_cap: Vec4,
    /// Per slot: the albedo multiplier where a sole lay ([`PrintResponse::albedo_gain`]).
    pub print_albedo: Vec4,
    /// Per slot: [`PrintResponse::roughness_gain`].
    pub print_roughness: Vec4,
    /// The prints' near store: `xy` its window's low corner in world XZ (m), `z` its side (m), `w`
    /// its texel (m) — [`crate::track_prints::near_params`], rewritten when the window moves.
    pub print_near: Vec4,
    /// World XZ to the prints' world-layer UV: `uv = world.xz * xy + zw`.
    pub print_world: Vec4,
    /// `x` the ground pressure (kPa) a full G channel of the near store stands for, `y` its window
    /// fade (m), `zw` the pixels per texel at which its normal is gone and whole
    /// ([`crate::track_prints::law_params`]).
    pub print_law: Vec4,
    /// `x` the clearance over a sole (m) an empty R channel of the near store stands for, `yzw`
    /// unused ([`crate::track_prints::store_params`]).
    pub print_store: Vec4,
    /// How the prints' relief is drawn ([`crate::track_prints::relief_params`]): `x` the level
    /// (0 lighting only, 1 parallax, 2 parallax with the sun's shadow), `y` the distance (m) relief
    /// reaches, `z` the distance over which it fades to lighting only (m).
    pub print_relief: Vec4,
    /// Per slot: [`GroundWeather::wetness`] times [`Pack::holds_water`].
    pub wetness: Vec4,
    /// Per slot: [`Pack::damp_albedo`].
    pub damp_albedo: Vec4,
    /// Per slot: 1 where the pack is ploughed ([`Pattern::Furrows`]), else 0.
    pub ploughed: Vec4,
    /// Per slot: 1 where the pack is [`Pattern::Tufts`], else 0.
    pub tufted: Vec4,
    /// Per slot: 1 where the pack is [`Pattern::Tufts`] or [`Pattern::Toned`], else 0.
    pub toned: Vec4,
    /// Per slot: [`GroundWeather::snow_left`] times [`Pack::keeps_snow`].
    pub snow_left: Vec4,
    /// `xy`: [`look::Patterns::share`], `z`: its `tone_crevices`, `w`: unused.
    pub pattern: Vec4,
    /// [`look::Furrows`]: `x` furrows per metre, `y` `slope`, `z` `bend`, `w`: unused.
    pub furrow: Vec4,
    /// [`crate::terrain_surface::Clods`], here and in the next three; 0 where nothing is ploughed. `xy` the
    /// large and the small ones per metre, `zw` the share of each.
    pub clod_sizes: Vec4,
    /// `x` `rounding`, `y` its [`mean_fold`], `z` `height_m`, `w`: unused.
    pub clod_shape: Vec4,
    /// `xy` `gaps`, `z` `gaps_dark`, `w`: unused.
    pub clod_gaps: Vec4,
    /// Its `light`: `x` `swing`, `y` `clods`, `z` `crevices`, `w` `furrows`.
    pub clod_light: Vec4,
    /// [`look::Water`]: `x` `track_gain`, `y` `damp_roughness`, `zw`: unused.
    pub wet: Vec4,
    /// `x` `narrow_gain`, `y` `small_gain`, `z` `crevice_gain`, `w`: unused.
    pub wet_low: Vec4,
    /// The sines of `runs_off_deg` (`xy`) and of `pools_level_deg` (`zw`).
    pub runoff: Vec4,
    /// `xyz`: `pool_albedo`, `w`: `pool_roughness`.
    pub pool: Vec4,
    /// `xy`: `pools_from`, `z`: [`look::GroundLook::soil_reflectance`], `w`: `reflectance`.
    pub pool_fill: Vec4,
    /// [`look::Snow`]: `xyz` `albedo`, `w` `roughness`.
    pub snow: Vec4,
    /// `x` `north`, `y` `hollows`, `z` `troughs`, `w` `crevices`.
    pub snow_keeps: Vec4,
    /// What each of [`Self::patches`] keeps: `x` `wide`, `y` `narrow`, `z` less `small`, `w`: unused.
    pub snow_patches: Vec4,
    /// `xyz`: what each size of the fray keeps, coarsest first: `fray` in all, as the root of the sum of
    /// their squares. `w`: the coarsest per metre.
    pub snow_fray: Vec4,
    /// `x` `edge`, `y` `buries`, `z` [`look::FRAY_FINER`], `w` `furrow_north`.
    pub snow_edge: Vec4,
    /// Per slot, of [`Pattern::Furrows`]: the variance that its `crevices` and the snow's make, and
    /// `crevices_m`. Where nothing is ploughed, none and 1.
    pub crevices: Vec4,
    pub crevices_m: Vec4,
}

/// The terrain blend's half of [`TerrainMaterial`]: the packs' three arrays ([`PackMap`]), the map's
/// weight mask and straw, the track prints' two stores, and [`TerrainBlendParams`].
///
/// Bindings start at 100 — bevy's convention for a material extension, keeping them clear of the
/// `StandardMaterial` slots in the same bind group.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
#[bind_group_data(TerrainAblate)]
pub(crate) struct TerrainBlend {
    /// Pricing instruments (`render_cost`'s `SPIKE_ABLATE=terrain_…`); all off in play.
    pub ablate: TerrainAblate,
    #[uniform(100)]
    pub params: TerrainBlendParams,
    #[texture(101, dimension = "2d_array")]
    #[sampler(102)]
    pub pack_albedo: Handle<Image>,
    #[texture(103, dimension = "2d_array")]
    #[sampler(104)]
    pub pack_normal: Handle<Image>,
    #[texture(105, dimension = "2d_array")]
    #[sampler(106)]
    pub pack_arm: Handle<Image>,
    /// The map's own weight masks, STRETCHED once over its world square: RGB a channel for each layer,
    /// linear weights that do not sum to 1, and A the land's hollows ([`hollows`]).
    #[texture(107)]
    #[sampler(108)]
    pub masks: Handle<Image>,
    /// The track prints' near store ([`crate::track_prints`]): R the reach, G the bearing, in a
    /// window that wraps. NO SAMPLER OF ITS OWN: the shader reads it through the pack albedo's
    /// repeating sampler, because every sampler the material declares counts against the 16 a
    /// stage that Metal and DX12 resource-binding tier 1 allow.
    #[texture(109)]
    pub prints_near: Handle<Image>,
    /// The track prints' world layer: trodden coverage over the map's square, mipmapped. Read
    /// through the mask's clamping sampler, for the same reason.
    #[texture(110)]
    pub prints_world: Handle<Image>,
    /// The way of the furrows, laid like the mask ([`ploughing_asset`]). No sampler: the shader loads one
    /// texel, since an angle between two fields' would be neither's.
    #[texture(111)]
    pub ploughing: Handle<Image>,
    /// Last year's straw, laid like the mask ([`straw`]) and read through its sampler.
    #[texture(112)]
    pub straw: Handle<Image>,
    /// How the straw looks that no tuft stands for. The straw's own module writes it ([`crate::grass`]);
    /// until then, and where that finds none, the ground paints none.
    #[uniform(113)]
    pub straw_lanes: StrawLanes,
    /// The terrain shadow ([`crate::terrain_shadow::TerrainShadow`]).
    #[texture(150, sample_type = "float", filterable = false)]
    pub terrain_shadow_field: Option<Handle<Image>>,
    #[uniform(151)]
    pub terrain_shadow: crate::terrain_shadow::TerrainShadowUniform,
}

#[cfg(test)]
impl TerrainBlend {
    /// FIXTURE: a ground of no pictures and no numbers.
    pub(crate) fn blank() -> Self {
        Self {
            ablate: default(),
            params: default(),
            pack_albedo: default(),
            pack_normal: default(),
            pack_arm: default(),
            masks: default(),
            prints_near: default(),
            prints_world: default(),
            ploughing: default(),
            straw: default(),
            straw_lanes: default(),
            terrain_shadow_field: None,
            terrain_shadow: default(),
        }
    }
}

/// Shader features removed from the terrain fragment to price them by difference. It is the
/// material's pipeline key, so each combination compiles its own variant; the default compiles
/// the shipped shader with no def set.
#[derive(Reflect, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(crate) struct TerrainAblate {
    /// Defines `TERRAIN_NO_PATCHES`: no patches and no straw, which the other laws then read as none.
    pub patches: bool,
    /// Defines `TERRAIN_NO_FURROWS`: no furrows and no clods.
    pub furrows: bool,
    /// Defines `TERRAIN_NO_WET`: no damp and no pools.
    pub wet: bool,
    /// Defines `TERRAIN_NO_SNOW`.
    pub snow: bool,
    /// Defines `TERRAIN_BASE_ONLY`: the base pack draws everywhere, whatever the mask paints.
    pub base_only: bool,
    /// Defines `TERRAIN_NO_GRASS`: the ground paints no straw. No tufts stand either ([`crate::grass`]).
    pub grass: bool,
}

impl From<&TerrainBlend> for TerrainAblate {
    fn from(material: &TerrainBlend) -> Self {
        material.ablate
    }
}

impl MaterialExtension for TerrainBlend {
    fn fragment_shader() -> ShaderRef {
        "shaders/terrain_blend.wesl".into()
    }

    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let ablate = key.bind_group_data;
        if ablate != TerrainAblate::default() {
            info!("terrain_blend: pipeline specialized with {ablate:?}");
        }
        if let Some(fragment) = descriptor.fragment.as_mut() {
            for (removed, def) in [
                (ablate.patches, "TERRAIN_NO_PATCHES"),
                (ablate.furrows, "TERRAIN_NO_FURROWS"),
                (ablate.wet, "TERRAIN_NO_WET"),
                (ablate.snow, "TERRAIN_NO_SNOW"),
                (ablate.base_only, "TERRAIN_BASE_ONLY"),
                (ablate.grass, "TERRAIN_NO_GRASS"),
            ] {
                if removed {
                    fragment.shader_defs.push(def.into());
                }
            }
        }
        Ok(())
    }
}

/// World XZ to mask UV for a map, as [`TerrainBlendParams::mask_map`] packs it. The mask shares
/// the heightmap's world extent and row order; unlike the heightmap it is never row-reversed at
/// load, so the row order is folded in HERE instead.
pub(crate) fn mask_map(extent: TerrainExtent, rows: RowOrder) -> Vec4 {
    let per_metre = 1.0 / extent.world_size_m;
    let toward_z = match rows {
        RowOrder::TowardPositiveZ => per_metre,
        RowOrder::TowardNegativeZ => -per_metre,
    };
    Vec4::new(per_metre, toward_z, 0.5, 0.5)
}

/// The picture of the way the played map's fields are ploughed, as the asset server names it: grey, the
/// line ACROSS a field's furrows as an angle, 0 to 180 degrees from +X toward +Z as 0 to 1, over the
/// map's square in the mask's row order. `scripts/map/build_map.py` writes it.
pub(crate) fn ploughing_asset() -> String {
    crate::map::derived_asset("ploughing.png")
}

/// Write what `weather` left on each pack of `surface` into `params`.
pub(crate) fn set_weather(
    params: &mut TerrainBlendParams,
    surface: &TerrainSurface,
    weather: GroundWeather,
) {
    let packs = surface.packs();
    params.wetness = Vec4::from_array(packs.map(|pack| weather.wetness * pack.holds_water));
    params.snow_left = Vec4::from_array(packs.map(|pack| weather.snow_left * pack.keeps_snow));
}

/// How high the shader's clods stand on the mean, on their noise's scale: the mean of `sqrt(n² + rounding²)`
/// over its noise `n` of -1 to 1. DERIVED: a fit to sums of that noise, within 0.002 for a `rounding` of 0.3 or
/// less and 0.005 for the most a surface may state.
fn mean_fold(rounding: f32) -> f32 {
    rounding.hypot(0.357 + 0.11 * rounding)
}

/// Write the ground's `look` into `params`: laid over what `surface` says of its packs.
fn set_look(params: &mut TerrainBlendParams, surface: &TerrainSurface, look: &GroundLook) {
    let lane = |of: &dyn Fn(&Pack) -> f32| Vec4::from_array(surface.packs().map(of));
    let wearing =
        |worn: &dyn Fn(Pattern) -> bool| lane(&|pack| f32::from(u8::from(worn(pack.pattern))));
    // How ploughed a pack is, the spread of its crevices and the pixel that leaves half of it.
    let ploughed = surface.packs().map(|pack| match pack.pattern {
        Pattern::Furrows {
            crevices,
            crevices_m,
            ..
        } => [1.0, crevices.0.0, crevices_m.0.0],
        Pattern::Plain | Pattern::Tufts { .. } | Pattern::Toned => [0.0, 0.0, 1.0],
    });
    let pair = |Span { low, high, .. }: Span, [z, w]: [f32; 2]| Vec4::new(low, high, z, w);

    let patterns = &look.patterns;
    let (patches, furrows) = (&patterns.patches, &patterns.furrows);
    params.patches = Vec4::new(
        1.0 / patches.wide_m.0.0,
        1.0 / patches.narrow_m.0.0,
        1.0 / patches.small_m.0.0,
        0.0,
    );
    params.wide_tint =
        Vec3::from_array(patches.wide_gain.0.map(|gain| gain.0)).extend(patches.narrow_gain.0.0);
    params.pattern = pair(patterns.share.0, [patterns.tone_crevices.0.0, 0.0]);
    params.ploughed = Vec4::from_array(ploughed.map(|[ploughed, ..]| ploughed));
    params.tufted = wearing(&|pattern| matches!(pattern, Pattern::Tufts { .. }));
    params.toned = params.tufted + wearing(&|pattern| pattern == Pattern::Toned);
    params.furrow = Vec4::new(
        1.0 / furrows.every_m.0.0,
        furrows.slope.0.0,
        furrows.bend.0.0,
        0.0,
    );
    if let Some(clods) = surface.clods() {
        let (small, rounding) = (clods.small_share.0.0, clods.rounding.0.0);
        params.clod_sizes = Vec4::new(
            1.0 / clods.wide_m.0.0,
            1.0 / clods.small_m.0.0,
            1.0 - small,
            small,
        );
        params.clod_shape = Vec4::new(rounding, mean_fold(rounding), clods.height_m.0.0, 0.0);
        params.clod_gaps = pair(clods.gaps.0, [clods.gaps_dark.0.0, 0.0]);
        let light = &clods.light;
        params.clod_light = Vec4::new(
            light.swing.0.0,
            light.clods.0.0,
            light.crevices.0.0,
            light.furrows.0.0,
        );
    }

    let water = &look.water;
    params.damp_albedo = lane(&|pack| pack.damp_albedo);
    params.wet = Vec4::new(water.track_gain.0.0, water.damp_roughness.0.0, 0.0, 0.0);
    params.wet_low = Vec4::new(
        water.narrow_gain.0.0,
        water.small_gain.0.0,
        water.crevice_gain.0.0,
        0.0,
    );
    let (damp, pools) = (water.runs_off_deg.0, water.pools_level_deg.0);
    params.runoff = Vec4::new(damp.low, damp.high, pools.low, pools.high)
        .map(|degrees| degrees.to_radians().sin());
    params.pool = water.pool_albedo.0.0.extend(water.pool_roughness.0.0);
    params.pool_fill = pair(
        water.pools_from.0,
        [look.soil_reflectance.0.0, water.reflectance.0.0],
    );

    let snow = &look.snow;
    params.snow = snow.albedo.0.0.extend(snow.roughness.0.0);
    params.snow_keeps = Vec4::new(
        snow.north.0.0,
        snow.hollows.0.0,
        snow.troughs.0.0,
        snow.crevices.0.0,
    );
    params.snow_patches = Vec4::new(snow.wide.0.0, snow.narrow.0.0, -snow.small.0.0, 0.0);
    let falls = look::FRAY_FINER.powf(-snow.fray_roughness.0.0);
    let sizes = Vec3::new(1.0, falls, falls * falls).normalize();
    params.snow_fray = (snow.fray.0.0 * sizes).extend(1.0 / snow.fray_m.0.0);
    params.snow_edge = Vec4::new(
        snow.edge.0.0,
        snow.buries.0.0,
        look::FRAY_FINER,
        snow.furrow_north.0.0,
    );
    let crevices = snow.crevices.0.0 * Vec4::from_array(ploughed.map(|[_, spread, _]| spread));
    params.crevices = crevices * crevices;
    params.crevices_m = Vec4::from_array(ploughed.map(|[.., pixel_m]| pixel_m));
}

/// What loose soil and what grows on it mirror, as a `StandardMaterial` takes it
/// ([`look::GroundLook::soil_reflectance`]).
pub(crate) fn soil_reflectance() -> f32 {
    GroundLook::shipped().soil_reflectance.0.0
}

/// How strongly standing water mirrors, as a `StandardMaterial` takes it ([`look::Water::reflectance`]).
pub(crate) fn water_reflectance() -> f32 {
    GroundLook::shipped().water.reflectance.0.0
}

/// The material's parameters for the map being drawn: each pack's UV scale and tint and the blend law from
/// the surface's data, the look laid over every map's ground, the mask mapping from the manifest, and each
/// pack's ground type's print response from `ground`, under the match's `weather`, with the prints' stores
/// as they start.
pub(crate) fn params(
    manifest: &MapManifest,
    ground: &GroundTypes,
    weather: GroundWeather,
) -> TerrainBlendParams {
    let surface = surface();
    let blend = &surface.blend;
    let mut params = TerrainBlendParams {
        pack_uv_scale: Vec4::from_array(surface.packs().map(|pack| surface.uv_scale(pack))),
        mask_map: mask_map(manifest.extent, manifest.rows),
        blend_law: Vec4::new(
            blend.ao_bias.0.0,
            blend.window.0.0,
            SKIP_WEIGHT,
            1.0 / surface.base.authored_m,
        ),
        blend_tufts: Vec4::new(
            blend.tufts_hold.0.0,
            blend.frays.0.0,
            1.0 / blend.fray_m.0.0,
            0.0,
        ),
        pack_tint: surface.packs().map(|pack| pack.tint.extend(0.0)),
        pack_occlusion: Vec4::from_array(surface.packs().map(|pack| pack.occlusion)),
        print_near: crate::track_prints::near_params(Vec2::ZERO),
        print_world: crate::track_prints::world_params(manifest.extent.world_size_m),
        print_law: crate::track_prints::law_params(),
        print_store: crate::track_prints::store_params(),
        print_relief: crate::track_prints::relief_params(Default::default(), Default::default()),
        ..default()
    };
    set_print_lanes(&mut params, ground);
    set_look(&mut params, surface, &GroundLook::shipped());
    set_weather(&mut params, surface, weather);
    params
}

/// The pack roster for the boot log: which pack each array slice is and the metres its contract
/// pins. The one runtime statement of what the ground is made of.
pub(crate) fn pack_census() -> String {
    surface()
        .packs()
        .map(|pack| format!("{} every {} m", pack.pack, pack.authored_m))
        .join(", ")
}

pub(crate) fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<TerrainMaterial>::default())
        .add_observer(show_specimen);
}

/// The ground's specimen for the warm-up: a tile of the map's own.
fn show_specimen(
    add: On<Add<warm_up::Rig>>,
    tiles: Query<(&Mesh3d, &MeshMaterial3d<TerrainMaterial>, &VisualScope)>,
    mut commands: Commands,
) {
    let (mesh, material, &scope) = tiles
        .iter()
        .next()
        .expect("every root that mounts the warm-up draws the map's ground");
    let group = warm_up::group(&mut commands, add.entity, scope);
    warm_up::show(&mut commands, group, &mesh.0, &material.0);
}

#[cfg(test)]
pub(crate) mod relief_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vfx::gpu_layout_tests::{rust_lanes, shader, wgsl_lanes};

    /// The shader reads the lanes the game writes. Nothing else holds the two declarations together: a
    /// lane added, dropped or moved on one side alone turns every later one into another. Mutant: two
    /// lanes swapped in the shader.
    #[test]
    fn the_shader_reads_the_lanes_the_game_writes() {
        let written = rust_lanes(&TerrainBlendParams::default());
        let read = wgsl_lanes(&shader("terrain_blend.wesl"), "TerrainBlendParams");
        for (lane, ty) in &read {
            assert!(ty.contains("vec4<f32>"), "lane `{lane}` is a {ty}");
        }
        let read: Vec<String> = read.into_iter().map(|(lane, _)| lane).collect();
        assert_eq!(written, read);
    }

    /// THE BINDING THE MATERIAL STANDS ON. This runs the shipped arrays through bevy's OWN loader and
    /// pins what the material declares: one slice per pack, a full mip chain, block compression, and a
    /// `D2Array` texture view — which is what makes `#[texture(_, dimension = "2d_array")]` legal. An
    /// array cut without `-tex_type 2darray` loads as a plain 2D texture and the bind group would fail
    /// at pipeline creation, on a machine with a window, at run time; one that lost its mips thrashes
    /// the texture cache at every grazing angle (MEASURED 30 fps from one-level PNGs).
    ///
    /// Read as `CompressedImageFormats::BC`: the transcode target follows the caller's flags, not the
    /// test machine's GPU. Apple Silicon takes ASTC 4x4, at the same 8 bits a texel.
    #[test]
    fn the_shipped_packs_are_mipmapped_compressed_arrays_of_one_slice_a_pack() {
        use bevy::image::{CompressedImageFormats, ktx2_buffer_to_image};
        use bevy::render::render_resource::{TextureFormat, TextureViewDimension};
        for (map, is_srgb, format) in [
            (PackMap::Albedo, true, TextureFormat::Bc7RgbaUnormSrgb),
            (PackMap::Normal, false, TextureFormat::Bc7RgbaUnorm),
            (PackMap::Arm, false, TextureFormat::Bc7RgbaUnorm),
        ] {
            let path = map.asset();
            let full = crate::map::tests::shipped_assets().join(&path);
            let bytes = std::fs::read(&full).unwrap_or_else(|err| {
                panic!("ground picture missing at {}: {err}", full.display())
            });
            assert!(
                bytes.len() > 4096,
                "{path} is {} bytes — a Git LFS POINTER, not the picture",
                bytes.len(),
            );
            let image = ktx2_buffer_to_image(&bytes, CompressedImageFormats::BC, is_srgb)
                .unwrap_or_else(|err| panic!("{path} failed to transcode: {err:?}"));
            let texture = &image.texture_descriptor;
            assert_eq!(texture.format, format, "{path}");
            assert_eq!(
                texture.size.depth_or_array_layers as usize,
                surface().packs().len(),
                "{path} carries one slice per pack",
            );
            assert_eq!(
                texture.mip_level_count,
                texture.size.width.max(texture.size.height).ilog2() + 1,
                "{path} carries every mip level down to one texel",
            );
            assert_eq!(
                image
                    .texture_view_descriptor
                    .as_ref()
                    .and_then(|view| view.dimension),
                Some(TextureViewDimension::D2Array),
                "{path} must present as texture_2d_array, or the material's \
                 dimension = \"2d_array\" binding cannot be satisfied",
            );
        }
    }

    /// THE PICTURES ARE THE PACKS': the shipped arrays are cut from what the shipped surface states, and
    /// a pack swapped, moved, left out or added since the last cut is refused, as is one that grew no straw
    /// then or has other metres now. FIXTURE DATA: four packs of 10 m, straw on the first.
    #[test]
    fn pictures_cut_from_other_packs_are_refused() {
        check_cut(&crate::map::tests::shipped_assets());

        let text = crate::terrain_surface::tests::grown_over_text();
        let surface = TerrainSurface::parse("surface", &text).expect("the fixture surface");
        let slices = slices(&surface);
        assert_eq!(cut_from("base:10.0\nred\ngreen\nblue\n", &slices), Ok(()));
        for cut in [
            "",
            "base:10.0\nred\ngreen\ngrey\n",
            "base:10.0\ngreen\nred\nblue\n",
            "base:10.0\nred\ngreen\n",
            "base:10.0\nred\ngreen\nblue\ngrey\n",
            "base\nred\ngreen\nblue\n",
            "base:9.0\nred\ngreen\nblue\n",
        ] {
            assert!(cut_from(cut, &slices).is_err(), "{cut:?}");
        }
    }

    /// EACH PACK NAMES A GROUND TYPE THE TABLE HAS, and its print lanes are that type's: the base
    /// pack in slot `x`, the layers in mask-channel order. A pack naming a missing type aborts the
    /// ground's build at load, and a lane read from the wrong slot would print one pack's depth
    /// under another's look.
    #[test]
    fn every_pack_takes_its_named_ground_types_print() {
        let table = GroundTypes::load(&GroundTypes::shipped_path()).expect("the shipped table");
        let [softness, cap, albedo, roughness] = print_lanes(&table);
        for (slot, name) in surface().grounds().into_iter().enumerate() {
            let print = &table.get(name).print;
            assert_eq!(
                softness[slot],
                print.softness_mm_per_kpa.value / 1000.0,
                "{name}"
            );
            assert_eq!(cap[slot], print.depth_cap_mm.value / 1000.0, "{name}");
            assert_eq!(albedo[slot], print.albedo_gain(), "{name}");
            assert_eq!(roughness[slot], print.roughness_gain.value, "{name}");
        }
    }

    /// THE PRINT'S GROUND WEIGHTS ARE A PARTITION OF THE PAINTED MASK: they sum to one, a silent
    /// mask is all base pack, a fully painted channel is all its layer, and an over-painted texel
    /// shares between its layers. A sum other than one would scale every depth the belt sinks by.
    #[test]
    fn the_print_weights_partition_the_painted_mask() {
        for mask in [
            Vec3::ZERO,
            Vec3::new(0.2, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.3, 0.9, 0.6),
        ] {
            let weights = print_weights(mask);
            assert!(
                (weights.element_sum() - 1.0).abs() < 1e-6,
                "{mask}: {weights}"
            );
            assert!(weights.min_element() >= 0.0, "{mask}: {weights}");
        }
        assert_eq!(print_weights(Vec3::ZERO), Vec4::X, "silent: the base pack");
        assert_eq!(print_weights(Vec3::Y), Vec4::Z, "the slopes' layer alone");
    }

    /// The mask is stretched ONCE over the map's square, and its rows run the way the manifest
    /// declares. Both corners of both row orders, so a sign flip cannot pass.
    #[test]
    fn the_mask_mapping_puts_the_worlds_corners_on_the_images_corners() {
        let extent = TerrainExtent {
            world_size_m: 1500.0,
            height_offset_m: 0.0,
            height_span_m: 50.0,
        };
        let half = extent.half_extent();
        for (rows, first_row_z) in [
            (RowOrder::TowardPositiveZ, -half),
            (RowOrder::TowardNegativeZ, half),
        ] {
            let map = mask_map(extent, rows);
            let uv = |x: f32, z: f32| Vec2::new(x * map.x + map.z, z * map.y + map.w);
            assert_eq!(
                uv(-half, first_row_z),
                Vec2::ZERO,
                "{rows:?}: the image's first texel is the -X corner of its first row",
            );
            assert_eq!(
                uv(half, -first_row_z),
                Vec2::ONE,
                "{rows:?}: the image's last texel is the +X corner of its last row",
            );
            assert_eq!(uv(0.0, 0.0), Vec2::splat(0.5), "{rows:?}: the world centre");
        }
    }
}
