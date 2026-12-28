// The clouds a blast throws (src/vfx/blast.rs).

import bevy_render::view::View;

// Resolution: how many pixels of the view one of the picture's stands for, each way.
override SHRINK: f32;

struct Cloud {
    at: vec3<f32>,
    radius: f32,
}

@group(0) @binding(0) var<uniform> view: View;
@if(MULTISAMPLED)
@group(0) @binding(1) var depth: texture_depth_multisampled_2d;
@else
@group(0) @binding(1) var depth: texture_depth_2d;

@if(LOOK)
@group(1) @binding(0) var<uniform> cloud: Cloud;

@if(!LOOK)
@group(1) @binding(0) var picture: texture_2d<f32>;
@if(!LOOK)
@group(1) @binding(1) var even: sampler;

struct Corner {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
}

// The distance along the view's axis of what the main pass drew at a pixel; the sky's is past all else.
fn solid_m(texel: vec2<i32>, sample: i32) -> f32 {
    let end = vec2<i32>(view.main_pass_viewport.zw) - 1;
    // The projection is infinite and reversed (src/near_blur.rs).
    return view.clip_from_view[3][2] / max(textureLoad(depth, min(texel, end), sample), 1e-7);
}

@if(LOOK)
@vertex
fn box(@builtin(vertex_index) vertex: u32) -> Corner {
    var sides = array<vec3<u32>, 12>(
        vec3<u32>(0, 2, 1), vec3<u32>(1, 2, 3), vec3<u32>(4, 5, 6), vec3<u32>(5, 7, 6),
        vec3<u32>(0, 1, 4), vec3<u32>(1, 5, 4), vec3<u32>(2, 6, 3), vec3<u32>(3, 6, 7),
        vec3<u32>(0, 4, 2), vec3<u32>(2, 4, 6), vec3<u32>(1, 3, 5), vec3<u32>(3, 7, 5),
    );
    let corner = sides[vertex / 3][vertex % 3];
    let share = vec3<f32>(f32(corner & 1), f32((corner >> 1) & 1), f32((corner >> 2) & 1));
    let world = cloud.at + (share * 2.0 - 1.0) * cloud.radius;
    return Corner(view.clip_from_world * vec4<f32>(world, 1.0), world);
}

@if(LOOK)
@fragment
fn look(in: Corner) -> @location(0) vec4<f32> {
    let away = normalize(in.world - view.world_position);
    let ahead = dot(away, -view.world_from_view[2].xyz);
    let eye = view.world_position - cloud.at;
    let middle = -dot(eye, away);
    let half = sqrt(max(cloud.radius * cloud.radius - dot(eye, eye) + middle * middle, 0.0));
    let start = max(middle - half, 0.0);
    let end = min(middle + half, solid_m(vec2<i32>(in.position.xy * SHRINK), 0) / ahead);
    if end <= start {
        discard;
    }
    let cover = 1.0 - exp(-0.5 * (end - start));
    let up = eye.y + away.y * start;
    return vec4<f32>(vec3<f32>(0.5, 0.2, 0.1) * (0.5 + 0.3 * up / cloud.radius) * cover, cover);
}

@if(!LOOK)
@vertex
fn whole(@builtin(vertex_index) vertex: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(vertex & 1) * 4.0 - 1.0, f32(vertex >> 1) * 4.0 - 1.0, 1.0, 1.0);
}

// How many samples of depth a pixel holds.
@if(!LOOK && MULTISAMPLED)
fn samples() -> i32 { return i32(textureNumSamples(depth)); }
@if(!LOOK && !MULTISAMPLED)
fn samples() -> i32 { return 1; }

@if(!LOOK)
@fragment
fn lay_over(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    // Four places of the picture round this pixel, each the mean of the two by two about it, which
    // holds all four starts of `look`.
    let drawn = ceil(view.main_pass_viewport.zw / SHRINK);
    let centre = position.xy / SHRINK - 1.0;
    let corner = floor(centre);
    let part = centre - corner;
    var near: array<vec4<f32>, 4>;
    var there: vec4<f32>;
    for (var k = 0; k < 4; k++) {
        let place = clamp(corner + vec2<f32>(f32(k & 1), f32(k >> 1)) + 1.0, vec2<f32>(1.0), drawn - 1.0);
        near[k] = textureSampleLevel(
            picture, even, place / vec2<f32>(textureDimensions(picture)), 0.0);
        there[k] = solid_m(vec2<i32>(place * SHRINK), 0);
    }
    if near[0].a + near[1].a + near[2].a + near[3].a + near[0].r + near[1].r + near[2].r + near[3].r <= 0.0 {
        discard;
    }
    let share = vec4<f32>((1.0 - part.x) * (1.0 - part.y), part.x * (1.0 - part.y),
        (1.0 - part.x) * part.y, part.x * part.y);
    // At an edge, the place whose depth is this pixel's counts; a pixel on the edge itself holds
    // samples of both sides, and gets the mean of what each would.
    var sum = vec4<f32>(0.0);
    for (var s = 0; s < samples(); s++) {
        let here = solid_m(vec2<i32>(position.xy), s);
        let weight = share / (0.02 + abs(there - here) / here);
        sum += (near[0] * weight.x + near[1] * weight.y + near[2] * weight.z + near[3] * weight.w)
            / (weight.x + weight.y + weight.z + weight.w);
    }
    return sum / f32(samples());
}
