// The yard before the Garage's doors (`src/garage/yard.rs`): one mesh, the ground and the painted card
// that stands where it ends, seen through the doorway alone. The ground's light is painted too, for an eye
// at the room's rear; what this adds is the night mirrored in the puddles, which moves with the eye and the
// rain.
//
// `uv` is the ground's place on its picture; a `uv.y` of 2 marks the card, whose own place on the night's
// picture is where it stands. Light is cd/m2 until the last line.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{globals, view};
import super::garage_outside::{across_a_pixel, in_room, random};

struct YardParams {
    // The card, metres: its left edge, width, foot and height.
    card: vec4<f32>,
    // The doorway's left and right jamb and its top, and from there to the card, metres.
    doorway: vec3<f32>,
    far: f32,
    // Metres on the card, across and up, over which rough water runs the mirrored night together.
    smear: vec2<f32>,
    // Metres between falling drops, for two sizes of ring, and drops a second in each such square.
    ring_cells: vec2<f32>,
    ring_rates: vec2<f32>,
    // cd/m2 of full white in the ground's picture and in the night's.
    yard_white: f32,
    night_white: f32,
    // The mirrored sky over the seen one, and the share of their height at which houses are mirrored.
    sky: f32,
    houses: f32,
    // Slopes: the slow waves', and a ring's as it starts; then a ring's width, metres.
    wind: f32,
    ring: f32,
    ring_wide: f32,
}

@group(3) @binding(0) var<uniform> params: YardParams;
// Light, and in alpha how much of the place is standing water.
@group(3) @binding(1) var yard_texture: texture_2d<f32>;
// Light, and in alpha how much of it is sky. One sampler reads both.
@group(3) @binding(2) var night_texture: texture_2d<f32>;
@group(3) @binding(3) var picture_sampler: sampler;

/// Water's reflectance looked at straight down.
const WATER: f32 = 0.02;
/// How far a drop's ring runs before it dies, in squares.
const RING_REACH: f32 = 0.42;

/// A place `(x, z)` of the card's plane on the night's picture.
fn on_the_card(at: vec2<f32>) -> vec2<f32> {
    return (at - params.card.xz) / params.card.yw;
}

/// Kept off the picture's top and bottom rows: a mip mixes them with what lies past them.
fn kept_on(uv: vec2<f32>) -> vec2<f32> {
    return vec2(uv.x, clamp(uv.y, 0.004, 0.996));
}

/// The water's slope at `at`: a slow breath of wind, and one ring for every fallen drop. `far` metres from
/// the eye, which looks down at it by `dip`. What is finer than a pixel is let go, or it would crawl.
fn ripples(at: vec2<f32>, far: f32, dip: f32) -> vec2<f32> {
    let time = globals.time;
    let pixel = far * across_a_pixel() / max(dip, 0.02);
    var slope = vec2(1.0, 0.3) * cos(dot(at, vec2(6.1, 1.7)) + time * 1.3)
        + vec2(-0.5, 1.0) * cos(dot(at, vec2(-4.3, 8.9)) + time * 1.9 + 2.0 * sin(at.x * 1.9))
        + vec2(0.4, 1.0) * cos(dot(at, vec2(5.2, 13.7)) - time * 2.6 + 2.0 * sin(at.x * 2.7 + 1.0));
    slope *= params.wind * (1.0 - smoothstep(0.10, 0.30, pixel));
    let clear = 1.0 - smoothstep(0.03, 0.14, pixel);
    for (var size = 0u; size < 2u; size++) {
        let side = params.ring_cells[size];
        let square = at / side + f32(size) * 7.3;
        let cell = floor(square);
        let drops = time * params.ring_rates[size] + random(cell);
        let drop = floor(drops);
        let age = drops - drop;
        let fell = 0.5 + 0.3 * (vec2(random(cell + drop * 1.7), random(cell + drop * 2.3 + 9.0)) - 0.5);
        let out = (fract(square) - fell) * side;
        let radius = length(out);
        let off = (radius - age * side * RING_REACH) / params.ring_wide;
        let wave = exp(-off * off) * sin(off * 2.2) * (1.0 - age) * params.ring;
        slope += out / max(radius, 0.001) * wave * clear;
    }
    return slope;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let at = in_room(in.world_position.xyz);
    let eye = in_room(view.world_position);
    let ray = at - eye;
    let look = normalize(ray);
    // What the pictures' mips are chosen by comes first, since what follows branches: `level` is where
    // still water would mirror the card, for a rough one's own places jitter.
    let still = vec3(look.xy, -look.z);
    let level = on_the_card(at.xz + still.xz * (-params.far - at.y) / min(still.y, -0.05));
    let level_across = dpdx(level);
    let level_down = dpdy(level);
    let night = textureSample(night_texture, picture_sampler, kept_on(on_the_card(at.xz))).rgb;
    let ground = textureSample(yard_texture, picture_sampler, in.uv);
    // An eye that looks in past a wall would see it beside the room and over it.
    if at.y < 0.0 {
        let through = eye + ray * (eye.y / (eye.y - at.y));
        if through.x < params.doorway.x || through.x > params.doorway.y || through.z > params.doorway.z {
            discard;
        }
    }
    if in.uv.y > 1.5 {
        return vec4(night * params.night_white * view.exposure, 1.0);
    }

    let water = normalize(vec3(-ripples(at.xy, length(ray), -look.z), 1.0));
    // Out of the water and away over the yard, whatever a steep ripple would send it into.
    let bounced = reflect(look, water);
    let out = vec3(bounced.x, min(bounced.y, -0.05), abs(bounced.z) + 0.004);
    let away = out.xz * vec2(1.0, 1.0 / params.houses) * (-params.far - at.y) / out.y;
    let mirrored = textureSampleGrad(
        night_texture,
        picture_sampler,
        kept_on(on_the_card(at.xz + away)),
        level_across + vec2(params.smear.x / params.card.y, 0.0),
        level_down + vec2(0.0, params.smear.y / params.card.w),
    );
    let night_sky = mirrored.rgb * params.night_white * mix(1.0, params.sky, mirrored.a);
    // Schlick's law.
    let shine = WATER + (1.0 - WATER) * pow(1.0 - clamp(-dot(look, water), 0.02, 1.0), 5.0);
    // `ground.a`: how much of the place is water.
    let light = ground.rgb * params.yard_white + night_sky * shine * ground.a;
    return vec4(light * view.exposure, 1.0);
}
