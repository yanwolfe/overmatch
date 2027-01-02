import constants::MATERIAL_BIND_GROUP;
import constants::PASS;

// The bodies of the tank in the picture of a hit (`src/damage_cam/pen_cam/material.rs`): a video game's damage
// model, game state only. Every pass draws the same meshes, and of them the bodies whose mode is its own. The tank
// carries its own light, which goes with the eye.

import bevy_pbr::render::{mesh_functions, mesh_view_bindings::view};
import super::pen_cam_tone::tone;

struct Body {
    // From its own frame to the record's.
    place: array<vec4<f32>, 3>,
    // rgb: linear. w: how much it lights up.
    colour: vec4<f32>,
    // Of glass x: how much it hides seen square on, y: how much more at its edges. Of a part x: its rim's share,
    // y: its seam, px. w: its mode.
    sides: vec4<f32>,
}

struct Table {
    // xyz: the way out of the cut. w: how far along it the plane lies.
    cut: vec4<f32>,
    // xyz: where it is. w: how far it reaches.
    lamp: vec4<f32>,
    // w: 1 where the tank is cut.
    lamp_light: vec4<f32>,
    // xyz: where the round stopped. w: the steel left before it.
    stop: vec4<f32>,
    // xyz: the way it went, a unit. w: the channel's radius.
    along: vec4<f32>,
    // rgb: the colour of the steel that held it. w: its share.
    held: vec4<f32>,
    // x: how hot the channel's end is. y: the least radius of that steel's colour. z: how far paint steps back.
    // w: how many corners the channel has.
    channel: vec4<f32>,
    // x: what is behind the tank keeps so much of its light. y: a px as a share of the height. z: the alpha of what is
    // solid. w: how bright glass that stands upright is.
    ground: vec4<f32>,
    // xyz: toward the light, a unit in the eye's frame. w: how narrow the edges of glass are.
    light: vec4<f32>,
    corners: array<vec4<f32>, 8>,
    bodies: array<Body>,
}

@group(MATERIAL_BIND_GROUP) @binding(0) var<storage, read> table: Table;

const BACKING = 0u;
const SOLID = 1u;
const SEAM = 2u;
const STILL_VEIL = 3u;
const STILL_GLASS = 4u;
const TANK_VEIL = 5u;
const TANK_GLASS = 6u;

const PAINT = 1u;
const QUIET = 2u;
const WHOLE = 3u;
const PART = 4u;
const STILL = 5u;
const TANK = 6u;
const FACE = 7u;

fn is_drawn(body: Body) -> bool {
    let mode = u32(body.sides.w);
    switch PASS {
        case SOLID: { return mode == PAINT || mode == QUIET || mode == WHOLE || mode == PART || mode == FACE; }
        case SEAM: { return mode == PART && body.sides.y > 0.0; }
        case STILL_VEIL, STILL_GLASS: { return mode == STILL; }
        // A gun's barrel is glass with no hull round it.
        case BACKING: { return mode == TANK || mode == STILL; }
        default: { return mode == TANK; }
    }
}

struct Corner {
    @builtin(instance_index) instance_index: u32,
    @location(0) place: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) swell: vec3<f32>,
    @location(3) body: u32,
}

struct Point {
    @invariant @builtin(position) clip: vec4<f32>,
    // In the record's frame, and in the world.
    @location(0) at: vec3<f32>,
    @location(1) world: vec3<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) @interpolate(flat) body: u32,
}

@vertex
fn vertex(in: Corner) -> Point {
    let body = table.bodies[in.body];
    var out: Point;
    out.body = in.body;
    out.clip = vec4(0.0, 0.0, 0.0, 1.0);
    if !is_drawn(body) {
        return out; // Its triangles have no area.
    }
    let to_world = mesh_functions::get_world_from_local(in.instance_index);
    let place = vec4(in.place, 1.0);
    out.at = vec3(dot(body.place[0], place), dot(body.place[1], place), dot(body.place[2], place));
    let turned = select(in.normal, in.swell, PASS == SEAM);
    let normal = vec3(
        dot(body.place[0].xyz, turned),
        dot(body.place[1].xyz, turned),
        dot(body.place[2].xyz, turned),
    );
    out.normal = (to_world * vec4(normal, 0.0)).xyz;
    out.world = (to_world * vec4(out.at, 1.0)).xyz;
    if PASS == SEAM {
        let depth = (view.clip_from_world * vec4(out.world, 1.0)).w;
        out.world += normalize(out.normal) * body.sides.y * pixel(depth);
    }
    out.clip = view.clip_from_world * vec4(out.world, 1.0);
    return out;
}

// A px of the picture at `depth`, in metres.
fn pixel(depth: f32) -> f32 {
    return 2.0 * depth * table.ground.y / view.clip_from_view[1][1];
}

fn lamp(at: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let to_lamp = table.lamp.xyz - at;
    let far = dot(to_lamp, to_lamp);
    let faces = 0.3 + 0.7 * abs(dot(normal, to_lamp)) / sqrt(far + 1e-6);
    return table.lamp_light.rgb * faces / (1.0 + 6.0 * far / (table.lamp.w * table.lamp.w));
}

// From over the eye's shoulder, with a little gloss, and by the burst's own light.
fn lit(colour: vec3<f32>, at: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let key = (view.world_from_view * vec4(table.light.xyz, 0.0)).xyz;
    let half_way = normalize(table.light.xyz + vec3(0.0, 0.0, 1.0));
    let gloss = pow(max(dot(normal, (view.world_from_view * vec4(half_way, 0.0)).xyz), 0.0), 24.0);
    let light = 0.16 + 0.24 * (0.5 + 0.5 * normal.y) + 0.72 * max(dot(normal, key), 0.0);
    return colour * (light + 0.25 * gloss) + (colour * 0.8 + 0.05) * lamp(at, normal);
}

// How far behind the cut, 0 to 1.
fn behind(at: vec3<f32>) -> f32 {
    return table.lamp_light.w * saturate((table.cut.w - dot(table.cut.xyz, at)) / 1.5);
}

// No light from a side, only a little more of it at the edges, and less the farther behind the cut.
fn quiet(colour: vec3<f32>, at: vec3<f32>, square: f32) -> vec3<f32> {
    return colour * (0.72 + 0.28 * square + 1.1 * pow(1.0 - square, 3.0)) * mix(1.0, 0.42, behind(at));
}

// The face of a cut: the channel the round left, hot at its end, and the steel it still had before it.
fn face(colour: vec3<f32>, at: vec3<f32>, is_held: bool) -> vec3<f32> {
    var rgb = colour;
    let bore = table.along.w;
    if is_held {
        let off = at - table.stop.xyz;
        let run = clamp(dot(off, table.along.xyz), 0.0, table.stop.w);
        let radius = max(table.channel.y, min(bore * 1.35, table.stop.w * 0.8 + 0.006));
        let near = 1.0 - smoothstep(radius * 0.55, radius, length(off - run * table.along.xyz));
        rgb = mix(rgb, table.held.rgb * 1.15, 0.88 * table.held.w * near);
        rgb += table.channel.x * vec3(2.6, 0.85, 0.16) * exp(-dot(off, off) / (bore * bore * 5.0));
    }
    let count = i32(table.channel.w);
    for (var i = 1; i < count; i++) {
        let start = table.corners[i - 1].xyz;
        let leg = table.corners[i].xyz - start;
        let far = length(leg);
        if far < 1e-5 {
            continue;
        }
        let run = dot(at - start, leg / far);
        let beside = length(at - start - run * leg / far);
        // Its end is round.
        let end = bore * sqrt(saturate((far - run) / (1.7 * bore)));
        if run > -bore && run < far && beside < select(bore, end, i == count - 1) {
            rgb = vec3(0.008, 0.009, 0.011);
        }
    }
    return rgb;
}

fn solid(body: Body, at: vec3<f32>, normal: vec3<f32>, square: f32, is_front: bool) -> vec3<f32> {
    let colour = body.colour.rgb;
    let dims = table.channel.z;
    switch u32(body.sides.w) {
        case PAINT: {
            if !is_front {
                // The inner side of what one looks into.
                return lit(colour * 0.16, at, normal) * (1.0 - 0.6 * dims);
            }
            return lit(colour, at, normal) * (1.0 - dims) * mix(1.0, 0.6, behind(at) * min(1.0, 3.0 * dims));
        }
        case QUIET: {
            // Where the cut goes through it it is flat.
            return select(colour * 1.15, quiet(colour, at, square), is_front);
        }
        case WHOLE: {
            return quiet(colour, at, square);
        }
        case FACE: {
            return face(colour, at, body.colour.w > 0.0);
        }
        default: {
            let rim = 0.5 * body.sides.x * smoothstep(0.55, 0.95, 1.0 - square);
            return mix(lit(colour, at, normal), vec3(1.0, 0.72, 0.62), rim) + body.colour.w * vec3(1.5, 0.75, 0.4);
        }
    }
}

@fragment
fn fragment(in: Point, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let body = table.bodies[in.body];
    if PASS == BACKING {
        return vec4(table.ground.x);
    }
    let mode = u32(body.sides.w);
    let is_cut = table.lamp_light.w > 0.5 && (mode == PAINT || mode == QUIET);
    if is_cut && dot(table.cut.xyz, in.at) > table.cut.w {
        discard;
    }
    if PASS == SEAM {
        return vec4(0.035, 0.006, 0.008, table.ground.z);
    }
    var normal = normalize(in.normal);
    let facing = dot(normal, normalize(view.world_position - in.world));
    normal = select(normal, -normal, facing < 0.0);
    let square = abs(facing);
    if PASS == SOLID {
        return vec4(shown(solid(body, in.at, normal, square, is_front)), table.ground.z);
    }
    let hides = body.sides.x + body.sides.y * pow(saturate(1.0 - square), table.light.w);
    let glass = body.colour.rgb * mix(table.ground.w, 1.0, abs(normal.y)) * hides;
    let light = 0.21 * lamp(in.at, normal);
    // What the backing left of the alpha is made good.
    return vec4(shown(glass + light) / (1.0 - table.ground.x), 0.0);
}

// In the corner, whose image nothing maps: what is brighter than paper goes toward white and keeps its hue.
fn shown(light: vec3<f32>) -> vec3<f32> {
@if(TONEMAP_IN_SHADER) {
    return tone(light);
}
@else {
    return light;
}
}
