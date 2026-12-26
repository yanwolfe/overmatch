// Rain and the drips off the lintel, on the quad that fills the Garage's doorway (`src/garage/yard.rs`):
// each look through it is followed out to four upright planes, one read of the picture at each. Light is
// cd/m2 until the last line, premultiplied: a streak adds its own and hides a little of what is behind it.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{globals, view};
import super::garage_outside::{across_a_pixel, in_room, random};

struct RainParams {
    // By plane, the drips' first: metres out of the doorway, times a streak's own width, and how bright a
    // streak must be to show.
    planes: vec4<f32>,
    widened: vec4<f32>,
    thinned: vec4<f32>,
    // The lamp the rain is lit by, metres; then square metres added to its distance squared.
    lamp: vec3<f32>,
    lamp_near: f32,
    // A streak's luminance a metre from that lamp, and what the night adds.
    lamp_glow: vec3<f32>,
    // Metres a second.
    speed: f32,
    sky_glow: vec3<f32>,
    // Sideways metres for each metre of fall.
    lean: f32,
    // Metres the picture covers.
    tile: vec2<f32>,
    // Seconds of its fall over which a drip fades in.
    drip_shows: vec2<f32>,
    // The lintel's height, metres.
    top: f32,
    // The share of what lies behind it that a full streak hides.
    hides: f32,
}

@group(3) @binding(0) var<uniform> params: RainParams;
// Red: the streaks. Green: the drips.
@group(3) @binding(1) var rain_texture: texture_2d<f32>;
@group(3) @binding(2) var rain_sampler: sampler;

/// m/s2.
const GRAVITY: f32 = 9.81;
/// How much of the picture lies between one plane's rows and the next's, so no two fall in step.
const APART: f32 = 0.37;
/// Streaks never close over what lies behind them.
const DENSEST: f32 = 0.9;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let eye = in_room(view.world_position);
    let look = in_room(in.world_position.xyz) - eye;
    let pixel = length(look) * across_a_pixel();
    var light = vec3(0.0);
    var cover = 0.0;
    for (var plane = 0u; plane < 4u; plane++) {
        let out = (-params.planes[plane] - eye.y) / look.y;
        let at = eye + look * out;
        let drips = plane == 0u;
        if at.z < 0.0 || (drips && at.z > params.top) {
            continue;
        }
        let fallen = sqrt(2.0 * max(params.top - at.z, 0.0) / GRAVITY);
        var row = (at.z + params.speed * globals.time) / params.tile.y + f32(plane) * APART;
        if drips {
            // A drip starts at rest, so its row is a moment and not a height.
            row = globals.time - fallen;
        }
        let across = params.tile.x * params.widened[plane];
        // Each time the picture repeats down the plane, it does so elsewhere across.
        let column = (at.x - params.lean * at.z) / across + random(vec2(floor(row), f32(plane)));
        let texels = f32(textureDimensions(rain_texture).x) / across;
        let level = log2(max(pixel * out * texels, 1.0));
        let drop = textureSampleLevel(rain_texture, rain_sampler, vec2(column, fract(row)), level);
        var bright = drop.r;
        if drips {
            bright = drop.g * smoothstep(params.drip_shows.x, params.drip_shows.y, fallen);
        }
        let least = params.thinned[plane];
        bright = max(bright - least, 0.0) / (1.0 - least);
        let to_lamp = params.lamp - at;
        let lit = params.lamp_glow / (dot(to_lamp, to_lamp) + params.lamp_near);
        light += bright * (params.sky_glow + lit);
        cover += bright;
    }
    return vec4(light * view.exposure, min(cover * params.hides, DENSEST));
}
