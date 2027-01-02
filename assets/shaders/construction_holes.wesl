import constants::MATERIAL_BIND_GROUP;

// A construction's holes, drawn without touching its mesh (`construction::view::hole_table`): the surface
// inside a hole is skipped, and the eye ray through it either leaves through the far side of the
// chunk (the hole is seen through) or meets the hole's inner wall inside the chunk. The main pass
// and the prepass (shadow casting) both ask `hole_at`, each with its own view's ray, so a hole
// lets through the light it lets the eye through.
//
// THE EDGE IS THE MATTER'S (`construction_torn.wesl`). The law's hole is round. What a nose or a burst crushed is
// drawn so, chipped; what was thrown out went by rows of whole units, or in splinters along a grain, and the
// eye ray steps from row to row through those that went. On average they take as much as the law's
// hole, whose middle they keep, and their edge lies nowhere more than half a unit off its own.
//
// THE TABLE (binding 105 of the material group, one `vec4` per record, mesh-local metres): record
// `c` for law chunk `c` is its header `(first, holes, planes, 0)`, then from record `first` what the chunk is laid
// of (`Laid`: `(run, +)`, `(up, +)`, `(into, +)`, `(head, course, leaf, stagger)`, `(core, headers_every)`), then
// its holes, of a tree with those of the chunks drawn with it that it meets, and those of the chunks beside it that
// come near it, which take off its coat alone, three records each
// (`construction::hole::Solid`: `(start, front)`, `(axis, length)`, `(flares, slope, back, sort)`: a bore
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
import super::construction_bindings::surface;
import super::construction_torn::{edge_at, given, Given, Laid, LAID_RECORDS, lumps_on, of_units, place_of, row_size, strips_at, way_of};
import super::noise::noise_at;

@group(MATERIAL_BIND_GROUP) @binding(105) var<storage, read> hole_table: array<vec4<f32>>;

// `breakage::HOLES_PER_CHUNK`, the most holes a chunk's header names (a test pins the two equal).
const HOLES_PER_CHUNK: u32 = 16u;

// How far past a plane, or past the end of a row, still counts as on it, m.
const ON_SURFACE_M: f32 = 1e-3;
// How many rows an eye ray crosses at most: through a breach a metre and a half wide, along the wall. Past them
// the wall shows where it is.
const ROWS: u32 = 48u;

const NO_HOLE: u32 = 0u;
const SEE_THROUGH: u32 = 1u;
const INNER_WALL: u32 = 2u;

// A hole that nobody's face is near.
const FAR: f32 = 1e3;

struct HoleHit {
    // NO_HOLE, SEE_THROUGH or INNER_WALL.
    kind: u32,
    // How far beside the nearest hole's edge the face lies, 1 where what coats it holds again; over 1 past that.
    struck: f32,
    // What the chunk is laid of, where `struck` is under FAR.
    laid: Laid,
    // INNER_WALL only: the wall's point and its unit normal, facing into the hole, world frame.
    at: vec3<f32>,
    normal: vec3<f32>,
    // The point along the axes of what it is laid of; where the face shows, and `struck` is under FAR, the face's.
    place: vec3<f32>,
    // INNER_WALL only: its normal along them, and whether it was crushed there and not parted.
    way: vec3<f32>,
    crushed: bool,
    // INNER_WALL only: the share of the open air's light that comes in through the mouth as far as that point.
    open: f32,
}

// How a hole was made (`construction::view::records`): what its bore held was crushed, and nothing of it left by the
// back; crushed, and the wall closes it; or thrown, by a burst.
const CRUSHED: u32 = 0u;
const BLIND: u32 = 1u;
const THROWN: u32 = 2u;
// Added to that, where it is no hole of this chunk's, which stands whole there and only loses its coat.
const COAT_ONLY: u32 = 3u;

// How far before the face it opens a burst's begins, m; a round's begins its front's radius before it, and no less.
const PAST_M: f32 = 0.005;

// A hole, as the table holds it.
struct Solid {
    start: vec3<f32>,
    front: f32,
    axis: vec3<f32>,
    length: f32,
    flares: f32,
    slope: f32,
    back: f32,
    sort: u32,
    // Whether the chunk is cut by it, or loses its coat alone.
    opens: bool,
}

fn solid_at(record: u32) -> Solid {
    let mouth = hole_table[record];
    let way = hole_table[record + 1u];
    let flare = hole_table[record + 2u];
    let made = u32(flare.w);
    return Solid(
        mouth.xyz, mouth.w, way.xyz, way.w, flare.x, flare.y, flare.z, made % COAT_ONLY, made < COAT_ONLY);
}

fn laid_at(record: u32) -> Laid {
    let cell = hole_table[record + 3u];
    let core = hole_table[record + 4u];
    return Laid(
        hole_table[record], hole_table[record + 1u], hole_table[record + 2u],
        cell.x, cell.y, cell.z, cell.w, core.xyz, core.w);
}

// Its radius `along` its axis.
fn radius_of(hole: Solid, along: f32) -> f32 {
    return min(hole.front + hole.slope * max(along - hole.flares, 0.0), hole.back);
}

// A rate under this, of a unit ray, reaches no boundary of a hole.
const PARALLEL: f32 = 1e-6;

// The radius of a crushed bore toward `off` from its axis, `along` it: chipped, each way another depth, to
// both sides of the law's.
fn chipped(hole: Solid, off: vec3<f32>, along: f32) -> f32 {
    let way = off / max(length(off), PARALLEL);
    let chips = noise_at(2.3 * way.xy + 5.7 * way.z + along / hole.front).x;
    return hole.front * (1.0 + surface.chips * chips);
}

// A place among the bits, `bit` m wide, that what was crushed broke into: along a grain they are strips.
fn bits_at(laid: Laid, at: vec3<f32>, bit: f32) -> vec2<f32> {
    return select(strips_at(way_of(laid, at)), (at.xy + at.z) / bit, of_units(laid));
}

// How many times as long as the law's a hole of `radius` is along what it is cut in: wood tears longer than it is
// wide, over the same area.
fn longer(laid: Laid, radius: f32) -> f32 {
    return select(min(surface.splinter_long, 1.0 + surface.splinter_longer_m / radius), 1.0, of_units(laid));
}

// Where it ends `off` its axis: where the wall closes it, as broken as its sides.
fn floored(hole: Solid, laid: Laid, off: vec3<f32>) -> f32 {
    if hole.sort != BLIND {
        return hole.length;
    }
    let chips = noise_at(bits_at(laid, off, min(hole.front, hole.length))).x;
    return hole.length * (1.0 + surface.chips * chips);
}

// The same `at` a place along a splinter torn out over `span`: it comes up to the face at both its ends, and half as
// deep again in the middle it takes as much.
fn torn_to(hole: Solid, laid: Laid, off: vec3<f32>, at: f32, span: vec2<f32>) -> f32 {
    let out = (2.0 * at - span.x - span.y) / max(span.y - span.x, ON_SURFACE_M);
    return floored(hole, laid, off) * 1.5 * max(1.0 - out * out, 0.0);
}

// Whether the crushed bore holds `p`.
fn bored(hole: Solid, laid: Laid, p: vec3<f32>) -> bool {
    let along = dot(p - hole.start, hole.axis);
    let off = p - hole.start - along * hole.axis;
    return along >= 0.0 && along <= floored(hole, laid, off) && length(off) < chipped(hole, off, along);
}

// How far the ray `p + t d` runs on in the crushed bore that holds `p`.
fn bored_to(hole: Solid, laid: Laid, p: vec3<f32>, d: vec3<f32>) -> f32 {
    let along = dot(p - hole.start, hole.axis);
    let rate = dot(d, hole.axis);
    let off = p - hole.start - along * hole.axis;
    let way = d - rate * hole.axis;
    var t = 1e30;
    if rate > PARALLEL {
        t = (hole.length - along) / rate;
        t = (floored(hole, laid, off + t * way) - along) / rate;
    } else if rate < -PARALLEL {
        t = -along / rate;
    }
    let a = dot(way, way);
    if a < PARALLEL {
        return max(t, 0.0);
    }
    let b = dot(off, way);
    // Its side: where the round one is met, then where the chipped one is, that way.
    var radius = max(hole.front, length(off));
    var side = 0.0;
    for (var look = 0u; look < 2u; look++) {
        side = (-b + sqrt(max(b * b - a * (dot(off, off) - radius * radius), 0.0))) / a;
        radius = chipped(hole, off + side * way, along + side * rate);
    }
    side = (-b + sqrt(max(b * b - a * (dot(off, off) - radius * radius), 0.0))) / a;
    return max(min(t, side), 0.0);
}

// A hole along the axes of what it is cut in.
struct Across {
    start: vec3<f32>,
    axis: vec3<f32>,
}

// No stretch of a row.
const NOTHING: Given = Given(vec2<f32>(1.0, -1.0), vec2<f32>(0.0, 0.0));

// Whether a round crushed the hole's bore into the matter. Wood wider than a splinter it tore.
fn crushes(hole: Solid, laid: Laid, size: vec2<f32>) -> bool {
    return select(hole.front < size.x, hole.sort != THROWN, of_units(laid));
}

// From where on along its axis the hole threw out what it took, each bit of it from its own depth, about `place`.
fn thrown_from(hole: Solid, crushed: bool, place: vec3<f32>) -> f32 {
    return select(-1e30, hole.flares + surface.broken_m * noise_at(place.xy / (2.0 * surface.broken_m)).x, crushed);
}

// What the hole throws out of `row` (`given`), beside its bore where that was `crushed`.
fn thrown(hole: Solid, crushed: bool, across: Across, laid: Laid, size: vec2<f32>, row: vec2<i32>) -> Given {
    let line = vec3(0.0, (vec2<f32>(row) + 0.5) * size) - across.start;
    // Where on it the hole's axis is nearest.
    let along_row = across.axis.x;
    let apart = max(1.0 - along_row * along_row, 0.05);
    let nearest = (along_row * dot(line, across.axis) - line.x) / apart;
    let to = line + vec3(nearest, 0.0, 0.0);
    let along = dot(to, across.axis);
    // A wall's outer row begins half a joint outside its face, and so may end before the hole does or begin before it.
    if along < -0.5 * size.y || along > hole.length + size.y {
        return NOTHING;
    }
    // It leaves whole, as much of it as the hole is wide at its middle: where the hole widens, the steps of the
    // rows then lie as far inside its edge as outside. The struck row goes by its face, for what the hole's front
    // lets through is all that gets through.
    let half_row = 0.5 * size.y * abs(across.axis.z);
    let face = select(max(hole.front, PAST_M), PAST_M, hole.sort == THROWN) * abs(across.axis.z);
    let struck = line.z * sign(across.axis.z) - 0.5 * size.y <= face + ON_SURFACE_M;
    let radius = radius_of(hole, along - select(0.0, half_row, struck));
    if crushed && radius <= hole.front {
        return NOTHING;
    }
    let long = longer(laid, radius);
    let beside = long * long * max(dot(to, to) - along * along, 0.0);
    if beside >= radius * radius {
        return NOTHING;
    }
    let half = long * sqrt((radius * radius - beside) / apart);
    return given(laid, row, vec2(nearest - half, nearest + half));
}

// What the view's ray shows at `world_position`, a fragment of the face tagged `tag` (module doc)
// on mesh instance `instance_index`.
fn hole_at(world_position: vec3<f32>, tag: f32, instance_index: u32) -> HoleHit {
    var hit: HoleHit;
    hit.kind = NO_HOLE;
    hit.struck = FAR;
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
    let laid = laid_at(first);
    hit.laid = laid;
    hit.place = place_of(laid, p);
    let cut = first + LAID_RECORDS;
    let size = row_size(laid);
    // How far past the law's edge its matter may give.
    let strays = select(1.5 * surface.splinter_strays_m, laid.head_m + surface.broken_m, of_units(laid)) + size.x;

    // The holes near the fragment, and how wide the mouth of the nearest is there.
    var near: array<u32, HOLES_PER_CHUNK>;
    var count = 0u;
    var mouth = 0.0;
    for (var k = 0u; k < holes; k++) {
        let hole = solid_at(cut + 3u * k);
        let along = dot(p - hole.start, hole.axis);
        let radius = radius_of(hole, along);
        var off = way_of(laid, p - hole.start - along * hole.axis);
        if !of_units(laid) {
            // What lies on wood tears off with its fibres: as much farther along them as less far across.
            off *= vec3(1.0 / surface.splinter_long, vec2(surface.splinter_long));
        }
        let beside = length(off) - radius;
        // A face need not lie square to the hole: beside it, it may lie as far past its ends. Not past a floor.
        let past = max(beside, 0.0) + ON_SURFACE_M;
        if along < -past || along > hole.length + select(past, ON_SURFACE_M, hole.sort == BLIND) {
            continue;
        }
        // A blow loosens as far as the cube root of its energy, and opens an area by the energy.
        let struck = beside / (surface.coat_struck * pow(radius, 2.0 / 3.0));
        if struck < hit.struck {
            hit.struck = struck;
            mouth = radius;
        }
        if hole.opens && beside < strays + 0.5 * radius {
            near[count] = k;
            count++;
        }
    }
    if count == 0u {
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
    // Where it leaves the chunk.
    var out = 1e30;
    for (var k = 0u; k < planes; k++) {
        let plane = hole_table[cut + 3u * holes + k];
        let rate = dot(plane.xyz, d);
        if rate > PARALLEL {
            out = min(out, (plane.w - dot(plane.xyz, p)) / rate);
        }
    }

    let place = hit.place;
    let way = way_of(laid, d);
    var t = 0.0;
    // What the ray met last: an end or a side of a row, or the wall of a crushed bore.
    var met = vec3(0.0);
    var by = HOLES_PER_CHUNK;
    // Whether that was where what a round crushed ends and the rest was thrown, or what closes a pit.
    var on_floor = false;
    var gave = NOTHING;
    for (var rows = 0u; rows < ROWS && t < out; rows++) {
        let inside = t + ON_SURFACE_M;
        let here = place + inside * way;
        let row = vec2<i32>(floor(here.yz / size));
        // Where it leaves the row, and through which side.
        let next = (vec2<f32>(row) + select(vec2(0.0), vec2(1.0), way.yz > vec2(0.0))) * size;
        let sides = select(vec2(1e30), (next - place.yz) / way.yz, abs(way.yz) > vec2(PARALLEL));
        var to = t;
        for (var n = 0u; n < count; n++) {
            let k = near[n];
            let hole = solid_at(cut + 3u * k);
            let crushed = crushes(hole, laid, size);
            if crushed && bored(hole, laid, p + inside * d) {
                let ends = inside + bored_to(hole, laid, p + inside * d, d);
                if ends > to {
                    to = ends;
                    by = k;
                    on_floor = false;
                }
            }
            if !crushed || hole.slope > 0.0 {
                let across = Across(place_of(laid, hole.start), way_of(laid, hole.axis));
                let goes = thrown(hole, crushed, across, laid, size, row);
                let span = edge_at(laid, goes, here.yz);
                let rate = dot(d, hole.axis);
                let begins = thrown_from(hole, crushed, here);
                let inner = p + inside * d - hole.start;
                let deep = dot(inner, hole.axis);
                let off = inner - deep * hole.axis;
                let closed = hole.sort == BLIND && deep > torn_to(hole, laid, off, here.x, span);
                if here.x > span.x && here.x < span.y && deep > begins && !closed {
                    // Its end, where the even one is met, then where the uneven one is there.
                    var ends = 1e30;
                    if abs(way.x) > PARALLEL {
                        ends = (select(span.x, span.y, way.x > 0.0) - place.x) / way.x;
                        let there = edge_at(laid, goes, place.yz + min(ends, min(sides.x, sides.y)) * way.yz);
                        ends = (select(there.x, there.y, way.x > 0.0) - place.x) / way.x;
                    }
                    // Toward the face the round came by, what it did not throw; the other way, what closes it.
                    var floors = select(1e30, inside + (begins - deep) / min(rate, -PARALLEL), rate < -PARALLEL);
                    if hole.sort == BLIND && rate > PARALLEL {
                        // Where an even floor is met, then where the uneven one is there.
                        var on = (hole.length - deep) / rate;
                        for (var look = 0u; look < 2u; look++) {
                            let there = off + on * (d - rate * hole.axis);
                            on = max(torn_to(hole, laid, there, here.x + on * way.x, span) - deep, 0.0) / rate;
                        }
                        floors = inside + on;
                    }
                    let leaves = min(min(ends, floors), min(sides.x, sides.y));
                    if leaves > to {
                        to = leaves;
                        by = HOLES_PER_CHUNK;
                        gave = NOTHING;
                        if ends <= leaves {
                            met = vec3(-sign(way.x), 0.0, 0.0);
                            gave = goes;
                        } else if floors <= leaves {
                            by = k;
                            on_floor = true;
                        } else if sides.x < sides.y {
                            met = vec3(0.0, -sign(way.y), 0.0);
                        } else {
                            met = vec3(0.0, 0.0, -sign(way.z));
                        }
                    }
                }
            }
        }
        if to <= t {
            break; // Matter.
        }
        t = to;
    }
    if t == 0.0 {
        return hit;
    }
    if t >= out - ON_SURFACE_M {
        hit.kind = SEE_THROUGH;
        return hit;
    }

    hit.kind = INNER_WALL;
    let leave = p + t * d;
    hit.crushed = by < HOLES_PER_CHUNK;
    if met.x != 0.0 && !hit.crushed {
        // As its end slopes across the row there.
        let there = place.yz + t * way.yz;
        let here = edge_at(laid, gave, there);
        let up = edge_at(laid, gave, there + vec2(2.0 * ON_SURFACE_M, 0.0));
        let deeper = edge_at(laid, gave, there + vec2(0.0, 2.0 * ON_SURFACE_M));
        let climbs = vec2(up.y - here.y, deeper.y - here.y);
        let falls = vec2(up.x - here.x, deeper.x - here.x);
        met = normalize(vec3(1.0, -select(falls, climbs, met.x < 0.0) / (2.0 * ON_SURFACE_M)) * sign(met.x));
    }
    if hit.crushed {
        let hole = solid_at(cut + 3u * by);
        let along = dot(leave - hole.start, hole.axis);
        let off = leave - hole.start - along * hole.axis;
        let beside = !on_floor && length(off) > chipped(hole, off, along) - 2.0 * ON_SURFACE_M;
        let floor_way = select(-hole.axis, hole.axis, hole.sort != BLIND);
        let even = select(floor_way, -off / max(length(off), PARALLEL), beside);
        // Each bit broke its own way, and a strip along its grain.
        let bit = bits_at(laid, leave, surface.chip_m);
        let along_it = select(0.0, noise_at(bit + 7.3).x, of_units(laid));
        let tilt = vec3(along_it, noise_at(bit).x, noise_at(bit + 3.7).x);
        met = normalize(way_of(laid, even) + surface.chips * tilt);
    }
    if of_units(laid) {
        met = normalize(met + lumps_on(place + t * way, met));
    }
    let normal = met.x * laid.run.xyz + met.y * laid.up.xyz + met.z * laid.into.xyz;
    hit.at = (mesh_functions::get_world_from_local(instance_index) * vec4(leave, 1.0)).xyz;
    hit.normal = normalize(mesh_functions::mesh_normal_local_to_world(normal, instance_index));
    hit.place = place + t * way;
    hit.way = met;
    // A round mouth, seen from as far in as the eye sees: a disc's form factor.
    hit.open = mouth * mouth / (mouth * mouth + t * t);
    return hit;
}
