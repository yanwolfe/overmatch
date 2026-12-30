import constants::MATERIAL_BIND_GROUP;

// The tank surface (`src/tank_surface.rs`, `TankSurfaceMaterial`): a material's visual, then what its
// tank wears where the visual takes paint — paint, camouflage and the number on the turret, weathered
// (`tank_weather.wesl`), worn off along the edges (`tank_wear.wesl`) and broken round the marks of its
// hits (`tank_hits.wesl`) — then the tank's dirt (`tank_dirt.wesl`) and the metal those hits have moved, through bevy's standard PBR
// lighting.
// Design: `.agents/docs/design/tank-surfaces.md`.
//
// TRIPLANAR IN THE REST FRAME, NEVER THROUGH UVS. A position is projected from the fragment's
// mesh-local position carried into its part's REST FRAME by the primitive's row of `rest_frames`
// (the row its tag names): the mesh-local frame through every node up to, and not including,
// the first one the tank file moves. Plates of one rigid part share that frame, so a pattern runs on
// across them; a moving part carries the frame with it, so nothing swims. The row is rigid (rotation
// and translation): the rest frame is in metres.
//
// Each projection axis reads a map at `uv = (a, −b)` for its two in-plane axes `(a, b)` — X: (z, y),
// Y: (x, z), Z: (x, y) — so `+a` is the image's right and `+b` its top, the direction an OpenGL
// (`nor_gl`) normal map's green points. Normals blend by the whiteout rule in the rest frame and go to
// world space through the mesh's inverse transpose.
//
// A visual without maps breaks its colour up with a grain out of the noise (`surface_noise.wesl`), read
// at the rest-frame position.
//
// DERIVATIVES ARE TAKEN ONCE, UP FRONT. A projection whose weight is below `SKIP` is not sampled, a
// branch that is not uniform across a quad, so every fetch of a map is `textureSampleGrad` with
// gradients computed outside it, and every one of the noise names its level.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
};
import super::contact::{open_toward, part_open, sky_at_rest, under_sky};
import super::surface_noise::{grain_at, lost, noise_at, noise_level, surface_sampler};
import super::tank_dirt::{dirtied, is_dirty, on_body, on_wheel, Face, Lies};
import super::tank_edges::{plate_of, row_of, to_edge, Edges, REACH};
import super::tank_hits::{opened, struck_at};
import super::tank_places::{cell_at, stained_at, to_seam, Cells, Stained};
import super::tank_stripped::{stripped, Under};
import super::tank_tag::{rides_turret, tank_tag, FRAME_TURRET};
import super::tank_wear::{worn_off, DRAWN, MELTED};
import super::tank_weather::{spots_at, weathered, Rests, Weather, LINES_GONE, TURNING_OPEN};
import super::terrain_shadow::visibility;

enable primitive_index;

struct TankSurfaceParams {
    // rgb: the grain's second colour, linear. a: the share of the surface it holds.
    second: vec4<f32>,
    // Repeats of the visual's maps per metre.
    repeats_per_metre: f32,
    // The grain's relief, 0..1.
    relief: f32,
    // The grain's growth rings per metre, 0 for patches.
    rings_per_metre: f32,
    // One over the metres from one piece's wood to the next.
    pieces_per_metre: f32,
    // `FLAG_*` below.
    flags: u32,
    // Bare steel where the paint is gone: its colour, linear, its roughness in a, and its metallic.
    steel_metallic: f32,
    // How far the seams' texture tells one, m.
    seam_reach: f32,
    // The lane of the kind's table the places begin at.
    places: u32,
    steel: vec4<f32>,
    // The hull's and the turret's.
    bodies: array<Cells, 2>,
}

// What one tank wears (`src/tank_surface/coat.rs`), colours linear.
struct Coat {
    // rgb: the paint. a: its perceptual roughness (1 − sheen).
    paint: vec4<f32>,
    // rgb: the colours for the pattern's R, G and B coverage in turn. a: 1 where the paint names that
    // colour, 0 where it does not.
    pattern_colours: array<vec4<f32>, 3>,
    // What the number is painted in, and its middle along the turret (m).
    ink: vec3<f32>,
    middle: f32,
    // The colour of the line over the ink, and a digit's height (m), 0 without a number.
    line: vec3<f32>,
    height: f32,
    // Each digit: x along the row from its middle, y up (m), z its lean (rad), w which digit it is.
    digits: array<vec4<f32>, 3>,
    // Repeats of the pattern per metre, 0 without one.
    repeats_per_metre: f32,
    // The layers of `marks`: the pattern's, and the hand's that writes the number.
    pattern: u32,
    hand: u32,
    // How worn the tank is, 0..1.
    worn: f32,
    // The colour of the primer under its paint.
    primer: vec3<f32>,
    weather: Weather,
}

// One rest frame: the rows of the rigid 3×4 transform from a primitive's mesh-local frame to its
// part's rest frame. `wheel`: on a wheel, its hub in the hull's frame and the radius its belt runs on
// (m), all 0 on what is none. `edges`: the primitive's own sharp edges. `mover`: what it moves with, the
// hull 0. `strays`: how far this shape of it lies off the near one, m. `body_x` and on: as `x`, to the frame
// of the hull, or of the turret for what rides it, every part at rest. `low`, `high`: the corners of the box
// it fills there, m.
struct RestFrame {
    x: vec4<f32>,
    y: vec4<f32>,
    z: vec4<f32>,
    wheel: vec4<f32>,
    edges: Edges,
    low: vec3<f32>,
    mover: u32,
    high: vec3<f32>,
    strays: f32,
    body_x: vec4<f32>,
    body_y: vec4<f32>,
    body_z: vec4<f32>,
}

@group(MATERIAL_BIND_GROUP) @binding(100) var<uniform> surface: TankSurfaceParams;
@group(MATERIAL_BIND_GROUP) @binding(101) var visual_albedo: texture_2d<f32>;
// The one sampler of the extension, `surface_sampler` at 102 (repeat, trilinear, anisotropic): every map,
// the marks and the noise read through it. Bevy takes it from the image at 101, which a surface always
// binds: the visual's albedo, or a stand-in carrying the same sampler where the surface draws none
// (`src/tank_surface.rs`). Every sampler a material declares counts against the 16 a stage gets
// (MEASURED: wgpu's default `max_samplers_per_shader_stage`, wgpu-types 30 `limits.rs`).
@group(MATERIAL_BIND_GROUP) @binding(103) var visual_normal: texture_2d<f32>;
@group(MATERIAL_BIND_GROUP) @binding(104) var visual_arm: texture_2d<f32>;
// The patterns and hands every livery names, one a layer (`assets/materials/marks.ron`).
@group(MATERIAL_BIND_GROUP) @binding(105) var marks: texture_2d_array<f32>;
@group(MATERIAL_BIND_GROUP) @binding(106) var<storage, read> rest_frames: array<RestFrame>;
// One a slot.
@group(MATERIAL_BIND_GROUP) @binding(108) var<storage, read> coats: array<Coat>;

// The visual ships maps (`Maps` in `visuals.ron`); without, the standard half's factors are its look.
const FLAG_MAPS: u32 = 1u;
// The visual takes the tank's paint.
const FLAG_PAINT: u32 = 2u;
// The part wears its tank's pattern, where its paint has one.
const FLAG_PATTERNED: u32 = 4u;
// The visual carries a grain (`Grain` in `visuals.ron`).
const FLAG_GRAIN: u32 = 8u;

// A projection weighing less than this is skipped and the rest renormalised. ASSUMED.
const SKIP: f32 = 0.02;

// The in-plane axes `(a, −b)` of projection `axis` (0 X, 1 Y, 2 Z) of a rest-frame position or of
// one of its screen derivatives.
fn project(p: vec3<f32>, axis: u32) -> vec2<f32> {
    switch axis {
        case 0u: { return vec2(p.z, -p.y); }
        case 1u: { return vec2(p.x, -p.z); }
        default: { return vec2(p.x, -p.y); }
    }
}

// The whiteout blend of tangent-space normal `t` (read on projection `axis`) onto the rest-frame
// surface normal `n`: a rest-frame vector, unnormalised.
fn whiteout(t: vec3<f32>, n: vec3<f32>, axis: u32) -> vec3<f32> {
    switch axis {
        case 0u: {
            let b = vec3(t.xy + n.zy, abs(t.z) * n.x);
            return b.zyx;
        }
        case 1u: {
            let b = vec3(t.xy + n.xz, abs(t.z) * n.y);
            return b.xzy;
        }
        default: {
            return vec3(t.xy + n.xy, abs(t.z) * n.z);
        }
    }
}

struct Grained {
    albedo: vec3<f32>,
    roughness: f32,
    metallic: f32,
    // What the relief adds to the normal, along the axes of the position.
    tilt: vec3<f32>,
}

// The bare numbers of the two grains are TASTE, judged by eye on both tanks: how a patch and a ring
// are drawn. What tells one visual from another is in `visuals.ron`.

// Patches of the second colour over the first, and an uneven surface.
fn patches(first: Grained, p: vec3<f32>, level: f32) -> Grained {
    const BROAD: f32 = 1.6;
    const FINE: f32 = 24.0;
    let broad = grain_at(p, BROAD, BROAD, 0.0, level);
    let fine = grain_at(p, FINE, FINE, 2.0, level);
    // What the reads average away widens the edge between the two colours by the same variance
    // (five times, a smoothstep's own being a fifth of its half width squared), so the second colour
    // holds its authored share at every distance: within 0.05 for shares of 0.2 to 0.8, MEASURED.
    let edge = sqrt(0.048 + 0.103 * lost(level + log2(BROAD)) + 0.120 * lost(level + log2(FINE)));
    let share = smoothstep(-edge, edge,
        (surface.second.a - 0.5) * 0.62 + 0.45 * broad.w + 0.49 * fine.w);
    var out: Grained;
    out.albedo = mix(first.albedo, surface.second.rgb, share) * (1.0 + 0.16 * fine.w);
    out.roughness = clamp(
        first.roughness + 0.12 * share * (1.0 - first.roughness) + 0.05 * fine.w, 0.0, 1.0);
    out.metallic = first.metallic * (1.0 - 0.35 * share);
    out.tilt = fine.xyz * (0.004 + 0.053 * surface.relief);
    return out;
}

// Bare wood, `p` in the piece's own frame, its length along Z: a tree's growth rings round a pith
// beside the piece, drawn out along its length. `px` is the pixel's size in metres.
fn wood(first: Grained, p: vec3<f32>, n: vec3<f32>, px: f32, level: f32) -> Grained {
    // Metres from the piece's middle to the pith.
    const PITH = vec2<f32>(0.045, 0.028);
    let rings = surface.rings_per_metre;
    let sway = noise_at(vec3(p.z * 0.7, 0.13, 0.37), 3.0).xy;
    // Never finer than 8 mm: sharper, the grain breaks up into streaks close by.
    let coarse = grain_at(p, 21.0, 0.8, 1.0, max(level, 0.0));
    let broad = grain_at(p, 1.6, 1.6, 0.0, level);
    let ring = fract(length(p.xy - PITH - 0.0011 * sway) * rings + 0.9 * coarse.w);
    // The dark wood of each summer's end; its average once a ring is no wider than a pixel.
    const LATE: f32 = 0.39;
    let late = mix(
        smoothstep(0.25, 0.92, ring) * (1.0 - smoothstep(0.95, 1.0, ring)),
        LATE,
        smoothstep(0.25, 0.9, px * rings),
    );
    let sawn = pow(abs(n.z), 4.0);
    let dark = saturate(
        surface.second.a + 0.62 * (late - LATE) + 0.28 * coarse.w + 0.25 * broad.w);
    // No two pieces come from one tree.
    let tone = 0.86 + 0.28 * fract(0.618 * round(p.z * surface.pieces_per_metre));
    var out = first;
    out.albedo = mix(first.albedo, surface.second.rgb, dark) * tone * (1.0 - 0.30 * sawn);
    out.tilt = vec3(coarse.xy, 0.0) * 0.024 * surface.relief * (1.0 - sawn);
    return out;
}

// A hand's layer: `CELLS` by `CELLS` square cells, the digits 0 to 9 from the top left. A digit's box
// is drawn over `BOX` of the layer inside its cell's empty rim, and stands `WIDE` of its height across
// (`scripts/visuals/turret_digits.py`: 224 of 1024 texels).
const CELLS: f32 = 4.0;
const BOX: f32 = 0.21875;
const WIDE: f32 = 0.55;

// `colour` under the number of the tank in `slot`, at `p` in the turret's own frame with the normal
// `n`: on both sides, read from the front to the rear on one and from the rear to the front on the
// other, and never on a face that looks inward.
fn numbered(colour: vec3<f32>, slot: u32, p: vec3<f32>, n: vec3<f32>, dpx: vec3<f32>, dpy: vec3<f32>) -> vec3<f32> {
    let height = coats[slot].height;
    if height == 0.0 || n.x * p.x <= 0.0 {
        return colour;
    }
    // From outside, +Z runs to the right on the side of −X and to the left on the other.
    let right = -sign(p.x);
    let at = vec2((p.z - coats[slot].middle) * right, p.y);
    var out = colour;
    for (var nth = 0u; nth < 3u; nth++) {
        let digit = coats[slot].digits[nth];
        let c = cos(digit.z);
        let s = sin(digit.z);
        // From the turret's side to the layer: the lean undone, y down as a picture runs.
        let drawn = mat2x2(c / WIDE, s, s / WIDE, -c) * (BOX / height);
        let off = drawn * (at - digit.xy);
        // The whole cell: its rim holds what the smaller levels spread past the box.
        if any(abs(off) > vec2(0.5 / CELLS)) {
            continue;
        }
        let cell = vec2(digit.w % CELLS, floor(digit.w / CELLS)) + 0.5;
        let cover = textureSampleGrad(
            marks, surface_sampler, cell / CELLS + off, coats[slot].hand,
            drawn * vec2(dpx.z * right, dpx.y), drawn * vec2(dpy.z * right, dpy.y)).rg;
        out = mix(mix(out, coats[slot].ink, cover.r), coats[slot].line, cover.g);
    }
    return out;
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
    @builtin(primitive_index) nth: u32,
) -> FragmentOutput {
@if(VERTEX_UVS_B)
    // A triangle a section has brought says which one it is a part of (`tank_viewer::section`): one more than its
    // number, 0 on all others.
    let triangle = select(nth, u32(round(in.uv_b.x)) - 1u, in.uv_b.x > 0.5);
@if(!VERTEX_UVS_B)
    let triangle = nth;
    // The standard half: the material's factors (white and 1 under a pack, the visual's own on a
    // finish), bevy's own normal preparation and every non-texture parameter.
    var pbr_input = pbr_input_from_standard_material(in, is_front);

    let world_from_local = mesh_functions::get_world_from_local(in.instance_index);
    let local_from_world = mesh_functions::get_local_from_world(in.instance_index);
    let tag = tank_tag(in.instance_index);
    let row = rest_frames[tag.row];
    let local = local_from_world * in.world_position;
    let p = vec3(dot(row.x, local), dot(row.y, local), dot(row.z, local));
    let rests = vec3(dot(row.body_x, local), dot(row.body_y, local), dot(row.body_z, local));
    let dpx = dpdx(p);
    let dpy = dpdy(p);
    // Rest from local, rotation only (the rows are rigid), and the normal's way back to world:
    // local → world through the mesh's inverse transpose.
    let rest_from_local = transpose(mat3x3(row.x.xyz, row.y.xyz, row.z.xyz));
    let world_m3 = mat3x3(world_from_local[0].xyz, world_from_local[1].xyz, world_from_local[2].xyz);
    let local_m3 = mat3x3(local_from_world[0].xyz, local_from_world[1].xyz, local_from_world[2].xyz);
    let local_n = transpose(world_m3) * pbr_input.world_normal;
    let n = normalize(rest_from_local * local_n);
    let faces = normalize(local_n * mat3x3(row.body_x.xyz, row.body_y.xyz, row.body_z.xyz));

    // How sharply the projections hand over around an edge: the weight of an axis is the eighth power
    // of the normal's component along it. ASSUMED: a fillet of a few degrees blends, a flat plate reads
    // one projection.
    let square = n * n;
    let fourth = square * square;
    var weights = fourth * fourth;
    weights /= weights.x + weights.y + weights.z;
    weights = select(weights, vec3(0.0), weights < vec3(SKIP));
    weights /= weights.x + weights.y + weights.z;

    let px = max(length(dpx), length(dpy));
    let level = noise_level(px);
    let to_eye = normalize(rest_from_local * (local_m3 * pbr_input.V));
    let struck = struck_at(tag.slot, row.mover, row.strays, p, n, to_eye, px, level);

    let flags = surface.flags;
    let paint = (flags & FLAG_PAINT) != 0u;
    var albedo = pbr_input.material.base_color.rgb;
    var roughness = pbr_input.material.perceptual_roughness;
    var metallic = pbr_input.material.metallic;
    var occlusion = 1.0;
    var normal = n;

    if (flags & FLAG_MAPS) != 0u {
        let s = surface.repeats_per_metre;
        var sampled_albedo = vec3(0.0);
        var arm = vec3(0.0);
        var blended = vec3(0.0);
        for (var axis = 0u; axis < 3u; axis++) {
            let w = weights[axis];
            if w <= 0.0 {
                continue;
            }
            let uv = project(p, axis) * s;
            let ddx = project(dpx, axis) * s;
            let ddy = project(dpy, axis) * s;
            // Paint covers all of a visual but its relief.
            if !paint {
                sampled_albedo += w * textureSampleGrad(visual_albedo, surface_sampler, uv, ddx, ddy).rgb;
                arm += w * textureSampleGrad(visual_arm, surface_sampler, uv, ddx, ddy).rgb;
            }
            let t = textureSampleGrad(visual_normal, surface_sampler, uv, ddx, ddy).rgb * 2.0 - 1.0;
            blended += w * whiteout(t, n, axis);
        }
        if !paint {
            albedo *= sampled_albedo;
            occlusion = arm.r;
            roughness *= arm.g;
            metallic *= arm.b;
        }
        normal = normalize(blended);
    }

    if (flags & FLAG_GRAIN) != 0u {
        let first = Grained(albedo, roughness, metallic, vec3(0.0));
        var grained: Grained;
        if surface.rings_per_metre > 0.0 {
            grained = wood(first, p, n, px, level);
        } else {
            grained = patches(first, p, level);
        }
        albedo = grained.albedo;
        roughness = grained.roughness;
        metallic = grained.metallic;
        normal = normalize(n - (grained.tilt - n * dot(grained.tilt, n)));
    }

    let turns = row.wheel.w > 0.0;
    let dirty = is_dirty(tag.slot);
    var sky = vec4(0.0);
    if !turns && (paint || dirty) {
        sky = sky_at_rest(tag.slot, rides_turret(tag), rests, faces, surface_sampler);
    }

    if paint {
        let slot = tag.slot;
        albedo = coats[slot].paint.rgb;
        roughness = coats[slot].paint.a;
        metallic = 0.0;
        let s = coats[slot].repeats_per_metre;
        if (flags & FLAG_PATTERNED) != 0u && s > 0.0 {
            let pattern = coats[slot].pattern;
            var coverage = vec3(0.0);
            for (var axis = 0u; axis < 3u; axis++) {
                let w = weights[axis];
                if w <= 0.0 {
                    continue;
                }
                let uv = project(p, axis) * s;
                coverage += w * textureSampleGrad(
                    marks, surface_sampler, uv, pattern, project(dpx, axis) * s,
                    project(dpy, axis) * s).rgb;
            }
            let first = coats[slot].pattern_colours[0];
            let second = coats[slot].pattern_colours[1];
            let third = coats[slot].pattern_colours[2];
            coverage *= vec3(first.a, second.a, third.a);
            // A pattern's coverage is non-negative and sums to at most 1 per texel
            // (`scripts/visuals/camo_stripes.py` cuts the second colour by the first), and linear
            // filtering and the projection blend keep that bound. Quantisation and compression can
            // push a sum just past 1, and a pattern made otherwise further: such a sum is scaled
            // back so the base paint's weight never goes negative.
            coverage /= max(1.0, coverage.r + coverage.g + coverage.b);
            albedo = albedo * (1.0 - coverage.r - coverage.g - coverage.b)
                + first.rgb * coverage.r + second.rgb * coverage.g + third.rgb * coverage.b;
        }
        if tag.frame == FRAME_TURRET {
            albedo = numbered(albedo, slot, p, n, dpx, dpy);
        }
        let own = row_of(row.edges, triangle);
        var edge = REACH;
        if px < LINES_GONE {
            edge = to_edge(row.edges, own, local.xyz);
        }
        let open = select(open_toward(sky, faces), TURNING_OPEN, turns);
        let spots = spots_at(rests, level);
        var seam = surface.seam_reach;
        var stained = Stained(0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        if !turns {
            let cells = surface.bodies[u32(rides_turret(tag))];
            let cell = cell_at(cells, rests);
            if px < LINES_GONE {
                seam = to_seam(cell, cells, rests, surface.seam_reach);
            }
            stained = stained_at(
                cell, surface.places, cells, rests, faces, spots.middle, spots.fine, px, level);
        }
        let handled = row.edges.handled;
        let painted = weathered(
            Face(albedo, roughness, metallic, pbr_input.material.reflectance, normal), coats[slot].weather,
            Rests(rests, faces, row.low, row.high, plate_of(own, row.body_y.w), turns, open, edge, handled, seam,
                stained),
            spots, px, level);
        albedo = painted.albedo;
        roughness = painted.roughness;
        let under = Under(coats[slot].primer, surface.steel.rgb, surface.steel.a, surface.steel_metallic);
        let worn = coats[slot].worn;
        // Boots wear an edge as hands do.
        let used = worn * max(handled, 0.8 * stained.trodden) * (1.0 - smoothstep(DRAWN, MELTED, px));
        var gone = 0.0;
        if used > 0.0 {
            let off = worn_off(used, worn, edge, spots, level);
            gone = off.x;
            let face = stripped(painted, under, off.x, off.y);
            albedo = face.albedo;
            roughness = face.roughness;
            metallic = face.metallic;
        }
        if struck.gone > gone {
            let face = stripped(painted, under, struck.gone, struck.soft);
            albedo = mix(albedo, face.albedo, struck.share);
            roughness = mix(roughness, face.roughness, struck.share);
            metallic = mix(metallic, face.metallic, struck.share);
        }
    }

    if dirty {
        var lies: Lies;
        if turns {
            lies = on_wheel(tag.slot, row.wheel.xyz, row.wheel.w, p, n);
        } else {
            let over = open_toward(sky, vec3(0.0, 1.0, 0.0));
            lies = on_body(tag.slot, rides_turret(tag), rests, faces.y, over, p, n);
        }
        lies.rubbed = max(lies.rubbed, struck.swept);
        let clean = Face(albedo, roughness, metallic, pbr_input.material.reflectance, normal);
        let soiled = dirtied(clean, tag.slot, lies, level);
        albedo = soiled.albedo;
        roughness = soiled.roughness;
        metallic = soiled.metallic;
        pbr_input.material.reflectance = soiled.reflectance;
        normal = soiled.normal;
    }

    if struck.touched {
        let cut = opened(Face(albedo, roughness, metallic, pbr_input.material.reflectance, normal), n, struck);
        albedo = cut.albedo;
        roughness = cut.roughness;
        metallic = cut.metallic;
        pbr_input.material.reflectance = cut.reflectance;
        normal = cut.normal;
        let open = mix(1.0, struck.open, struck.inside);
        occlusion *= open;
        pbr_input.specular_occlusion *= open;
        pbr_input.directional_shadow_factor *= mix(1.0, struck.sunlit, struck.inside);
    }

    pbr_input.material.base_color = vec4(albedo, pbr_input.material.base_color.a);
    pbr_input.material.perceptual_roughness = roughness;
    pbr_input.material.metallic = metallic;
    pbr_input.diffuse_occlusion *= occlusion;
    pbr_input.N = normalize(transpose(local_m3) * (transpose(rest_from_local) * normal));

    pbr_input.material.base_color = alpha_discard(pbr_input.material.flags, pbr_input.material.alpha_cutoff, pbr_input.material.base_color);
    pbr_input.directional_shadow_factor *= visibility(pbr_input.world_position.xyz);
    under_sky(&pbr_input, part_open(tag.slot, rides_turret(tag), pbr_input.world_position.xyz, pbr_input.N, surface_sampler));

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
