// The prepass fragment of a material that can be cut (`tank_cut.wesl`). Bevy runs it for one that may discard, a
// copy that is cut, and for all where the GPU has to be shown a depth beyond the light's near plane. The shadow
// pass is a prepass, so light falls into a tank through the cut. It tests no alpha: a tank is drawn opaque.
//
// No game camera carries a normal, motion-vector or deferred prepass (`scene_depth`).

import bevy_pbr::prepass::io::VertexOutput;

@if(TANK_CUT)
import super::tank_cut::is_cut_away;

@if(PREPASS_FRAGMENT)
import bevy_pbr::prepass::io::FragmentOutput;

fn cut(in: VertexOutput) {
@if(TANK_CUT) {
    if is_cut_away(in.world_position.xyz) {
        discard;
    }
}
}

@if(PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    cut(in);
    var out: FragmentOutput;
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.frag_depth = in.unclipped_depth;
}
    return out;
}
@else
@fragment
fn fragment(in: VertexOutput) {
    cut(in);
}
