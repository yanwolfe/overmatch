// The scatter constructions' surface (`src/construction_surface.rs` — `ConstructionMaterial`): on every face the
// one layer of the arrays that its vertices name, or, on a construction of a kind drawn in limbs, that kind's
// bark through bevy's standard PBR path. Such a kind's wood, bared by a break or on a hole's inner wall, is
// freshly split and wears no picture (`construction_wood.wesl`). So is the inner wall of a hole in any matter of no
// units; in a wall of units it shows their ends, beds and broken core (`construction_torn.wesl`).
//
// THE VERTEX STAGE PUTS EVERY FACE IN METRES. A mesh (`construction::view::mesh`) carries its UV in units of
// its own frame: `uv = (p·t, −p·b)` for a corner `p`, tangent `t` and image-up `b = w · n × t`. Under the
// instance's transform a unit along `t` spans `|M t|` metres and one along `b` spans `|M b|`, so scaling the
// two UV lanes by those lengths maps every face at one UV per metre, whatever the instance's scale. The
// pictures' own repeats are applied after: a bark's by the standard half's `uv_transform`, a layer's by its
// `per_m`. A twig's UV is its place in the twig picture and keeps it: its tangent and image-up are unit
// vectors, and every instance is posed rigidly.
//
// Otherwise bevy's own mesh vertex stage (`bevy_pbr/src/render/mesh.wesl`) for an unskinned,
// unmorphed mesh, which a construction always is.
//
// ONE LAYER OR SHEET IS READ, WHATEVER THE FACE SHOWS. Where a coat has come off (`construction_coat.wesl`) or a hole
// bares what is under it, the layer is chosen before the arrays are read, so a pixel costs three fetches at most. The
// choice is not uniform across a quad, so they are `textureSampleGrad` with the UV's gradients taken outside of
// every branch. A hole is asked for after a bark's maps, whose derivatives a discard would break.
//
// A BREAK FACE IS CORE (`construction::view::relief`): its UV is the asset-frame position along the element's run
// and up, in metres, its vertex colour its substance's exposed linear colour with its depth from the element's
// face in alpha. It draws that colour with its layer's mortar where a bed, head or leaf joint plane crosses it
// (heads and leaves shifting the visual's stagger of a unit each course), none for a visual without units, under
// its drawn normal, unoccluded, at the layer's roughness and metallic.
//
// HOLES AND TWIGS ONLY WHERE THE MATERIAL MAY DISCARD. A construction with a hole, and one of a kind
// that holds twigs, wears an alpha-masked material of its own (`construction::view::Look`), and only
// that variant compiles their paths (`construction_holes.wesl`, `construction_twigs.wesl`): every other
// construction draws exactly as it would without them.
//
// A TWIG IS DECIDED BEFORE ANY MAP IS READ, since most of a kite is gaps. What a face shows is one value over
// a triangle, so the branch splits no quad, and the maps' own derivatives after it hold.
//
// EVERY DISCARD RETURNS. On Metal `discard` alone does not end the function, and a gap would be lit.

import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_functions,
    mesh_functions::get_tag,
    view_transformations::position_world_to_clip,
    pbr_fragment::{pbr_input_from_standard_material, pbr_input_from_vertex_output},
    pbr_bindings,
    pbr_functions,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types,
};
@if(MAY_DISCARD)
import super::construction_holes::{hole_at, SEE_THROUGH, INNER_WALL};
@if(MAY_DISCARD)
import super::construction_twigs::kept_samples;

import super::construction_bindings::{
    layer_albedo,
    layer_arm,
    layer_normal,
    sheet_albedo,
    sheet_normal,
    shown_of,
    surface,
    surface_sampler,
    wash_of,
    LIMED,
    MENDED,
};
import super::contact::under_sky;
import super::construction_coat::coat_at;
import super::construction_mends::mended_at;
import super::construction_torn::{Laid, of_units, stripped, Torn, torn_at};
import super::construction_wood::split_wood;
import super::construction_pressed::trodden_down;
@if(MAY_DISCARD)
import super::construction_pressed::{pressed_table, trodden};
import super::terrain_shadow::visibility;

// Every construction mesh supplies UV1: x says what the face shows (`shown_of`), y is its hole tag. An
// instance's tag is its construction's number on the map.

// Bevy's own `VertexOutput`, but for what it says of a face outside of that. A face seen edge on covers a sample or two
// of a pixel, whose centre lies many times its width beside it: read there, a colour may be far under 0 and blacken the
// pixel, and a normal is none. So those are read within the face. Where a point lies and its UV mean the same out there,
// and their slopes, by which a picture is read, hold from centre to centre alone.
struct SurfaceVertex {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) @interpolate(perspective, centroid) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) uv_b: vec2<f32>,
    @location(4) @interpolate(perspective, centroid) world_tangent: vec4<f32>,
@if(VERTEX_COLORS)
    @location(5) @interpolate(perspective, centroid) color: vec4<f32>,
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    @location(6) @interpolate(flat) instance_index: u32,
@if(VISIBILITY_RANGE_DITHER)
    @location(7) @interpolate(flat) visibility_range_dither: i32,
}

fn bevys(vertex: SurfaceVertex) -> VertexOutput {
    var out: VertexOutput;
    out.position = vertex.position;
    out.world_position = vertex.world_position;
    out.world_normal = vertex.world_normal;
    out.uv = vertex.uv;
    out.uv_b = vertex.uv_b;
    out.world_tangent = vertex.world_tangent;
@if(VERTEX_COLORS) {
    out.color = vertex.color;
}
@if(VERTEX_OUTPUT_INSTANCE_INDEX) {
    out.instance_index = vertex.instance_index;
}
@if(VISIBILITY_RANGE_DITHER) {
    out.visibility_range_dither = vertex.visibility_range_dither;
}
    return out;
}

struct SurfaceOutput {
    @location(0) color: vec4<f32>,
    // The samples the fragment is written to, of those its triangle covers.
@if(MAY_DISCARD && MULTISAMPLED)
    @builtin(sample_mask) samples: u32,
}

@vertex
fn vertex(vertex_in: Vertex) -> SurfaceVertex {
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    var out: SurfaceVertex;
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(
        vertex.normal, vertex_in.instance_index);
    out.world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local, vec4(trodden_down(vertex.position, vertex.uv_b.y), 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);

    let axes = mat3x3(world_from_local[0].xyz, world_from_local[1].xyz, world_from_local[2].xyz);
    let image_up = vertex.tangent.w * cross(vertex.normal, vertex.tangent.xyz);
    out.uv = vertex.uv * vec2(length(axes * vertex.tangent.xyz), length(axes * image_up));
    out.uv_b = vertex.uv_b;
@if(VERTEX_COLORS) {
    // What `construction::view` lays there: a tint over the picture, and its fourth number on a break, a coat or a
    // sheet.
    out.color = vertex.color;
}
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(
        world_from_local, vertex.tangent, vertex_in.instance_index);

@if(VERTEX_OUTPUT_INSTANCE_INDEX) {
    out.instance_index = vertex_in.instance_index;
}
@if(VISIBILITY_RANGE_DITHER) {
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        vertex_in.instance_index, world_from_local[3]);
}
    return out;
}

// The light on `surface_input` under the terrain's shadow, and what the main pass does after it.
fn lit(surface_input: pbr_types::PbrInput) -> vec4<f32> {
    var pbr_input = surface_input;
    pbr_input.directional_shadow_factor *= visibility(pbr_input.world_position.xyz);
    return main_pass_post_lighting_processing(pbr_input, apply_pbr_lighting(pbr_input));
}

// A twig of its vertex colour: round, so it is lit as the side that faces the eye, leaning to the
// sky, and not as the flat kite it is drawn on. Its shadow is looked up along the same normal.
@if(MAY_DISCARD)
fn lit_twig(in: VertexOutput, is_front: bool) -> vec4<f32> {
    var pbr_input = pbr_input_from_vertex_output(in, is_front, false);
    // The material's own flags: among them the one that lets fog reach it.
    pbr_input.material.flags = pbr_bindings::material.flags;
    pbr_input.material.perceptual_roughness = surface.twig_roughness;
    pbr_input.N = normalize(pbr_input.V + vec3(0.0, surface.twig_lean, 0.0));
    pbr_input.world_normal = pbr_input.N;
    return lit(pbr_input);
}

@fragment
fn fragment(vertex: SurfaceVertex, @builtin(front_facing) is_front: bool) -> SurfaceOutput {
    let in = bevys(vertex);
    var out: SurfaceOutput;
    let shown = shown_of(in.uv_b.x);
    let ddx = dpdx(in.uv);
    let ddy = dpdy(in.uv);
    // Metres of UV one pixel spans.
    let footprint = max(fwidth(in.uv.x), fwidth(in.uv.y));

@if(MAY_DISCARD) {
    let kept = kept_samples(in.uv_b.x, in.uv);
    if kept == 0u {
        discard;
        return out;
    }
@if(MULTISAMPLED) {
    out.samples = kept;
}
    if shown.is_twig {
        if trodden(in.world_position.xyz, in.instance_index, in.uv_b.y, in.uv, true).gone {
            discard;
            return out;
        }
        out.color = lit_twig(in, is_front);
        return out;
    }
}

    // A kind's own bark, through the whole standard path: albedo, normal map against the mesh tangents, ARM. The
    // shared material holds no map there, and gives what no picture says.
    var pbr_input = pbr_input_from_standard_material(in, is_front);

    // Through a hole the eye sees past the chunk, or the hole's inner wall: the chunk's own matter,
    // lit where the wall is and facing into the hole, without the face's normal map.
    var walled = false;
    var wall_at = vec3(0.0);
    var wall_normal = vec3(0.0);
    var wall_open = 1.0;
    // What it is laid of, and its point and normal along the axes of that.
    var laid: Laid;
    var wall_place = vec3(0.0);
    var wall_way = vec3(0.0);
    var crushed = false;
    // How far beside a hole's edge this lies, 1 where a coat holds again.
    var struck = 1e3;
    // The share of the wood that a track has covered with mud, bark and break alike.
    var mud = 0.0;
@if(MAY_DISCARD) {
    let left = trodden(in.world_position.xyz, in.instance_index, in.uv_b.y, in.uv, false);
    if left.gone {
        discard;
        return out;
    }
    mud = left.mud;
    let hole = hole_at(in.world_position.xyz, in.uv_b.y, in.instance_index);
    if hole.kind == SEE_THROUGH {
        discard;
        return out;
    }
    walled = hole.kind == INNER_WALL;
    wall_at = hole.at;
    wall_normal = hole.normal;
    wall_open = hole.open;
    laid = hole.laid;
    wall_place = hole.place;
    wall_way = hole.way;
    crushed = hole.crushed;
    struck = hole.struck;
}

    // The wood of the wall, along its grain and across it; on the end of a splinter, over that end.
    let wall_grain = select(
        vec2(wall_place.x, select(wall_place.y, wall_place.z, abs(wall_way.y) > abs(wall_way.z))),
        wall_place.yz,
        abs(wall_way.x) > 0.7);

    let bared = !walled && !shown.is_break && stripped(laid, wall_place, struck);

    if surface.barked == 1u {
        if walled || bared || !shown.is_bark {
            // A bare face's grain runs along its u, a limb along the v of its bark.
            let at = select(select(in.uv, in.uv.yx, shown.is_bark), wall_grain, walled);
            let split = split_wood(surface.wood, at, footprint);
            pbr_input.material.base_color = vec4(split.colour, pbr_input.material.base_color.a);
            pbr_input.N = pbr_input.world_normal;
            if !shown.is_bark {
                // A bare face's v, along which the wood rises, runs back along `across`.
                let across = cross(pbr_input.world_normal, in.world_tangent.xyz) * in.world_tangent.w;
                pbr_input.N = normalize(pbr_input.world_normal + split.slope * across);
            }
            pbr_input.diffuse_occlusion = vec3(1.0);
            pbr_input.material.perceptual_roughness = surface.wood_roughness;
            pbr_input.material.metallic = 0.0;
        }
    } else {
        let number = get_tag(in.instance_index);
        var layer = select(shown.coat, shown.bare, walled || shown.is_break);
        let wash = wash_of(layer, number);
        var light = wash.colour;
        var damp = 0.0;
@if(VERTEX_COLORS) {
        // Only a construction view's mesh wears a coat or draws a break, and it always carries colours. A face
        // whose own matter comes off has nothing under it to show, and keeps it.
        if !walled && !shown.is_break {
            let wear = surface.layers[layer].wear;
            if wear == LIMED && shown.coat != shown.bare {
                let bare = wash_of(shown.bare, number).colour;
                let coat = coat_at(in.uv, in.color.a, number, wash, bare, footprint, struck);
                layer = select(layer, shown.bare, coat.gone);
                light = select(in.color.rgb, vec3(1.0), coat.gone) * coat.light;
                damp = coat.damp;
            } else if wear == MENDED {
                light = in.color.rgb * mix(wash.colour, wash.other, mended_at(in.uv, number, wash.course_m, footprint));
            } else {
                light *= in.color.rgb;
            }
        }
}
        let per_m = surface.layers[layer].per_m;
        let mortar = surface.layers[layer].breaks[0];
        var uv = in.uv * per_m;
        var torn: Torn;
        if walled && of_units(laid) {
            torn = torn_at(laid, wall_place, wall_way, crushed, mortar.w, footprint);
            uv = vec2(torn.picture.x, -torn.picture.y) * per_m;
        }
        var albedo: vec3<f32>;
        var tangent_normal: vec3<f32>;
        var arm: vec3<f32>;
        if layer >= surface.sheets_from {
            let sheet = layer - surface.sheets_from;
            albedo = textureSampleGrad(
                sheet_albedo, surface_sampler, uv, sheet, ddx * per_m, ddy * per_m).rgb;
            tangent_normal = textureSampleGrad(
                sheet_normal, surface_sampler, uv, sheet, ddx * per_m, ddy * per_m).rgb;
            arm = vec3(1.0, surface.layers[layer].roughness, 0.0);
        } else {
            albedo = textureSampleGrad(
                layer_albedo, surface_sampler, uv, layer, ddx * per_m, ddy * per_m).rgb;
            tangent_normal = textureSampleGrad(
                layer_normal, surface_sampler, uv, layer, ddx * per_m, ddy * per_m).rgb;
            arm = textureSampleGrad(
                layer_arm, surface_sampler, uv, layer, ddx * per_m, ddy * per_m).rgb;
        }
        pbr_input.material.base_color = vec4(albedo * light, 1.0);
        let double_sided = (pbr_input.material.flags
            & pbr_types::STANDARD_MATERIAL_FLAGS_DOUBLE_SIDED_BIT) != 0u;
        let TBN = pbr_functions::calculate_tbn_mikktspace(pbr_input.world_normal, in.world_tangent);
        pbr_input.N = pbr_functions::apply_normal_mapping(
            pbr_input.material.flags, TBN, double_sided, is_front, tangent_normal);
        pbr_input.diffuse_occlusion = vec3(arm.r);
        pbr_input.material.perceptual_roughness = mix(arm.g, surface.coat_damp_roughness, damp);
        pbr_input.material.metallic = arm.b;
@if(VERTEX_COLORS) {
        // Only what a script draws wears a sheet, and its fourth number is the share of the sky that the thing itself
        // lets reach the corner (`construction::drawn::Patch::skies`).
        if !walled && !shown.is_break && layer >= surface.sheets_from {
            under_sky(&pbr_input, saturate(in.color.a));
        }
        if walled || bared {
            pbr_input.diffuse_occlusion = vec3(1.0);
            if of_units(laid) {
                let fired = mix(pbr_input.material.base_color.rgb, laid.core * torn.grain, torn.core) * torn.light;
                pbr_input.material.base_color = vec4(mix(fired, mortar.rgb * torn.grain, torn.mortar), 1.0);
            } else {
                let grain = select(wall_place.xy + wall_place.xz * vec2(0.0, 1.0), wall_grain, walled);
                let split = split_wood(laid.core, grain, footprint);
                pbr_input.material.base_color = vec4(split.colour, 1.0);
                pbr_input.material.perceptual_roughness = surface.wood_roughness;
                pbr_input.material.metallic = 0.0;
            }
        } else if shown.is_break {
            var joint = 0.0;
            if mortar.w > 0.0 {
                let units = surface.layers[layer].breaks[1];
                let course = (in.uv.y - units.y) * units.x;
                let shift = surface.layers[layer].breaks[2].x * floor(course);
                let head = in.uv.x * units.z + shift;
                let leaf = in.color.a * units.w + shift;
                // The distance to the nearest joint's centre plane, m.
                let off_joint = min(
                    min(abs(fract(course + 0.5) - 0.5) / units.x, abs(fract(head + 0.5) - 0.5) / units.z),
                    abs(fract(leaf + 0.5) - 0.5) / units.w);
                joint = 1.0 - smoothstep(
                    0.5 * mortar.w - footprint, 0.5 * mortar.w + footprint, off_joint);
            }
            pbr_input.material.base_color = vec4(mix(in.color.rgb, mortar.rgb, joint), 1.0);
            pbr_input.N = pbr_input.world_normal;
            pbr_input.diffuse_occlusion = vec3(1.0);
        }
}
    }

@if(MAY_DISCARD) {
    pbr_input.material.base_color = vec4(
        mix(pbr_input.material.base_color.rgb, pressed_table.mud_linear, mud),
        pbr_input.material.base_color.a);
}

    if walled {
        pbr_input.world_position = vec4(wall_at, 1.0);
        pbr_input.world_normal = wall_normal;
        pbr_input.N = wall_normal;
        // The share of the light on a wall that meets a wall again: thrown back, and not out of the mouth. Each
        // round leaves that share of the one before: open x (1 + back + back^2 + ...) = open / (1 - back).
        let back = pbr_input.material.base_color.rgb * (1.0 - wall_open);
        pbr_input.diffuse_occlusion = wall_open / (1.0 - back);
        pbr_input.specular_occlusion = wall_open;
        pbr_input.V = pbr_functions::calculate_view(
            pbr_input.world_position, pbr_input.is_orthographic);
    }

    pbr_input.material.base_color = alpha_discard(pbr_input.material.flags, pbr_input.material.alpha_cutoff, pbr_input.material.base_color);
    out.color = lit(pbr_input);
    return out;
}
