// One plate of the Gunner's glass, or one aiming sign (`sight::plate`): strokes and triangles, filled
// or in outline, in the pixels of the node they stand on, so a turned node turns them and no size
// blurs them.

import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct Plate {
    // Linear RGBA.
    ink: vec4<f32>,
    rim: vec4<f32>,
    // No shape stands nearer the node's middle than x. The shapes are inked y in from their edges, and
    // the rim runs z out from the ink. The plate's origin stands w down the node.
    cut: vec4<f32>,
    // The share x of the whole is shown, as far as y down from the plate's origin.
    shown: vec4<f32>,
}

// `ends`: the stroke's two ends, or a triangle's first two corners. `rest`: the triangle's third
// corner, then half the stroke's width, which a triangle has none of.
struct Shape {
    ends: vec4<f32>,
    rest: vec4<f32>,
}

@group(1) @binding(0) var<uniform> plate: Plate;
@group(1) @binding(1) var<storage, read> shapes: array<Shape>;
// The node's height in equal bands from the top: the first of `shapes` a band holds, and the one
// after its last.
@group(1) @binding(2) var<storage, read> bands: array<vec2<u32>>;

fn to_segment(at: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let along = b - a;
    let share = clamp(dot(at - a, along) / max(dot(along, along), 1e-9), 0.0, 1.0);
    return distance(at, a + share * along);
}

fn side(at: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    return (b.x - a.x) * (at.y - a.y) - (b.y - a.y) * (at.x - a.x);
}

// How far `at` lies outside the shape, negative within it.
fn outside(at: vec2<f32>, shape: Shape) -> f32 {
    let a = shape.ends.xy;
    let b = shape.ends.zw;
    if shape.rest.z > 0.0 {
        return to_segment(at, a, b) - shape.rest.z;
    }
    let c = shape.rest.xy;
    let edge = min(min(to_segment(at, a, b), to_segment(at, b, c)), to_segment(at, c, a));
    let sides = vec3(side(at, a, b), side(at, b, c), side(at, c, a));
    let within = all(sides >= vec3(0.0)) || all(sides <= vec3(0.0));
    return select(edge, -edge, within);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let at = in.uv * in.size;
    if distance(at, 0.5 * in.size) < plate.cut.x || at.y - plate.cut.w > plate.shown.y {
        return vec4(0.0);
    }
    let count = arrayLength(&bands);
    let band = bands[min(u32(in.uv.y * f32(count)), count - 1u)];
    var nearest = 1e9;
    for (var index = band.x; index < band.y; index += 1u) {
        nearest = min(nearest, outside(at, shapes[index]));
    }
    // Outside the ink: past the shapes' edge, or deeper within it than the ink goes.
    let off = max(nearest, -nearest - plate.cut.y);
    let ink = plate.ink.a * clamp(0.5 - off, 0.0, 1.0);
    let rim = plate.rim.a * clamp(0.5 - off + plate.cut.z, 0.0, 1.0) * (1.0 - ink);
    let colour = (plate.ink.rgb * ink + plate.rim.rgb * rim) / max(ink + rim, 1e-6);
    return vec4(colour, plate.shown.x * (ink + rim));
}
