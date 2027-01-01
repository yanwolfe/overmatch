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
//! the drawn belt sinks by that depth (`track::view`), and nothing senses the ground per stamp.

use std::path::Path;

use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{
    ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;

use crate::checked::Span;
use crate::grass::StrawLanes;
use crate::ground_types::{GroundTypes, LyingSoil, PrintResponse};
use crate::map::MapManifest;
use crate::render_policy::VisualScope;
use crate::sky::GroundWeather;
use crate::terrain_grid::{RowOrder, TerrainExtent};
use crate::terrain_surface::{Pack, Pattern, Scan, TerrainSurface, surface};
use crate::track_prints::{PrintDepths, WetGround};
use crate::warm_up;

pub(crate) mod hollows;
mod look;
pub(crate) mod mean;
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

/// What `ground` gives a gun's blast over it, per slot: its share of a dry, fully erodible ground's dust (the
/// slot's painted weight times its [`crate::ground_types::DustResponse::erodibility`], less the share
/// that water binds) and its soil as it lies. The shares sum to 0..=1, and to 0 on soaked ground.
pub(crate) fn dust_sources(table: &GroundTypes, ground: &WetGround) -> [(f32, LyingSoil); 4] {
    let grounds = slot_grounds(table);
    std::array::from_fn(|slot| {
        let dust = &grounds[slot].dust;
        let soil = LyingSoil {
            bare: dust.soil(),
            wet: ground.wetness[slot],
        };
        let share = ground.weights[slot] * dust.erodibility.value * soil.loose();
        (share, soil)
    })
}

/// What a tank that drives on a ground takes up of it once it carries as much as it will: rgb the
/// colour of the dry soil, linear, times w, how much of it there is, in 0..=1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Soil {
    pub(crate) dust: Vec4,
    pub(crate) mud: Vec4,
    /// The colour of that mud's soil when it is wet, linear, times `mud.w`.
    pub(crate) wet_mud: Vec3,
}

/// The soil at world XZ `at`, the one answer to its colour, dry and wet, how wet it is and how much sticks:
/// a track digs under what the day's weather wets, so of each ground there the share that lies dry in this season
/// ([`Pack::lies_wet`]) gives its dust as readily as a blast lifts it, the wet share its mud as well as it
/// sticks.
pub(crate) fn soil(table: &GroundTypes, painted: &PrintDepths, at: Vec2) -> Soil {
    let weights = painted.ground_weights(at).to_array();
    let mut soil = Soil {
        dust: Vec4::ZERO,
        mud: Vec4::ZERO,
        wet_mud: Vec3::ZERO,
    };
    for ((ground, pack), share) in (slot_grounds(table).into_iter())
        .zip(surface().packs())
        .zip(weights)
    {
        let bare = ground.dust.soil();
        let colour = bare.albedo.extend(1.0);
        let mud = colour * (share * ground.sticks.value * pack.lies_wet);
        soil.dust += colour * (share * ground.dust.erodibility.value * (1.0 - pack.lies_wet));
        soil.mud += mud;
        soil.wet_mud += mud.truncate() * bare.damp_albedo;
    }
    soil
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

/// The mean linear albedo of the played map's soils of print weights `weights`, as damp as they hold the water.
fn soil_from_afar(params: &TerrainBlendParams, weights: Vec4) -> Vec3 {
    let dry: Vec3 = (surface().packs().iter().zip(weights.to_array()))
        .map(|(pack, weight)| pack.albedo * weight)
        .sum();
    dry * damp_gain(params, weights, wetness_of(params, weights))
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
        soil_from_afar(&self.params, weights)
    }

    /// The linear albedo of the ground that grows straw. Asked where some stands, so a pack grows it.
    pub(crate) fn under_straw(&self) -> Vec3 {
        let growing = self.params.tufted;
        self.albedo(growing / growing.element_sum())
    }
}

/// How much of ground of print weights `weights` grows straw, 0..=1, from the material's own lanes.
pub(crate) fn grown(params: &TerrainBlendParams, weights: Vec4) -> f32 {
    pattern_share(params, weights.dot(params.tufted))
}

/// How far a pattern shows, 0..=1, on ground of which the packs that wear it are the share `worn`:
/// `terrain_blend.wesl`'s `pattern_share`, there of what shows of the packs.
fn pattern_share(params: &TerrainBlendParams, worn: f32) -> f32 {
    let [start, whole] = params.pattern.xy().to_array();
    let along = ((worn - start) / (whole - start)).clamp(0.0, 1.0);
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

/// What each slice of `surface`'s arrays is cut from, in slot order: a pack; if its scan is evened first, the
/// metres it spans and the two numbers of that; and whether the tufts that lie flat are drawn into it.
fn slices(surface: &TerrainSurface) -> [String; 4] {
    surface.packs().map(|pack| {
        let evened = match pack.scan {
            Scan::AsTaken => String::new(),
            Scan::Evened { over_m, within } => {
                format!(
                    ":evened:{:?}:{:?}:{:?}",
                    pack.authored_m, over_m.0.0, within.0.0
                )
            }
        };
        let tufts = match pack.pattern {
            Pattern::Tufts { .. } => ":tufts",
            Pattern::Plain | Pattern::Furrows { .. } | Pattern::Toned => "",
        };
        format!("{}{evened}{tufts}", pack.pack)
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
/// home of every number the blend law uses. What each lane means is said in the shader, whose block has the same
/// lanes in the same order.
#[derive(ShaderType, Reflect, Debug, Clone, Default)]
pub(crate) struct TerrainBlendParams {
    pub pack_uv_scale: Vec4,
    /// Carries the map's extent AND the row order its mask image was exported in (a `-Z` image has a
    /// negative `y`), so the mask lands on the terrain the author painted it for.
    pub mask_map: Vec4,
    pub blend_law: Vec4,
    pub blend_tufts: Vec4,
    pub patches: Vec4,
    pub wide_tint: Vec4,
    pub pack_tint: [Vec4; 4],
    pub pack_occlusion: Vec4,
    pub print_softness: Vec4,
    pub print_cap: Vec4,
    pub print_albedo: Vec4,
    pub print_roughness: Vec4,
    /// [`crate::track_prints::near_params`], rewritten when the window moves.
    pub print_near: Vec4,
    pub print_world: Vec4,
    pub print_law: Vec4,
    pub print_store: Vec4,
    pub print_relief: Vec4,
    pub wetness: Vec4,
    pub damp_albedo: Vec4,
    pub ploughed: Vec4,
    pub tufted: Vec4,
    pub toned: Vec4,
    pub snow_left: Vec4,
    pub pattern: Vec4,
    pub furrow: Vec4,
    pub clod_sizes: Vec4,
    pub clod_shape: Vec4,
    pub clod_gaps: Vec4,
    pub clod_light: Vec4,
    pub churned_sizes: Vec4,
    pub churned_shape: Vec4,
    pub churned_shares: Vec4,
    pub churned_rut: Vec4,
    pub churned_far: Vec4,
    pub churned_light: Vec4,
    pub churned_dark: Vec4,
    pub churned_water: Vec4,
    pub churned_shine: Vec4,
    pub churned_edge: Vec4,
    pub wet: Vec4,
    pub wet_low: Vec4,
    pub runoff: Vec4,
    pub pool: Vec4,
    pub pool_fill: Vec4,
    pub snow: Vec4,
    pub snow_keeps: Vec4,
    pub snow_patches: Vec4,
    pub snow_fray: Vec4,
    pub snow_edge: Vec4,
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
    /// How the ground is worked, laid like the mask ([`worked_asset`]). The shader loads one texel of the way of
    /// the furrows, since an angle between two fields' would be neither's, and reads how churned a place is
    /// through the mask's sampler.
    #[texture(111)]
    pub worked: Handle<Image>,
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
    /// What the tanks near leave of the sky's light ([`crate::contact_shade`]).
    #[storage(152, read_only)]
    pub contact_table: Handle<ShaderBuffer>,
    #[texture(153, dimension = "3d")]
    pub contact_blocks: Handle<Image>,
    #[storage(155, read_only)]
    pub contact_grid: Handle<ShaderBuffer>,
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
            worked: default(),
            straw: default(),
            straw_lanes: default(),
            terrain_shadow_field: None,
            terrain_shadow: default(),
            contact_table: default(),
            contact_blocks: default(),
            contact_grid: default(),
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
    /// Defines `TERRAIN_NO_CHURNED`: the roads and yards wear their pack alone, and end where the mask says.
    pub churned: bool,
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
                (ablate.churned, "TERRAIN_NO_CHURNED"),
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

/// The picture of how the played map's ground is worked, as the asset server names it, over the map's square in
/// the mask's row order. Red: the line ACROSS a field's furrows as an angle, 0 to 180 degrees from +X toward
/// +Z as 0 to 1. Green: how far wheels and feet have churned the pale earth, 1 on a road's bed.
/// `scripts/map/build_map.py` writes it.
pub(crate) fn worked_asset() -> String {
    crate::map::derived_asset("worked.png")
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

    let churned = &look.churned;
    params.churned_sizes = Vec4::new(
        1.0 / churned.spots_m.0.0,
        1.0 / churned.heaps_m.0.0,
        1.0 / churned.lumps_m.0.0,
        1.0 / churned.crumbs_m.0.0,
    );
    params.churned_shape = Vec4::new(
        churned.lump_height_m.0.0,
        churned.heap_height_m.0.0,
        churned.bends_m.0[0].0,
        churned.bends_m.0[1].0,
    );
    let banks = churned.banks_deg.0;
    params.churned_shares = Vec4::new(
        churned.crumbs.0.0,
        churned.heaps.0.0,
        banks.low.to_radians().sin(),
        banks.high.to_radians().sin(),
    );
    let gone = churned.lumps_gone.0;
    params.churned_rut = Vec4::new(
        churned.fallen.0.0,
        gone.low,
        gone.high,
        churned.least_lumps.0.0,
    );
    params.churned_far = Vec4::new(
        churned.far.trodden.0.0,
        churned.far.ruts.0.0,
        churned.far.most.0.0,
        0.0,
    );
    let light = &churned.light;
    params.churned_light = Vec4::new(
        light.swing.0.0,
        light.by_height.0.0,
        light.by_crevice.0.0,
        light.smears.0.0,
    );
    params.churned_dark = pair(light.gaps.0, [light.gaps_dark.0.0, light.lumps_dark.0.0]);
    let wet = &churned.water;
    params.churned_water = Vec4::new(
        wet.rut_gain.0.0,
        wet.rut_level.0.0,
        wet.lump_gain.0.0,
        wet.patches.0.0,
    );
    params.churned_shine = pair(
        wet.shines_from.0,
        [wet.shine_roughness.0.0, churned.fresh_kpa.0.0],
    );
    let [coarse, fine] = churned.edge_m.0;
    params.churned_edge = Vec4::new(
        1.0 / coarse.0,
        1.0 / fine.0,
        churned.frays.0.0,
        look.snow.slush.0.0,
    );

    let water = &look.water;
    params.damp_albedo = lane(&|pack| pack.damp_albedo);
    params.wet = Vec4::new(
        water.track_gain.0.0,
        water.damp_roughness.0.0,
        water.clod_gain.0.0,
        0.0,
    );
    params.wet_low = Vec4::new(
        water.narrow_gain.0.0,
        water.small_gain.0.0,
        water.crevice_gain.0.0,
        water.trough_gain.0.0,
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
    params.snow_patches = Vec4::new(
        snow.wide.0.0,
        snow.narrow.0.0,
        -snow.small.0.0,
        1.0 / snow.trodden.0.0,
    );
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

/// The bearing (kPa) under which the ground's material takes a print in churned mud for a tank's own.
#[cfg(test)]
pub(crate) fn fresh_print_kpa() -> f32 {
    GroundLook::shipped().churned.fresh_kpa.0.0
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
    use crate::vfx::gpu_layout_tests::{shader, typed_lanes, wgsl_lanes};

    /// A PLACE IS A MIX OF GROUNDS, and a tank takes up of each by its share, in its own colour, dry and
    /// wet, never more than it can carry, whatever today's weather: the shader reads the amount as a share.
    /// Mutants: the strongest ground alone, which turns a tank's colour at once as it crosses a border; one damp
    /// share for all, or the mean share on the mean colour, either of which draws a wet mix paler than both its
    /// soils; the wetness that stands on the ground, which leaves a tank clean on a dry day.
    #[test]
    fn a_tank_takes_up_each_ground_by_its_share() {
        // Fixture: a damp share of its own for each ground.
        let mut table = GroundTypes::load_shipped();
        for (nth, ground) in table.types.values_mut().enumerate() {
            ground.dust.damp_albedo.value = 0.15 * (nth + 1) as f32;
        }
        let on = |mask| soil(&table, &PrintDepths::painted_everywhere(mask), Vec2::ZERO);
        let whole = [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z].map(on);
        for one in whole {
            assert!(one.mud.w > 0.0, "{one:?}");
            assert!(
                one.dust.w >= 0.0 && one.dust.w + one.mud.w <= 1.0,
                "{one:?}"
            );
        }
        // Fixture: a share an 8-bit mask holds whole.
        let mixed = on(Vec3::X * 0.6);
        for lies in [|soil: Soil| soil.dust, |soil: Soil| soil.mud] {
            let shares = lies(whole[0]) * 0.4 + lies(whole[1]) * 0.6;
            assert!(lies(mixed).distance(shares) < 1e-6, "{mixed:?}");
        }
        let wet = whole[0].wet_mud * 0.4 + whole[1].wet_mud * 0.6;
        assert!(mixed.wet_mud.distance(wet) < 1e-6, "{mixed:?}");
        for (one, ground) in whole.into_iter().zip(slot_grounds(&table)) {
            let own = one.mud.truncate() * ground.dust.soil().damp_albedo;
            assert!(one.wet_mud.distance(own) < 1e-6, "{one:?}");
        }
    }

    /// The shader reads the lanes the game writes. Nothing else holds the two declarations together: a
    /// lane added, dropped or moved on one side alone turns every later one into another. Mutant: two
    /// lanes swapped in the shader.
    #[test]
    fn the_shader_reads_the_lanes_the_game_writes() {
        let read = wgsl_lanes(&shader("terrain_blend.wesl"), "TerrainBlendParams");
        assert_eq!(typed_lanes::<TerrainBlendParams>(), read);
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
    /// a pack swapped, moved, left out or added since the last cut is refused, as is one that was evened
    /// otherwise or grew no straw then. FIXTURE DATA: four packs of 10 m, the first evened and grown over.
    #[test]
    fn pictures_cut_from_other_packs_are_refused() {
        check_cut(&crate::map::tests::shipped_assets());

        let evened =
            r#"(Evened(over_m: (0.1, Taste("fixture")), within: (0.5, Taste("fixture"))),"#;
        let text =
            crate::terrain_surface::tests::grown_over_text().replacen("(AsTaken,", evened, 1);
        let surface = crate::terrain_surface::tests::parsed(&text).expect("the fixture surface");
        let slices = slices(&surface);
        let base = "base:evened:10.0:0.1:0.5:tufts";
        let cut = |base: &str, layers: &str| cut_from(&format!("{base}\n{layers}"), &slices);
        assert_eq!(cut(base, "red\ngreen\nblue\n"), Ok(()));
        assert!(cut_from("", &slices).is_err());
        for layers in [
            "red\ngreen\ngrey\n",
            "green\nred\nblue\n",
            "red\ngreen\n",
            "red\ngreen\nblue\ngrey\n",
        ] {
            assert!(cut(base, layers).is_err(), "{layers:?}");
        }
        for base in [
            "base:evened:10.0:0.1:0.5",
            "base:tufts",
            "base:evened:9.0:0.1:0.5:tufts",
            "base:evened:10.0:0.2:0.5:tufts",
            "base:evened:10.0:0.1:0.0:tufts",
        ] {
            assert!(cut(base, "red\ngreen\nblue\n").is_err(), "{base:?}");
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
