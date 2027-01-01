import constants::MATERIAL_BIND_GROUP;

// The ground's surface blend: four packs mixed by the map's mask into the albedo, normal, occlusion
// and roughness that bevy's standard PBR lighting takes. The CPU half and every constant this reads
// out of `blend.blend_law` live in `src/terrain_blend.rs`; the blend law itself lives here.
//
// DERIVATIVES ARE TAKEN ONCE, UP FRONT. A pack whose weight is zero is not sampled, and that
// branch is not uniform across the quad — so every pack fetch is `textureSampleGrad` with
// gradients computed outside the branch. `textureSample`'s implicit derivatives are undefined
// under non-uniform control flow and would cost the skip its licence. The prints' near store has
// one level and is read only near the eye, by `textureLoad` and `textureSampleLevel`, which need
// none — the only kinds of read its loops may make.
//
// TRACK PRINTS (`src/track_prints.rs`, cosmetic terrain marks). Each pack names a ground type
// (`src/ground_types.rs`), and the prints' depth reads the ground by the map's PAINTED weights
// (`print_weights`), which the CPU reproduces for the belt sink. A near-store texel holds the shoe's
// reach there (R: one less its clearance over the sole, over the clearance an empty R stands for)
// and the pressure its link bore (G: the laying tank's, times how far into its press the link is,
// nonzero exactly on a footprint); its depth is the sole's sinkage, the ground's
// `softness × pressure` capped, less that clearance (`texel_sunk`), and between texels the
// depths are filtered, never the channels (`sunk_at`). Hard ground, softness zero, takes no depth.
// The world layer's trodden coverage darkens and roughens everywhere; inside the near store's
// window the depth's gradient bends the normal, and up to the player's relief distance the view
// ray is marched into the depth (parallax), and from where it lands toward the sun (the rut's
// self-shadow). Both offset the UV and the world position BEFORE the standard PBR input is built,
// so the picture and its lighting shift together.
//
// THE GROUND'S LOOK is laid over the blended packs in this order: the patches and the straw, the furrows,
// the prints, the water (`wet_ground`), the last snow (`snowy_ground`), and over them the straw that no tuft
// stands for (`far_straw.wesl`). Each reads the ground by what SHOWS of the packs there, once they have met by
// their height. The painted weights run from one ground to the next over metres, and a look laid by them
// would lie past the edge that the packs make. All of it is looks: no grip reads it. A pattern finer than the
// pixels fades to its own mean (`shown`), so a field keeps its colour from near to far, and a pack's
// picture fades to its mean before its repeat reads as a grid (`coarseness`). The relief a pack's
// picture has of its own, its crevices, breaks the edges of the straw and the snow; it counts from the
// pack's mean, which is what the mips leave of it from afar.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types,
    mesh_view_bindings as view_bindings,
};
import super::contact::{ground_open, under_sky};
import super::far_straw::{Sighting, closing, painted_straw};
import super::noise::{lumps_at, noise_at};
import super::straw::{StrawLanes, picture_tone};
import super::terrain_shadow::visibility;

@group(MATERIAL_BIND_GROUP) @binding(113) var<uniform> straw_lanes: StrawLanes;

// Where a lane is told by its name in `assets/terrain/ground_look.ron` alone, that file says what it means.
struct TerrainBlendParams {
    // Per slot (x the base, yzw the layers), the pack's UV multiplier over the mesh's own UV.
    pack_uv_scale: vec4<f32>,
    // World XZ to mask UV: uv = world.xz * xy + zw.
    mask_map: vec4<f32>,
    // x: AO bias, y: blend window, z: skip threshold, w: the mesh's UV per world metre.
    blend_law: vec4<f32>,
    // Of a pack that grows straw, x: `tufts_hold`, y: `frays`, z: 1 over `fray_m`. w: unused.
    blend_tufts: vec4<f32>,
    // The patches of noise (`patches_at`), periods per metre: x: the wide, y: the narrow, z: the small.
    // w: unused.
    patches: vec4<f32>,
    // xyz: `wide_gain`, w: `narrow_gain`.
    wide_tint: vec4<f32>,
    // xyz: each slot's albedo multiplier, linear. w: unused.
    pack_tint: array<vec4<f32>, SLOTS>,
    // Per slot, the mean of the pack's occlusion.
    pack_occlusion: vec4<f32>,
    // Per slot (x the base, yzw the layers), the ground type each pack names: the sole's sinkage per
    // kPa of ground pressure (m, zero on hard ground), sinkage cap (m), albedo gain, roughness gain.
    print_softness: vec4<f32>,
    print_cap: vec4<f32>,
    print_albedo: vec4<f32>,
    print_roughness: vec4<f32>,
    // The near store: xy its window's low corner (world XZ, m), z its side (m), w its texel (m).
    print_near: vec4<f32>,
    // World XZ to world-layer UV: uv = world.xz * xy + zw.
    print_world: vec4<f32>,
    // x: the ground pressure (kPa) a full G channel stands for, y: window fade (m), z/w: pixels per
    // texel at which the near normal is gone / whole.
    print_law: vec4<f32>,
    // x: the clearance over a sole (m) an empty R channel stands for. yzw: unused.
    print_store: vec4<f32>,
    // x: relief level (0 lighting only, 1 parallax, 2 parallax and the sun's shadow), y: the
    // distance relief reaches (m), z: the distance it fades to lighting only over (m).
    print_relief: vec4<f32>,
    // Per slot: how wet the ground is today, 0..1, and what is left of its albedo when it is soaked.
    wetness: vec4<f32>,
    damp_albedo: vec4<f32>,
    // Per slot: 1 where the pack is ploughed, 1 where it grows straw, 1 where it wears the tone of the straw's
    // picture, and how much snow is left on it.
    ploughed: vec4<f32>,
    tufted: vec4<f32>,
    toned: vec4<f32>,
    snow_left: vec4<f32>,
    // xy: `share`, z: `tone_crevices`. w: unused.
    pattern: vec4<f32>,
    // x: furrows per metre, y: `slope`, z: `bend`. w: unused.
    furrow: vec4<f32>,
    // The ploughed pack's clods (`terrain_surface::Clods`). xy: the large and the small ones per metre, zw: the
    // share of each in how high a place stands.
    clod_sizes: vec4<f32>,
    // x: `rounding`, y: the mean height that makes, z: `height_m`. w: unused.
    clod_shape: vec4<f32>,
    // xy: `gaps`, z: `gaps_dark`. w: unused.
    clod_gaps: vec4<f32>,
    // The light and dark of that ground. x: `swing`, y: `clods`, z: `crevices`, w: `furrows`.
    clod_light: vec4<f32>,
    // Churned mud (`look::Churned`). Periods per metre, x: of the `spots`, y: `heaps`, z: `lumps`, w: `crumbs`.
    churned_sizes: vec4<f32>,
    // x: `lump_height_m`, y: `heap_height_m`, zw: `bends_m`.
    churned_shape: vec4<f32>,
    // How much of how high a place stands is x: the crumbs', y: the heaps', the lumps' being 1. zw: the sines of
    // `banks_deg`.
    churned_shares: vec4<f32>,
    // x: `fallen`, yz: `lumps_gone`, w: `least_lumps`.
    churned_rut: vec4<f32>,
    // How deep a rut lies out of the near store. x: of what is trodden round about, y: of what more is here, z: the
    // most. w: unused.
    churned_far: vec4<f32>,
    // x: `swing`, y: `by_height`, z: `by_crevice`, w: `smears`.
    churned_light: vec4<f32>,
    // xy: `gaps`, z: `gaps_dark`, w: `lumps_dark`.
    churned_dark: vec4<f32>,
    // x: `rut_gain`, y: `rut_level`, z: `lump_gain`, w: `patches`.
    churned_water: vec4<f32>,
    // xy: `shines_from`, z: `shine_roughness`, w: `fresh_kpa`.
    churned_shine: vec4<f32>,
    // The two noises by which bare earth strays (`strayed`), xy: periods per metre, z: how far. w: the snow's `slush`.
    churned_edge: vec4<f32>,
    // x: `track_gain`, y: `damp_roughness`, z: `clod_gain`. w: unused.
    wet: vec4<f32>,
    // x: `narrow_gain`, y: `small_gain`, z: `crevice_gain`, w: `trough_gain`.
    wet_low: vec4<f32>,
    // The sines xy: of `runs_off_deg`, zw: of `pools_level_deg`.
    runoff: vec4<f32>,
    // rgb: `pool_albedo`, w: `pool_roughness`.
    pool: vec4<f32>,
    // xy: `pools_from`, z: `soil_reflectance`, w: the water's `reflectance`.
    pool_fill: vec4<f32>,
    // The snow's, from here on. rgb: `albedo`, w: `roughness`.
    snow: vec4<f32>,
    // x: `north`, y: `hollows`, z: `troughs`, w: `crevices`.
    snow_keeps: vec4<f32>,
    // The patches', in their order: `wide`, `narrow` and `small`, the last below 0: the straw's tufts'.
    // w: 1 over `trodden`.
    snow_patches: vec4<f32>,
    // xyz: how much of `fray` each size of that noise has, from the coarsest on, w: the coarsest's periods
    // per metre.
    snow_fray: vec4<f32>,
    // x: `edge`, y: `buries`, z: how many times finer each size of the fray is than the one before it,
    // w: `furrow_north`.
    snow_edge: vec4<f32>,
    // The crevices in a ploughed pack's picture, per slot: the variance they add to what keeps snow, and the
    // width of a pixel (m) that leaves half of it to see. Where nothing is ploughed, no variance and a width
    // above 0.
    crevices: vec4<f32>,
    crevices_m: vec4<f32>,
}

@group(MATERIAL_BIND_GROUP) @binding(100) var<uniform> blend: TerrainBlendParams;
@group(MATERIAL_BIND_GROUP) @binding(101) var pack_albedo_texture: texture_2d_array<f32>;
@group(MATERIAL_BIND_GROUP) @binding(102) var pack_albedo_sampler: sampler;
@group(MATERIAL_BIND_GROUP) @binding(103) var pack_normal_texture: texture_2d_array<f32>;
@group(MATERIAL_BIND_GROUP) @binding(104) var pack_normal_sampler: sampler;
@group(MATERIAL_BIND_GROUP) @binding(105) var pack_arm_texture: texture_2d_array<f32>;
@group(MATERIAL_BIND_GROUP) @binding(106) var pack_arm_sampler: sampler;
// RGB: the painted weight of each layer. A: the land's hollows (`hollow_of`).
@group(MATERIAL_BIND_GROUP) @binding(107) var masks_texture: texture_2d<f32>;
@group(MATERIAL_BIND_GROUP) @binding(108) var masks_sampler: sampler;
// The prints' stores. No samplers of their own: the near store wraps, so it is read through the
// pack albedo's repeating sampler; the world layer is stretched once, like the mask, and read
// through the mask's.
@group(MATERIAL_BIND_GROUP) @binding(109) var print_near_texture: texture_2d<f32>;
@group(MATERIAL_BIND_GROUP) @binding(110) var print_world_texture: texture_2d<f32>;
// How the ground is worked, laid like the mask. R: the line across each field's furrows, as an angle: 0 to 180
// degrees from +X toward +Z as 0 to 1, read with `textureLoad`, so no two fields' angles are ever mixed. G: how
// far wheels and feet have churned the pale earth, 0..1, read through the mask's sampler.
@group(MATERIAL_BIND_GROUP) @binding(111) var worked_texture: texture_2d<f32>;
// Last year's straw, laid like the mask and read through its sampler. The share of a place under R: tall
// tufts, A: short ones. G: the tall ones' height, over the map's tallest. B: the tone of the ground, 1 at 128.
@group(MATERIAL_BIND_GROUP) @binding(112) var straw_texture: texture_2d<f32>;

// The packs: the base, then a layer for each of the mask's three channels. A pack's slot is its slice
// in the arrays.
const SLOTS: u32 = 4u;

const PI: f32 = 3.14159265;
// The variance of `patch_noise` over its range of -1 to 1 (DERIVED: a corner's 1/3, times the 0.743
// that the smoothstep between two corners leaves of it, once for each axis).
const PATCH_VARIANCE: f32 = 0.184;

// How finely a pack's picture is drawn far off. It stands for soil that does not repeat, so its repeat
// is the sampling's and not the ground's, and a hill of repeats reads as a grid of dots. Resolution, by
// eye on packs of 2 m: the pixels a repeat spans when it starts to fade to its mean and when it has
// faded, and how many times as coarsely as the pixels it is read then: as if it spanned under 2. Never
// dearer: the same samples, of a smaller mip.
const REPEAT_WHOLE_PX: f32 = 50.0;
const REPEAT_GONE_PX: f32 = 14.0;
const REPEAT_GONE_COARSENESS: f32 = 8.0;

// The near store's G (the pressure a link bore, over its full scale) that reads as wholly trodden.
// Resolution: G is nonzero exactly on a footprint, and a link bears at least its first press step
// of its tank's pressure, far above the 4 kPa this gain whole-reads, so the near footprint is the
// set of texels a sole bore, as the world layer counts it, and its edge is the bilinear crossing of
// one texel.
const FOOTPRINT_GAIN: f32 = 255.0 / 4.0;
// The parallax march's step limits. ASSUMED minimum; the maximum covers the deepest cap the
// ground table admits, the near store's 255 mm clearance span, which at PARALLAX_MIN_DOWN spans at
// most 5.1 m, or 218 half-texel steps (DERIVED).
const PARALLAX_STEPS_MIN: f32 = 4.0;
const PARALLAX_STEPS_MAX: f32 = 256.0;
// The least depth per unit of view ray the march accepts: views flatter than about 3° to the ground
// march as if at 3°. ASSUMED.
const PARALLAX_MIN_DOWN: f32 = 0.05;
// The sun march's steps, from where the view ray lands up out of the rut toward the sun. ASSUMED,
// within the approaches note's 4–8.
const SUN_STEPS: u32 = 6u;
// How deep (as a share of the landing depth, m at least) the ground must stand over the sun ray to
// shade it fully: the shadow's soft edge. ASSUMED.
const SUN_SOFTNESS_SHARE: f32 = 0.25;
const SUN_SOFTNESS_MIN_M: f32 = 0.003;
// The sun lower than this over the ground's own plane (its sine) casts no rut shadow: the plane's
// own lighting already has it dark. ASSUMED.
const SUN_MIN_SINE: f32 = 0.02;

// The noise at `p` alone, in -1..1.
fn patch_noise(p: vec2<f32>) -> f32 {
    return noise_at(p).x;
}

// How much of a pattern is drawn where a pixel spans `periods` of it: the whole to a quarter, none
// from a half on, where the pixels could no longer follow it and it would crawl. What is not drawn is
// the pattern's mean.
fn shown(periods: f32) -> f32 {
    return 1.0 - smoothstep(0.25, 0.5, periods);
}

// How many times as coarsely as its pixels a pack is read, where a pixel's short side spans `repeats` of
// it: 1 near by, so nothing near changes.
fn coarseness(repeats: f32) -> f32 {
    return mix(1.0, REPEAT_GONE_COARSENESS,
        smoothstep(1.0 / REPEAT_WHOLE_PX, 1.0 / REPEAT_GONE_PX, repeats));
}

// How wide a pixel is on the ground, m, `ddx`/`ddy` the screen derivatives of its world XZ: the side of a
// square of its footprint's AREA, not its long axis. At a low view a pixel stretches far along the ground
// and stays narrow across it, and the long axis would fade a print 10 m off and leave a patch of snow at
// 40 m no edge but a smear.
fn pixel_size(ddx: vec2<f32>, ddy: vec2<f32>) -> f32 {
    return sqrt(abs(ddx.x * ddy.y - ddx.y * ddy.x));
}

// The noise the ground's look is broken by at one place. `Patches()` is none.
struct Patches {
    // The wide, the narrow and the small one, each in -1..1 and faded to 0, its mean.
    value: vec3<f32>,
    // The variance of each that is too fine to draw.
    lost: vec3<f32>,
}

// The patches at world XZ `p`, where a pixel is `pixel_m` wide (`pixel_size`), on ground that has `straw`
// of it (0..1): there the straw's own tufts are what is small. The small one is not computed where it would
// not show.
fn patches_at(p: vec2<f32>, pixel_m: f32, straw: f32) -> Patches {
    let spanned = pixel_m * blend.patches.xyz;
    let left = vec3(1.0, 1.0, 1.0 - straw);
    let drawn = left * vec3(shown(spanned.x), shown(spanned.y), shown(spanned.z));
    var value = vec3(patch_noise(p * blend.patches.x), patch_noise(p * blend.patches.y), 0.0);
    if drawn.z > 0.0 {
        value.z = patch_noise(p * blend.patches.z);
    }
    return Patches(value * drawn, PATCH_VARIANCE * (left * left - drawn * drawn));
}

// How far a place lies in a hollow of the land, from what the mask's fourth channel holds there: -1 on a
// ridge to 1 in a ditch or at the foot of a bank, 0 on an even slope. `terrain_blend::hollows` measures it.
fn hollow_of(stored: f32) -> f32 {
    return (stored * 255.0 - 128.0) / 127.0;
}

// How whole a pattern is where its ground has `share` of the place.
fn pattern_share(share: f32) -> f32 {
    return smoothstep(blend.pattern.x, blend.pattern.y, share);
}

// Last year's straw at one place. `Straw()` is none.
struct Straw {
    // How much of the place grows it, 0..1.
    grown: f32,
    // The share of that under tufts, tall or short.
    tufts: f32,
}

// The albedo gain of ground of `tone` in a `crevice` of it. A spot of the picture is over a metre wide and
// its edge a smooth ramp, which alone reads as a stain. So the further its tone is from 1, dark or pale, the
// darker its crevices are and the lighter what stands clear of them: a spot is coarser ground, and its edge
// follows the clods. A crevice is 0 on the mean, so the mean gain is the tone (DERIVED: within 4 % of it for tones
// of 0.4 to 2 on the shipped loess and grass, where a pixel spans 4 mm or more).
fn tone_gain(tone: f32, crevice: f32) -> f32 {
    let coarse = abs(tone - 1.0) / max(tone, 1.0);
    return tone * (1.0 - coarse * clamp(blend.pattern.z * crevice, -1.0, 1.0));
}

// Resolution, by eye: how the second copy of the mat's picture hides the repeat of the first. The cosine and the
// sine of its turn against it, 72 degrees, how far it is moved, in repeats, the periods per metre of the noise by
// which the two take turns, and how near to 0 that noise is where both are seen.
const COPY_TURN: vec2<f32> = vec2(0.309, 0.951);
const COPY_MOVED: f32 = 0.21;
const COPIES_PER_M: f32 = 0.09;
const COPIES_MEET: f32 = 0.12;

// THE MAT. Dead grass lies in tufts that the snow pressed flat, a hand to a metre wide, with dark holes between
// them, and nothing else the ground is drawn from is that wide: a scan that grows straw is evened, since its marks
// would stand in rows, one a repeat, and a spot of the map's straw is over a metre. So the blue of such a pack's
// shading picture is a picture of them. This is how far a place at world XZ `p` stands on a tuft, up to 0.5, or in
// a hole, down to -0.5: by `StrawLanes::mat`, in the arrays' `slice`, `ddx`/`ddy` the screen derivatives of `p`.
fn clump_at(mat: vec4<f32>, slice: i32, p: vec2<f32>, ddx: vec2<f32>, ddy: vec2<f32>) -> f32 {
    let second = smoothstep(-COPIES_MEET, COPIES_MEET, patch_noise(p * COPIES_PER_M));
    var clump = -0.5;
    if second < 1.0 {
        clump += (1.0 - second) * textureSampleGrad(pack_arm_texture, pack_arm_sampler,
            p * mat.x, slice, ddx * mat.x, ddy * mat.x).b;
    }
    if second > 0.0 {
        let turn = mat2x2<f32>(COPY_TURN, vec2(-COPY_TURN.y, COPY_TURN.x)) * mat.y;
        clump += second * textureSampleGrad(pack_arm_texture, pack_arm_sampler,
            turn * p + COPY_MOVED, slice, turn * ddx, turn * ddy).b;
    }
    return clump;
}

// The albedo gain of matted grass on ground of `tone`: on a `clump` of it, where it lies `open`, -1..1, and in a
// `crevice` of the scan. `counts` and `light` are `StrawLanes::mat_counts` and `mat_light`. A darker place has more
// holes in it and fewer lumps, and no darker straw, so its edge is ragged and none reads as a stain. From afar the
// picture is its mean, a clump of 0, and the holes no longer meet their limit: a place of tone 0.8 is then 7 %
// darker than on the mean near by, and one of 1.2 is 6 % lighter (DERIVED from the picture and the shipped look).
fn mat_gain(counts: vec4<f32>, light: vec4<f32>, tone: f32, clump: f32, open: f32, crevice: f32) -> f32 {
    let clear = 0.5 + dot(counts, vec4(clump, tone - 1.0, open, -crevice));
    return mix(light.x, light.y, smoothstep(light.z, light.w, clear));
}

// Resolution: the least a pack's hold comes to, so that a pack that lies alone, a hole of its mat included, is
// never left without a weight to divide by.
const LEAST_HOLD: f32 = 0.1;

// How well a pack holds its ground against the others there: its painted weight counts so many times. One whose
// light is let through by `occlusion` holds more of it than one in its own crevices. And straw, where the pack is
// `matted`, ends where its last tufts lie, not on a line: on a `clump` of it (`clump_at`) it holds, and in a hole it
// gives way, by a noise at world XZ `p` more in some places than in others, where a pixel is `pixel_m` wide.
fn holds(occlusion: f32, matted: f32, clump: f32, p: vec2<f32>, pixel_m: f32) -> f32 {
    var hold = 1.0 + blend.blend_law.x * occlusion;
    if matted > 0.0 {
        let frays = patch_noise(p * blend.blend_tufts.z) * shown(pixel_m * blend.blend_tufts.z);
        hold += blend.blend_tufts.x * clump + blend.blend_tufts.y * frays;
    }
    return max(hold, LEAST_HOLD);
}

// What is painted of each pack at one place, once it has strayed.
struct Strayed {
    painted: vec4<f32>,
    // The variance of one pack's lead over another that is too fine to draw.
    lost: f32,
}

// Where bare earth meets any other ground, turf or mud, wheels and feet have carried the one into the other, here
// this way and there that. `painted`: the map's weights at world XZ `p`, where a pixel is `pixel_m` wide.
fn strayed(painted: vec4<f32>, p: vec2<f32>, pixel_m: f32) -> Strayed {
    let earth = blend.toned - blend.tufted;
    let bare = dot(painted, earth);
    let other = 1.0 - bare;
    if bare <= 0.0 || other <= 0.0 {
        return Strayed(painted, 0.0);
    }
    let per_m = blend.churned_edge.xy;
    let drawn = vec2(shown(pixel_m * per_m.x), shown(pixel_m * per_m.y));
    let far = 0.5 * blend.churned_edge.z * bare * other;
    let moved = clamp(far * dot(drawn, vec2(patch_noise(p * per_m.x), patch_noise(p * per_m.y))), -bare, other);
    // What the one gains the other loses, so the lead between them moves twice as far.
    return Strayed(painted * mix(vec4(1.0 - moved / other), vec4(1.0 + moved / bare), earth),
        4.0 * far * far * PATCH_VARIANCE * (2.0 - dot(drawn, drawn)));
}

// THE BLEND LAW. What shows of each pack by how well it `held` the place: everything more than a window behind the
// leader is cut. The window widens by what has `lost` its pattern (`Strayed::lost`), so a road that is half mud is
// so from afar too, and no edge that is ragged near by is a line there.
fn shows_of(held: vec4<f32>, lost: f32) -> vec4<f32> {
    let leader = max(max(held.x, held.y), max(held.z, held.w));
    let weights = held * max(1.0 - (leader - held) / widened(blend.blend_law.y, lost), vec4(0.0));
    return weights / dot(weights, vec4(1.0));
}

// The luminance of linear Rec. 709 colour.
const LUMINANCE: vec3<f32> = vec3(0.2126, 0.7152, 0.0722);

// The albedo gain of the wide and the narrow patches of `value`. Where straw has `grown` they turn the hue
// alone: how light the place is, is its tone. Bare ground keeps their light under its tone, since most
// of a road has a tone of 1.
fn patch_gain(value: vec2<f32>, grown: f32) -> vec3<f32> {
    let gain = 1.0 + blend.wide_tint.rgb * value.x + blend.wide_tint.w * value.y;
    return gain / mix(1.0, dot(gain, LUMINANCE), grown);
}

// The ground `look`, `hidden` of it by straw of `albedo`, on a plane of normal `plane`.
fn under_straw(look: Look, albedo: vec3<f32>, hidden: f32, plane: vec3<f32>) -> Look {
    return Look(
        mix(look.albedo, albedo, hidden),
        mix(look.roughness, 1.0, hidden),
        normalize(mix(look.normal, plane, hidden)),
        mix(look.occlusion, 1.0, hidden),
        mix(look.reflectance, blend.pool_fill.z, hidden),
    );
}

// A ploughed field's furrows at one place. `Furrows()` is none.
struct Furrows {
    // How ploughed the place is, 0..1.
    ploughed: f32,
    // -1 on a crest to 1 in a trough, faded to 0, its mean.
    wave: f32,
    // How much of the wave is drawn.
    shown: f32,
    // The same of a strip half as wide as a furrow, like the water in its trough.
    strips: f32,
    // The ground's fall toward the trough, world XZ in xz, like the prints' `depth_slope`.
    slope: vec3<f32>,
    // Where the place lies among them. x: furrows across them, a whole number on each crest, y: metres along
    // them.
    at: vec2<f32>,
    // The steepest that `slope` falls to the south or the north, drawn whole.
    southing: f32,
}

// The furrows at world XZ `p`, `angle` the line across them (radians from +X toward +Z), `ddx`/`ddy`
// the screen derivatives of `p`, `bend` the narrow patches' value.
fn furrows_at(
    p: vec2<f32>, angle: f32, ploughed: f32, ddx: vec2<f32>, ddy: vec2<f32>, bend: f32,
) -> Furrows {
    let across = vec2(cos(angle), sin(angle)) * blend.furrow.x;
    let spanned = abs(dot(ddx, across)) + abs(dot(ddy, across));
    let drawn = shown(spanned);
    let counted = dot(p, across) + blend.furrow.z * bend;
    let turn = fract(counted) * 2.0 * PI;
    let fall = cos(turn) * blend.furrow.y * ploughed * drawn / blend.furrow.x;
    let at = vec2(counted + 0.25, dot(p, vec2(-sin(angle), cos(angle))));
    return Furrows(
        ploughed, sin(turn) * drawn, drawn, shown(2.0 * spanned), vec3(across.x * fall, 0.0, across.y * fall), at,
        sin(angle) * blend.furrow.y * ploughed);
}

// The clods between those furrows at one place.
struct Clods {
    // How high the place stands, on the noise's scale: above 0, the mean, on a clod and below it in a gap.
    stands: f32,
    // The variance of that which is not drawn.
    lost: f32,
    // How fast it climbs along world X and Z, per metre.
    climbs: vec2<f32>,
}

// Resolution: the cosine and the sine by which the small clods' lattice is turned against the large ones', so
// that no line of the one lies along the other.
const CLODS_TURN: vec2<f32> = vec2(0.8, 0.6);

// One size of clods, `per_m` of them to a metre, `drawn` of it, 0..1. x: how high world XZ `p` stands on it, yz:
// how fast that climbs along `p`. A gap runs where the noise passes 0, so no two are alike and none comes again.
fn clod_at(p: vec2<f32>, per_m: f32, drawn: f32) -> vec3<f32> {
    if drawn <= 0.0 {
        return vec3(0.0);
    }
    let noise = noise_at(p * per_m);
    let high = length(vec2(noise.x, blend.clod_shape.x));
    return drawn * vec3(high - blend.clod_shape.y, noise.yz * (noise.x / high * per_m));
}

// The clods at world XZ `p`, where a pixel is `pixel_m` wide, as far as they still lie there as the plough left
// them, `whole` 0..1.
fn clods_at(p: vec2<f32>, pixel_m: f32, whole: f32) -> Clods {
    let per_m = blend.clod_sizes.xy;
    let shares = blend.clod_sizes.zw;
    let drawn = whole * vec2(shown(pixel_m * per_m.x), shown(pixel_m * per_m.y));
    let turn = mat2x2<f32>(CLODS_TURN, vec2(-CLODS_TURN.y, CLODS_TURN.x));
    let large = shares.x * clod_at(p, per_m.x, drawn.x);
    let small = shares.y * clod_at(turn * p, per_m.y, drawn.y);
    let rounding = blend.clod_shape.x;
    let spread = PATCH_VARIANCE + rounding * rounding - blend.clod_shape.y * blend.clod_shape.y;
    return Clods(large.x + small.x, spread * dot(shares * shares, 1.0 - drawn * drawn),
        large.yz + small.yz * turn);
}

// A PLOUGHED FIELD IS ITS PACK'S ALBEDO FROM AFAR. This is the gain of one place of it: on a crest or a trough of
// the furrows by their `wave`, as high as it `stands` among the clods and in a `crevice` of the picture. All
// three are 0 on the mean and where they are too fine to draw, and the gain is 1 there and goes as far up as
// down, so it is 1 on the mean too (DERIVED: within 0.01 for the shipped look).
fn field_gain(wave: f32, stands: f32, crevice: f32) -> f32 {
    return sway_gain(blend.clod_light.x, dot(blend.clod_light.yzw, vec3(stands, -crevice, -wave)));
}

// A gain that goes `swing` up and down from 1 as `sways` goes from -1 to 1.
fn sway_gain(swing: f32, sways: f32) -> f32 {
    return 1.0 + swing * (2.0 * smoothstep(-1.0, 1.0, sways) - 1.0);
}

// What the gaps between the `clods` leave of the light of the sky. xy of `gaps`: how low a place stands wholly in
// one and just clear of it, z: the most it takes. Where they are not drawn, as much as on the mean.
fn gaps_gain(clods: Clods, gaps: vec3<f32>) -> f32 {
    let edge = widened(0.5 * (gaps.y - gaps.x), clods.lost);
    let middle = 0.5 * (gaps.x + gaps.y);
    return 1.0 - gaps.z * (1.0 - smoothstep(middle - edge, middle + edge, clods.stands));
}

// Mud that wheels and feet have churned, at one place. `Churned()` is none.
struct Churned {
    // How far the place is churned, 0..1.
    share: f32,
    // How deep it lies in a rut once lumps have fallen in, as a share of the deepest that a sole goes there.
    lies: f32,
    // How flat its lumps lie, 0..1, but for those.
    flat: f32,
    // How far it is a track that a tank has just left, 0..1.
    fresh: f32,
    // What they left of the slopes of the rut.
    left: f32,
    // How whole its lumps lie, 0..1: 0 on the floor of a rut.
    whole: f32,
    // Its lumps and crumbs, in heaps, on a scale of their own. `climbs` is in metres up per metre.
    lumps: Clods,
    // How much loose mud lies there, about -1..1, its mean 0.
    loose: f32,
}

// The mean and the variance of how high `lumps_at` stands (MEASURED: over 12 million places).
const LUMPS_MEAN: f32 = 0.104;
const LUMPS_VARIANCE: f32 = 0.0378;
// Resolution: the world layer's level that says how much of a road's width is trodden: texels of 3 m, wider than
// the ruts of one pass and narrower than a road.
const ABOUT_LEVEL: f32 = 3.0;

// A noise's value, its mean 0, as a share: a half on the mean, and 0 or 1 where the noise is seldom farther out.
fn share_of(noise: f32) -> f32 {
    return smoothstep(-0.5, 0.5, noise);
}

// The churned mud at world XZ `p`, where a pixel is `pixel_m` wide, on a place that is churned by `share`. `rut`:
// how deep it lies in one, of the deepest that a sole goes there; `fresh`: how far a tank's own track covers it. The
// mud is loose, so a sole flattens it however little it sinks, as a plate does that rides on its bars. In an old rut
// lumps have come back since, but where it is deep they lie in the slurry. `fallen`: the most of the depth that lumps
// fill which fell in one by one. `small` is the small patches' value there.
fn churned_at(
    p: vec2<f32>, pixel_m: f32, share: f32, rut: f32, fresh: f32, fallen: f32, small: f32,
) -> Churned {
    let per_m = blend.churned_sizes;
    let drawn = vec4(shown(pixel_m * per_m.x), shown(pixel_m * per_m.y), shown(pixel_m * per_m.z),
        shown(pixel_m * per_m.w));
    let spot = drawn.x * noise_at(p * per_m.x);
    let heap = drawn.y * noise_at(p * per_m.y);
    // Where the loose mud lies thick its lumps are whole, and more of them have fallen into the ruts.
    let thick = 0.5 * (spot.x + small);
    let loose = 0.5 * (thick + heap.x);
    let left = 1.0 - fallen * share_of(loose);
    let lies = rut * left;
    let flat = max(smoothstep(blend.churned_rut.y, blend.churned_rut.z, lies), fresh * left);
    let whole = mix(blend.churned_rut.w, 1.0, share_of(thick)) * (1.0 - flat);

    // The slopes of the coarser noises bend the outlines of the finer lumps, which would be pebbles without.
    let turn = mat2x2<f32>(CLODS_TURN, vec2(-CLODS_TURN.y, CLODS_TURN.x));
    var ragged = drawn.w * noise_at(turn * p * per_m.w);
    ragged = vec3(ragged.x, ragged.yz * turn);
    let bends = blend.churned_shape.zw;
    let bent = p + bends.x * (spot.yz + heap.yz);
    let large = lumps_at(turn * (bent + bends.x * ragged.yz) * per_m.z);
    let crumbs = lumps_at((bent + bends.y * ragged.yz) * per_m.w);

    let shares = blend.churned_shares;
    let stands = drawn.z * (large.x - LUMPS_MEAN)
        + shares.x * (drawn.w * (crumbs.x - LUMPS_MEAN) + ragged.x) + shares.y * heap.x;
    let climbs = drawn.z * per_m.z * large.yz * turn
        + shares.x * per_m.w * (drawn.w * crumbs.yz + ragged.yz);
    let gone = 1.0 - drawn * drawn;
    let lost = LUMPS_VARIANCE * gone.z + shares.x * shares.x * (LUMPS_VARIANCE + PATCH_VARIANCE) * gone.w
        + shares.y * shares.y * PATCH_VARIANCE * gone.y;
    return Churned(share, lies, flat, fresh, left, whole,
        Clods(whole * stands, whole * whole * lost,
            whole * (blend.churned_shape.x * climbs + blend.churned_shape.y * per_m.y * heap.yz)),
        loose);
}

// What churning leaves of the albedo: the lumps lighter on top and darker in between, all of them darker than the
// floor of a rut, whose mud is smeared unevenly.
fn churned_gain(mud: Churned, crevice: f32) -> f32 {
    let light = blend.churned_light;
    return sway_gain(light.x, dot(light.yz, vec2(mud.lumps.stands, -crevice)))
        * (1.0 - blend.churned_dark.w * mud.whole)
        * (1.0 + light.w * mud.flat * mud.loose);
}

// The ground as the light meets it.
struct Look {
    albedo: vec3<f32>,
    roughness: f32,
    normal: vec3<f32>,
    occlusion: f32,
    // What of the light it mirrors, on the engine's scale.
    reflectance: f32,
}

// Where that ground lies.
struct Place {
    // What shows of each pack once they have met by their height, slot order. It adds up to 1.
    ground: vec4<f32>,
    // How much of the last snow the packs painted here keep today, 0..1, and how much of that wheels and feet have
    // taken. By the paint and not by what shows: snow lies over turf and earth alike and thins out from the one to
    // the other, where the edge between their pictures would cut it off.
    keeps_snow: f32,
    snow_trodden: f32,
    // The normal of the ground's own plane, no relief in it.
    plane: vec3<f32>,
    // `hollow_of`.
    hollow: f32,
    // The share of the place a sole has covered, as the prints' world layer has it: smooth over the links. As far
    // as the place is churned, how deep it lies in a rut (`Churned::lies`).
    trodden: f32,
    // The same as the print is drawn: near by, as sharp as the links' own outline. As far as the place is churned,
    // how flat it is pressed (`Churned::flat`).
    footprint: f32,
    patches: Patches,
    straw: Straw,
    furrows: Furrows,
    clods: Clods,
    churned: Churned,
    // How much less light the relief of its packs' pictures leaves it than it does on the mean: above 0 in
    // a dip, 0 from afar.
    crevice: f32,
    // World XZ, and how wide a pixel is there, m (`pixel_size`).
    at: vec2<f32>,
    pixel: f32,
}

// How wet ground is today that shows `ground` of each pack, 0..1, before any slope or track.
// `terrain_blend::wetness_of` is this law, for whoever asks on the CPU.
fn wetness_of(ground: vec4<f32>) -> f32 {
    return dot(ground, blend.wetness);
}

// What damp leaves of the albedo of ground that shows `ground` of each pack, `damp` 0 dry and 1 soaked.
// `terrain_blend::damp_gain`.
fn damp_gain(ground: vec4<f32>, damp: f32) -> f32 {
    return 1.0 - damp * (1.0 - dot(ground, blend.damp_albedo));
}

// The half-width a smoothstep's edge of half-width `half` takes on where `lost`, the variance of what is
// too fine to draw, is gone from its argument: near by the pattern puts some places over the edge and
// some under, and the share of a field over it must stay the same from afar. A smoothstep of half-width h
// spreads its edge like a distribution of variance h²/5.
fn widened(half: f32, lost: f32) -> f32 {
    return sqrt(half * half + 5.0 * lost);
}

// THE WATER. Damp darkens the soil and leaves it dull; only water that stands is smooth. A place holds
// water by its ground, and a sole presses it lower, so a track holds more of the same: ground that
// holds none stays dry under any track. It lies level across the links, so it reads the smooth coverage:
// by the footprint a pool's shore would run link by link. On churned mud it reads how deep the print is, whose
// walls slope. Water runs off a slope. Ground of wetness 0
// keeps its look, but for the shine of a scan taken wet: no soil is smoother than soaked soil.
fn wet_ground(look: Look, place: Place) -> Look {
    let held = wetness_of(place.ground) * (1.0 + blend.wet.x * place.trodden);
    // The sine of the ground's slope.
    let steep = length(place.plane.xz);
    let damp = saturate(held) * (1.0 - smoothstep(blend.runoff.x, blend.runoff.y, steep));
    // Water stands where it stands deepest: in the patches' low spots, between the straw's tufts and in
    // the soil's crevices first. Here a crevice counts from full light, not from the pack's mean as
    // `place.crevice` does, and `pools_from` is set to that.
    // On a field it runs from the crests and off the clods into the troughs, and on a churned road off the lumps
    // into the ruts, so that there the patches count for less. A strip in a trough goes over into an even sheen before
    // it is as thin as a pixel, or it comes and goes in dashes under a moving eye. A fresh track has not drained into
    // the ruts yet.
    let mud = place.churned;
    let furrows = place.furrows;
    let ways = blend.churned_water;
    let trough = blend.wet_low.w * furrows.ploughed;
    let clods = blend.wet.z * furrows.ploughed;
    let lumps = ways.z * mud.share;
    let swings = blend.wet_low.xy * mix(1.0, ways.w, mud.share);
    let low = 1.0 + dot(swings, place.patches.value.yz)
        + blend.wet_low.z * (1.0 - look.occlusion)
        + trough * furrows.strips * furrows.wave - clods * place.clods.stands
        + mud.share * ways.x * (max(mud.lies, mud.fresh * ways.y) - ways.y) - lumps * mud.lumps.stands;
    // A track across the field has flattened both, and nothing of them is lost there.
    let left = 1.0 - place.footprint;
    let field = 0.5 * trough * trough * (1.0 - furrows.strips * furrows.strips)
        + clods * clods * place.clods.lost;
    let lost = dot(swings * swings, place.patches.lost.yz) + left * left * field
        + lumps * lumps * mud.lumps.lost;
    let edge = widened(0.5 * (blend.pool_fill.y - blend.pool_fill.x), held * held * lost);
    let brim = 0.5 * (blend.pool_fill.x + blend.pool_fill.y);
    // In the straw's gaps, and on its tufts.
    let raised = blend.wet_low.y * place.straw.grown;
    let depth = held * max(low + vec2(raised, -raised), vec2(0.0));
    let pools = smoothstep(vec2(brim - edge), vec2(brim + edge), depth);
    let pool = mix(pools.x, pools.y, place.straw.tufts)
        * (1.0 - smoothstep(blend.runoff.z, blend.runoff.w, steep));

    var wet = look;
    wet.albedo *= damp_gain(place.ground, damp) * mix(vec3(1.0), blend.pool.rgb, pool);
    // What is smeared smooth shines before any water stands on it.
    let shine = blend.churned_shine;
    let film = mud.share * (1.0 - mud.whole) * smoothstep(shine.x, shine.y, depth.x);
    let dull = mix(mix(max(look.roughness, blend.wet.y), blend.wet.y, damp), shine.z, film);
    wet.roughness = mix(dull, blend.pool.w, pool);
    wet.normal = normalize(mix(look.normal, place.plane, pool));
    wet.occlusion = mix(look.occlusion, 1.0, pool);
    wet.reflectance = mix(look.reflectance, blend.pool_fill.w, max(pool, film));
    return wet;
}

// THE LAST SNOW lies where what keeps it passes a bar, by the law `assets/terrain/ground_look.ron` tells.
// North is -Z. None is left where a sole has been or where wheels and feet have taken it all, and with none left the
// ground is unchanged.
fn snowy_ground(look: Look, place: Place) -> Look {
    let left = place.keeps_snow * (1.0 - place.snow_trodden) * (1.0 - place.footprint);
    if left <= 0.0 {
        return look;
    }
    let trough = 0.5 * blend.snow_keeps.z * place.furrows.ploughed;
    let shade = blend.snow_edge.w * place.furrows.southing;
    // Churned mud has gaps between its lumps for the crevices of a picture.
    let mud = place.churned;
    let dip = mix(place.crevice, -mud.lumps.stands, mud.share);
    var lies = -blend.snow_keeps.x * place.plane.z
        + blend.snow_keeps.y * place.hollow
        + trough * (1.0 + place.furrows.wave)
        - blend.snow_edge.w * place.furrows.slope.z
        + blend.snow_keeps.w * dip
        + dot(blend.snow_patches.xyz, place.patches.value);

    let finer = blend.snow_edge.z;
    let sizes = vec3(1.0, finer, finer * finer);
    let per_metre = blend.snow_fray.w * sizes;
    let spanned = place.pixel * per_metre;
    // Where some of it is trodden it ends in slush, broken up at the finest size, a hand wide.
    let frays = blend.snow_fray.xyz + vec3(0.0, 0.0, blend.churned_edge.w * place.snow_trodden);
    let fray = frays * vec3(shown(spanned.x), shown(spanned.y), shown(spanned.z));

    // A field's ridges are all alike, so a patch of the fray that lay over several would bare each of them at the
    // same place, and the field would stand in rows of dots. They thaw one by one. So as far as the furrows are
    // drawn the fray lies along them: a patch of its coarsest size is one ridge wide, and so long that it is as
    // large as elsewhere and fades where it does there.
    let rows = place.furrows.ploughed * place.furrows.shown;
    let in_rows = place.furrows.at
        * vec2(1.0, blend.snow_fray.w * blend.snow_fray.w / blend.furrow.x);

    // `lost` holds the spread of every patch, furrow and size of the fray too fine to draw, so a field keeps
    // its share of snow from near to far. The straw needs no part in it: what lies in its gaps and on its
    // tufts is mixed by the share of each, whose mean the mips keep. Of the crevices it holds those of
    // ploughed ground alone: they break up the snow's edge on a ridge near by, and without them the ridges
    // stand out of it from afar as rows of black dashes. In the straw the same term would draw every patch
    // from some metres on as mist. Their part of the share is small, 0.005 of a field at most on any slope
    // (DERIVED for the shipped look). Half way from the one fray to the other the two together spread less than
    // either, which is left out: 0.02 of a field at most.
    let kept_by_patches = blend.snow_patches.xyz * blend.snow_patches.xyz;
    // Of the ploughed packs here, each by its share of them.
    let crevices = dot(place.ground, blend.crevices * place.pixel / (place.pixel + blend.crevices_m))
        / max(dot(place.ground, blend.ploughed), 1e-6);
    let lost = dot(kept_by_patches, place.patches.lost)
        + PATCH_VARIANCE * (dot(frays, frays) - dot(fray, fray))
        + 0.5 * (trough * trough + shade * shade) * (1.0 - place.furrows.shown * place.furrows.shown)
        + place.furrows.ploughed * crevices
        + blend.snow_keeps.w * blend.snow_keeps.w * mud.share * mud.share * mud.lumps.lost;
    let edge = blend.snow_edge.x;
    let half = widened(edge, lost);
    let bar = 1.0 - left + edge;
    let kept = -blend.snow_patches.z * place.straw.grown;

    // A size of the fray is worked out only where it and the finer ones together (`rest`) could still carry
    // the place over the edge: elsewhere it is all snow or none whatever they say.
    let rest = vec3(fray.x + fray.y + fray.z, fray.y + fray.z, fray.z);
    for (var i = 0u; i < 3u; i++) {
        if rest[i] <= 0.0 || abs(lies - bar) >= half + abs(kept) + rest[i] {
            break;
        }
        var value = 0.0;
        if rows < 1.0 {
            value = patch_noise(place.at * per_metre[i]);
        }
        if rows > 0.0 {
            value = mix(value, patch_noise(in_rows * sizes[i]), rows);
        }
        lies += fray[i] * value;
    }

    let snows = smoothstep(vec2(bar - half), vec2(bar + half), lies + vec2(kept, -kept));
    let snow = mix(snows.x, snows.y, place.straw.tufts) * saturate(left / (2.0 * edge));

    let buried = snow * blend.snow_edge.y;
    var white = look;
    white.albedo = mix(look.albedo, blend.snow.rgb, snow);
    white.roughness = mix(look.roughness, blend.snow.w, snow);
    white.normal = normalize(mix(look.normal, place.plane, buried));
    white.occlusion = mix(look.occlusion, 1.0, buried);
    white.reflectance = mix(look.reflectance, blend.pool_fill.z, snow);
    return white;
}

// The print's ground weights from the mask's painted weights, in slot order: the base pack where
// the mask is silent, each layer by its painted weight, normalised. `terrain_blend::print_weights`
// is this law, line for line, for the belt sink.
fn print_weights(mask: vec3<f32>) -> vec4<f32> {
    let base = 1.0 - saturate(mask.r + mask.g + mask.b);
    let weights = max(vec4(base, mask.r, mask.g, mask.b), vec4(0.0));
    return weights / max(dot(weights, vec4(1.0)), 1e-6);
}

// The depth (m) a sole sinks to under a ground pressure of `kpa`, on ground of print weights
// `ground`: each slot's `softness × pressure`, capped, blended. `terrain_blend::sinkage_m`.
fn sinkage(ground: vec4<f32>, kpa: f32) -> f32 {
    return dot(ground, min(blend.print_cap, blend.print_softness * kpa));
}

// The near store at world XZ `p`, filtered: R the reach, G the bearing, each over its full scale.
fn near_texel(p: vec2<f32>) -> vec2<f32> {
    // Repeating addresses the torus, not another copy of the world. A grazing march can leave
    // the resident window; its wrapped storage there belongs to unrelated ground.
    let local = p - blend.print_near.xy;
    if any(local < vec2(0.0)) || any(local >= vec2(blend.print_near.z)) {
        return vec2(0.0);
    }
    return textureSampleLevel(
        print_near_texture, pack_albedo_sampler, p / blend.print_near.z, 0.0).rg;
}

// How hard (kPa) the sole bore that pressed the near store's texel at world XZ `p`, 0 where none did.
fn near_bearing(p: vec2<f32>) -> f32 {
    let side = vec2<i32>(textureDimensions(print_near_texture));
    let at = vec2<i32>(floor(p / blend.print_near.w));
    return textureLoad(print_near_texture, (at % side + side) % side, 0).g * blend.print_law.x;
}

// World-space ray motion per metre of VERTICAL print depth. The depth law and the belt sink
// lower the height field vertically; on a sloped plane its normal separation is N.y * depth.
// Keeping the entire ray vector makes the UV's XZ and the PBR position the same landing.
fn vertical_depth_ray(direction: vec3<f32>, normal: vec3<f32>, normal_speed: f32) -> vec3<f32> {
    return direction * (normal.y / normal_speed);
}

// How far (m) the ground is sunk under the near window's texel `at` (its low corner's texel 0), on
// ground of print weights `ground`: the sole's sinkage under the texel's bearing, less the shoe's
// clearance over its sole there. `terrain_blend::print_depth_m`. Off the window it is unprinted,
// like `near_texel`.
fn texel_sunk(at: vec2<i32>, ground: vec4<f32>) -> f32 {
    let side = vec2<i32>(textureDimensions(print_near_texture));
    if any(at < vec2(0)) || any(at >= side) {
        return 0.0;
    }
    // The window's low corner is a whole texel of the torus (`store::NearStore::origin_m`).
    let origin = vec2<i32>(round(blend.print_near.xy / blend.print_near.w));
    let texel = textureLoad(print_near_texture, ((origin + at) % side + side) % side, 0).rg;
    let clearance = (1.0 - texel.r) * blend.print_store.x;
    return max(sinkage(ground, texel.g * blend.print_law.x) - clearance, 0.0);
}

// How far (m) the ground is sunk at world XZ `p`, on ground of print weights `ground`: its four
// nearest texels' depths, mixed bilinearly. The texels are decoded before the mix, never their
// channels: the cap and the floor at zero make the decode non-linear, so two texels' mixed
// channels can print deeper between them than either one does.
fn sunk_at(p: vec2<f32>, ground: vec4<f32>) -> f32 {
    let f = (p - blend.print_near.xy) / blend.print_near.w - 0.5;
    let low = floor(f);
    let w = f - low;
    let at = vec2<i32>(low);
    return mix(
        mix(texel_sunk(at, ground), texel_sunk(at + vec2(1, 0), ground), w.x),
        mix(texel_sunk(at + vec2(0, 1), ground), texel_sunk(at + vec2(1, 1), ground), w.x),
        w.y,
    );
}

// How much the prints' near store speaks at world XZ `p`, 0..1: whole inside its window and where
// a texel spans enough pixels, fading to nothing at the window's edge and as a texel shrinks below
// a couple of pixels, where its gradient would alias. `ddx`/`ddy` are `p`'s screen derivatives.
fn near_weight(p: vec2<f32>, ddx: vec2<f32>, ddy: vec2<f32>) -> f32 {
    let half = 0.5 * blend.print_near.z;
    let centre = blend.print_near.xy + vec2(half);
    let inside = half - max(abs(p.x - centre.x), abs(p.y - centre.y));
    let window = saturate(inside / blend.print_law.y);
    let px_per_texel = blend.print_near.w / max(pixel_size(ddx, ddy), 1e-6);
    let detail = saturate(
        (px_per_texel - blend.print_law.z) / (blend.print_law.w - blend.print_law.z));
    return window * detail;
}

// How much of the prints' relief (parallax and the sun) is drawn at `distance` m from the eye:
// whole up to the player's distance less its fade, nothing beyond it.
fn relief_weight(distance: f32) -> f32 {
    let reach = blend.print_relief.y;
    let fade = max(blend.print_relief.z, 1e-3);
    return saturate((reach - distance) / fade);
}

// The parallax march: from world XZ `p` on the surface, down the view ray whose surface-plane
// motion per metre of depth is `lateral`, to where it meets the sunk ground (depth scaled by
// `scale`). Returns the vertical depth (m) it lands at; the landing's world-XZ
// point is `p + lateral * depth`. `bound` is the deepest the ground can be here.
fn parallax_depth(
    p: vec2<f32>, lateral: vec2<f32>, ground: vec4<f32>, scale: f32, bound: f32,
) -> f32 {
    var h_prev = sunk_at(p, ground) * scale;
    if h_prev <= 0.0 {
        return 0.0;
    }
    let travel = length(lateral) * bound / (0.5 * blend.print_near.w);
    let steps = clamp(ceil(travel), PARALLAX_STEPS_MIN, PARALLAX_STEPS_MAX);
    let dz = bound / steps;
    var z_prev = 0.0;
    for (var i = 1.0; i <= steps; i += 1.0) {
        let z = dz * i;
        let h = sunk_at(p + lateral * z, ground) * scale;
        if z >= h {
            // Between the last step above the ground and this one below it, where the two lines
            // cross.
            let above = h_prev - z_prev;
            let below = z - h;
            return mix(z_prev, z, above / max(above + below, 1e-6));
        }
        z_prev = z;
        h_prev = h;
    }
    return bound;
}

// The sun's visibility (0..1) at the landing: world XZ `p` on the surface plane at depth `depth`,
// marched toward the sun, whose surface-plane motion per metre of rise is `lateral`, until the ray
// leaves the rut. Where the ground there is sunk less than the ray is deep, the ground stands over
// the ray and shades it, softly; a rut's open floor, sunk as deep as the ray, does not.
// `scale` fades both the relief height and the shadow strength to lighting only.
fn sun_visibility(
    p: vec2<f32>, depth: f32, lateral: vec2<f32>, ground: vec4<f32>, scale: f32,
) -> f32 {
    let softness = max(depth * SUN_SOFTNESS_SHARE, SUN_SOFTNESS_MIN_M);
    var occluded = 0.0;
    for (var k = 1u; k <= SUN_STEPS; k++) {
        let rise = depth * f32(k) / f32(SUN_STEPS);
        let h = sunk_at(p + lateral * rise, ground) * scale;
        occluded = max(occluded, ((depth - rise) - h) / softness);
    }
    return 1.0 - scale * saturate(occluded);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // Derivatives of the surface as the mesh draws it, before any print moves it: continuous across
    // a rut's edge, where the moved UV is not.
    let world_xz = in.world_position.xz;
    let ddx_xz = dpdx(world_xz);
    let ddy_xz = dpdy(world_xz);
    let ddx_uv = dpdx(in.uv);
    let ddy_uv = dpdy(in.uv);

    let mask_uv = world_xz * blend.mask_map.xy + blend.mask_map.zw;
    let mask = textureSample(masks_texture, masks_sampler, mask_uv);
    let ground = print_weights(mask.rgb);

    // The prints' world layer: what share of this ground a sole has covered. Uniform control
    // flow, so its implicit derivatives pick the mip.
    let print_uv = world_xz * blend.print_world.xy + blend.print_world.zw;
    let trodden = textureSample(print_world_texture, masks_sampler, print_uv).r;

    // TRACK PRINTS. Far from the eye the world layer's coverage is all there is; inside the near
    // store its sharp footprint takes over for all but the water, its depth's gradient tilts the
    // normal, and within the relief distance the view lands on the sunk ground and the sun is marched
    // across the rut.
    let near = near_weight(world_xz, ddx_xz, ddy_xz);
    let geometric_normal = normalize(in.world_normal);
    var landed_xz = world_xz;
    var landed_depth = 0.0;
    var landed_offset = vec3(0.0);
    var sun = 1.0;
    var footprint = trodden;
    var depth_slope = vec3(0.0);
    var sunk = 0.0;
    var fresh = 0.0;
    if near > 0.0 {
        let relief = near * relief_weight(distance(view_bindings::view.world_position, in.world_position.xyz));
        // The deepest the ground can be sunk here: a sole under the store's full pressure scale.
        let bound = sinkage(ground, blend.print_law.x) * relief;
        if blend.print_relief.x >= 0.5 && bound > 1e-4 {
            // The view ray into the vertically lowered height field.
            let into = normalize(in.world_position.xyz - view_bindings::view.world_position);
            let down = max(-dot(into, geometric_normal), PARALLAX_MIN_DOWN);
            let ray = vertical_depth_ray(into, geometric_normal, down);
            let lateral = ray.xz;
            landed_depth = parallax_depth(world_xz, lateral, ground, relief, bound);
            landed_offset = ray * landed_depth;
            landed_xz = world_xz + landed_offset.xz;
            if blend.print_relief.x >= 1.5 && landed_depth > 0.0
                && view_bindings::lights.n_directional_lights > 0u {
                let to_sun = view_bindings::lights.directional_lights[0].direction_to_light;
                let rise = dot(to_sun, geometric_normal);
                if rise > SUN_MIN_SINE {
                    let sun_lateral = vertical_depth_ray(to_sun, geometric_normal, rise).xz;
                    sun = sun_visibility(landed_xz, landed_depth, sun_lateral, ground, relief);
                }
            }
        }
        let texel_m = blend.print_near.w;
        let here = near_texel(landed_xz);
        // d(depth)/dx and d(depth)/dz, world space: the surface DESCENDS toward a deeper texel.
        let about = vec4(
            sunk_at(landed_xz + vec2(texel_m, 0.0), ground),
            sunk_at(landed_xz - vec2(texel_m, 0.0), ground),
            sunk_at(landed_xz + vec2(0.0, texel_m), ground),
            sunk_at(landed_xz - vec2(0.0, texel_m), ground),
        );
        let gradient = (about.xz - about.yw) / (2.0 * texel_m);
        // How deep the place lies, as a share of the deepest that a sole goes here.
        sunk = dot(about, vec4(0.25)) / max(sinkage(ground, blend.print_law.x), 1e-4);
        depth_slope = vec3(gradient.x, 0.0, gradient.y) * near;
        footprint = mix(trodden, saturate(here.g * FOOTPRINT_GAIN), near);
        // By the texel's own bearing: between an old rut and bare ground the filter passes through every lighter one.
        let bearing = near_bearing(landed_xz);
        fresh = near * f32(bearing > 0.0 && bearing < blend.churned_shine.w);
    }

    // The surface as the view meets it, on the view ray: the UV and the PBR position share the
    // landing's actual XZ.
    var landed = in;
    let shift = landed_xz - world_xz;
    landed.uv = in.uv + shift * blend.blend_law.w;
    landed.world_position = vec4(
        in.world_position.xyz + landed_offset,
        in.world_position.w,
    );

    // The material brings its lighting parameters and no maps: every pack's come from the arrays, and
    // all four are multiplied by the material's factors, so they answer to one material. The tint is
    // each pack's own.
    var pbr_input = pbr_input_from_standard_material(landed, is_front);
    let base_color_factor = pbr_input.material.base_color.rgb;
    let roughness_factor = pbr_input.material.perceptual_roughness;

    let double_sided = (pbr_input.material.flags
        & pbr_types::STANDARD_MATERIAL_FLAGS_DOUBLE_SIDED_BIT) != 0u;
    let TBN = pbr_functions::calculate_tbn_mikktspace(pbr_input.world_normal, in.world_tangent);

    // Gather each pack that lies here, its weight biased by how well it holds the place. A skipped one holds
    // nothing, which the blend law carries through to a zero final weight.
    var albedo = array<vec3<f32>, SLOTS>();
    var normal = array<vec3<f32>, SLOTS>();
    var occlusion = array<f32, SLOTS>();
    var roughness = array<f32, SLOTS>();
    var lumps = array<f32, SLOTS>();
    var held = vec4(0.0);
    let pixel = pixel_size(ddx_xz, ddy_xz);
    var painted = ground;
    var lost = 0.0;
@if(TERRAIN_BASE_ONLY) {
    painted = vec4(1.0, 0.0, 0.0, 0.0);
}
@if(!TERRAIN_NO_CHURNED) {
    let strays = strayed(painted, world_xz, pixel);
    painted = strays.painted;
    lost = strays.lost;
}
    // Per slot, 1 where the pack is matted: it grows straw, whose lanes hold nothing until it stands, and never
    // where none does.
    var matted = vec4(0.0);
@if(!TERRAIN_NO_GRASS) {
    matted = select(vec4(0.0), blend.tufted, straw_lanes.mat.x > 0.0);
}
    // The short side of the pixel on the ground, in the mesh's UV.
    let pixel_uv = min(length(ddx_xz), length(ddy_xz)) * blend.blend_law.w;
    for (var slot = 0u; slot < SLOTS; slot++) {
        let weight = painted[slot];
        if weight <= blend.blend_law.z {
            continue;
        }
        let scale = blend.pack_uv_scale[slot];
        let uv = landed.uv * scale;
        let read_as = scale * coarseness(pixel_uv * scale);
        let ddx = ddx_uv * read_as;
        let ddy = ddy_uv * read_as;
        let slice = i32(slot);
        albedo[slot] = base_color_factor * blend.pack_tint[slot].rgb * textureSampleGrad(
            pack_albedo_texture, pack_albedo_sampler, uv, slice, ddx, ddy).rgb;
        let tangent_normal = textureSampleGrad(
            pack_normal_texture, pack_normal_sampler, uv, slice, ddx, ddy).rgb;
        normal[slot] = pbr_functions::apply_normal_mapping(
            pbr_input.material.flags, TBN, double_sided, is_front, tangent_normal);
        let arm = textureSampleGrad(
            pack_arm_texture, pack_arm_sampler, uv, slice, ddx, ddy).rgb;
        occlusion[slot] = arm.r;
        roughness[slot] = roughness_factor * arm.g;
        if matted[slot] > 0.0 {
            lumps[slot] = clump_at(straw_lanes.mat, slice, landed_xz, ddx_xz, ddy_xz);
        }
        held[slot] = weight * holds(occlusion[slot], matted[slot], lumps[slot], world_xz, pixel);
    }
    let shows = shows_of(held, lost);

    var blended_albedo = vec3(0.0);
    var blended_normal = vec3(0.0);
    var blended_occlusion = 0.0;
    var blended_roughness = 0.0;
    var crevice = 0.0;
    var lump = 0.0;
    for (var i = 0u; i < SLOTS; i++) {
        let weight = shows[i];
        blended_albedo += albedo[i] * weight;
        // Normals blend as VECTORS, in world space, and are renormalized below.
        blended_normal += normal[i] * weight;
        blended_occlusion += occlusion[i] * weight;
        crevice += (blend.pack_occlusion[i] - occlusion[i]) * weight;
        lump += lumps[i] * weight;
        blended_roughness += roughness[i] * weight;
    }

    // THE PATCHES. Every pack repeats at its own authored metres, and a repeat is caught by its
    // large-scale BRIGHTNESS pattern rather than by its detail — so a low-frequency gain over the
    // blended albedo breaks the read without touching normal, ARM or the packs themselves. The gain
    // stays above 0: its amplitudes add up to less than 1. On grass the tone of the
    // map's picture of its straw does it alone, and on bare slopes besides.
    //
    // A function of world XZ, faded by the pixel's footprint: it does not swim under motion.
    var patches = Patches();
    var straw = Straw();
    // The map's picture of its straw here.
    var straw_spot = vec4(0.0);
@if(!TERRAIN_NO_PATCHES) {
    let grown = pattern_share(dot(shows, blend.tufted));
    // A pack that grows straw is toned too, so nothing grows where nothing is toned.
    let toned = pattern_share(dot(shows, blend.toned));
    if toned > 0.0 {
        straw_spot = textureSampleGrad(straw_texture, masks_sampler, mask_uv,
            ddx_xz * blend.mask_map.xy, ddy_xz * blend.mask_map.xy);
        straw = Straw(grown, min(straw_spot.r + straw_spot.a, 1.0));
        let tone = picture_tone(straw_spot.b);
        var gain = tone_gain(tone, crevice);
        // A sole presses it flat.
        let lies = pattern_share(dot(shows, matted)) * (1.0 - footprint);
        if lies > 0.0 {
            let open = patch_noise(world_xz * straw_lanes.mat.z) * shown(pixel * straw_lanes.mat.z);
            gain = mix(gain, mat_gain(
                straw_lanes.mat_counts, straw_lanes.mat_light, tone, lump, open, crevice), lies);
        }
        blended_albedo *= mix(1.0, gain, toned);
    }
    patches = patches_at(world_xz, pixel, grown);
    blended_albedo *= patch_gain(patches.value.xy, grown);
}

    // The furrows and their clods. A track flattens both and leaves the soil as light and dark as they are on the
    // mean, so that from afar it is told from the field beside it by the track's own look.
    var furrows = Furrows();
    var clods = Clods();
@if(!TERRAIN_NO_FURROWS) {
    let ploughed = pattern_share(dot(shows, blend.ploughed));
    if ploughed > 0.0 {
        let texel = vec2<i32>(mask_uv * vec2<f32>(textureDimensions(worked_texture)));
        let angle = textureLoad(worked_texture, texel, 0).r * PI;
        furrows = furrows_at(world_xz, angle, ploughed, ddx_xz, ddy_xz, patches.value.y);
        let whole = 1.0 - footprint;
        furrows.wave *= whole;
        furrows.slope *= whole;
        clods = clods_at(world_xz, pixel, whole);
        blended_albedo *= mix(1.0, field_gain(furrows.wave, clods.stands, crevice), ploughed);
        blended_occlusion *= mix(1.0, gaps_gain(clods, blend.clod_gaps.xyz), ploughed);
        // The prints' slope is of a depth, so what climbs is taken from it.
        depth_slope += furrows.slope
            - ploughed * blend.clod_shape.z * vec3(clods.climbs.x, 0.0, clods.climbs.y);
    }
}

    // The mud of the roads and yards. No sole flattens it all: its lumps lie between the ruts and fall into them.
    var churned = Churned();
    var snow_trodden = 0.0;
@if(!TERRAIN_NO_CHURNED) {
    var worked = 0.0;
    let earth = dot(painted, blend.toned - blend.tufted);
    if earth > 0.0 {
        worked = textureSampleLevel(worked_texture, masks_sampler, mask_uv, 0.0).g;
        snow_trodden = saturate(blend.snow_patches.w * earth * worked);
        // None lies on a bank, where the pale earth is a cut and no way.
        let banks = blend.churned_shares.zw;
        worked *= pattern_share(dot(shows, blend.toned - blend.tufted))
            * (1.0 - smoothstep(banks.x, banks.y, length(geometric_normal.xz)));
    }
    if worked > 0.0 {
        // Out of the near store a rut is where the world layer holds more than round about.
        let about = textureSampleLevel(print_world_texture, masks_sampler, print_uv, ABOUT_LEVEL).r;
        let far = blend.churned_far;
        let afar = clamp(far.x * about + far.y * (trodden - about), 0.0, far.z);
        // Seen as flat as from there, the lumps that fell in would cut the ruts crosswise into the rungs of a ladder.
        churned = churned_at(world_xz, pixel, worked, mix(afar, sunk, near), fresh, near * blend.churned_rut.x,
            patches.value.z);
        footprint = mix(footprint, churned.flat, worked);
        blended_albedo *= mix(1.0, churned_gain(churned, crevice), worked);
        blended_occlusion *= mix(1.0, gaps_gain(churned.lumps, blend.churned_dark.xyz), worked);
        depth_slope = depth_slope * mix(1.0, churned.left, worked)
            - worked * vec3(churned.lumps.climbs.x, 0.0, churned.lumps.climbs.y);
    }
}

    // The trodden ground's look.
    blended_albedo *= mix(1.0, dot(shows, blend.print_albedo), footprint);
    blended_roughness *= mix(1.0, dot(shows, blend.print_roughness), footprint);
    // Mikkelsen's surface gradient: the ground's height is `−depth`, so its normal leans along
    // the depth's gradient, projected into the surface's own plane.
    let surface_normal = normalize(blended_normal);
    let leaned = surface_normal + depth_slope - surface_normal * dot(surface_normal, depth_slope);

    var look = Look(
        blended_albedo,
        blended_roughness,
        normalize(leaned),
        blended_occlusion,
        blend.pool_fill.z,
    );
    let place = Place(shows, dot(painted, blend.snow_left), snow_trodden, geometric_normal, hollow_of(mask.a),
        mix(trodden, churned.lies, churned.share), footprint, patches, straw, furrows, clods, churned, crevice,
        world_xz, pixel);
@if(!TERRAIN_NO_WET) {
    look = wet_ground(look, place);
}
@if(!TERRAIN_NO_SNOW) {
    look = snowy_ground(look, place);
}

@if(!TERRAIN_NO_GRASS) {
    // The straw that no tuft stands for. It is dry on any soil, and lit as the ground's plane is. The prints
    // press it flat.
    let to_eye = view_bindings::view.world_position - in.world_position.xyz;
    let off = length(to_eye);
    let seen = Sighting(in.world_position.xyz, to_eye / off, geometric_normal, off,
        2.0 * off / view_bindings::view.clip_from_view[1][1]);
    if straw.grown > 0.0 {
        let closed = closing(straw_lanes, straw_spot, seen);
        look = under_straw(look, closed.rgb, closed.a * straw.grown * (1.0 - footprint), geometric_normal);
    }
    // Straw stands before a road too, where none grows.
    let strips = painted_straw(straw_lanes, straw_texture, blend.mask_map, print_world_texture,
        blend.print_world, masks_sampler, seen);
    if strips.a > 0.0 {
        look = under_straw(look, strips.rgb / strips.a, strips.a, geometric_normal);
    }
}

    pbr_input.material.base_color = vec4(look.albedo, pbr_input.material.base_color.a);
    pbr_input.N = look.normal;
    pbr_input.diffuse_occlusion = vec3(look.occlusion);
    pbr_input.material.perceptual_roughness = look.roughness;
    pbr_input.material.reflectance = vec3(look.reflectance);

    pbr_input.material.base_color = alpha_discard(pbr_input.material.flags, pbr_input.material.alpha_cutoff, pbr_input.material.base_color);

    // The rut's self-shadow and the terrain's baked shadow join the sun's shadow: each takes the
    // direct sunlight, and only that, where ground stands over the ray to the sun. They are sun
    // shadows like any other, so they lapse with them where the sun casts none (Shadows Off).
    pbr_input.directional_shadow_factor = sun * visibility(pbr_input.world_position.xyz);
    // The tanks near take of the sky's light, and only that.
    under_sky(&pbr_input, ground_open(pbr_input.world_position.xyz, pbr_input.N, masks_sampler));

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
