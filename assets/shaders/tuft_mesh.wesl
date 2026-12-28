// The vertex stage of last year's straw (`src/grass/draw.rs`): each strip of a batch stood on the ground by
// its tuft's record, then the shared stage (`placed_mesh.wesl`). A vertex of the mesh is no place but a
// corner of a strip: x: its side, -1 or 1, and 0 at the tip, y: how far up the strip, 0 to 1, z: which strip
// of its tuft. What does not stand is drawn as one point.

import constants::{
    MATERIAL_BIND_GROUP, TUFT_FEW_STRIPS, TUFT_STEEPEST, TUFT_TALLEST_M, TUFT_TILE_M,
};
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_functions::{get_tag, get_world_from_local},
    mesh_view_bindings::view,
};
import super::placed_mesh::placed_vertex;
import super::straw::{
    StrawLanes, TURN, Tuft, chance, clear_at, hidden, light_at, metres_along, pressed, standing, strip_albedo,
    toward, unpacked,
};

// The tufts of one sort on one tile, as `table::Pile` packs them: they follow each other in `tufts`.
struct Pile {
    first: u32,
    // Twice their number, and 1 more where they are short ones.
    count_and_sort: u32,
}

struct TuftLanes {
    straw: StrawLanes,
    // World XZ to the UV of the prints' world layer: uv = world.xz * xy + zw.
    print_world: vec4<f32>,
}

@group(MATERIAL_BIND_GROUP) @binding(100) var<storage, read> tufts: array<Tuft>;
@group(MATERIAL_BIND_GROUP) @binding(101) var<storage, read> piles: array<Pile>;
@group(MATERIAL_BIND_GROUP) @binding(102) var<uniform> lanes: TuftLanes;
// The prints' world layer: the share of the ground that soles have covered.
@group(MATERIAL_BIND_GROUP) @binding(103) var print_world_texture: texture_2d<f32>;
@group(MATERIAL_BIND_GROUP) @binding(104) var print_world_sampler: sampler;

// Resolution: how far (m) the foot of a strip stands in the ground, so that no gap shows under it.
const SUNK_M: f32 = 0.02;
// The numbers of chance that are a tuft's own, and those of each of its strips.
const TUFT_CHANCES: u32 = 8u;
const STRIP_CHANCES: u32 = 5u;
const SEEDS: u32 = 64u;

// A corner of a strip: its place in the world, the ground's normal and its albedo.
struct Corner {
    at: vec3<f32>,
    up: vec3<f32>,
    albedo: vec3<f32>,
}

// The corner `corner` (this file's head) of tuft `id`, on the tile whose lowest corner is `tile`.
fn stood(id: u32, short: bool, corner: vec3<f32>, tile: vec2<f32>) -> Corner {
    let straw = lanes.straw;
    let tuft = unpacked(tufts[id], f32(TUFT_TILE_M), f32(TUFT_TALLEST_M), f32(TUFT_STEEPEST));
    let ground = tuft.at + vec3(tile.x, 0.0, tile.y);
    let up = normalize(vec3(-tuft.climb.x, 1.0, -tuft.climb.y));
    let nothing = Corner(ground, up, vec3(0.0));

    let seed = id * SEEDS;
    let print_uv = ground.xz * lanes.print_world.xy + lanes.print_world.zw;
    let trodden = textureSampleLevel(print_world_texture, print_world_sampler, print_uv, 0.0).r;
    if pressed(straw, trodden, chance(seed)) {
        return nothing;
    }
    // THE LAW OF THINNING, tuft by tuft: as the share that stands falls to its rank, it shrinks away.
    let off = distance(ground, view.world_position);
    let thinning = select(straw.tall, straw.short, short);
    let size = saturate(
        (standing(thinning, off) - tuft.rank) / (straw.chance.y * tuft.rank + thinning.w));
    if size <= 0.0 {
        return nothing;
    }

    let strip = u32(corner.z);
    let own = seed + TUFT_CHANCES + strip * STRIP_CHANCES;
    let lot = vec4(chance(own), chance(own + 1u), chance(own + 2u), chance(own + 3u));
    let bent = 1.0 - smoothstep(straw.detail.x, straw.detail.y, off);
    let few = smoothstep(straw.detail.z, straw.detail.w, off);
    var height = size * tuft.height * mix(straw.foot.z, straw.foot.w, lot.y);
    if strip >= u32(TUFT_FEW_STRIPS) {
        height *= 1.0 - few;
    }

    // A bunch, not a star: the feet stand side by side across the lay, and the strips fall with it, but a
    // share of them against it. The tuft as a whole leans a way of its own.
    let lay = tuft.lay;
    let across = vec2(-lay.y, lay.x);
    let against = fract(f32(strip + 1u) * straw.shape.x) < straw.shape.x;
    let turn = straw.bend.w * (lot.x - 0.5) + select(0.0, 0.5 * TURN, against);
    let whole = straw.lean.z * lay
        + straw.lean.w * chance(seed + 1u) * chance(seed + 2u) * toward(TURN * chance(seed + 3u));
    let upright = straw.bend.x / max(tuft.height, straw.bend.x);
    let lean = whole + upright * mix(straw.lean.x, straw.lean.y, lot.z * lot.z)
        * (cos(turn) * lay + sin(turn) * across);
    // Along the ground, so that a strip never leans into a slope.
    let falls = vec3(lean.x, 0.0, lean.y) - up * dot(vec3(lean.x, 0.0, lean.y), up);
    // The golden ratio spreads any number of feet evenly.
    let beside = mix(straw.foot.x, straw.foot.y, few)
        * (across * (fract(f32(strip) * 0.618034 + lot.y) - 0.5) + straw.shape.y * lay * (lot.w - 0.5));
    let foot = ground + vec3(beside.x, dot(tuft.climb, beside), beside.y) - up * SUNK_M;

    // A straight strip is the chord of the bent one, so only its middle moves as it straightens.
    let t = corner.y;
    let lost = straw.bend.z * min(length(falls), 1.0) * lot.w;
    let run = t * mix(1.0, sqrt(t), bent);
    let rise = t * (1.0 - lost * mix(1.0, t, bent));
    let middle = foot + height * (run * falls + rise * up);

    let picture_m = 2.0 * off / view.clip_from_view[1][1];
    // The tip of either is one point; a bent strip keeps most of its width up to its joint.
    let width = max(straw.strip.x, straw.strip.y * picture_m) * mix(1.0 - t, 1.0 - straw.shape.z * t, bent);
    let sideways = cross(falls + (1.0 - lost) * up, view.world_position - middle);
    let at = middle + 0.5 * width * corner.x * sideways / max(length(sideways), 1e-4);

    let thick = tuft.share * select(straw.full.x, straw.full.z, short);
    let eye = (view.world_position - ground) / max(off, 1e-4);
    let closed = hidden(straw, thick, tuft.height, metres_along(eye, up));
    // A strip always turns to the eye, so chance and not the sun says which edge is the dark one.
    let round = 1.0 + select(-straw.bend.y, straw.bend.y, lot.x < 0.5) * corner.x;
    // As its shape straightens, so does its light: a straight strip is lit at its foot and its tip alone.
    let clear = mix(t, clear_at(straw, t), bent);
    let albedo = strip_albedo(straw, tuft.tone, chance(own + 4u))
        * light_at(straw, clear, closed) * round;
    return Corner(at, up, albedo);
}

@vertex
fn vertex(vertex_in: Vertex, @location(15) record: u32) -> VertexOutput {
    var vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let corner = vertex.position;
    let pile = piles[get_tag(vertex_in.instance_index)];
    let tile = get_world_from_local(vertex_in.instance_index)[3].xyz;
    vertex.position = vec3(0.0);
    // A batch has room for more tufts than its pile may hold.
    let count = pile.count_and_sort >> 1u;
    if record < count {
        let short = (pile.count_and_sort & 1u) == 1u;
        let drawn = stood(pile.first + record, short, corner, tile.xz);
        // The batch stands unturned at its tile's corner.
        vertex.position = drawn.at - tile;
@if(VERTEX_NORMALS) {
        vertex.normal = drawn.up;
}
@if(VERTEX_COLORS) {
        vertex.color = vec4(drawn.albedo, 1.0);
}
    }
    return placed_vertex(vertex, vertex_in.instance_index);
}
