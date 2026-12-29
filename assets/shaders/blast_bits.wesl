// What a blast throws one by one (src/vfx/blast.rs): clods and chips, jets of dust in pieces, and what glows
// by itself, a splinter or the flash. Each is one quad toward the eye, as long as it is itself or, if it is
// round, as it moves while the shutter is open. Its place follows from its age alone, so nothing is stepped
// or stored.

import bevy_render::view::View;

struct Bit {
    start: vec3<f32>,
    // Half its width, m.
    size: f32,
    velocity: vec3<f32>,
    // What the air takes of its speed, per second.
    drag: f32,
    // A clod's own, linear; what a glowing bit sends the eye, cd/m2.
    colour: vec3<f32>,
    // When a clod lands, a jet is gone or a glowing bit has burnt out, s.
    ends_s: f32,
    // How much farther than its width it reaches from its middle, m, a piece of a jet once that has gone all
    // its way; and how fast it tumbles end over end toward the way it flies, rad/s.
    along: vec3<f32>,
    tumbles: f32,
    // How fast half the width of a jet grows, m/s, and at what half width it hides two thirds of what is
    // behind it, m.
    widens: f32,
    hides_m: f32,
}

struct Thrown {
    age_s: f32,
    // How long the shutter stands open, s.
    shutter_s: f32,
    // How much of a landed clod, or of a jet, still shows, 0..1.
    left: f32,
    gravity: f32,
    // How much of its cover or light one keeps that is drawn long, beside what its length thins.
    keeps: f32,
    // How soft a clod's edge is, and how much more on one drawn long; how deep its outline is notched.
    soft: vec2<f32>,
    ragged: f32,
    // The sun's light on a white face turned to it, cd/m2, and the way to it.
    sun: vec3<f32>,
    toward_sun: vec3<f32>,
    // The sky's on faces to +x, +y, +z, then to the other side of each.
    sky_high: array<vec4<f32>, 3>,
    sky_low: array<vec4<f32>, 3>,
}

@group(0) @binding(0) var<uniform> view: View;
@group(1) @binding(0) var<uniform> thrown: Thrown;
@group(1) @binding(1) var<storage, read> bits: array<Bit>;

struct Seen {
    @builtin(position) position: vec4<f32>,
    // Across it in half widths, along the way it moves first.
    @location(0) across: vec2<f32>,
    @location(1) @interpolate(flat) colour: vec4<f32>,
    // How much longer than wide it is drawn, and its own dice.
    @location(2) @interpolate(flat) longer: f32,
    @location(3) @interpolate(flat) dice: f32,
    @location(4) @interpolate(flat) along: vec3<f32>,
    @location(5) @interpolate(flat) aside: vec3<f32>,
    @location(6) @interpolate(flat) toward_eye: vec3<f32>,
    // How soft a clod's edge is, a share of the radius.
    @location(7) @interpolate(flat) soft: f32,
}

fn unseen() -> Seen {
    var none: Seen;
    none.position = vec4<f32>(0.0, 0.0, -1.0, 1.0);
    return none;
}

// Where `bit` is and how fast it goes `age` after it was thrown: the air slows it in proportion to its
// speed. `blast::Bit::at` is the same law, where it lands follows from it.
struct Flight {
    place: vec3<f32>,
    velocity: vec3<f32>,
}
fn flight(bit: Bit, age: f32) -> Flight {
    let left = exp(-bit.drag * age);
    let falls = vec3<f32>(0.0, thrown.gravity / bit.drag, 0.0);
    return Flight(bit.start + (bit.velocity + falls) * (1.0 - left) / bit.drag - falls * age,
        (bit.velocity + falls) * left - falls);
}

// `along`: how much farther than its width a long one reaches from its middle now; nothing for a round one.
fn drawn(vertex: u32, bit: Bit, place: vec3<f32>, velocity: vec3<f32>, along: vec3<f32>, colour: vec3<f32>) -> Seen {
    let corner = vec2<f32>(f32(vertex & 1), f32(vertex >> 1)) * 2.0 - 1.0;
    let to_eye = view.world_position - place;
    let far = length(to_eye);
    let toward_eye = to_eye / far;
    // Resolution: no thinner than two pixels, and then as much fainter: nothing flickers, and nothing grows.
    let pixel = far / (view.clip_from_view[1][1] * view.main_pass_viewport.w);
    let size = max(bit.size, pixel);
    // A long one shows its own shape, not the way it went meanwhile.
    let is_long = any(bit.along != vec3<f32>(0.0));
    let went = select(velocity * thrown.shutter_s * 0.5, vec3<f32>(0.0), is_long);
    let reaches = went + along;
    let seen_way = reaches - toward_eye * dot(reaches, toward_eye);
    let longer = length(seen_way);
    let level = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), toward_eye));
    let lengthwise = select(level, seen_way / max(longer, 1e-6), longer > 5e-5);
    let aside = cross(toward_eye, lengthwise);
    let half_long = size + longer;
    let world = place - went + lengthwise * corner.x * half_long + aside * corner.y * size;
    // As much fainter as it is drawn larger; what is drawn long because it moves keeps more than that.
    let blurred = select(longer / size, 0.0, is_long);
    let faint = select(bit.size * bit.size / (size * size) * mix(size / half_long, 1.0, thrown.keeps),
        bit.size * (bit.size + longer) / (size * half_long), is_long);
    return Seen(view.clip_from_world * vec4<f32>(world, 1.0), vec2<f32>(corner.x * half_long / size, corner.y),
        vec4<f32>(colour, faint), longer / size, fract(bit.size * 9173.0), lengthwise, aside, toward_eye,
        thrown.soft.x + thrown.soft.y * blurred / (blurred + 1.0));
}

@vertex
fn clod(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> Seen {
    let bit = bits[instance];
    let lies = thrown.age_s >= bit.ends_s;
    if lies && thrown.left <= 0.0 {
        return unseen();
    }
    let now = flight(bit, min(thrown.age_s, bit.ends_s));
    // One that has landed lies half in the ground, and sinks into it at the end.
    let place = now.place + select(vec3<f32>(0.0), vec3<f32>(0.0, (thrown.left - 1.0) * bit.size, 0.0), lies);
    let turned = bit.tumbles * min(thrown.age_s, bit.ends_s);
    let along = bit.along * cos(turned) + normalize(now.velocity) * length(bit.along) * sin(turned);
    return drawn(vertex, bit, place, select(now.velocity, vec3<f32>(0.0), lies),
        select(along, vec3<f32>(along.x, 0.0, along.z), lies), bit.colour);
}

@fragment
fn earth(in: Seen) -> @location(0) vec4<f32> {
    let past = max(abs(in.across.x) - in.longer, 0.0);
    let off = length(vec2<f32>(past, in.across.y));
    let round = atan2(in.across.y, in.across.x);
    // Three waves round it, each as high as it is long, 1.7 in all, set off by its dice.
    let waves = sin(round + in.dice * 40.0) + sin(round * 2.0 + in.dice * 93.0) / 2.0
        + sin(round * 5.0 + in.dice * 57.0) / 5.0;
    let edge = 1.0 - thrown.ragged * (1.0 + waves / 1.7);
    let cover = smoothstep(edge, edge - in.soft, off) * in.colour.a;
    if cover < 0.01 {
        discard;
    }
    let faces = normalize(in.along * clamp(in.across.x, -1.0, 1.0) + in.aside * in.across.y
        + in.toward_eye * sqrt(max(1.0 - off * off, 0.0)));
    let share = faces * faces;
    var light = thrown.sun * max(dot(faces, thrown.toward_sun), 0.0);
    for (var axis = 0; axis < 3; axis++) {
        light += share[axis] * select(thrown.sky_low[axis].rgb, thrown.sky_high[axis].rgb, faces[axis] > 0.0);
    }
    return vec4<f32>(in.colour.rgb * light * view.exposure, 1.0) * cover;
}

// A piece of a jet. The jet grows out of its foot, so a piece is as long as its share of the way gone.
@vertex
fn jet(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> Seen {
    let bit = bits[instance];
    var wider = bit;
    wider.size += bit.widens * thrown.age_s;
    let along = bit.along * (1.0 - exp(-bit.drag * thrown.age_s));
    var seen = drawn(vertex, wider, flight(bit, thrown.age_s).place, vec3<f32>(0.0), along, bit.colour);
    // The same dust over more width hides less.
    seen.colour.a *= thrown.left * (1.0 - exp(-bit.hides_m / wider.size));
    seen.soft = thrown.soft.x + thrown.soft.y * seen.longer / (seen.longer + 1.0);
    return seen;
}

@fragment
fn dust(in: Seen) -> @location(0) vec4<f32> {
    let past = max(abs(in.across.x) - in.longer, 0.0);
    let cover = smoothstep(1.0, 1.0 - in.soft, length(vec2<f32>(past, in.across.y))) * in.colour.a;
    if cover < 0.01 {
        discard;
    }
    // Dust has no faces: it takes the light of all sides alike, and of the sun's what a ball does.
    var light = thrown.sun * 0.25;
    for (var axis = 0; axis < 3; axis++) {
        light += (thrown.sky_low[axis].rgb + thrown.sky_high[axis].rgb) / 6.0;
    }
    return vec4<f32>(in.colour.rgb * light * view.exposure, 1.0) * cover;
}

@vertex
fn ember(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> Seen {
    let bit = bits[instance];
    if thrown.age_s >= bit.ends_s {
        return unseen();
    }
    let now = flight(bit, thrown.age_s);
    // It cools from white to red: green and blue go first.
    let left = 1.0 - thrown.age_s / bit.ends_s;
    let heat = vec3<f32>(left, left * left, left * left * left);
    return drawn(vertex, bit, now.place, now.velocity, vec3<f32>(0.0), bit.colour * heat);
}

@fragment
fn fire(in: Seen) -> @location(0) vec4<f32> {
    let past = max(abs(in.across.x) - in.longer, 0.0);
    let off = length(vec2<f32>(past, in.across.y));
    // The longer it is drawn, the more its light gathers at the head.
    let front = mix(1.0 / (1.0 + in.longer), 1.0, smoothstep(-in.longer - 1.0, in.longer + 1.0, in.across.x));
    let inside = max(1.0 - off * off, 0.0);
    let bright = inside * inside * inside * front * in.colour.a;
    return vec4<f32>(in.colour.rgb * bright * view.exposure, 0.0);
}
