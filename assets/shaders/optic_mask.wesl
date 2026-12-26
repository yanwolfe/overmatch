// The Gunner's surround: an opaque field with one circular hole in it, the glass. The CPU places the
// hole (`sight::glass::place_glass`): it follows the drawn gun, so its centre is the node's only
// while the camera looks along the gun's own glass.

import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct OpticMask {
    // xy: the glass centre in node UV. z: its radius, w: how far in from there its edge blurs, both
    // as fractions of the node's HEIGHT, so the hole stays a circle at any aspect ratio.
    glass: vec4<f32>,
    // What lies outside the glass, linear RGBA.
    surround: vec4<f32>,
}

@group(1) @binding(0)
var<uniform> mask: OpticMask;

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    // Height units in both axes: the UV offset is stretched by the node's aspect on x alone.
    let offset = (in.uv - mask.glass.xy) * vec2<f32>(in.size.x / max(in.size.y, 1.0), 1.0);
    // A zero blur would collapse the smoothstep's interval and undefine the edge.
    let blur = max(mask.glass.w, 1e-6);
    let surround = smoothstep(mask.glass.z - blur, mask.glass.z, length(offset));
    return vec4<f32>(mask.surround.rgb, mask.surround.a * surround);
}
