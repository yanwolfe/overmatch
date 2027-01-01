import constants::MATERIAL_BIND_GROUP;

// A construction's holes, drawn without touching its mesh (`construction::view::hole_table`): the surface
// inside a hole is skipped, and the eye ray through it either leaves through the far side of the
// chunk (the hole is seen through) or meets the hole's inner wall inside the chunk. The main pass
// and the prepass (shadow casting) both ask `hole_at`, each with its own view's ray, so a hole
// lets through the light it lets the eye through.
//
// THE TABLE (binding 105 of the material group, one `vec4` per record, mesh-local metres): record
// `c` for law chunk `c` is its header `(first, holes, planes, 0)`, then from record `first` its
// holes and, of a tree, those of the chunks drawn with it that it meets, three records each
// (`construction::hole::Solid`: `(start, front)`, `(axis, length)`, `(flares, slope, back, 0)`: a bore
// of radius `front` along unit `axis` that widens by `slope` from `flares` on, as far as `back`), then
// its hull's planes (`(n, o)`: a point `x` is inside when `n · x ≤ o`), of a tree each moved to where the wood
// drawn on the hull ends, and none where the hull meets a chunk drawn with it
// (`construction::view::table`). A face
// carries `c + 1` in its second UV's `y`, 0 on a whole element, which holds no hole. A construction
// without a hole may bind a table shorter than its chunks (`construction_surface::no_holes`): a chunk past
// its end has none.
//
// The depth written stays the face's own: an inner wall is shaded where it is but sorted where
// the face is, so a body inside the hole's volume hides behind the face it went through.

import bevy_pbr::render::{mesh_functions, mesh_view_bindings::view};

@group(MATERIAL_BIND_GROUP) @binding(105) var<storage, read> hole_table: array<vec4<f32>>;

// `breakage::HOLES_PER_CHUNK`, the most holes a chunk's header names (a test pins the two equal).
const HOLES_PER_CHUNK: u32 = 16u;
// The convex parts they are of.
const PARTS: u32 = 2u * HOLES_PER_CHUNK;

// How far past a plane, or past a span's end, still counts as on it, m.
const ON_SURFACE_M: f32 = 1e-3;

const NO_HOLE: u32 = 0u;
const SEE_THROUGH: u32 = 1u;
const INNER_WALL: u32 = 2u;

struct HoleHit {
    // NO_HOLE, SEE_THROUGH or INNER_WALL.
    kind: u32,
    // INNER_WALL only: the wall's point and its unit normal, facing into the hole, world frame.
    at: vec3<f32>,
    normal: vec3<f32>,
    // INNER_WALL only: the share of the open air's light that comes in through the mouth as far as that point.
    open: f32,
}

// A hole, as the table holds it.
struct Solid {
    start: vec3<f32>,
    front: f32,
    axis: vec3<f32>,
    length: f32,
    flares: f32,
    slope: f32,
    back: f32,
}

fn solid_at(record: u32) -> Solid {
    let mouth = hole_table[record];
    let way = hole_table[record + 1u];
    let flare = hole_table[record + 2u];
    return Solid(mouth.xyz, mouth.w, way.xyz, way.w, flare.x, flare.y, flare.z);
}

// Its radius `along` its axis.
fn radius_of(hole: Solid, along: f32) -> f32 {
    return min(hole.front + hole.slope * max(along - hole.flares, 0.0), hole.back);
}

const MISSED: vec2<f32> = vec2(1e30, -1e30);
// A rate under this, of a unit ray, reaches no boundary of a hole.
const PARALLEL: f32 = 1e-6;

// `span` of the ray `p + t d` narrowed to where it lies within the radius `radius + slope (s - flares)`
// of the hole's axis, `s` along it (`construction::hole::Solid::round`).
fn round_span(hole: Solid, p: vec3<f32>, d: vec3<f32>, radius: f32, slope: f32, span: vec2<f32>) -> vec2<f32> {
    let from_start = p - hole.start;
    let along = dot(from_start, hole.axis);
    let rate = dot(d, hole.axis);
    let off = from_start - along * hole.axis;
    let way = d - rate * hole.axis;
    let wide = radius + slope * (along - hole.flares);
    let grows = slope * rate;
    let a = dot(way, way) - grows * grows;
    let b = dot(off, way) - wide * grows;
    let c = dot(off, off) - wide * wide;
    if abs(a) < PARALLEL {
        if abs(b) < PARALLEL {
            return select(MISSED, span, c <= 0.0);
        }
        let t = -c / (2.0 * b);
        return select(vec2(max(span.x, t), span.y), vec2(span.x, min(span.y, t)), b > 0.0);
    }
    let disc = b * b - a * c;
    if disc <= 0.0 {
        return select(MISSED, span, a < 0.0);
    }
    let root = sqrt(disc);
    let t0 = min((-b - root) / a, (-b + root) / a);
    let t1 = max((-b - root) / a, (-b + root) / a);
    if a > 0.0 {
        return vec2(max(span.x, t0), min(span.y, t1));
    }
    return select(vec2(span.x, min(span.y, t0)), vec2(max(span.x, t1), span.y), grows > 0.0);
}

// The ray's span between the planes across the hole's axis at `near` and at its end.
fn along_span(hole: Solid, p: vec3<f32>, d: vec3<f32>, near: f32) -> vec2<f32> {
    let along = dot(p - hole.start, hole.axis);
    let rate = dot(d, hole.axis);
    if abs(rate) < PARALLEL {
        return select(MISSED, vec2(-1e30, 1e30), along >= near && along <= hole.length);
    }
    let t0 = (near - along) / rate;
    let t1 = (hole.length - along) / rate;
    return vec2(min(t0, t1), max(t0, t1));
}

// The unit normal of the hole's wall at `x` on it, facing into the hole.
fn wall_normal(hole: Solid, x: vec3<f32>) -> vec3<f32> {
    let along = dot(x - hole.start, hole.axis);
    if along > hole.length - ON_SURFACE_M {
        return -hole.axis;
    }
    if along < ON_SURFACE_M {
        return hole.axis;
    }
    let off = x - hole.start - along * hole.axis;
    let flaring = along > hole.flares && length(off) < hole.back - ON_SURFACE_M;
    return normalize(select(0.0, hole.slope, flaring) * hole.axis - normalize(off));
}

// What the view's ray shows at `world_position`, a fragment of the face tagged `tag` (module doc)
// on mesh instance `instance_index`.
fn hole_at(world_position: vec3<f32>, tag: f32, instance_index: u32) -> HoleHit {
    var hit: HoleHit;
    hit.kind = NO_HOLE;
    let chunk = u32(round(tag));
    if chunk == 0u || chunk > arrayLength(&hole_table) {
        return hit;
    }
    let header = hole_table[chunk - 1u];
    let first = u32(header.x);
    let holes = min(u32(header.y), HOLES_PER_CHUNK);
    let planes = u32(header.z);
    if holes == 0u {
        return hit;
    }
    let local_from_world = mesh_functions::get_local_from_world(instance_index);
    let p = (local_from_world * vec4(world_position, 1.0)).xyz;

    var inside = false;
    // How wide the widest mouth about the fragment is.
    var mouth = 0.0;
    for (var k = 0u; k < holes; k++) {
        let hole = solid_at(first + 3u * k);
        let along = dot(p - hole.start, hole.axis);
        let radius = radius_of(hole, along);
        if along >= 0.0 && along <= hole.length && distance(p, hole.start + along * hole.axis) < radius {
            inside = true;
            mouth = max(mouth, radius);
        }
    }
    if !inside {
        return hit;
    }

    // The view's ray through the fragment, away from the eye (`pbr_functions::calculate_view`,
    // reversed): one direction on an orthographic view (a directional light's), from the eye on a
    // perspective one.
    var ray: vec3<f32>;
    if view.clip_from_view[3].w == 1.0 {
        ray = -vec3(view.clip_from_world[0].z, view.clip_from_world[1].z, view.clip_from_world[2].z);
    } else {
        ray = world_position - view.world_position.xyz;
    }
    // A unit ray in the mesh's frame, so the walk's `t` is in its metres.
    let d = normalize((local_from_world * vec4(ray, 0.0)).xyz);

    // Each hole's two convex parts, which overlap: its bore run on to its end, then its cone.
    var spans: array<vec2<f32>, PARTS>;
    for (var k = 0u; k < holes; k++) {
        let hole = solid_at(first + 3u * k);
        spans[2u * k] = round_span(hole, p, d, hole.front, 0.0, along_span(hole, p, d, 0.0));
        var cone = MISSED;
        if hole.slope > 0.0 {
            cone = round_span(hole, p, d, hole.front, hole.slope, along_span(hole, p, d, hole.flares));
            cone = round_span(hole, p, d, hole.back, 0.0, cone);
        }
        spans[2u * k + 1u] = cone;
    }
    // Where the ray leaves the holes' union: walk from the face to the far end of every span that
    // holds the walk's point, until none does. Each pass that moves takes one more span; as many
    // passes as spans take them all.
    var t = 0.0;
    var last = 0u;
    for (var sweep = 0u; sweep < 2u * holes; sweep++) {
        var moved = false;
        for (var k = 0u; k < 2u * holes; k++) {
            let span = spans[k];
            if span.x <= span.y && span.x <= t + ON_SURFACE_M && span.y > t {
                t = span.y;
                last = k / 2u;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    let leave = p + t * d;

    hit.kind = INNER_WALL;
    for (var k = 0u; k < planes; k++) {
        let plane = hole_table[first + 3u * holes + k];
        if dot(plane.xyz, leave) > plane.w + ON_SURFACE_M {
            hit.kind = SEE_THROUGH;
        }
    }
    if hit.kind == INNER_WALL {
        let inward = wall_normal(solid_at(first + 3u * last), leave);
        hit.at = (mesh_functions::get_world_from_local(instance_index) * vec4(leave, 1.0)).xyz;
        hit.normal = normalize(mesh_functions::mesh_normal_local_to_world(inward, instance_index));
        // A round mouth, seen from as far in as the eye sees: a disc's form factor.
        hit.open = mouth * mouth / (mouth * mouth + t * t);
    }
    return hit;
}
