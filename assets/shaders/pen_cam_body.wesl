import constants::MATERIAL_BIND_GROUP;
import constants::PASS;

// The bodies of the tank in the picture of a hit (`src/damage_cam/pen_cam/material.rs`): a video game's damage
// model, game state only. Every pass draws the same meshes, and of them the bodies whose mode is its own; one, `PAINTED`,
// draws the tank's inside by the colours of its vertices. The tank carries its own light, which goes with the eye.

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

// Looks: `hit.bodies` in `assets/ui/tank_viewer.ron` says what each is.
struct Shade {
    lit: vec4<f32>,
    gloss: vec4<f32>,
    lamp: vec4<f32>,
    glass: vec4<f32>,
    behind: vec4<f32>,
    inner: vec4<f32>,
    quiet: vec4<f32>,
    held: vec4<f32>,
    held_light: vec4<f32>,
    heat: vec4<f32>,
    channel: vec4<f32>,
    rim: vec4<f32>,
    rim_from: vec4<f32>,
    pop: vec4<f32>,
    seam: vec4<f32>,
    painted: vec4<f32>,
    hollow: vec4<f32>,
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
    shade: Shade,
    corners: array<vec4<f32>, 8>,
    bodies: array<Body>,
}

@group(MATERIAL_BIND_GROUP) @binding(0) var<storage, read> table: Table;

const BACKING = 0u;
const SOLID = 1u;
const SEAM = 3u;
const STILL_VEIL = 4u;
const STILL_GLASS = 5u;
const TANK_VEIL = 6u;
const TANK_GLASS = 7u;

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

@if(!PAINTED)
struct Corner {
    @builtin(instance_index) instance_index: u32,
    @location(0) place: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) swell: vec3<f32>,
    @location(3) body: u32,
}

@if(!PAINTED)
struct Point {
    @invariant @builtin(position) clip: vec4<f32>,
    // In the record's frame, and in the world.
    @location(0) at: vec3<f32>,
    @location(1) world: vec3<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) @interpolate(flat) body: u32,
}

@if(!PAINTED) @vertex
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
    let faces = mix(table.shade.lamp.x, 1.0, abs(dot(normal, to_lamp)) / sqrt(far + 1e-6));
    return table.lamp_light.rgb * faces / (1.0 + table.shade.lamp.y * far / (table.lamp.w * table.lamp.w));
}

// From over the eye's shoulder, with a little gloss, and by the burst's own light.
fn lit(colour: vec3<f32>, at: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let key = (view.world_from_view * vec4(table.light.xyz, 0.0)).xyz;
    let half_way = normalize(table.light.xyz + vec3(0.0, 0.0, 1.0));
    let shade = table.shade;
    let gloss = pow(max(dot(normal, (view.world_from_view * vec4(half_way, 0.0)).xyz), 0.0), shade.gloss.y);
    let light = dot(shade.lit.xyz, vec3(1.0, 0.5 + 0.5 * normal.y, max(dot(normal, key), 0.0)));
    return colour * (light + shade.gloss.x * gloss) + (colour * shade.lamp.z + shade.lamp.w) * lamp(at, normal);
}

// How far behind the cut, 0 to 1.
fn behind(at: vec3<f32>) -> f32 {
    return table.lamp_light.w * saturate((table.cut.w - dot(table.cut.xyz, at)) / table.shade.behind.x);
}

// No light from a side, only a little more of it at the edges, and less the farther behind the cut.
fn quiet(colour: vec3<f32>, at: vec3<f32>, square: f32) -> vec3<f32> {
    let look = table.shade.quiet;
    let light = mix(look.x, 1.0, square) + look.y * pow(1.0 - square, look.z);
    return colour * light * mix(1.0, table.shade.behind.y, behind(at));
}

// The face of a cut: the channel the round left, hot at its end, and the steel it still had before it.
fn face(colour: vec3<f32>, at: vec3<f32>, is_held: bool) -> vec3<f32> {
    var rgb = colour;
    let bore = table.along.w;
    let shade = table.shade;
    if is_held {
        let off = at - table.stop.xyz;
        let run = clamp(dot(off, table.along.xyz), 0.0, table.stop.w);
        let radius = max(table.channel.y, min(bore * shade.held.x, table.stop.w * shade.held.y + shade.held.z));
        let near = 1.0 - smoothstep(radius * shade.held.w, radius, length(off - run * table.along.xyz));
        rgb = mix(rgb, table.held.rgb * shade.held_light.x, shade.held_light.y * table.held.w * near);
        rgb += table.channel.x * shade.heat.rgb * exp(-dot(off, off) / (bore * bore * shade.heat.w));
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
        let end = bore * sqrt(saturate((far - run) / (shade.channel.w * bore)));
        if run > -bore && run < far && beside < select(bore, end, i == count - 1) {
            rgb = shade.channel.rgb;
        }
    }
    return rgb;
}

fn solid(body: Body, at: vec3<f32>, normal: vec3<f32>, square: f32, is_front: bool) -> vec3<f32> {
    let colour = body.colour.rgb;
    let dims = table.channel.z;
    let shade = table.shade;
    switch u32(body.sides.w) {
        case PAINT: {
            if !is_front {
                // The inner side of what one looks into.
                return lit(colour * shade.inner.x, at, normal) * (1.0 - shade.inner.y * dims);
            }
            let back = behind(at) * min(1.0, shade.behind.w * dims);
            return lit(colour, at, normal) * (1.0 - dims) * mix(1.0, shade.behind.z, back);
        }
        case QUIET: {
            // Where the cut goes through it it is flat.
            return select(colour * shade.quiet.w, quiet(colour, at, square), is_front);
        }
        case WHOLE: {
            return quiet(colour, at, square);
        }
        case FACE: {
            return face(colour, at, body.colour.w > 0.0);
        }
        default: {
            let rim = shade.rim.w * body.sides.x * smoothstep(shade.rim_from.x, shade.rim_from.y, 1.0 - square);
            return mix(lit(colour, at, normal), shade.rim.rgb, rim) + body.colour.w * shade.pop.rgb;
        }
    }
}

@if(!PAINTED) @fragment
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
        return vec4(table.shade.seam.rgb, table.ground.z);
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
    let light = table.shade.glass.x * lamp(in.at, normal);
    // What the backing left of the alpha is made good.
    return vec4(shown(glass + light) / (1.0 - table.ground.x), 0.0);
}

@if(PAINTED)
struct Corner {
    @builtin(instance_index) instance_index: u32,
    // In the record's frame.
    @location(0) place: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // rgb: linear. a: 1 where the cut goes through it.
    @location(2) colour: vec4<f32>,
}

@if(PAINTED)
struct Point {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) world: vec3<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) colour: vec4<f32>,
}

@if(PAINTED) @vertex
fn vertex(in: Corner) -> Point {
    let to_world = mesh_functions::get_world_from_local(in.instance_index);
    var out: Point;
    out.at = in.place;
    out.world = (to_world * vec4(in.place, 1.0)).xyz;
    out.normal = (to_world * vec4(in.normal, 0.0)).xyz;
    out.colour = in.colour;
    out.clip = view.clip_from_world * vec4(out.world, 1.0);
    return out;
}

// Resolution: black paint is taken for this bright where paint is set off against its own brightness.
const BLACK = 0.004;
// How bright linear red, green and blue are (Rec. 709).
const BRIGHT = vec3(0.2126, 0.7152, 0.0722);

@if(PAINTED) @fragment
fn fragment(in: Point, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let is_cut = in.colour.a > 0.5;
    if is_cut && dot(table.cut.xyz, in.at) > table.cut.w {
        discard;
    }
    let look = table.shade.painted;
    let most = max(in.colour.r, max(in.colour.g, in.colour.b));
    var colour = in.colour.rgb * look.x / pow(max(most, BLACK), look.y);
    colour = mix(colour, vec3(dot(colour, BRIGHT)), look.z);
    if is_cut && !is_front {
        colour *= table.shade.hollow.x;
    }
    var normal = normalize(in.normal);
    normal = select(normal, -normal, dot(normal, view.world_position - in.world) < 0.0);
    return vec4(shown(lit(colour, in.at, normal) * mix(1.0, look.w, behind(in.at))), table.ground.z);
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
