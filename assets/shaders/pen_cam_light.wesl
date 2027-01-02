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

// Looks: `hit.strokes` in `assets/ui/tank_viewer.ron` says what each is.
struct Shade {
    halo: vec4<f32>,
    halo_from: vec4<f32>,
    hole: vec4<f32>,
    crew: vec4<f32>,
    scar: vec4<f32>,
    scored: vec4<f32>,
    burst: vec4<f32>,
    rough: vec4<f32>,
    ball: vec4<f32>,
    spikes: vec4<f32>,
    fire: vec4<f32>,
    fire_core: vec4<f32>,
    glow: vec4<f32>,
    glows: vec4<f32>,
    room: vec4<f32>,
}

struct Light {
    // x: a px as a share of the picture's height.
    picture: vec4<f32>,
    shade: Shade,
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

// Resolution: a square reaches so far that what fades on it has faded: of a mark in its radii, of a burst in its sizes.
const MARK_REACH = 4.5;
const BURST_REACH = 2.2;
// Resolution, metres: a mark lies so far before its face, which may curve, and so far toward the eye.
const BEFORE = vec2(0.004, 0.02);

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
            let over = start + normal * BEFORE.x + to_eye * BEFORE.y;
            if u32(stroke.face.w) == SCAR {
                let leg = (to_world * vec4(stroke.end.xyz - stroke.start.xyz, 0.0)).xyz;
                let reach = 2.0 * out.radius;
                out.at = vec2(mix(-reach, length(leg) + reach, 0.5 + 0.5 * side.x), side.y * reach);
                let along = normalize(leg);
                let place = over + along * out.at.x + cross(normal, along) * out.at.y;
                out.clip = view.clip_from_world * vec4(place, 1.0);
                return out;
            }
            out.at = side * MARK_REACH;
            let up = select(vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), abs(normal.y) > 0.9);
            let right = normalize(cross(up, normal));
            let place = over + (right * out.at.x + cross(normal, right) * out.at.y) * out.radius;
            out.clip = view.clip_from_world * vec4(place, 1.0);
        }
        case BURST: {
            out.at = side * BURST_REACH;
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

// The numbers of chance hold no look, only that none repeats in sight.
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
    let look = light.shade.halo;
    let from_rim = light.shade.halo_from;
    return over(vec4(0.0), look.rgb, exp(-max(off - from_rim.x, 0.0) * from_rim.y) * heat * look.w);
}

fn hole(stroke: Stroke, at: vec2<f32>, soft: f32) -> vec4<f32> {
    let look = light.shade.hole;
    let off = length(at);
    let rim = mix(stroke.first.rgb, stroke.last.rgb, stroke.first.w);
    let glow = over(halo(off, stroke.first.w), rim, 1.0 - smoothstep(look.y - soft, look.y + soft, off));
    return over(glow, vec3(look.x), 1.0 - smoothstep(1.0 - soft, 1.0 + soft, off));
}

// Bare steel drawn out the way the round went, narrower toward its end.
fn scar(stroke: Stroke, at: vec2<f32>, radius: f32, across: f32) -> vec4<f32> {
    let far = length(stroke.end.xyz - stroke.start.xyz);
    let run = saturate(at.x / far);
    var off = length(vec2(at.x - run * far, at.y)) / radius;
    let glow = halo(off, stroke.first.w);
    let look = light.shade.scar;
    let grooves = light.shade.scored;
    let broad = mix(1.0, look.x, run * run);
    off /= broad;
    let soft = across / (radius * broad);
    let scored = stroke.first.rgb * (grooves.x + grooves.y * noise(at.y / radius * grooves.z + 31.0));
    let colour = mix(scored, stroke.last.rgb, stroke.first.w);
    return over(glow, colour, 1.0 - smoothstep(look.y - soft, 1.0 + soft, off));
}

// The sign of a burst: a ball and rays that come at once and go, and a glow that stays.
fn burst(stroke: Stroke, at: vec2<f32>) -> vec3<f32> {
    let age = stroke.end.y;
    let seed = stroke.end.w;
    let far = length(at);
    let shade = light.shade;
    let grown = 1.0 - pow(1.0 - min(age * shade.burst.x, 1.0), 3.0);
    let rays = shade.burst.y;
    let turn = (atan2(at.y, at.x) / 6.28318 + 0.5) * rays;
    // The last two rays run into the first.
    let ray = mix(noise(turn + seed), noise(seed), smoothstep(rays - 2.0, rays, turn));
    let lumps = shade.rough;
    let rough = noise_2(at * lumps.x + seed) * lumps.y + noise_2(at * lumps.z + seed * 2.0) * lumps.w;
    let left = max(1.0 - age, 0.0);
    let ball = far / (grown * (shade.ball.x + shade.ball.y * rough) + 1e-4);
    let spike = far / (grown * mix(shade.spikes.x, shade.spikes.y, ray * ray * ray) + 1e-4);
    let core = shade.ball.w * exp(-ball * ball * shade.ball.z) * left * left
        + shade.spikes.w * pow(max(1.0 - spike, 0.0), shade.spikes.z) * left * left * left;
    let fire = mix(shade.fire.rgb, shade.fire_core.rgb, smoothstep(shade.fire.w, 1.0, core)) * core;
    let wide = exp(-far * far * shade.glows.x) * left * left * shade.glows.y;
    let glow = wide + exp(-far * far * shade.glows.z) * stroke.end.z;
    // Nothing of it ends at the square's edge.
    let fades = 1.0 - smoothstep(BURST_REACH - 0.4, BURST_REACH, far);
    return (fire + shade.glow.rgb * glow) * fades;
}

// What it adds, and how much of what is behind it it hides.
@fragment
fn fragment(in: Point) -> @location(0) vec4<f32> {
    let stroke = light.strokes[in.stroke];
    // Across a pixel.
    let soft = max(fwidth(in.at.x), fwidth(in.at.y));
    switch u32(stroke.face.w) {
        case GROUND: {
            let look = light.shade.room;
            let off = length(vec2(in.at.x * look.x, in.at.y + look.y));
            return vec4(mix(stroke.first.rgb, stroke.last.rgb, smoothstep(look.z, look.w, off)), 1.0);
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
            let share = exp(-light.shade.crew.x * dot(in.at, in.at));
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
