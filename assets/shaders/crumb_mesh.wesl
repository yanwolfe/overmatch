// The vertex stage of small rubble (`construction::view::crumbs::draw`): each slot of the batch drawn
// as its record's form, placed by that record, then the shared stage (`placed_mesh.wesl`). What the
// batch's mesh carries is which record and which of a form's corners a vertex is; its position, normal
// and UVs only declare what this stage writes.

import super::crumb_table::{FORM_CORNERS, crumb_forms, crumb_table};
import super::placed_mesh::placed_vertex;

@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{Vertex, VertexOutput, decompress_vertex};
@else
import bevy_pbr::render::forward_io::{Vertex, VertexOutput, decompress_vertex};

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

// `slot`: the record in its low half, the form's corner in its high one.
@vertex
fn vertex(vertex_in: Vertex, @location(15) slot: u32) -> VertexOutput {
    var vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let record = slot & 0xffffu;
    let crumb = crumb_table[record];
    let corner = crumb_forms[crumb.form * FORM_CORNERS + (slot >> 16u)];
    let turn = turn_of(crumb.turn);
    let own = corner[0].xyz * crumb.half_size;
    vertex.position = crumb.at + turned(turn, own);

@if(!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS) {
@if(VERTEX_NORMALS) {
    // A normal scales by the inverse of its box's sides; an empty record has none to divide by, and a
    // triangle of no size no normal.
    vertex.normal = turned(turn, normalize(corner[1].xyz / max(crumb.half_size, vec3(1e-4)) + vec3(0.0, 1e-9, 0.0)));
}
}

    // For the fragment: its place on the crumb, m, and the record with whether its face is broken.
@if(VERTEX_UVS_A) {
    vertex.uv = own.xy;
}
@if(VERTEX_UVS_B) {
    vertex.uv_b = vec2(own.z, f32(2u * record) + corner[0].w);
}

    return placed_vertex(vertex, vertex_in.instance_index);
}
