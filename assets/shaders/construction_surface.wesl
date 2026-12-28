// The scatter constructions' surface (`src/construction_surface.rs` — `ConstructionMaterial`): the primary pack
// through bevy's standard PBR path on every face, the secondary pack swapped in on the timber. The
// primary pack is the walls' brick, or its own bark for a kind drawn in limbs. Such a kind's wood, bared
// by a break or on a hole's inner wall, is freshly split and wears no pack (`construction_wood.wesl`).
//
// THE VERTEX STAGE PUTS EVERY FACE IN METRES. The mesh (`construction_surface::unit_box`) is the unit
// cube each construction's block transform scales, its UV in face units: `uv = (p·t, −p·b)` for a
// corner `p`, tangent `t` and image-up `b = w · n × t`. Under the instance's transform a face unit
// along `t` spans `|M t|` metres and one along `b` spans `|M b|`, so scaling the two UV lanes by
// those lengths maps every face at one UV per metre, whatever the box's proportions and the
// instance's scale. The packs' own repeats are applied after: the primary's by the standard half's
// `uv_transform`, the secondary's by `surface.secondary_per_m`. A twig's UV is its place in the twig
// picture and keeps it: its tangent and image-up are unit vectors, and every instance is posed rigidly.
//
// Otherwise bevy's own mesh vertex stage (`bevy_pbr/src/render/mesh.wesl`) for an unskinned,
// unmorphed mesh, which a construction always is.
//
// DERIVATIVES ARE TAKEN ONCE, UP FRONT. The secondary branch is not uniform across a quad at the eaves or
// at a hole's rim, so its fetches are `textureSampleGrad` with the UV's gradients computed outside the
// branch. A hole is asked for after the primary pack's maps, whose derivatives a discard would break.
//
// A BREAK FACE IS CORE (`construction::view::relief`): lane `2 + lane` in UV1.x, its UV the
// asset-frame position along the element's run and up, in metres, its vertex colour its substance's
// exposed linear colour with its depth from the element's face in alpha. It draws that colour with
// the lane visual's mortar where a bed, head or leaf joint plane crosses it (heads and leaves
// shifting the visual's stagger of a unit each course), none for a visual without units, under its
// drawn normal, unoccluded, at the lane pack's roughness and metallic.
//
// HOLES AND TWIGS ONLY WHERE THE MATERIAL MAY DISCARD. A construction with a hole, and one of a kind
// that holds twigs, wears an alpha-masked material of its own (`construction::view::Look`), and only
// that variant compiles their paths (`construction_holes.wesl`, `construction_twigs.wesl`): every other
// construction draws exactly as it would without them.
//
// A TWIG IS DECIDED BEFORE ANY MAP IS READ, since most of a kite is gaps. Its lane is one value over
// a triangle, so the branch splits no quad, and the maps' own derivatives after it hold.
//
// EVERY DISCARD RETURNS. On Metal `discard` alone does not end the function, and a gap would be lit.

import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_functions,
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
import super::construction_twigs::{kept_samples, is_twig};

import super::construction_bindings::{
    surface,
    secondary_albedo_texture,
    secondary_sampler,
    secondary_normal_texture,
    secondary_arm_texture,
};
import super::construction_wood::split_wood;
import super::construction_pressed::trodden_down;
@if(MAY_DISCARD)
import super::construction_pressed::{pressed_table, trodden};
import super::terrain_shadow::visibility;

// Every construction mesh supplies UV1: x is the declared palette lane, 2 more on a break face, or a
// twig's own; y its hole tag.

struct SurfaceOutput {
    @location(0) color: vec4<f32>,
    // The samples the fragment is written to, of those its triangle covers.
@if(MAY_DISCARD && MULTISAMPLED)
    @builtin(sample_mask) samples: u32,
}

@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    var out: VertexOutput;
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
    // A dressing's tint (`construction::view`): the standard path multiplies the primary pack by it.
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
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> SurfaceOutput {
    var out: SurfaceOutput;
    let secondary_uv = in.uv * surface.secondary_per_m;
    let ddx = dpdx(secondary_uv);
    let ddy = dpdy(secondary_uv);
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
    if is_twig(in.uv_b.x) {
        if trodden(in.world_position.xyz, in.instance_index, in.uv_b.y, in.uv, true).gone {
            discard;
            return out;
        }
        out.color = lit_twig(in, is_front);
        return out;
    }
}

    // The primary pack, through the whole standard path: albedo, normal map against the mesh
    // tangents, ARM, and every non-texture material parameter.
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color *= vec4(surface.primary_tint, 1.0);

    // Through a hole the eye sees past the chunk, or the hole's inner wall: the chunk's own matter,
    // lit where the wall is and facing into the hole, without the face's normal map.
    var walled = false;
    var wall_at = vec3(0.0);
    var wall_normal = vec3(0.0);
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
}

    let core = in.uv_b.x > 1.5;
    let timber = in.uv_b.x - select(0.0, 2.0, core) > 0.5;
    if surface.barked == 1u && (timber || walled) {
        // A bare face's grain runs along its u, a limb along the v of its bark.
        let at = select(in.uv.yx, in.uv, timber);
        let split = split_wood(at, footprint);
        pbr_input.material.base_color = vec4(
            pbr_bindings::material.base_color.rgb * split.colour,
            pbr_input.material.base_color.a);
        pbr_input.N = pbr_input.world_normal;
        if timber {
            // A bare face's v, along which the wood rises, runs back along `across`.
            let across = cross(pbr_input.world_normal, in.world_tangent.xyz) * in.world_tangent.w;
            pbr_input.N = normalize(pbr_input.world_normal + split.slope * across);
        }
        pbr_input.diffuse_occlusion = vec3(1.0);
        pbr_input.material.perceptual_roughness = surface.wood_roughness;
        pbr_input.material.metallic = 0.0;
    } else if timber {
        let double_sided = (pbr_input.material.flags
            & pbr_types::STANDARD_MATERIAL_FLAGS_DOUBLE_SIDED_BIT) != 0u;
        let TBN = pbr_functions::calculate_tbn_mikktspace(pbr_input.world_normal, in.world_tangent);
        let albedo =
            textureSampleGrad(secondary_albedo_texture, secondary_sampler, secondary_uv, ddx, ddy).rgb
            * surface.secondary_tint;
        let tangent_normal =
            textureSampleGrad(secondary_normal_texture, secondary_sampler, secondary_uv, ddx, ddy).rgb;
        let arm =
            textureSampleGrad(secondary_arm_texture, secondary_sampler, secondary_uv, ddx, ddy).rgb;
        // The material's own factors multiply the secondary pack as they do the primary pack, so the two
        // answer to one material.
        var tint = vec3(1.0);
@if(VERTEX_COLORS) {
        tint = in.color.rgb;
}
        pbr_input.material.base_color = vec4(
            pbr_bindings::material.base_color.rgb * albedo * tint, pbr_input.material.base_color.a);
        pbr_input.N = pbr_functions::apply_normal_mapping(
            pbr_input.material.flags, TBN, double_sided, is_front, tangent_normal);
        pbr_input.diffuse_occlusion = vec3(arm.r);
        pbr_input.material.perceptual_roughness = pbr_bindings::material.perceptual_roughness * arm.g;
        pbr_input.material.metallic = pbr_bindings::material.metallic * arm.b;
    }

@if(VERTEX_COLORS) {
    // Only a construction view's mesh draws a break face, and it always carries colours.
    if core {
        let lane = select(0u, 3u, timber);
        let mortar = surface.breaks[lane];
        var joint = 0.0;
        if mortar.w > 0.0 {
            let units = surface.breaks[lane + 1u];
            let course = (in.uv.y - units.y) * units.x;
            let shift = surface.breaks[lane + 2u].x * floor(course);
            let head = in.uv.x * units.z + shift;
            let leaf = in.color.a * units.w + shift;
            // The distance to the nearest joint's centre plane, m.
            let off_joint = min(
                min(abs(fract(course + 0.5) - 0.5) / units.x, abs(fract(head + 0.5) - 0.5) / units.z),
                abs(fract(leaf + 0.5) - 0.5) / units.w);
            joint = 1.0 - smoothstep(
                0.5 * mortar.w - footprint, 0.5 * mortar.w + footprint, off_joint);
        }
        pbr_input.material.base_color = vec4(
            pbr_bindings::material.base_color.rgb * mix(in.color.rgb, mortar.rgb, joint),
            pbr_bindings::material.base_color.a);
        pbr_input.N = pbr_input.world_normal;
        pbr_input.diffuse_occlusion = vec3(1.0);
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
        pbr_input.V = pbr_functions::calculate_view(
            pbr_input.world_position, pbr_input.is_orthographic);
    }

    pbr_input.material.base_color = alpha_discard(pbr_input.material.flags, pbr_input.material.alpha_cutoff, pbr_input.material.base_color);
    out.color = lit(pbr_input);
    return out;
}
