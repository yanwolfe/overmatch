// The vertex stage of a mesh whose material places each vertex by a table record (a belt's shoes,
// small rubble), in the main pass and in the prepass (depth, and shadow casting) alike:
// `PREPASS_PIPELINE` selects the matching IO. It is bevy's own mesh vertex stage (`bevy_pbr` 0.20.1
// `render/mesh.wesl` / `prepass/prepass.wesl`) without skinning or morph targets, which no such
// mesh carries. Main and prepass place a vertex through the one function, so the depth they write
// agrees.

import bevy_pbr::render::{mesh_functions, view_transformations::position_world_to_clip};

@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{UncompressedVertex, VertexOutput};
@else
import bevy_pbr::render::forward_io::{UncompressedVertex, VertexOutput};

// `vertex`, already placed in its instance's frame. `instance_index` is the entry point's own
// input, as bevy passes it: naga's dx12 output needs it so (gfx-rs/naga issue 2416).
fn placed_vertex(vertex: UncompressedVertex, instance_index: u32) -> VertexOutput {
    var out: VertexOutput;
    let world_from_local = mesh_functions::get_world_from_local(instance_index);
    out.world_position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);

@if(PREPASS_PIPELINE) {
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}
}

@if(VERTEX_UVS_A) {
    out.uv = vertex.uv;
}
@if(VERTEX_UVS_B) {
    out.uv_b = vertex.uv_b;
}

@if(!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS) {
@if(VERTEX_NORMALS) {
    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, instance_index);
}
@if(VERTEX_TANGENTS) {
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(world_from_local, vertex.tangent, instance_index);
}
}

@if(VERTEX_COLORS) {
    out.color = vertex.color;
}

@if(PREPASS_PIPELINE) {
@if(MOTION_VECTOR_PREPASS) {
    // The instance's previous transform carrying this frame's record: a record's own motion is not
    // a motion vector (no table history is kept, and no pass reads one).
    out.previous_world_position = mesh_functions::mesh_position_local_to_world(
        mesh_functions::get_previous_world_from_local(instance_index),
        vec4<f32>(vertex.position, 1.0)
    );
}
}

@if(VERTEX_OUTPUT_INSTANCE_INDEX) {
    out.instance_index = instance_index;
}

@if(VISIBILITY_RANGE_DITHER) {
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        instance_index, world_from_local[3]);
}

    return out;
}
