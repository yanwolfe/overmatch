import constants::MATERIAL_BIND_GROUP;

// Armour the player looks through (`src/tank_viewer/damage/glass.rs`): clear seen square on, closed towards its
// edges, unlit. The dark backing behind it is drawn with this too, the same all over.

import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::view};

struct Tint {
    // rgb: linear. w: how much of what is behind it it hides, seen square on.
    colour: vec4<f32>,
    // x: how much more at its edges. y: how narrow they are. z: how bright what stands upright is.
    edge: vec4<f32>,
}

@group(MATERIAL_BIND_GROUP) @binding(0) var<uniform> tint: Tint;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let normal = normalize(in.world_normal);
    // An orthographic eye's rays are all alike.
    let is_orthographic = view.clip_from_view[3][3] == 1.0;
    let to_eye = select(view.world_position - in.world_position.xyz, view.world_from_view[2].xyz, is_orthographic);
    let square = abs(dot(normal, normalize(to_eye)));
    let hides = tint.colour.w + tint.edge.x * pow(saturate(1.0 - square), tint.edge.y);
    return vec4(tint.colour.rgb * mix(tint.edge.z, 1.0, abs(normal.y)), saturate(hides));
}
