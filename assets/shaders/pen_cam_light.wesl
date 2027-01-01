import constants::MATERIAL_BIND_GROUP;

// What is light in the picture of a hit, and no body (`src/damage_cam/pen_cam/light.rs`): the round's way, debris,
// marks, the sign of a burst, the dark room behind the tank. A video game's damage model, game state only. Each
// stroke is a square spread out toward the eye, and stands at its true depth.

import bevy_pbr::render::{mesh_functions, mesh_view_bindings::view};
import super::pen_cam_tone::tone;

struct Stroke {
    // In the record's frame. Of a line its ends, w: how broad it is there, px. Of a mark xyz: its place, w: its radius
    // (m). Of a scar its two ends. Of a burst xyz: its place, w: its size (m).
    start: vec4<f32>,
    // Of a mark w: its least radius, px. Of a burst x: how far before it it is drawn (m), y: its age, 0 to 1, z: its
    // glow, w: its seed.
    end: vec4<f32>,
    // rgb: linear. Of a line w: how much it hides at that end. Of a mark it is its colour once it is cold, and w: how hot
    // it is still.
    first: vec4<f32>,
    // Of a mark rgb: its colour when it is hot.
    last: vec4<f32>,
    // Of a mark xyz: out of its face, a unit. w: what the stroke is.
    face: vec4<f32>,
}

struct Light {
    // x: a px as a share of the picture's height.
    picture: vec4<f32>,
    strokes: array<Stroke>,
}

@group(MATERIAL_BIND_GROUP) @binding(0) var<storage, read> light: Light;

const GROUND = 1u;
// What it hides it hides, or it only adds.
const LINE = 2u;
const GLOW = 3u;
const HOLE = 4u;
const CREW = 5u;
const SCAR = 6u;
const BURST = 7u;

struct Corner {
    @builtin(instance_index) instance_index: u32,
    // Of a square, from -1 to 1.
    @location(0) place: vec3<f32>,
    @location(1) stroke: u32,
}

struct Point {
    @builtin(position) clip: vec4<f32>,
    // Of a mark in its radii. Of a scar in metres from its first end, along and across.
    @location(0) at: vec2<f32>,
    @location(1) colour: vec4<f32>,
    @location(2) @interpolate(flat) radius: f32,
    @location(3) @interpolate(flat) stroke: u32,
}

@vertex
fn vertex(in: Corner) -> Point {
    let stroke = light.strokes[in.stroke];
    let to_world = mesh_functions::get_world_from_local(in.instance_index);
    let start = (to_world * vec4(stroke.start.xyz, 1.0)).xyz;
    let side = in.place.xy;
    var out: Point;
    out.stroke = in.stroke;
    out.at = side;
    out.clip = vec4(0.0, 0.0, 0.0, 1.0); // Of what is not drawn: its triangles have no area.
    switch u32(stroke.face.w) {
        case GROUND: {
            out.clip = vec4(side, 0.0, 1.0); // As far as anything can be.
        }
        case LINE, GLOW: {
            let end = (to_world * vec4(stroke.end.xyz, 1.0)).xyz;
            let run = 0.5 + 0.5 * side.y;
            let here = mix(start, end, run);
            let across = normalize(cross(end - start, here - view.world_position));
            let broad = mix(stroke.start.w, stroke.end.w, run) * pixel(here);
            out.clip = view.clip_from_world * vec4(here + across * 0.5 * side.x * broad, 1.0);
            out.colour = mix(stroke.first, stroke.last, run);
        }
        case HOLE, CREW, SCAR: {
            let normal = normalize((to_world * vec4(stroke.face.xyz, 0.0)).xyz);
            let to_eye = normalize(view.world_position - start);
            if dot(normal, to_eye) < 0.0 {
                return out; // On the far side of its body.
            }
            out.radius = max(stroke.start.w, stroke.end.w * pixel(start));
            // Before its face, which may curve.
            let over = start + normal * 0.004 + to_eye * 0.02;
            if u32(stroke.face.w) == SCAR {
                let leg = (to_world * vec4(stroke.end.xyz - stroke.start.xyz, 0.0)).xyz;
                let reach = 2.0 * out.radius;
                out.at = vec2(mix(-reach, length(leg) + reach, 0.5 + 0.5 * side.x), side.y * reach);
                let along = normalize(leg);
                let place = over + along * out.at.x + cross(normal, along) * out.at.y;
                out.clip = view.clip_from_world * vec4(place, 1.0);
                return out;
            }
            out.at = side * 4.5;
            let up = select(vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), abs(normal.y) > 0.9);
            let right = normalize(cross(up, normal));
            let place = over + (right * out.at.x + cross(normal, right) * out.at.y) * out.radius;
            out.clip = view.clip_from_world * vec4(place, 1.0);
        }
        case BURST: {
            out.at = side * 2.2;
            let near = start + normalize(view.world_position - start) * stroke.end.x;
            let right = view.world_from_view[0].xyz;
            let up = view.world_from_view[1].xyz;
            let place = near + (right * out.at.x + up * out.at.y) * stroke.start.w;
            out.clip = view.clip_from_world * vec4(place, 1.0);
        }
        default: {}
    }
    return out;
}

// A px of the picture at `place`, in metres.
fn pixel(place: vec3<f32>) -> f32 {
    let depth = max((view.clip_from_world * vec4(place, 1.0)).w, 0.05);
    return 2.0 * depth * light.picture.x / view.clip_from_view[1][1];
}

fn random(at: f32) -> f32 {
    return fract(sin(at * 127.1) * 43758.5453);
}

fn random_2(at: vec2<f32>) -> f32 {
    return fract(sin(dot(at, vec2(127.1, 311.7))) * 43758.5453);
}

fn noise(at: f32) -> f32 {
    let part = fract(at);
    return mix(random(floor(at)), random(floor(at) + 1.0), part * part * (3.0 - 2.0 * part));
}

fn noise_2(at: vec2<f32>) -> f32 {
    let cell = floor(at);
    let part = fract(at);
    let smooth_part = part * part * (3.0 - 2.0 * part);
    let low = mix(random_2(cell), random_2(cell + vec2(1.0, 0.0)), smooth_part.x);
    let high = mix(random_2(cell + vec2(0.0, 1.0)), random_2(cell + 1.0), smooth_part.x);
    return mix(low, high, smooth_part.y);
}

fn over(under: vec4<f32>, colour: vec3<f32>, share: f32) -> vec4<f32> {
    return vec4(mix(under.rgb, colour, share), max(under.a, share));
}

// The glow round a mark, `off` radii from its middle.
fn halo(off: f32, heat: f32) -> vec4<f32> {
    return over(vec4(0.0), vec3(1.9, 0.62, 0.12), exp(-max(off - 1.4, 0.0) * 1.3) * heat * 0.8);
}

fn hole(stroke: Stroke, at: vec2<f32>, soft: f32) -> vec4<f32> {
    let off = length(at);
    let rim = mix(stroke.first.rgb, stroke.last.rgb, stroke.first.w);
    let glow = over(halo(off, stroke.first.w), rim, 1.0 - smoothstep(1.5 - soft, 1.5 + soft, off));
    return over(glow, vec3(0.006), 1.0 - smoothstep(1.0 - soft, 1.0 + soft, off));
}

// Bare steel drawn out the way the round went, narrower toward its end.
fn scar(stroke: Stroke, at: vec2<f32>, radius: f32, across: f32) -> vec4<f32> {
    let far = length(stroke.end.xyz - stroke.start.xyz);
    let run = saturate(at.x / far);
    var off = length(vec2(at.x - run * far, at.y)) / radius;
    let glow = halo(off, stroke.first.w);
    let broad = mix(1.0, 0.25, run * run);
    off /= broad;
    let soft = across / (radius * broad);
    let scored = stroke.first.rgb * (0.55 + 0.7 * noise(at.y / radius * 7.0 + 31.0));
    let colour = mix(scored, stroke.last.rgb, stroke.first.w);
    return over(glow, colour, 1.0 - smoothstep(0.8 - soft, 1.0 + soft, off));
}

// The sign of a burst: a ball and rays that come at once and go, and a glow that stays.
fn burst(stroke: Stroke, at: vec2<f32>) -> vec3<f32> {
    let age = stroke.end.y;
    let seed = stroke.end.w;
    let far = length(at);
    let grown = 1.0 - pow(1.0 - min(age * 6.0, 1.0), 3.0);
    let turn = (atan2(at.y, at.x) / 6.28318 + 0.5) * 48.0;
    let ray = mix(noise(turn + seed), noise(seed), smoothstep(46.0, 48.0, turn));
    let rough = noise_2(at * 2.3 + seed) * 0.65 + noise_2(at * 5.1 + seed * 2.0) * 0.35;
    let left = max(1.0 - age, 0.0);
    let ball = far / (grown * (0.42 + 0.5 * rough) + 1e-4);
    let spike = far / (grown * mix(0.3, 1.15, ray * ray * ray) + 1e-4);
    let core = 1.15 * exp(-ball * ball * 1.5) * left * left
        + 0.9 * pow(max(1.0 - spike, 0.0), 1.6) * left * left * left;
    let fire = mix(vec3(2.6, 0.72, 0.09), vec3(7.0, 5.6, 3.8), smoothstep(0.15, 1.0, core)) * core;
    let glow = exp(-far * far * 2.0) * left * left * 0.8 + exp(-far * far * 9.0) * stroke.end.z;
    return (fire + vec3(1.7, 0.55, 0.1) * glow) * (1.0 - smoothstep(1.8, 2.2, far));
}

// What it adds, and how much of what is behind it it hides.
@fragment
fn fragment(in: Point) -> @location(0) vec4<f32> {
    let stroke = light.strokes[in.stroke];
    // Across a pixel.
    let soft = max(fwidth(in.at.x), fwidth(in.at.y));
    switch u32(stroke.face.w) {
        case GROUND: {
            let off = length(vec2(in.at.x * 0.8, in.at.y + 0.1));
            return vec4(mix(stroke.first.rgb, stroke.last.rgb, smoothstep(0.1, 1.25, off)), 1.0);
        }
        case LINE: {
            return vec4(shown(in.colour.rgb) * in.colour.a, in.colour.a);
        }
        case GLOW: {
            return vec4(shown(in.colour.rgb) * in.colour.a, 0.0);
        }
        case BURST: {
            return vec4(shown(burst(stroke, in.at)), 0.0);
        }
        case CREW: {
            let share = exp(-0.9 * dot(in.at, in.at));
            return vec4(shown(stroke.last.rgb * share) * share, share);
        }
        case HOLE: {
            let mark = hole(stroke, in.at, soft);
            return vec4(shown(mark.rgb) * mark.a, mark.a);
        }
        default: {
            let mark = scar(stroke, in.at, in.radius, soft);
            return vec4(shown(mark.rgb) * mark.a, mark.a);
        }
    }
}

fn shown(colour: vec3<f32>) -> vec3<f32> {
@if(TONEMAP_IN_SHADER) {
    return tone(colour);
}
@else {
    return colour;
}
}
