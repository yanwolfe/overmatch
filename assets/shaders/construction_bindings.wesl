import constants::MATERIAL_BIND_GROUP;

// What the constructions' material (`src/construction_surface.rs`, `Surface`) binds for every pass:
// the main pass reads all of it, the prepass what a twig needs (`construction_twigs.wesl`), and a
// shader may declare a binding once. The hole table, the table of a pressed piece and the terrain shadow are
// declared beside what reads them (`construction_holes.wesl`, `construction_pressed.wesl`, `terrain_shadow.wesl`).

// The most layers and sheets there may be: `LAYERS_MAX` in `src/construction_surface.rs`.
const LAYERS_MAX: u32 = 16u;

// The most washes of all of them: `WASHES_MAX` in `src/construction_surface.rs`.
const WASHES_MAX: u32 = 64u;

// How a layer wears where it is not laid alike all over: `Wear::code` in `src/construction_surface.rs`.
const MENDED: u32 = 1u;
const LIMED: u32 = 2u;

// A surface the constructions wear.
struct LayerParams {
    // Its picture's repeats per metre.
    per_m: f32,
    // `MENDED` (`construction_mends.wesl`), `LIMED` (`construction_coat.wesl`) or neither.
    wear: u32,
    // A sheet's, which brings no picture of it.
    roughness: f32,
    // Where its washes begin among all, and how many they are: a construction wears one by its number.
    washes_from: u32,
    washes: u32,
    // How a break in its matter is drawn: (mortar linear rgb, joint width m, zero without units), (courses
    // per m, a bed joint's height m, heads per m, leaves per m), (stagger per course in units, unused).
    breaks: array<vec4<f32>, 3>,
}

// What one construction wears of a layer.
struct Wash {
    // What its picture's linear albedo is multiplied by.
    colour: vec3<f32>,
    // How long ago it was limed, from this spring's at 0 to the oldest at 1.
    age: f32,
    // The same as `colour`, on a limed wall's plinth, or where a roof is mended.
    other: vec3<f32>,
    // The height of a course of what it is mended with, m.
    course_m: f32,
}

struct SurfaceParams {
    // The coverage from which a sample of a twig is kept, and the level of its picture from which on that
    // holds a share instead; 0 on a material no twig wears.
    twig_cutoff: f32,
    twig_far_level: u32,
    // How far a twig's lit normal leans from the eye to the sky, to one unit towards the eye.
    twig_lean: f32,
    twig_roughness: f32,
    // 1 where the standard half holds a kind's own bark, over wood that `construction_wood.wesl` draws.
    barked: u32,
    // That wood where it is bared, as `assets/vfx/presentation.ron` has it by the same names.
    wood_roughness: f32,
    fibre_m: f32,
    fibre_run_m: f32,
    fibre_shade: f32,
    fibre_relief: f32,
    finer_run: f32,
    finer_wide: f32,
    finer_counts: f32,
    stave_size: f32,
    stave_relief: f32,
    groove_shade: f32,
    darkest: f32,
    // The linear colour of that wood.
    wood: vec3<f32>,
    // 1 on a piece that a sole has pressed (`construction_pressed.wesl`).
    pressed: u32,
    // How far across the bark's picture rods lie side by side, m, and how wide each is; 0 where it shows none.
    rods: vec2<f32>,
    // How a coat comes off, as `construction_coat` in `assets/vfx/presentation.ron` has it, its runs' width and
    // length in one.
    coat_patch_m: f32,
    coat_ragged_m: f32,
    coat_ragged: f32,
    coat_corner_m: f32,
    coat_corner: f32,
    coat_foot_m: f32,
    coat_foot: f32,
    coat_soiled: f32,
    coat_run_m: vec2<f32>,
    coat_runs: f32,
    coat_rim: f32,
    coat_rim_shade: f32,
    coat_damp_m: f32,
    coat_damp_apart: f32,
    coat_damp_roughness: f32,
    coat_age: f32,
    coat_bared: f32,
    coat_plinth_m: f32,
    coat_plinth_apart: f32,
    coat_plinth_waver_m: f32,
    coat_splash_m: f32,
    coat_drop_m: f32,
    coat_drops: f32,
    coat_clumps: f32,
    // How far from a hole's edge a coat comes off, by the two-thirds power of the hole's radius.
    coat_struck: f32,
    // How matter gives about a hole (`construction_torn.wesl`), as `construction_holes` there has it.
    broken_share: f32,
    broken_m: f32,
    chipped_m: f32,
    bedded_share: f32,
    unit_apart: f32,
    chips: f32,
    chip_m: f32,
    splinter_long: f32,
    splinter_longer_m: f32,
    splinter_m: vec2<f32>,
    stripped: f32,
    splinter_strays: f32,
    splinter_strays_m: f32,
    bed_steep: f32,
    // The sizes the tone of broken masonry varies in, a metre, and how far each goes (`crumbs.ron`).
    grains_per_m: vec3<f32>,
    grains: vec3<f32>,
    coat_soil: vec3<f32>,
    coat_damp: vec3<f32>,
    coat_splash: vec3<f32>,
    // Where roofs are mended, as `construction_mends` there has it.
    mend_every_m: vec2<f32>,
    mend_share: f32,
    mend_least: f32,
    mend_ragged_m: f32,
    // Where the sheets begin in `layers`.
    sheets_from: u32,
    // The arrays' layers in their order, then the sheets; empty past the last.
    layers: array<LayerParams, LAYERS_MAX>,
    // Those of each, one after the other; empty past the last.
    washes: array<Wash, WASHES_MAX>,
}

@group(MATERIAL_BIND_GROUP) @binding(100) var<uniform> surface: SurfaceParams;
@group(MATERIAL_BIND_GROUP) @binding(101) var layer_albedo: texture_2d_array<f32>;
@group(MATERIAL_BIND_GROUP) @binding(102) var surface_sampler: sampler;
@group(MATERIAL_BIND_GROUP) @binding(103) var layer_normal: texture_2d_array<f32>;
@group(MATERIAL_BIND_GROUP) @binding(104) var layer_arm: texture_2d_array<f32>;
// One channel of coverage, the picture of a kind that holds twigs, read by `construction_twigs.wesl`
// alone.
@group(MATERIAL_BIND_GROUP) @binding(106) var twig_picture: texture_2d<f32>;
// The pictures made for props, a slice a sheet.
@group(MATERIAL_BIND_GROUP) @binding(108) var sheet_albedo: texture_2d_array<f32>;
@group(MATERIAL_BIND_GROUP) @binding(109) var sheet_normal: texture_2d_array<f32>;

// What a face shows, out of UV1.x (`Shown` in `src/construction_surface.rs`).
struct Shown {
    // The layer or sheet on it, and that of the matter under it: one on a face without a coat.
    coat: u32,
    bare: u32,
    // At most one holds: a break in that matter, a kind's own bark, a kite of its twigs.
    is_break: bool,
    is_bark: bool,
    is_twig: bool,
}

// What the construction `number` wears of `layer`.
fn wash_of(layer: u32, number: u32) -> Wash {
    return surface.washes[surface.layers[layer].washes_from + number % surface.layers[layer].washes];
}

fn shown_of(code: f32) -> Shown {
    let whole = u32(round(code));
    let layers = whole % (LAYERS_MAX * LAYERS_MAX);
    let sort = whole / (LAYERS_MAX * LAYERS_MAX);
    return Shown(layers % LAYERS_MAX, layers / LAYERS_MAX, sort == 1u, sort == 2u, sort == 3u);
}
