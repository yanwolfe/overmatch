// The vertex stage of small rubble (`construction::view::crumbs::draw`): each box of the batch
// placed by its record, then the shared stage (`placed_mesh.wesl`). A batch carries normals and a
// white colour, no tangent.

import constants::MATERIAL_BIND_GROUP;
import super::placed_mesh::placed_vertex;

@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{Vertex, VertexOutput, decompress_vertex};
@else
import bevy_pbr::render::forward_io::{Vertex, VertexOutput, decompress_vertex};

// One crumb, as `Drawn` writes it. All zero is no crumb: its box is one point.
struct Crumb {
    at: vec3<f32>,
    turn: u32,
    half_size: vec3<f32>,
    colour: u32,
}

@group(MATERIAL_BIND_GROUP) @binding(100) var<storage, read> crumb_table: array<Crumb>;

// `v` turned by the unit quaternion `q`.
fn turned(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

// The turn a record packs; an empty one's is none.
fn turn_of(packed: u32) -> vec4<f32> {
    let q = unpack4x8snorm(packed);
    if dot(q, q) > 0.0 {
        return normalize(q);
    }
    return vec4(0.0, 0.0, 0.0, 1.0);
}

@vertex
fn vertex(vertex_in: Vertex, @location(15) record: u32) -> VertexOutput {
    var vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let crumb = crumb_table[record];
    let turn = turn_of(crumb.turn);
    vertex.position = crumb.at + turned(turn, vertex.position * crumb.half_size);

@if(!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS) {
@if(VERTEX_NORMALS) {
    // A normal scales by the inverse of its box's sides; an empty record has none to divide by.
    vertex.normal = turned(turn, normalize(vertex.normal / max(crumb.half_size, vec3(1e-4))));
}
}

@if(VERTEX_COLORS) {
    vertex.color *= vec4(unpack4x8unorm(crumb.colour).rgb, 1.0);
}

    return placed_vertex(vertex, vertex_in.instance_index);
}
