// The constructions' prepass fragment (`src/construction_surface.rs`, `PREPASS_SHADER`): what is
// discarded of a construction with a hole (`construction_holes.wesl`), of a kind that holds twigs
// (`construction_twigs.wesl`), or of a piece that a track has pressed (`construction_pressed.wesl`). The
// shadow pass is a prepass, so a light passes through the gaps between twigs, and through a hole wherever
// its ray leaves the chunk through it; an inner wall casts where the face it is seen through would.
//
// No game camera carries a normal, motion-vector or deferred prepass (`scene_depth`), so the
// normal written here is the face's own, without the normal map bevy's `pbr_prepass.wesl` applies.

import bevy_pbr::{prepass::io::VertexOutput, render::{pbr_functions, pbr_prepass_functions}};
@if(MAY_DISCARD)
import super::construction_holes::{hole_at, SEE_THROUGH};
@if(MAY_DISCARD)
import super::construction_twigs::kept_samples;
@if(MAY_DISCARD)
import super::construction_pressed::in_the_mud;

@if(PREPASS_FRAGMENT)
import bevy_pbr::prepass::io::FragmentOutput;

// Skip a fragment the view's ray sees past: a gap between twigs, or a hole. A light's view draws one
// sample a pixel and no game camera draws a prepass, so a fragment is all there or not at all. The
// opaque material has neither, and runs this stage only where the light's depth is written by hand.
fn see_through(in: VertexOutput) {
@if(MAY_DISCARD && VERTEX_UVS_B) {
    if kept_samples(in.uv_b.x, in.uv) == 0u {
        discard;
    }
    if in_the_mud(in.world_position.xyz, in.instance_index, in.uv_b.y) {
        discard;
    }
    if hole_at(in.world_position.xyz, in.uv_b.y, in.instance_index).kind == SEE_THROUGH {
        discard;
    }
}
}

@if(PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    see_through(in);
    var out: FragmentOutput;
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.frag_depth = in.unclipped_depth;
}
@if(NORMAL_PREPASS) {
    let world_normal = pbr_functions::prepare_world_normal(in.world_normal, false, is_front);
    out.normal = vec4(world_normal * 0.5 + vec3(0.5), 1.0);
}
@if(MOTION_VECTOR_PREPASS) {
    out.motion_vector = pbr_prepass_functions::calculate_motion_vector(
        in.world_position, in.previous_world_position);
}
    return out;
}
@else
@fragment
fn fragment(in: VertexOutput) {
    see_through(in);
}
