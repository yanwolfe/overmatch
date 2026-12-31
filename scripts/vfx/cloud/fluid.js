// Hot gas, smoke and thrown soil in a box of cells, on the graphics card: the film of a cloud for the
// game's visual effects (`make.py`). Metres, seconds, thousands of kelvin above the air. y leads away
// from the face that was struck: the ground, or a wall.
//
// A step carries speed and matter along (MacCormack's scheme, kept within what stood around), pours in
// and pushes, then takes the divergence out by Jacobi steps. Matter is smoke, soil, heat and fuel.

/// Resolution: the most sources one moment has.
const SOURCES = 5;
const NOW = /*wgsl*/ `
// A ball that pushes out from its middle, or a stream: a short piece of a round beam that pushes along
// \`speed\` and spreads the more the further from its axis. Both swell as a ball.
struct Source {
    at: vec3f, radius: f32,
    // \`spread\` is the speed outward at the rim.
    speed: vec3f, spread: f32,
    // Smoke, soil, heat and fuel per second.
    pours: vec4f,
    // How fast it swells per second, how uneven it is and how firmly it holds; 1 for a stream.
    swells: f32, uneven: f32, grip: f32, stream: f32,
}
struct Now {
    cells: vec3f, cell_m: f32,
    dt: f32, t: f32,
    // A whole number.
    seed: f32,
    // m/s2 for each kK of heat, and down for each part of soil.
    lift: f32, weight: f32,
    // How strongly whirls are held together, and how strongly noise stirs.
    swirl: f32, stir: f32,
    // Per second: heat lost to mixing, and to glowing; smoke and soil lost.
    cools: f32, cools_glowing: f32, smoke_fades: f32, soil_fades: f32,
    // Fuel: burnt per second where it is hot, and the heat and smoke it gives; 1 if it also needs air, and
    // burns only where it is thin.
    burns: f32, heat_per_fuel: f32, smoke_per_fuel: f32, needs_air: f32,
    // m2/s: matter and speed spread by this much, speed by this much more.
    spreads: f32, calms: f32,
    drag: f32,
    // Per second: what is lost close to the box's sides, or the box would show.
    lost_at_sides: f32,
    // Clods shed so much of their mass per second at rest and more per m/s, none before a moment, and from
    // it on the less by so much per second.
    sheds_at_rest: f32, sheds_flying: f32, sheds_from: f32, sheds_dying: f32,
    count: f32,
    // Smoke, soil, heat and fuel in a part of what they shed.
    sheds: vec4f,
    // Which way things fall.
    down: vec3f,
    // The face, which nothing passes: the layer of cells it lies under, the middle and half of its width
    // along x, and its end along z, m.
    face_layer: f32, face_middle: f32, face_half: f32, face_end: f32,
    sources: array<Source, ${SOURCES}>,
}
@group(0) @binding(0) var<uniform> now: Now;

fn last() -> vec3i { return vec3i(now.cells) - 1; }
fn outside(cell: vec3i) -> bool { return any(cell < vec3i(0)) || any(cell > last()); }

// Whether the face is there at a place along x and z, in cells.
fn faced(p: vec2f) -> bool {
    let at = p * now.cell_m;
    return abs(at.x - now.face_middle) < now.face_half && at.y < now.face_end;
}
fn before(layer: f32) -> bool { return layer >= now.face_layer; }
// Whether the face lies between two cells.
fn parted(a: vec3i, b: vec3i) -> bool {
    return before(f32(a.y)) != before(f32(b.y)) && faced(vec2f(a.xz) + 0.5);
}
// Nothing flows into the face.
fn held(cell: vec3i, speed: vec3f) -> vec3f {
    var y = speed.y;
    if parted(cell, cell - vec3i(0, 1, 0)) { y = max(y, 0.0); }
    if parted(cell, cell + vec3i(0, 1, 0)) { y = min(y, 0.0); }
    return vec3f(speed.x, y, speed.z);
}

// Chance for a corner of the noise, -1 to 1: PCG3D (Jarzynski and Olano, "Hash Functions for GPU Rendering",
// 2020). Whole numbers alone, so that every card throws the same: a source is as uneven as its noise, and by
// that alone the first tenth of a second burns with half to twice the fire. The customary hash by a sine gives
// other numbers on each card.
fn hash(corner: vec3f) -> vec3f {
    var v = vec3u(vec3i(corner)) * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v ^= v >> vec3u(16u);
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return vec3f(v >> vec3u(8u)) / 8388608.0 - 1.0;
}
fn noise(p: vec3f) -> f32 {
    let cell = floor(p);
    let f = fract(p);
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    var sum = 0.0;
    for (var k = 0; k < 8; k++) {
        let corner = vec3f(f32(k & 1), f32((k >> 1) & 1), f32((k >> 2) & 1));
        let share = mix(1.0 - w, w, corner);
        sum += dot(hash(cell + corner + now.seed), f - corner) * share.x * share.y * share.z;
    }
    return sum;
}
fn three(p: vec3f) -> vec3f { return vec3f(noise(p), noise(p + 17.3), noise(p + 41.7)); }
// The curl of three noises: it stirs and neither fills nor empties a cell.
fn stirring(p: vec3f) -> vec3f {
    let e = 0.13;
    let x = three(p + vec3f(e, 0.0, 0.0)) - three(p - vec3f(e, 0.0, 0.0));
    let y = three(p + vec3f(0.0, e, 0.0)) - three(p - vec3f(0.0, e, 0.0));
    let z = three(p + vec3f(0.0, 0.0, e)) - three(p - vec3f(0.0, 0.0, e));
    return vec3f(y.z - z.y, z.x - x.z, x.y - y.x) / (2.0 * e);
}
// How far a place, 0..1 along each axis of a box, is from the nearest of its sides that is not ground.
fn from_side(share: vec3f) -> f32 {
    let side = min(min(min(share.x, 1.0 - share.x), min(share.z, 1.0 - share.z)), 1.0 - share.y);
    let on_ground = now.face_layer == 0.0 && now.face_half > 0.0;
    return select(min(side, share.y), side, on_ground);
}
// How much of what lies at p, m, the film keeps. Clods that leave the box shed dust up to its very side,
// where it would end in a line: it thins to nothing there, unevenly. Smoke lies flat on the face, and past
// the end of a real one that would show from behind as a slab: near the face's end it thins toward the
// face, unevenly.
fn thinned(p: vec3f) -> f32 {
    let wide = 0.06 + 0.1 * clamp(0.5 + 1.1 * noise(p * 0.5), 0.0, 1.0);
    let kept = smoothstep(0.0, wide, from_side(p / (now.cells * now.cell_m)));
    let off = p.y - now.face_layer * now.cell_m;
    if off < 0.0 { return kept; }
    let near_end = smoothstep(now.face_end - 1.8, now.face_end - 0.9, p.z)
        * (1.0 - smoothstep(now.face_end, now.face_end + 0.8, p.z));
    let deep = 0.3 + 1.5 * clamp(0.5 + 1.1 * noise(p * 0.85), 0.0, 1.0);
    return kept * mix(1.0, smoothstep(0.0, 1.0, off / deep), near_end);
}
// Hot smoke is seen through.
fn sooty(heat: f32) -> f32 { return 1.0 - 0.82 * smoothstep(0.45, 1.3, heat); }
`;

const carry = (way) => NOW + /*wgsl*/ `
@group(0) @binding(1) var even: sampler;
@group(0) @binding(2) var speeds: texture_3d<f32>;
@group(0) @binding(3) var carried: texture_3d<f32>;
@group(0) @binding(4) var result: texture_storage_3d<rgba16float, write>;
${FROM}
@compute @workgroup_size(4, 4, 4)
fn main(@builtin(global_invocation_id) cell: vec3u) {
    if outside(vec3i(cell)) { return; }
    let origin = this_side(cell, came_from(cell, ${way}.0));
    let found = textureSampleLevel(carried, even, origin / now.cells, 0.0);
    textureStore(result, cell, select(vec4f(0.0), found, within(origin)));
}`;

// Where what is in a cell now stood a step ago, in cells; the same on the cell's side of the face, since
// nothing comes through it; and whether that is in the box.
const FROM = /*wgsl*/ `
fn came_from(cell: vec3u, way: f32) -> vec3f {
    let here = vec3f(cell) + 0.5;
    let k = way * now.dt / now.cell_m;
    let half_way = here - 0.5 * k * textureLoad(speeds, cell, 0).xyz;
    return here - k * textureSampleLevel(speeds, even, half_way / now.cells, 0.0).xyz;
}
fn this_side(cell: vec3u, p: vec3f) -> vec3f {
    if !faced(p.xz) { return p; }
    let nearest = select(min(p.y, now.face_layer - 0.5), max(p.y, now.face_layer + 0.5), before(f32(cell.y)));
    return vec3f(p.x, nearest, p.z);
}
fn within(p: vec3f) -> bool { return all(p >= vec3f(0.5)) && all(p <= now.cells - 0.5); }`;

// What the way there and back lost is put back, within what stood around the place it came from.
const CORRECT = NOW + /*wgsl*/ `
@group(0) @binding(1) var even: sampler;
@group(0) @binding(2) var speeds: texture_3d<f32>;
@group(0) @binding(3) var carried: texture_3d<f32>;
@group(0) @binding(4) var there: texture_3d<f32>;
@group(0) @binding(5) var back: texture_3d<f32>;
@group(0) @binding(6) var result: texture_storage_3d<rgba16float, write>;
${FROM}
@compute @workgroup_size(4, 4, 4)
fn main(@builtin(global_invocation_id) cell: vec3u) {
    if outside(vec3i(cell)) { return; }
    let origin = came_from(cell, 1.0);
    if !within(this_side(cell, origin)) {
        textureStore(result, cell, vec4f(0.0));
        return;
    }
    var least = vec4f(1e9);
    var most = vec4f(-1e9);
    for (var k = 0; k < 8; k++) {
        let corner = vec3i(floor(origin - 0.5)) + vec3i(k & 1, (k >> 1) & 1, (k >> 2) & 1);
        var near = clamp(corner, vec3i(0), last());
        if parted(near, vec3i(cell)) { near.y = i32(now.face_layer) - select(1, 0, before(f32(cell.y))); }
        let found = textureLoad(carried, near, 0);
        least = min(least, found);
        most = max(most, found);
    }
    let lost = textureLoad(carried, cell, 0) - textureLoad(back, cell, 0);
    textureStore(result, cell, clamp(textureLoad(there, cell, 0) + 0.5 * lost, least, most));
}`;

const X = "vec3i(1, 0, 0)", Y = "vec3i(0, 1, 0)", Z = "vec3i(0, 0, 1)";

const WHIRLS = NOW + /*wgsl*/ `
@group(0) @binding(1) var speeds: texture_3d<f32>;
@group(0) @binding(2) var result: texture_storage_3d<rgba16float, write>;
fn at(cell: vec3i) -> vec3f { return textureLoad(speeds, clamp(cell, vec3i(0), last()), 0).xyz; }
@compute @workgroup_size(4, 4, 4)
fn main(@builtin(global_invocation_id) id: vec3u) {
    let cell = vec3i(id);
    if outside(cell) { return; }
    let x = at(cell + ${X}) - at(cell - ${X});
    let y = at(cell + ${Y}) - at(cell - ${Y});
    let z = at(cell + ${Z}) - at(cell - ${Z});
    let whirl = vec3f(y.z - z.y, z.x - x.z, x.y - y.x) * 0.5 / now.cell_m;
    textureStore(result, id, vec4f(whirl, length(whirl)));
}`;

// All that pushes, heats and burns, and what is poured in.
const PUSH = NOW + /*wgsl*/ `
@group(0) @binding(1) var speeds: texture_3d<f32>;
@group(0) @binding(2) var matters: texture_3d<f32>;
@group(0) @binding(3) var whirls: texture_3d<f32>;
@group(0) @binding(4) var<storage, read> shed: array<vec4i>;
@group(0) @binding(5) var pushed: texture_storage_3d<rgba16float, write>;
@group(0) @binding(6) var mixed: texture_storage_3d<rgba16float, write>;
fn whirl(cell: vec3i) -> f32 { return textureLoad(whirls, clamp(cell, vec3i(0), last()), 0).w; }
@compute @workgroup_size(4, 4, 4)
fn main(@builtin(global_invocation_id) id: vec3u) {
    let cell = vec3i(id);
    if outside(cell) { return; }
    let place = (vec3f(id) + 0.5) * now.cell_m;
    var speed = textureLoad(speeds, id, 0).xyz;
    var matter = max(textureLoad(matters, id, 0), vec4f(0.0));

    var beside = array<vec3i, 6>(${X}, -${X}, ${Y}, -${Y}, ${Z}, -${Z});
    var matter_beside = -6.0 * textureLoad(matters, id, 0);
    var speed_beside = -6.0 * textureLoad(speeds, id, 0).xyz;
    for (var k = 0; k < 6; k++) {
        var near = clamp(cell + beside[k], vec3i(0), last());
        if parted(cell, near) { near = cell; }
        matter_beside += textureLoad(matters, near, 0);
        speed_beside += textureLoad(speeds, near, 0).xyz;
    }
    // An explicit step of spreading is stable below a sixth.
    let per_cell = now.dt / (now.cell_m * now.cell_m);
    matter = max(matter + min(now.spreads * per_cell, 0.15) * matter_beside, vec4f(0.0));
    speed += min((now.spreads + now.calms) * per_cell, 0.15) * speed_beside;

    let rise = vec3f(whirl(cell + ${X}) - whirl(cell - ${X}), whirl(cell + ${Y}) - whirl(cell - ${Y}),
        whirl(cell + ${Z}) - whirl(cell - ${Z}));
    if length(rise) > 1e-4 {
        let held = cross(normalize(rise), textureLoad(whirls, id, 0).xyz);
        let some = clamp((matter.x + matter.y + matter.z) * 4.0, 0.0, 1.0);
        speed += now.dt * now.swirl * now.cell_m * held * some;
    }
    speed -= now.dt * (now.lift * matter.z - now.weight * matter.y) * now.down;
    if matter.x + matter.y + matter.z > 0.003 {
        let coarse = stirring(place * 1.3 + vec3f(0.0, -now.t * 0.8, 0.0));
        let fine = stirring(place * 3.4 + vec3f(5.0, -now.t * 1.7, 0.0));
        speed += now.dt * now.stir * min(length(speed), 14.0) * (coarse + 0.6 * fine);
    }

    let aired = mix(1.0, clamp(1.5 - 1.3 * matter.w, 0.04, 1.0), now.needs_air);
    let burnt = min(matter.w, matter.w * now.burns * now.dt * smoothstep(0.35, 0.9, matter.z) * aired);
    matter += burnt * vec4f(now.smoke_per_fuel, 0.0, now.heat_per_fuel, -1.0);
    matter.z *= exp(-now.dt * (now.cools + now.cools_glowing * matter.z * matter.z * matter.z));
    matter.x *= exp(-now.dt * now.smoke_fades);
    matter.y *= exp(-now.dt * now.soil_fades);
    speed *= exp(-now.dt * now.drag);

    let side = from_side(place / (now.cells * now.cell_m));
    matter *= exp(-now.dt * now.lost_at_sides * (1.0 - smoothstep(0.0, 0.17, side)));

    for (var i = 0; i < i32(now.count) && before(f32(cell.y)); i++) {
        let source = now.sources[i];
        let off = place - source.at;
        var full = 0.0;
        var out = source.speed;
        if source.stream > 0.0 {
            let way = normalize(source.speed);
            let along = dot(off, way);
            let aside = (off - along * way) / source.radius;
            full = (1.0 - smoothstep(0.6, 1.0, length(aside)))
                * (1.0 - smoothstep(0.7, 1.0, abs(along) / (1.6 * source.radius)));
            out += aside * source.spread;
        } else {
            full = 1.0 - smoothstep(0.45, 1.0, length(off) / source.radius);
            out += normalize(off + 1e-5) * source.spread;
        }
        if full <= 0.0 { continue; }
        let lumpy = 0.5 + 0.5 * clamp(
            noise(place * 1.75 / source.radius + vec3f(now.t * 40.0, 0.0, 0.0)) * 2.2, -1.0, 1.0);
        full *= mix(1.0, lumpy, source.uneven);
        speed = mix(speed, out, 1.0 - exp(-now.dt * source.grip * full));
        matter += source.pours * now.dt * full;
    }

    // What the clods shed in passing, and the air they drag along.
    let dust = shed[cell.x + (last().x + 1) * (cell.y + (last().y + 1) * cell.z)];
    if dust.x > 0 {
        let mass = f32(dust.x) / 65536.0;
        let share_of_it = mass / (mass + matter.x + matter.y + matter.w + 0.02);
        matter += mass * now.sheds;
        speed = mix(speed, vec3f(dust.yzw) / 65536.0 / mass, share_of_it * 0.7);
    }
    speed = held(cell, speed);
    textureStore(pushed, id, vec4f(clamp(speed, vec3f(-900.0), vec3f(900.0)), 0.0));
    textureStore(mixed, id, matter);
}`;

const DIVERGENCE = NOW + /*wgsl*/ `
@group(0) @binding(1) var speeds: texture_3d<f32>;
@group(0) @binding(2) var result: texture_storage_3d<r32float, write>;
fn beside(cell: vec3i, step: vec3i) -> vec3f {
    if parted(cell, cell + step) { return textureLoad(speeds, cell, 0).xyz * vec3f(1.0, -1.0, 1.0); }
    return textureLoad(speeds, clamp(cell + step, vec3i(0), last()), 0).xyz;
}
@compute @workgroup_size(4, 4, 4)
fn main(@builtin(global_invocation_id) id: vec3u) {
    let cell = vec3i(id);
    if outside(cell) { return; }
    let parts = (beside(cell, ${X}).x - beside(cell, -${X}).x + beside(cell, ${Y}).y - beside(cell, -${Y}).y
        + beside(cell, ${Z}).z - beside(cell, -${Z}).z) * 0.5 / now.cell_m;
    var swells = 0.0;
    for (var i = 0; i < i32(now.count) && before(f32(cell.y)); i++) {
        let source = now.sources[i];
        let off = length((vec3f(id) + 0.5) * now.cell_m - source.at) / source.radius;
        swells += source.swells * (1.0 - smoothstep(0.5, 1.0, off));
    }
    textureStore(result, id, vec4f(parts - swells, 0.0, 0.0, 0.0));
}`;

// Pressure: the same as the cell's own behind the face, none outside the box.
const PRESSURE = /*wgsl*/ `
@group(0) @binding(1) var pressures: texture_3d<f32>;
fn beside(cell: vec3i, step: vec3i) -> f32 {
    if parted(cell, cell + step) { return textureLoad(pressures, cell, 0).x; }
    return select(textureLoad(pressures, cell + step, 0).x, 0.0, outside(cell + step));
}`;

// One Jacobi step with Chebyshev's weight on it: `result` holds the pressures of the step before the last.
const RELAX = NOW + PRESSURE + /*wgsl*/ `
@group(0) @binding(2) var divergences: texture_3d<f32>;
@group(0) @binding(3) var<uniform> weight: vec4f;
@group(0) @binding(4) var result: texture_storage_3d<r32float, read_write>;
@compute @workgroup_size(4, 4, 4)
fn main(@builtin(global_invocation_id) id: vec3u) {
    let cell = vec3i(id);
    if outside(cell) { return; }
    let around = beside(cell, ${X}) + beside(cell, -${X}) + beside(cell, ${Y}) + beside(cell, -${Y})
        + beside(cell, ${Z}) + beside(cell, -${Z});
    let here = textureLoad(divergences, id, 0).x * now.cell_m * now.cell_m;
    let earlier = textureLoad(result, id).x;
    textureStore(result, id, vec4f(mix(earlier, (around - here) / 6.0, weight.x), 0.0, 0.0, 0.0));
}`;

const PROJECT = NOW + PRESSURE + /*wgsl*/ `
@group(0) @binding(2) var speeds: texture_3d<f32>;
@group(0) @binding(3) var result: texture_storage_3d<rgba16float, write>;
@compute @workgroup_size(4, 4, 4)
fn main(@builtin(global_invocation_id) id: vec3u) {
    let cell = vec3i(id);
    if outside(cell) { return; }
    let slope = vec3f(beside(cell, ${X}) - beside(cell, -${X}), beside(cell, ${Y}) - beside(cell, -${Y}),
        beside(cell, ${Z}) - beside(cell, -${Z})) * 0.5 / now.cell_m;
    let speed = held(cell, textureLoad(speeds, id, 0).xyz - slope);
    textureStore(result, id, vec4f(speed, 0.0));
}`;

// Clods on their way: each falls, is slowed by the air and sheds into the cells it passes: dust off a clod of
// soil, soot, heat and fuel off a grain of powder.
const CLODS = NOW + /*wgsl*/ `
struct Clod { at: vec3f, mass: f32, speed: vec3f, drag: f32 }
@group(0) @binding(1) var<storage, read_write> clods: array<Clod>;
@group(0) @binding(2) var<storage, read_write> shed: array<atomic<i32>>;
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= arrayLength(&clods) { return; }
    var clod = clods[id.x];
    if clod.mass <= 0.0 { return; }
    let cells = last() + 1;
    let steps = clamp(i32(ceil(length(clod.speed) * now.dt / now.cell_m / 0.7)), 1, 12);
    let dt = now.dt / f32(steps);
    for (var i = 0; i < steps; i++) {
        clod.speed += dt * 9.81 * now.down;
        clod.speed *= exp(-dt * clod.drag * length(clod.speed));
        clod.at += dt * clod.speed;
        if clod.at.y < now.face_layer * now.cell_m && faced(clod.at.xz / now.cell_m) {
            clod.mass = 0.0;
            break;
        }
        let dust = select(0.0, clod.mass * dt * (now.sheds_at_rest + now.sheds_flying * length(clod.speed))
            * exp(-now.sheds_dying * (now.t - now.sheds_from)), now.t >= now.sheds_from);
        clod.mass -= clod.mass * dt * 0.55;
        let place = clod.at / now.cell_m - 0.5;
        for (var k = 0; k < 8; k++) {
            let corner = vec3i(k & 1, (k >> 1) & 1, (k >> 2) & 1);
            let cell = vec3i(floor(place)) + corner;
            if outside(cell) || (faced(vec2f(cell.xz) + 0.5) && !before(f32(cell.y))) { continue; }
            let share = mix(1.0 - fract(place), fract(place), vec3f(corner));
            // Whole numbers, because only those can be added up by many at once.
            let part = dust * share.x * share.y * share.z * 65536.0;
            let first = 4 * (cell.x + cells.x * (cell.y + cells.y * cell.z));
            atomicAdd(&shed[first], i32(part));
            let push = vec3i(clod.speed * part * 0.6);
            atomicAdd(&shed[first + 1], push.x);
            atomicAdd(&shed[first + 2], push.y);
            atomicAdd(&shed[first + 3], push.z);
        }
    }
    clods[id.x] = clod;
}`;

// How the film sees matter: how much light a metre of it stops, for full smoke and full soil, and how
// brightly a metre of it glows.
const SEEN = /*wgsl*/ `
struct Seen { smoke: f32, soil: f32, glow: f32 }
`;

// What lies between each cell and the two ends of the box along one axis.
const shade = (axis) => NOW + SEEN + /*wgsl*/ `
@group(0) @binding(1) var matters: texture_3d<f32>;
@group(0) @binding(2) var result: texture_storage_3d<rgba16float, write>;
@group(0) @binding(3) var<uniform> seen: Seen;
fn place(id: vec2u, along: u32) -> vec3u {
    return ${["vec3u(along, id.x, id.y)", "vec3u(id.x, along, id.y)", "vec3u(id.x, id.y, along)"][axis]};
}
fn stops(cell: vec3u) -> f32 {
    let matter = textureLoad(matters, cell, 0);
    return (matter.x * sooty(matter.z) * seen.smoke + matter.y * seen.soil) * now.cell_m;
}
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
    if outside(vec3i(place(id.xy, 0u))) { return; }
    let count = u32(now.cells[${axis}]);
    var whole = 0.0;
    for (var i = 0u; i < count; i++) { whole += stops(place(id.xy, i)); }
    var before = 0.0;
    for (var i = 0u; i < count; i++) {
        let here = stops(place(id.xy, i));
        textureStore(result, place(id.xy, i),
            vec4f(before + 0.5 * here, whole - before - 0.5 * here, 0.0, 0.0));
        before += here;
    }
}`;

// One moment as a small volume; a voxel is the mean of 27 places in it. Fine: thickness and glow, as
// square roots. Coarse: the light that arrives from each side, as square roots, with the share of soil
// and the heat.
const develop = (fine) => NOW + SEEN + /*wgsl*/ `
struct Frame { low: vec3f, thickest: f32, size: vec3f, brightest: f32, voxels: vec3u, tile: vec2u }
@group(0) @binding(1) var even: sampler;
@group(0) @binding(2) var matters: texture_3d<f32>;
@group(0) @binding(3) var<uniform> seen: Seen;
@group(0) @binding(4) var<uniform> frame: Frame;
@group(0) @binding(5) var first: texture_storage_3d<rgba8unorm, write>;
${fine ? "" : /*wgsl*/ `
@group(0) @binding(6) var second: texture_storage_3d<rgba8unorm, write>;
@group(0) @binding(7) var shade_x: texture_3d<f32>;
@group(0) @binding(8) var shade_y: texture_3d<f32>;
@group(0) @binding(9) var shade_z: texture_3d<f32>;
// Light goes on through a cloud after its first bounce, ever weaker: three falls stand in for it.
fn arrives(t: vec3f) -> vec3f { return (exp(-t) + 0.42 * exp(-0.28 * t) + 0.14 * exp(-0.07 * t)) / 1.56; }`}
@compute @workgroup_size(4, 4, 4)
fn main(@builtin(global_invocation_id) id: vec3u) {
    if any(id >= frame.voxels) { return; }
    var stops = 0.0;
    var soil = 0.0;
    var glow = 0.0;
    var heat = 0.0;
    var from_high = vec3f(0.0);
    var from_low = vec3f(0.0);
    var weight = 0.0;
    for (var k = 0; k < 27; k++) {
        let off = (vec3f(f32(k % 3), f32((k / 3) % 3), f32(k / 9)) - 1.0) / 3.0;
        let share = (vec3f(id) + 0.5 + off) / vec3f(frame.voxels);
        let place = (frame.low + share * frame.size) / (now.cells * now.cell_m);
        if any(place < vec3f(0.0)) || any(place > vec3f(1.0)) { continue; }
        let matter = textureSampleLevel(matters, even, place, 0.0);
        let here = matter.x * sooty(matter.z) * seen.smoke + matter.y * seen.soil;
        let hot = max(matter.z - 0.55, 0.0);
        // A frame's own box ends in no line either: film.html leaves it a twentieth to spare.
        let kept = thinned(place * now.cells * now.cell_m) * smoothstep(0.0, 0.05, from_side(share));
        let glows = kept * hot * hot * seen.glow * (0.15 + matter.x + matter.w);
        stops += kept * here;
        soil += kept * matter.y * seen.soil;
        glow += glows;
        heat += glows * matter.z;
        ${fine ? "" : /*wgsl*/ `
        let x = textureSampleLevel(shade_x, even, place, 0.0).xy;
        let y = textureSampleLevel(shade_y, even, place, 0.0).xy;
        let z = textureSampleLevel(shade_z, even, place, 0.0).xy;
        from_high += (here + 1e-3) * arrives(vec3f(x.y, y.y, z.y));
        from_low += (here + 1e-3) * arrives(vec3f(x.x, y.x, z.x));
        weight += here + 1e-3;`}
    }
    let to = vec3u(id.xy + frame.tile * frame.voxels.xy, id.z);
    ${fine ? /*wgsl*/ `
    textureStore(first, to, vec4f(sqrt(clamp(stops / 27.0 / frame.thickest, 0.0, 1.0)),
        sqrt(clamp(glow / 27.0 / frame.brightest, 0.0, 1.0)), 0.0, 1.0));` : /*wgsl*/ `
    textureStore(first, to, vec4f(sqrt(from_high / max(weight, 1e-6)), soil / max(stops, 1e-5)));
    textureStore(second, to, vec4f(sqrt(from_low / max(weight, 1e-6)),
        clamp(heat / max(glow, 1e-5) / 3.0, 0.0, 1.0)));`}
}`;

export async function card() {
    const adapter = await navigator.gpu?.requestAdapter({ powerPreference: "high-performance" });
    if (!adapter) throw Error("the browser offers no graphics card to compute on");
    const { maxStorageBufferBindingSize, maxBufferSize } = adapter.limits;
    const device = await adapter.requestDevice({
        requiredLimits: { maxStorageBufferBindingSize, maxBufferSize },
    });
    device.addEventListener("uncapturederror", ({ error }) => { device.fault ??= error.message; });
    return { device, name: `${adapter.info.vendor} ${adapter.info.architecture}` };
}

/// Resolution: Jacobi steps to a step's pressure. With twice as many no sum over the cloud moves by a hundredth
/// (MEASURED on the earth's).
const RELAXED = 100;
/// Resolution: what they may leave of a wave of pressure.
const UNRELAXED = 0.05;
const TILES = GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.STORAGE_BINDING;
const volume = (device, size, format, usage = TILES) =>
    device.createTexture({ size, format, dimension: "3d", usage });

/// The floor of the box is ground, all of it, and as good as without an end.
export const GROUND = { down: [0, -1, 0], layer: 0, middle: 0, half: 1000, end: 1000 };
/// Air on every side: a face without a width.
export const OPEN = { ...GROUND, half: -1 };

/// A box of `cells`, each `cell_m` across, with a `face` in it and `clods` on their way through it.
export function box(device, cells, cell_m, face, clods) {
    const field = (format = "rgba16float") => volume(device, cells, format);
    let speed = field(), speed_next = field(), matter = field(), matter_next = field();
    let pressure = field("r32float"), pressure_next = field("r32float");
    const there = field(), back = field(), whirl = field(), divergence = field("r32float");
    const shades = [field(), field(), field()];
    const { STORAGE, COPY_DST, UNIFORM } = GPUBufferUsage;
    const buffer = (data, usage) => {
        const made = device.createBuffer({ size: data.byteLength, usage: usage | COPY_DST });
        device.queue.writeBuffer(made, 0, data);
        return made;
    };
    const count = cells[0] * cells[1] * cells[2];
    const shed = device.createBuffer({ size: count * 16, usage: STORAGE | COPY_DST });
    const thrown = buffer(clods, STORAGE);
    const now = device.createBuffer({ size: 160 + 64 * SOURCES, usage: UNIFORM | COPY_DST });
    const even = device.createSampler({ magFilter: "linear", minFilter: "linear" });
    const pipeline = (code) => device.createComputePipeline({
        layout: "auto", compute: { module: device.createShaderModule({ code }), entryPoint: "main" },
    });
    const carries = pipeline(carry(1)), carries_back = pipeline(carry(-1)), corrects = pipeline(CORRECT);
    const whirls = pipeline(WHIRLS), pushes = pipeline(PUSH), diverges = pipeline(DIVERGENCE);
    const relaxes = pipeline(RELAX), projects = pipeline(PROJECT), flies = pipeline(CLODS);
    const shading = [0, 1, 2].map((axis) => pipeline(shade(axis)));
    const develops = [pipeline(develop(true)), pipeline(develop(false))];
    const run = (encoder, what, resources, groups = cells.map((side) => Math.ceil(side / 4))) => {
        const resource = (one) => one instanceof GPUTexture ? one.createView()
            : one instanceof GPUBuffer ? { buffer: one } : one;
        const pass = encoder.beginComputePass();
        pass.setPipeline(what);
        pass.setBindGroup(0, device.createBindGroup({
            layout: what.getBindGroupLayout(0),
            entries: [now, ...resources].map((one, binding) => ({ binding, resource: resource(one) })),
        }));
        pass.dispatchWorkgroups(...groups);
        pass.end();
    };
    // Plain Jacobi steps hardly touch the widest waves of pressure. What is left of them pushes the air in the
    // next step as a spring would, and the whole cloud swells and shrinks. Chebyshev's weights for so many
    // steps bring all waves those can reach down to a share of `UNRELAXED`, and wider ones as far as they can;
    // weights for wider waves than that would turn some round, by so much that they grow.
    const reach = 1 / Math.cosh(Math.acosh(1 / UNRELAXED) / RELAXED);
    const weights = [1];
    for (let last = 2; weights.length < RELAXED;) weights.push(last = 1 / (1 - (reach * reach * last) / 4));
    const relaxing = weights.map((weight) => buffer(new Float32Array([weight, 0, 0, 0]), UNIFORM));
    let t = 0;
    const set = (air, dt) => {
        const { sources, sheds } = air;
        if (sources.length > SOURCES) throw Error(`${sources.length} sources: raise SOURCES in fluid.js`);
        // `Now`, in its own order.
        const all = new Float32Array([...cells, cell_m, dt, t, air.seed, air.lift, air.weight, air.swirl,
            air.stir, air.cools, air.cools_glowing, air.smoke_fades, air.soil_fades, air.burns,
            air.heat_per_fuel, air.smoke_per_fuel, air.needs_air, air.spreads, air.calms, air.drag,
            air.lost_at_sides, sheds.at_rest, sheds.flying, sheds.from, sheds.dying, sources.length,
            ...sheds.matter, ...face.down, face.layer, face.middle, face.half, face.end, 0,
            ...sources.flatMap((one) => [...one.at, one.radius, ...one.speed, one.spread, ...one.pours,
                one.swells, one.uneven, one.grip, one.stream])]);
        if (all.some(Number.isNaN)) throw Error(`the air at ${t} s is not whole`);
        device.queue.writeBuffer(now, 0, all);
    };
    return {
        get t() { return t; },
        step(air, dt) {
            set(air, dt);
            const encoder = device.createCommandEncoder();
            for (const [from, to] of [[speed, speed_next], [matter, matter_next]]) {
                run(encoder, carries, [even, speed, from, there]);
                run(encoder, carries_back, [even, speed, there, back]);
                run(encoder, corrects, [even, speed, from, there, back, to]);
            }
            [speed, speed_next, matter, matter_next] = [speed_next, speed, matter_next, matter];
            encoder.clearBuffer(shed);
            run(encoder, flies, [thrown, shed], [Math.ceil(clods.length / 8 / 64)]);
            run(encoder, whirls, [speed, whirl]);
            run(encoder, pushes, [speed, matter, whirl, shed, speed_next, matter_next]);
            [speed, speed_next, matter, matter_next] = [speed_next, speed, matter_next, matter];
            run(encoder, diverges, [speed, divergence]);
            for (const weight of relaxing) {
                run(encoder, relaxes, [pressure, divergence, weight, pressure_next]);
                [pressure, pressure_next] = [pressure_next, pressure];
            }
            run(encoder, projects, [pressure, speed, speed_next]);
            [speed, speed_next] = [speed_next, speed];
            device.queue.submit([encoder.finish()]);
            t += dt;
        },
        /// This moment into `film`'s frame `index`: the part of the box from `low`, `size` large.
        develop(film, index, { low, size, thickest, brightest }, seen) {
            const encoder = device.createCommandEncoder();
            const look = buffer(new Float32Array([seen.smoke, seen.soil, seen.glow, 0]), UNIFORM);
            const side = ([a, b]) => [Math.ceil(cells[a] / 8), Math.ceil(cells[b] / 8)];
            [[1, 2], [0, 2], [0, 1]].forEach((plane, axis) =>
                run(encoder, shading[axis], [matter, shades[axis], look], side(plane)));
            develops.forEach((what, coarse) => {
                const voxels = film.voxels.map((side) => side / (coarse + 1)), frame = new ArrayBuffer(64);
                new Float32Array(frame, 0, 8).set([...low, thickest, ...size, brightest]);
                new Uint32Array(frame, 32, 6)
                    .set([...voxels, 0, index % film.across, Math.floor(index / film.across)]);
                const into = coarse ? [film.high, film.low, ...shades] : [film.fine];
                run(encoder, what, [even, matter, look, buffer(frame, UNIFORM), ...into],
                    voxels.map((side) => Math.ceil(side / 4)));
            });
            device.queue.submit([encoder.finish()]);
        },
        rest: () => device.queue.onSubmittedWorkDone(),
    };
}

/// Frames of `voxels` side by side in blocks: `fine`, and `high` and `low` of half as many a side.
export function film(device, voxels, across, down) {
    const block = ([x, y, z]) =>
        volume(device, [x * across, y * down, z], "rgba8unorm", TILES | GPUTextureUsage.COPY_SRC);
    const half = voxels.map((side) => side / 2);
    return { voxels, across, fine: block(voxels), high: block(half), low: block(half) };
}

/// The bytes of a block of a film, x fastest, then y, then z.
export async function bytes(device, { width, height, depthOrArrayLayers: depth }, texture) {
    const row = width * 4, stride = Math.ceil(row / 256) * 256;
    const { COPY_DST, MAP_READ } = GPUBufferUsage;
    const read = device.createBuffer({ size: stride * height * depth, usage: COPY_DST | MAP_READ });
    const encoder = device.createCommandEncoder();
    encoder.copyTextureToBuffer({ texture }, { buffer: read, bytesPerRow: stride, rowsPerImage: height },
        [width, height, depth]);
    device.queue.submit([encoder.finish()]);
    await read.mapAsync(GPUMapMode.READ);
    const padded = new Uint8Array(read.getMappedRange()), tight = new Uint8Array(row * height * depth);
    for (let i = 0; i < height * depth; i++) tight.set(padded.subarray(i * stride, i * stride + row), i * row);
    read.destroy();
    return tight;
}
