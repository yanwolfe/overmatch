// A `StandardMaterial` look that receives the terrain shadow (`src/terrain_shadow.rs`): bevy's own
// forward fragment (`bevy_pbr`'s `render/pbr.wesl`, its forward branch) with the field's visibility
// multiplied into the sun's shadow. It draws the track belt (`BeltShoes`), the surface of crushed
// rubble (`MoundShade`), small rubble (`CrumbTable`), the loose straw and the joinery. The forward-only
// game runs no meshlet, deferred or OIT pass and lays no forward decal, so their branches are not carried.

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

// A belt dresses its shoes and asks for its tank's contact shade by its block of the table. Crushed
// rubble is ground, and asks for that of every tank near, as the ground does; it shows the stones it is
// of. The crumbs on it show what broke of them, and ask for no contact shade.
@if(LOOSE_BRICK)
import super::crumb_look::broken;
@if(FINE_RUBBLE)
import super::fine_rubble::stony;
@if(GROUND_CONTACT)
import bevy_pbr::render::pbr_bindings;
@if(GROUND_CONTACT)
import super::contact::{ground_open, under_sky};
@if(BELT_CONTACT)
import super::contact::{part_open, under_sky};
@if(BELT_CONTACT)
import super::surface_noise::surface_sampler;
@if(BELT_CONTACT)
import super::track_belt::belt_slot;
@if(BELT_CONTACT)
import super::track_shoe::dress;

import super::terrain_shadow::visibility;

@fragment
fn fragment(vertex_output: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var in = vertex_output;

@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);

    var pbr_input = pbr_input_from_standard_material(in, is_front);
@if(BELT_CONTACT)
    let slot = belt_slot(in.instance_index);
@if(BELT_CONTACT) {
    let px = max(length(dpdx(in.world_position.xyz)), length(dpdy(in.world_position.xyz)));
    // The glow over a belt that is pointed at is unlit, and keeps its own colour.
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        // The mesh writes a vertex's link and how rubbed it is, 0 to 1, in its UVs (`track::belt_draw::repeated_shoes`).
        // A face seen edge on covers a sample or two of a pixel, whose centre lies many times the face's width outside
        // of it: read there, it may be far past 1, where the dust's law (`dirtied`) grows without bound.
        dress(&pbr_input, in.instance_index, slot, u32(round(in.uv.x)), saturate(in.uv.y), in.world_position.xyz, px);
    }
}
@if(LOOSE_BRICK || FINE_RUBBLE)
    let pixel = max(length(dpdx(in.world_position.xyz)), length(dpdy(in.world_position.xyz)));
@if(LOOSE_BRICK)
    broken(&pbr_input, in.uv, in.uv_b, pixel);
@if(FINE_RUBBLE)
    stony(&pbr_input, in.world_position.xyz, pixel);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color
    );
    apply_decals(&pbr_input);
    pbr_input.directional_shadow_factor *= visibility(pbr_input.world_position.xyz);
@if(BELT_CONTACT) {
    under_sky(&pbr_input, part_open(slot, false, pbr_input.world_position.xyz, pbr_input.N, surface_sampler));
}
@if(GROUND_CONTACT) {
    under_sky(&pbr_input, ground_open(pbr_input.world_position.xyz, pbr_input.N, pbr_bindings::base_color_sampler));
}

    var out: FragmentOutput;
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);

    return out;
}
