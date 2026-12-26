// The arcs round the aim (`loading_hud::arc`): stretches of one circle, each over its own dark rim.

import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct Stretch {
    // x: its middle, radians clockwise from the right. y: half its angle. z: half its width.
    place: vec4<f32>,
    // Linear RGBA.
    colour: vec4<f32>,
}

// Lengths in the node's own pixels.
struct Arcs {
    // xy: the circle's centre from the node's corner. z: its radius. w: how far the rim reaches past a stretch.
    circle: vec4<f32>,
    // Linear RGBA.
    rim: vec4<f32>,
    stretches: array<Stretch, 4>,
}

@group(1) @binding(0) var<uniform> arcs: Arcs;

// `colour` laid on `under`, whose channels are multiplied by its opacity.
fn over(under: vec4<f32>, colour: vec4<f32>, share: f32) -> vec4<f32> {
    let opacity = colour.a * clamp(share, 0.0, 1.0);
    return vec4(colour.rgb * opacity, opacity) + under * (1.0 - opacity);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let at = in.uv * in.size - arcs.circle.xy;
    let off = abs(length(at) - arcs.circle.z);
    var ink = vec4(0.0);
    for (var index = 0u; index < 4u; index += 1u) {
        let place = arcs.stretches[index].place;
        let middle = vec2(cos(place.x), sin(place.x));
        let turned = abs(atan2(middle.x * at.y - middle.y * at.x, dot(middle, at)));
        // How far inside the stretch's ends, and inside its edges.
        let along = (place.y - turned) * arcs.circle.z;
        let across = place.z - off;
        ink = over(ink, arcs.rim, min(along, across + arcs.circle.w) + 0.5);
        ink = over(ink, arcs.stretches[index].colour, min(along, across) + 0.5);
    }
    return vec4(ink.rgb / max(ink.a, 1e-6), ink.a);
}
