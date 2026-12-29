// A `StandardMaterial` look that receives the terrain shadow (`src/terrain_shadow.rs`): bevy's own
// forward fragment (`bevy_pbr`'s `render/pbr.wesl`, its forward branch, forward decals included)
// with the field's visibility multiplied into the sun's shadow. It draws the track belt
// (`BeltShoes`), the inside of a tank on view (`tank_cut::CutLook`) and the hull marks
// (`TerrainShadowed` under bevy's forward decal, and without it the crushed rubble on the ground). The
// forward-only game runs no meshlet, deferred
// or OIT pass, so their branches are not carried.

import bevy_pbr::{
    render::{
        forward_io::{VertexOutput, FragmentOutput},
        pbr_fragment::pbr_input_from_standard_material,
        pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
        pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
    },
    decal::clustered::apply_decals,
};

@if(VISIBILITY_RANGE_DITHER)
import bevy_pbr::render::pbr_functions::visibility_range_dither;

@if(FORWARD_DECAL)
import bevy_pbr::decal::forward::get_forward_decal_info;

// What hangs on a tank asks for its contact shade, a belt (`BeltShoes`) by its block of the table and a
// mark (`TerrainShadowed`) by its tag. What has no tag there is ground, and asks as the ground does; the
// crumbs of small rubble bind none.
@if(BELT_CONTACT || MARK_CONTACT)
import bevy_pbr::render::pbr_bindings;
@if(BELT_CONTACT || MARK_CONTACT)
import super::contact::{part_open, under_sky};
@if(MARK_CONTACT)
import super::contact::ground_open;
@if(BELT_CONTACT)
import super::track_belt::{belt_at, belt_slot, off_link, on_link};
@if(BELT_CONTACT)
import super::surface_noise::noise_level;
@if(BELT_CONTACT)
import super::tank_dirt::{dirtied, is_dirty, on_shoe, Face};
@if(BELT_CONTACT)
import bevy_pbr::render::mesh_functions;
@if(MARK_CONTACT)
import super::tank_tag::{rides_turret, tank_tag};

import super::terrain_shadow::visibility;

@if(TANK_CUT)
import super::tank_cut::{cut_face, is_unseen, to_cut_face};

@fragment
fn fragment(vertex_output: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var in = vertex_output;

@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);

@if(FORWARD_DECAL)
    let forward_decal_info = get_forward_decal_info(in);
@if(FORWARD_DECAL)
    in.world_position = forward_decal_info.world_position;
@if(FORWARD_DECAL)
    in.uv = forward_decal_info.uv;

@if(TANK_CUT)
    let face = cut_face(in.world_position.xyz);

    var pbr_input = pbr_input_from_standard_material(in, is_front);
@if(BELT_CONTACT)
    let slot = belt_slot(in.instance_index);
@if(BELT_CONTACT) {
    let px = max(length(dpdx(in.world_position.xyz)), length(dpdy(in.world_position.xyz)));
    if is_dirty(slot) && (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        // The mesh writes a vertex's link in its second UV set (`track::belt_draw::repeated_shoes`).
        let link = u32(round(in.uv_b.x));
        let belt = belt_at(in.instance_index);
        let world_from_local = mesh_functions::get_world_from_local(in.instance_index);
        let local_from_world = mesh_functions::get_local_from_world(in.instance_index);
        // Belt from world and back, rotation only: a belt hangs from its tank unscaled.
        let turned = mat3x3(local_from_world[0].xyz, local_from_world[1].xyz, local_from_world[2].xyz);
        let lies = on_link(belt, link, (local_from_world * in.world_position).xyz, turned * pbr_input.world_normal);
        let bumped = on_link(belt, link, vec3(0.0), turned * pbr_input.N)[1];
        let clean = Face(
            pbr_input.material.base_color.rgb, pbr_input.material.perceptual_roughness,
            pbr_input.material.metallic, pbr_input.material.reflectance, bumped);
        let dirty = dirtied(clean, slot, on_shoe(slot, link, lies[0], lies[1]), noise_level(px));
        pbr_input.material.base_color = vec4(dirty.albedo, pbr_input.material.base_color.a);
        pbr_input.material.perceptual_roughness = dirty.roughness;
        pbr_input.material.metallic = dirty.metallic;
        pbr_input.material.reflectance = dirty.reflectance;
        pbr_input.N = normalize((world_from_local * vec4(off_link(belt, link, dirty.normal), 0.0)).xyz);
    }
}
@if(TANK_CUT) {
    // After every derivative: none may follow a discard.
    if is_unseen(in.world_position.xyz, is_front, face) {
        discard;
    }
}
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color
    );
    apply_decals(&pbr_input);
@if(TANK_CUT) {
    // What only lights up a mesh lights up the faces cut into it too.
    if !is_front && (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        to_cut_face(&pbr_input, face);
    }
}
    pbr_input.directional_shadow_factor *= visibility(pbr_input.world_position.xyz);
@if(BELT_CONTACT) {
    under_sky(&pbr_input, part_open(slot, false, pbr_input.world_position.xyz, pbr_input.N, pbr_bindings::base_color_sampler));
}
@if(MARK_CONTACT) {
    let tag = tank_tag(in.instance_index);
    var open = 1.0;
    if tag.slot == 0u {
        open = ground_open(pbr_input.world_position.xyz, pbr_input.N, pbr_bindings::base_color_sampler);
    } else {
        open = part_open(tag.slot, rides_turret(tag), pbr_input.world_position.xyz, pbr_input.N, pbr_bindings::base_color_sampler);
    }
    under_sky(&pbr_input, open);
}

    var out: FragmentOutput;
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);

@if(FORWARD_DECAL)
    out.color.a = min(forward_decal_info.alpha, out.color.a);

    return out;
}
