import constants::MATERIAL_BIND_GROUP;

// Armour the player looks through (`src/tank_viewer/damage/glass.rs`): clear seen square on, closed towards its
// edges, unlit. A face the section cuts into it is not clear.

import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::view};

@if(TANK_CUT)
import super::tank_cut::{cut_face, is_unseen, tank_cut};

struct Tint {
    // rgb: linear. w: how much of what is behind it it hides, seen square on.
    colour: vec4<f32>,
    // x: how much more at its edges. y: how narrow they are. z: how bright what stands upright is.
    edge: vec4<f32>,
}

@group(MATERIAL_BIND_GROUP) @binding(0) var<uniform> tint: Tint;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let normal = normalize(in.world_normal);
@if(TANK_CUT) {
    let face = cut_face(in.world_position.xyz);
    if is_unseen(in.world_position.xyz, is_front, face) {
        discard;
    }
    if !is_front {
        return vec4(tank_cut.face.rgb * (1.0 - tank_cut.lines.w * face.line), 1.0);
    }
}
    let square = abs(dot(normal, normalize(view.world_position - in.world_position.xyz)));
    let hides = tint.colour.w + tint.edge.x * pow(1.0 - square, tint.edge.y);
    return vec4(tint.colour.rgb * mix(tint.edge.z, 1.0, abs(normal.y)), saturate(hides));
}
