import constants::MATERIAL_BIND_GROUP;

// The contact shade (`src/contact_shade.rs`, which owns the tables and the texture): how much of the
// sky's light the tanks leave to a point, and what that does to its light. One law for the ground,
// the tanks' surfaces, their belts and the Garage's floor; a prop's sheet, whose corners bring their own share
// (`construction_surface.wesl`), takes `under_sky` alone.

import bevy_pbr::render::pbr_lighting::perceptualRoughnessToRoughness;
import bevy_pbr::render::pbr_types::PbrInput;

// One shown tank, at its slot. `hull` and `turret`: the rows that take a place in the world into the
// hull's and the turret node's frames. `hull_sky`, `turret_sky` and `ground_sky`: its kind's blocks, the
// first and the last in the hull's frame. `dust` and `mud`: rgb the dry colour, linear, a how much of it
// lies on the tank, 0 to 1. `wet_mud`: rgb the mud's colour where it is wet, a the share of it that is.
// `bared`: not 0 while the tank is not whole, as it was baked.
struct Shown {
    hull: mat3x4<f32>,
    turret: mat3x4<f32>,
    hull_sky: Block,
    turret_sky: Block,
    ground_sky: Block,
    dust: vec4<f32>,
    mud: vec4<f32>,
    wet_mud: vec4<f32>,
    gear: Gear,
    bared: u32,
}

// Where a kind's belts lie at rest, in the hull's frame, m, the right one's for both
// (`src/tank_dirt.rs`).
struct Gear {
    // Where the turret stands on the hull.
    turret: vec3<f32>,
    // The middle of the belt along the hull.
    middle_z: f32,
    // Eight corners (z, y) round the line of its pins, two a lane.
    line: array<vec4<f32>, 4>,
    // Its middle and half its width across the hull.
    middle_x: f32,
    half_width: f32,
    // The highest point of the line, and half its length.
    top: f32,
    half_length: f32,
    // From the line of the pins to a shoe's outer and inner face.
    outer: f32,
    inner: f32,
    // The height of level ground.
    ground: f32,
    // How much of the tank's wet mud has dried where they bring none, 0 to 1.
    dried: f32,
}

// One block of the texture, in the frame it is fixed to: its lowest corner (m), its cells per metre,
// its size (cells) and its lowest layer.
struct Block {
    low: vec3<f32>,
    cells_per_m: f32,
    size: vec3<f32>,
    first_layer: f32,
}

struct Contact {
    tanks: array<Shown>,
}

// `cells`: squares of the world, by whole cell & 127, so they repeat. Each says where in `near` its tanks
// start and how many they are, by slot; a tank's block refuses what only the repeat brought in.
struct Grid {
    cells: array<vec2<u32>, 16384>,
    near: array<u32>,
}

@group(MATERIAL_BIND_GROUP) @binding(152) var<storage, read> contact_table: Contact;
// The pictures of the open sky (`scripts/tank/openness.py`), x across, z down and height in layers. A
// texel's `a` and its rgb, stretched to −1..1, are the `a` and `b` of `open = a + b · normal`.
@group(MATERIAL_BIND_GROUP) @binding(153) var contact_blocks: texture_3d<f32>;
// Bound by the ground alone, the only one to ask which tanks are near.
@group(MATERIAL_BIND_GROUP) @binding(155) var<storage, read> contact_grid: Grid;

// `ACROSS` and one over `CELL_M` of `src/contact_shade.rs`.
const ACROSS: u32 = 128u;
const CELLS_PER_M: f32 = 0.25;

// What `block` holds of the sky over `place`, in its own frame, asked `off` cells along `facing` off the
// surface: `b` in rgb and `a`. Outside the block is open. The clamp keeps the read off the block's
// neighbours, so any filtering sampler does.
fn sky_in(block: Block, place: vec3<f32>, facing: vec3<f32>, off: f32, filtering: sampler) -> vec4<f32> {
    let size = block.size;
    let cell = (place - block.low) * block.cells_per_m + facing * off;
    let within = min(cell, size - cell);
    if min(within.x, min(within.y, within.z)) < 0.0 {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    let texel = clamp(cell, vec3<f32>(0.5), size - vec3<f32>(0.5))
        + vec3<f32>(0.0, block.first_layer, 0.0);
    let share = textureSampleLevel(
        contact_blocks,
        filtering,
        texel.xzy / vec3<f32>(textureDimensions(contact_blocks)),
        0.0,
    );
    return vec4<f32>(share.rgb * 2.0 - vec3<f32>(1.0), share.a);
}

// The open share of `sky`, `sky_in`'s, for what faces `facing` in the same frame.
fn open_toward(sky: vec4<f32>, facing: vec3<f32>) -> f32 {
    return saturate(sky.a + dot(sky.rgb, facing));
}

// The open share at `place` facing `normal`, both the world's, by `block`, into whose frame `rows`
// take them; asked `off` cells off the surface.
fn open_in(
    block: Block,
    rows: mat3x4<f32>,
    place: vec3<f32>,
    normal: vec3<f32>,
    off: f32,
    filtering: sampler,
) -> f32 {
    let facing = vec4<f32>(normal, 0.0) * rows;
    return open_toward(sky_in(block, vec4<f32>(place, 1.0) * rows, facing, off, filtering), facing);
}

// What the tank in `slot` leaves the ground at `place` facing `normal`.
fn ground_open_under(slot: u32, place: vec3<f32>, normal: vec3<f32>, filtering: sampler) -> f32 {
    let ground = contact_table.tanks[slot].ground_sky;
    return open_in(ground, contact_table.tanks[slot].hull, place, normal, 0.0, filtering);
}

// What every tank near leaves of what the others left.
fn ground_open(place: vec3<f32>, normal: vec3<f32>, filtering: sampler) -> f32 {
    let at = vec2<u32>(vec2<i32>(floor(place.xz * CELLS_PER_M)) & vec2<i32>(127));
    let cell = contact_grid.cells[at.y * ACROSS + at.x];
    var open = 1.0;
    for (var nth = 0u; nth < cell.y; nth++) {
        open *= ground_open_under(contact_grid.near[cell.x + nth], place, normal, filtering);
    }
    return open;
}

// What the tank in `slot` leaves a part of its own, now at `place` facing `normal`: by the turret's
// block for what rides the turret, else by the hull's. Slot 0 is no tank: open, and so is every part of
// a bared one. Half a cell off the surface, or the cells behind it would shade it.
fn part_open(
    slot: u32,
    rides_turret: bool,
    place: vec3<f32>,
    normal: vec3<f32>,
    filtering: sampler,
) -> f32 {
    if slot == 0u || contact_table.tanks[slot].bared != 0u {
        return 1.0;
    }
    if rides_turret {
        let turret = contact_table.tanks[slot].turret_sky;
        return open_in(turret, contact_table.tanks[slot].turret, place, normal, 0.5, filtering);
    }
    let hull = contact_table.tanks[slot].hull_sky;
    return open_in(hull, contact_table.tanks[slot].hull, place, normal, 0.5, filtering);
}

// `sky_in` for a part of the tank in `slot` as it was baked, whole and every part at rest: at `place`
// facing `facing` in the frame of the hull, or of the turret for what rides it. What lies on a part goes
// by this, wherever the part has moved to. Farther off the surface than the shade, or the cells' own
// steps would show in the grime as dashes, and within the block's margin (`scripts/tank/openness.py`).
fn sky_at_rest(
    slot: u32,
    rides_turret: bool,
    place: vec3<f32>,
    facing: vec3<f32>,
    filtering: sampler,
) -> vec4<f32> {
    if rides_turret {
        return sky_in(contact_table.tanks[slot].turret_sky, place, facing, 1.7, filtering);
    }
    return sky_in(contact_table.tanks[slot].hull_sky, place, facing, 1.7, filtering);
}

// Leave the surface `open` of the sky's light, and never touch the sun's. What light gets in goes on
// between the surface and what covers it, which is taken to have the surface's own colour. The mirror
// image's share is bevy's own estimate from the open share (`pbr_fragment.wesl`, Lagarde and de
// Rousiers 2014).
fn under_sky(pbr_input: ptr<function, PbrInput>, open: f32) {
    if open >= 1.0 {
        return;
    }
    let albedo = (*pbr_input).material.base_color.rgb;
    // The least: a white surface that gets no light would be 0 / 0, which bloom spreads.
    let kept = max(vec3<f32>(1.0) - albedo * (1.0 - open), vec3<f32>(1e-4));
    let bounced = vec3<f32>(open) / kept;
    (*pbr_input).diffuse_occlusion = (*pbr_input).diffuse_occlusion * bounced;
    let roughness = perceptualRoughnessToRoughness((*pbr_input).material.perceptual_roughness);
    let facing = max(dot((*pbr_input).N, (*pbr_input).V), 0.0001);
    let mirrored = saturate(pow(facing + open, exp2(-16.0 * roughness - 1.0)) - 1.0 + open);
    (*pbr_input).specular_occlusion = (*pbr_input).specular_occlusion * mirrored;
}
