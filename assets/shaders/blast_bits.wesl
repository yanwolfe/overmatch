// What a blast throws one by one (src/vfx/blast.rs): clods of earth, and what glows by itself, a splinter
// or the flash. Each is one quad toward the eye, as long as it moves while the shutter is open, and its
// place follows from its age alone, so nothing is stepped or stored.

import bevy_render::view::View;

struct Bit {
    start: vec3<f32>,
    // Half its width, m.
    size: f32,
    velocity: vec3<f32>,
    // What the air takes of its speed, per second.
    drag: f32,
    // A clod's share of the soil's colour; what a glowing bit sends the eye, cd/m2.
    colour: vec3<f32>,
    // When a clod lands or a glowing bit has burnt out, s.
    ends_s: f32,
}

struct Thrown {
    age_s: f32,
    // How long the shutter stands open, s.
    shutter_s: f32,
    // How much of a landed clod still shows, 0..1.
    lying: f32,
    gravity: f32,
    soil: vec3<f32>,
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

fn drawn(vertex: u32, bit: Bit, place: vec3<f32>, velocity: vec3<f32>, colour: vec4<f32>, half_faded: f32) -> Seen {
    let corner = vec2<f32>(f32(vertex & 1), f32(vertex >> 1)) * 2.0 - 1.0;
    let to_eye = view.world_position - place;
    let far = length(to_eye);
    let toward_eye = to_eye / far;
    // No thinner than a pixel, and then as much fainter: nothing flickers, and nothing grows.
    let pixel = 1.1 * far / (view.clip_from_view[1][1] * view.main_pass_viewport.w);
    let size = max(bit.size, pixel);
    let went = velocity * thrown.shutter_s;
    let seen_way = went - toward_eye * dot(went, toward_eye);
    let long = length(seen_way);
    let level = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), toward_eye));
    let along = select(level, seen_way / max(long, 1e-6), long > 1e-4);
    let aside = cross(toward_eye, along);
    let half_long = size + long * 0.5;
    let world = place - went * 0.5 + along * corner.x * half_long + aside * corner.y * size;
    let faint = bit.size * bit.size / (size * size) * mix(1.0, 2.0 * size / (2.0 * size + long), half_faded);
    return Seen(view.clip_from_world * vec4<f32>(world, 1.0), vec2<f32>(corner.x * half_long / size, corner.y),
        vec4<f32>(colour.rgb, colour.a * faint), half_long / size - 1.0, fract(bit.size * 9173.0),
        along, aside, toward_eye);
}

@vertex
fn clod(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> Seen {
    let bit = bits[instance];
    let lies = thrown.age_s >= bit.ends_s;
    if lies && thrown.lying <= 0.0 {
        return unseen();
    }
    let now = flight(bit, min(thrown.age_s, bit.ends_s));
    // One that has landed lies half in the ground, and sinks into it at the end.
    let place = now.place + select(vec3<f32>(0.0), vec3<f32>(0.0, (thrown.lying * 1.25 - 1.0) * bit.size, 0.0), lies);
    return drawn(vertex, bit, place, select(now.velocity, vec3<f32>(0.0), lies),
        vec4<f32>(bit.colour * thrown.soil, 1.0), 0.85);
}

@fragment
fn earth(in: Seen) -> @location(0) vec4<f32> {
    let past = max(abs(in.across.x) - in.longer, 0.0);
    let off = length(vec2<f32>(past, in.across.y));
    let round = atan2(in.across.y, in.across.x);
    let edge = 0.78 + 0.13 * sin(round + in.dice * 40.0) + 0.09 * sin(round * 2.0 + in.dice * 93.0)
        + 0.05 * sin(round * 5.0 + in.dice * 57.0);
    let cover = smoothstep(edge, edge - 0.22 - 1.5 * in.longer / (in.longer + 3.0), off) * in.colour.a;
    if cover < 0.01 {
        discard;
    }
    let faces = normalize(in.along * clamp(in.across.x, -1.0, 1.0) * 0.8 + in.aside * in.across.y * 0.9
        + in.toward_eye * sqrt(max(1.0 - off * off, 0.05)));
    let share = faces * faces;
    var light = thrown.sun * max(dot(faces, thrown.toward_sun), 0.0);
    for (var axis = 0; axis < 3; axis++) {
        light += share[axis] * select(thrown.sky_low[axis].rgb, thrown.sky_high[axis].rgb, faces[axis] > 0.0);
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
    return drawn(vertex, bit, now.place, now.velocity, vec4<f32>(bit.colour * heat, 1.0), 0.55);
}

@fragment
fn fire(in: Seen) -> @location(0) vec4<f32> {
    let past = max(abs(in.across.x) - in.longer, 0.0);
    let off = length(vec2<f32>(past, in.across.y));
    let front = select(1.0, 0.25 + 0.75 * smoothstep(-in.longer - 1.0, in.longer + 1.0, in.across.x), in.longer > 0.5);
    let bright = exp(-3.5 * off * off) * smoothstep(1.0, 0.7, off) * front * in.colour.a;
    return vec4<f32>(in.colour.rgb * bright * view.exposure, 0.0);
}
