// The belt's vertex stage for its `StandardMaterial` look (`track::belt_draw::BeltShoes`): the shoe
// placed in the belt's frame (`track_belt.wesl`), then the shared stage (`placed_mesh.wesl`).

import super::placed_mesh::placed_vertex;
import super::track_belt::{belt_at, link_position, link_direction};

@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{Vertex, VertexOutput, decompress_vertex};
@else
import bevy_pbr::render::forward_io::{Vertex, VertexOutput, decompress_vertex};

@vertex
fn vertex(vertex_in: Vertex, @location(15) link: u32) -> VertexOutput {
    var vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let belt = belt_at(vertex_in.instance_index);
    vertex.position = link_position(belt, link, vertex.position);

@if(!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS) {
@if(VERTEX_NORMALS) {
    vertex.normal = link_direction(belt, link, vertex.normal);
}
@if(VERTEX_TANGENTS) {
    vertex.tangent = vec4<f32>(link_direction(belt, link, vertex.tangent.xyz), vertex.tangent.w);
}
}

    return placed_vertex(vertex, vertex_in.instance_index);
}
