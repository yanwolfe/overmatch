// Dust and mud on a tank (`src/tank_dirt.rs`, which owns how much of each lies on it): one law for its
// body, its wheels and its belts, over paint and number and under the light. Design:
// `.agents/docs/design/tank-surfaces.md`.
//
// The bare numbers here are TASTE, judged by eye on both tanks: how thick, how speckled and how far from
// the belts dirt lies; one that is not says so. How much there is, its colour and how wet it is come from
// the ground.
//
// What turns has met every side of its turn, so nothing on it tells up from down: a wheel's dirt goes by
// its distance from the hub, wherever it stands, and every shoe is as dirty as one on the ground.

import super::contact::contact_table;
import super::surface_noise::{grain_at, lost};

// What the light reads of a surface. `normal`: of unit length, in the frame of `Lies::at`.
struct Face {
    albedo: vec3<f32>,
    roughness: f32,
    metallic: f32,
    reflectance: vec3<f32>,
    normal: vec3<f32>,
}

// Where a point lies, as its dirt sees it.
struct Lies {
    // Where the flecks are read, in a frame that moves with the part, m, and what tells it from the
    // other parts that share its numbers.
    at: vec3<f32>,
    nth: f32,
    // Its smooth normal, in that frame.
    normal: vec3<f32>,
    // Repeats of the broad and the fine flecks a metre, and what they weigh against the place.
    broad: f32,
    fine: f32,
    weight: f32,
    // The share of dust that settles on it, and of what the belts throw at it from beside.
    settles: f32,
    beside: f32,
    // Metres from the belt.
    gap: f32,
    // How much of it was in mud as deep as the tank has met; on what turns, the share of a turn that a
    // wheel standing on the ground spends in it, for its belt brings a raised one the same mud.
    dips: f32,
    // Whether it stands over the belts, with the fenders between, and what their ends throw on top.
    above: f32,
    ends: f32,
    // How much of its dirt what it runs on takes off again.
    rubbed: f32,
}

// Whether the tank in `slot` carries any dirt. Slot 0 is no tank, and clean.
fn is_dirty(slot: u32) -> bool {
    return contact_table.tanks[slot].dust.a + contact_table.tanks[slot].mud.a > 0.0;
}

// How high over the ground a tank with `mud` has met it, m.
fn deep(mud: f32) -> f32 {
    return 0.10 + 0.72 * mud;
}

// The square of how far `place` lies from the line between `a` and `b`.
fn off_line(place: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let along = b - a;
    let to = place - a;
    let off = to - along * saturate(dot(to, along) / dot(along, along));
    return dot(off, off);
}

// Metres from `place`, in the frame of the hull in `slot`, to its nearer belt at rest.
fn belt_gap(slot: u32, place: vec3<f32>) -> f32 {
    var last = contact_table.tanks[slot].gear.line[3].zw;
    var nearest = 1e9;
    for (var pair = 0u; pair < 4u; pair++) {
        let corners = contact_table.tanks[slot].gear.line[pair];
        nearest = min(nearest, off_line(place.zy, last, corners.xy));
        nearest = min(nearest, off_line(place.zy, corners.xy, corners.zw));
        last = corners.zw;
    }
    let across = abs(abs(place.x) - contact_table.tanks[slot].gear.middle_x)
        - contact_table.tanks[slot].gear.half_width;
    return length(vec2(max(across, 0.0), max(sqrt(nearest) - contact_table.tanks[slot].gear.outer, 0.0)));
}

// `Lies::above` and `Lies::ends` at the height `y` and the length `z` of the hull in `slot`.
fn thrown(slot: u32, y: f32, z: f32) -> vec2<f32> {
    let top = contact_table.tanks[slot].gear.top;
    let out = abs(z - contact_table.tanks[slot].gear.middle_z)
        / contact_table.tanks[slot].gear.half_length;
    return vec2(smoothstep(top, top + 0.2, y), 1.0 + 0.45 * smoothstep(0.58, 1.04, out));
}

// The body of the tank in `slot`, resting at `rests` in the frame of the hull or of the turret it rides:
// its dirt stays with a part that moves. `up`: how far it faces up there, −1..1. `open`: the share of the
// sky over it. `at` and `normal`: its place and its smooth normal in the part's own frame.
fn on_body(
    slot: u32,
    rides_turret: bool,
    rests: vec3<f32>,
    up: f32,
    open: f32,
    at: vec3<f32>,
    normal: vec3<f32>,
) -> Lies {
    let on_hull = rests + select(vec3<f32>(0.0), contact_table.tanks[slot].gear.turret, rides_turret);
    let mud = contact_table.tanks[slot].mud.a;
    let far = thrown(slot, on_hull.y, on_hull.z);
    var lies: Lies;
    lies.at = at;
    lies.nth = 0.0;
    lies.normal = normal;
    lies.broad = 2.6;
    lies.fine = 16.0;
    lies.weight = 1.0;
    lies.settles = mix(0.28, 1.0, smoothstep(0.0, 0.95, up)) * mix(0.45, 1.0, smoothstep(0.0, 0.5, open));
    lies.beside = 1.0 - saturate(up);
    lies.gap = belt_gap(slot, on_hull);
    lies.dips = 1.0
        - smoothstep(-0.12, 0.12, on_hull.y - contact_table.tanks[slot].gear.ground - deep(mud));
    lies.above = far.x;
    lies.ends = far.y;
    lies.rubbed = 0.0;
    return lies;
}

// What the top run and the hull leave open over what turns.
const UNDER_THE_BELT: f32 = 0.6;

// A wheel of the tank in `slot`, whose `hub` lies there in the hull's frame and whose belt runs on it at
// `rim` metres from the hub, at `at` from the hub.
fn on_wheel(slot: u32, hub: vec3<f32>, rim: f32, at: vec3<f32>, normal: vec3<f32>) -> Lies {
    let from_hub = length(at.yz);
    // The share of a turn that the face looks up, a third of it for one that looks outward.
    let round = length(normal.yz);
    let sole = rim + contact_table.tanks[slot].gear.inner + contact_table.tanks[slot].gear.outer;
    let mud = contact_table.tanks[slot].mud.a;
    let far = thrown(slot, hub.y, hub.z);
    // The tread, which the belt keeps wiping down to a smear.
    let tread = smoothstep(rim - 0.05, rim - 0.01, from_hub)
        * smoothstep(0.6, 0.95, dot(normal.yz, at.yz) / max(from_hub, 1e-3));
    var lies: Lies;
    lies.at = at;
    // One for all the parts that turn about the hub.
    lies.nth = hub.x + 5.0 * hub.z;
    lies.normal = normal;
    lies.broad = 8.0;
    lies.fine = 38.0;
    lies.weight = 0.45;
    // DERIVED: a turn's averages of what `on_body` says of a face, the first fitted in `round` to 0.004 and
    // the second 1/π of it.
    lies.settles = mix(0.28, 1.0, 0.345 * smoothstep(0.0, 1.1, round)) * UNDER_THE_BELT;
    lies.beside = 1.0 - 0.318 * round;
    lies.gap = 0.10 + 0.70 * max(rim - 0.02 - from_hub, 0.0);
    lies.dips = 0.5 + asin(clamp(
        (deep(mud) - sole) / sqrt(from_hub * from_hub + 0.0144), -1.0, 1.0)) / 3.14159265;
    lies.above = far.x;
    lies.ends = far.y;
    lies.rubbed = 0.7 * tread;
    return lies;
}

// The shoe `link` of a belt of the tank in `slot`: `at` and `normal` in the shoe's own frame, x across
// the tank from its middle and y from the line of its pins toward the inner face.
fn on_shoe(slot: u32, link: u32, at: vec3<f32>, normal: vec3<f32>) -> Lies {
    let flat = abs(normal.y);
    let inner = contact_table.tanks[slot].gear.inner;
    let outer = contact_table.tanks[slot].gear.outer;
    // The two faces something runs on: the wheels on the inner one, the ground on the other.
    let face = max(
        smoothstep(inner - 0.02, inner - 0.006, at.y),
        smoothstep(outer - 0.02, outer - 0.006, -at.y),
    );
    var lies: Lies;
    lies.at = at;
    lies.nth = f32(link);
    lies.normal = normal;
    lies.broad = 11.0;
    lies.fine = 38.0;
    lies.weight = 0.45;
    // It takes dust from above on the top run and from below on the ground.
    lies.settles = mix(0.28, 1.0, smoothstep(0.0, 0.95, flat)) * UNDER_THE_BELT;
    // DERIVED: a face looks up on one run, a little under half of its way round.
    lies.beside = 1.0 - 0.465 * flat;
    lies.gap = 0.0;
    lies.dips = 1.0;
    lies.above = 0.0;
    lies.ends = 1.0;
    lies.rubbed = face * smoothstep(0.8, 0.97, flat);
    return lies;
}

// `clean`, a face of the tank in `slot`, under its dirt. `level` is `noise_level`'s.
fn dirtied(clean: Face, slot: u32, lies: Lies, level: f32) -> Face {
    let broad = grain_at(lies.at, lies.broad, lies.broad, 8.0 + lies.nth, level);
    let fine = grain_at(lies.at, lies.fine, lies.fine, 4.0 + lies.nth, level);
    var out = clean;

    // Dust lies on what looks up and lies open, and the belts throw it at what stands beside them.
    let dust = contact_table.tanks[slot].dust;
    let lying = dust.a * (lies.settles + 0.50 * exp(-lies.gap / 0.40) * lies.beside)
        * (1.0 + 0.22 * broad.w + 0.16 * fine.w) * (1.0 - 0.85 * lies.rubbed);
    let hides = 1.0 - exp(-1.65 * lying);
    // A thin coat takes the shine off long before it hides the paint.
    let dulls = 1.0 - exp(-7.0 * lying);
    out.albedo = mix(out.albedo, dust.rgb * (1.0 + 0.06 * fine.w + 0.05 * broad.w), hides);
    out.roughness = mix(out.roughness, 0.97, dulls);
    out.metallic *= 1.0 - dulls;
    out.reflectance *= sqrt(1.0 - 0.6 * dulls);
    out.normal = mix(out.normal, lies.normal, 0.45 * hides);

    // Mud is thick by the belts and thinner with the distance and the height.
    let mud = contact_table.tanks[slot].mud;
    if mud.a <= 0.0 {
        out.normal = normalize(out.normal);
        return out;
    }
    let met = mud.a * (1.55 * exp(-lies.gap / (0.10 + 0.34 * mud.a))
            * mix(1.0, 0.3, lies.above) * lies.ends + 0.95 * lies.dips);
    let place = met - 0.50 - 0.10 * (1.0 - mud.a);
    let kept = min(place, 0.20 + 0.22 * mud.a) - 0.75 * lies.rubbed * (1.0 - 0.5 * mud.a);
    let thick = kept + lies.weight * (0.46 * broad.w + 0.30 * fine.w);
    // Thin, a film the paint shows through; thick, clods that hide it. The edge of a clod widens by
    // what the reads average away.
    let broad_lost = lost(level + log2(lies.broad));
    let fine_lost = lost(level + log2(lies.fine));
    let film = 1.0 - exp(-4.5 * max(thick + 0.20, 0.0));
    let clod = smoothstep(-0.02 - 0.45 * broad_lost, 0.06 + 0.45 * broad_lost, thick - 0.04);
    // Without the last factor the highest flecks alone would speckle a tank that has met no mud.
    let coat = (film * 0.62 + clod * 0.36) * smoothstep(0.0, 0.12, met);
    // Single drops past the edge of the coat.
    let flung = mud.a * 1.3 * exp(-lies.gap / (0.25 + 0.55 * mud.a)) * mix(1.0, 0.55, lies.above) - 0.10;
    let drops = smoothstep(0.0, 0.10 + 0.5 * fine_lost,
            fine.w + 0.35 * broad.w - (0.62 - 0.62 * flung))
        * step(0.01, flung) * (1.0 - lies.rubbed);
    let covers = max(coat, drops * 0.9);
    // The belts keep bringing wet mud, most beside them and as deep as they stand in it; what lies farther
    // off came earlier and has dried. A film dries with the clods: how thick it lies says nothing of its
    // water.
    let brings = 1.45 * exp(-lies.gap / 0.12) * mix(1.0, 0.08, lies.above) * lies.ends + 0.45 * lies.dips;
    let fresh = smoothstep(0.45, 0.85, brings + 0.55 * lies.weight * (0.7 * broad.w + 0.3 * fine.w));
    let wet_mud = contact_table.tanks[slot].wet_mud;
    let wet = wet_mud.a * mix(1.0, fresh, contact_table.tanks[slot].gear.dried);
    let soil = mix(mud.rgb, wet_mud.rgb, wet);
    out.albedo = mix(out.albedo, soil * (1.0 + 0.22 * broad.w + 0.22 * fine.w), covers);
    out.roughness = mix(out.roughness, mix(0.95, 0.28 + 0.24 * saturate(0.5 + 0.9 * fine.w), wet), covers);
    out.metallic *= 1.0 - covers;
    // An F0 of 0.03: water and wet earth.
    out.reflectance = mix(out.reflectance, vec3<f32>(0.433), covers);
    let tilt = broad.xyz * 0.055 + fine.xyz * 0.09;
    out.normal = normalize(mix(
        out.normal,
        lies.normal - (tilt - lies.normal * dot(tilt, lies.normal)),
        covers * (0.35 + 0.65 * clod),
    ));
    return out;
}
