import constants::MATERIAL_BIND_GROUP;

// A component of a tank's damage model as it stands (`src/tank_viewer/damage/part.rs`): a video game's state only.
// It carries its own light, which goes with the eye: it reads the same at dusk, inside a hull that casts and from
// every side.

import bevy_pbr::render::{
    forward_io::VertexOutput, mesh_functions::get_local_from_world, mesh_view_bindings::view,
};

struct Part {
    // rgb: linear, above the level. w: the alpha by which the glass's dark backing leaves it as it is.
    tint: vec4<f32>,
    // rgb: below the level. w: 1 where it is hatched in `line`.
    gone: vec4<f32>,
    // rgb: the line at the level, or the hatch. w: the line's width, px.
    line: vec4<f32>,
    // xyz: the tank's up at rest, a unit in the mesh's own frame. w: how high along it the level lies (m).
    level: vec4<f32>,
    // x: from one hatch line to the next, px. y: a line's share of that.
    hatch: vec4<f32>,
    // xyz: toward the light, a unit in the eye's frame: right, up, back.
    light: vec4<f32>,
}

@group(MATERIAL_BIND_GROUP) @binding(0) var<uniform> part: Part;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let local = get_local_from_world(in.instance_index) * vec4(in.world_position.xyz, 1.0);
    let over = dot(part.level.xyz, local.xyz) - part.level.w;
    let pixel = fwidth(over);
    var rgb = select(part.tint.rgb, part.gone.rgb, over <= 0.0);
    let on_hatch = fract((in.position.x + in.position.y) / part.hatch.x) < part.hatch.y;
    let on_line = abs(over) < 0.5 * part.line.w * pixel;
    if (part.gone.w > 0.5 && on_hatch) || (part.gone.w < 0.5 && on_line) {
        rgb = part.line.rgb;
    }
    let light = (view.world_from_view * vec4(part.light.xyz, 0.0)).xyz;
    let lit = 0.5 + 0.5 * dot(normalize(in.world_normal), light);
    return vec4(rgb * lit, part.tint.w);
}
