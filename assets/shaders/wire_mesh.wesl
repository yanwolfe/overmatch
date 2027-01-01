// The vertex stage of the wires along a line of poles (`src/construction/view/wires.rs`), then the shared stage
// (`placed_mesh.wesl`). Each point of a wire comes twice, once for each edge of a strip, which is turned here to the eye
// about the wire's own way.
//
// NO WIRE IS DRAWN THINNER THAN A PIXEL. One that is thinner is drawn a pixel wide and hides as much less of what is
// behind it, so a far wire fades and does not break up into dots.

import constants::MATERIAL_BIND_GROUP;
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_functions::get_world_from_local,
    mesh_view_bindings::view,
};
import super::placed_mesh::placed_vertex;

// Half a wire's thickness, m.
@group(MATERIAL_BIND_GROUP) @binding(100) var<uniform> half_m: f32;

@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    var vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
// The mesh holds the wire's way in its normals, and in its UVs' x which edge a corner is, -1 or 1.
@if(VERTEX_NORMALS && VERTEX_UVS_A && VERTEX_COLORS) {
    // It stands unturned.
    let at = vertex.position + get_world_from_local(vertex_in.instance_index)[3].xyz;
    let to_eye = view.world_position - at;
    let half_pixel_m = length(to_eye) / (view.clip_from_view[1][1] * view.viewport.w);
    let drawn_m = max(half_m, half_pixel_m);
    let aside = cross(vertex.normal, to_eye);
    vertex.position += vertex.uv.x * drawn_m / max(length(aside), 1e-4) * aside;
    vertex.color = vec4(1.0, 1.0, 1.0, half_m / drawn_m);
}
    return placed_vertex(vertex, vertex_in.instance_index);
}
