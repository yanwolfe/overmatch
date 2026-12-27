import constants::MATERIAL_BIND_GROUP;

// THROWAWAY, never to land: the planned contact shade, priced before anything is baked (#523). One
// law for the ground, the tanks' surfaces and the belts: how much of the sky's light the tanks leave
// to a point (`ground_open`, `part_open`, `rest_open`), and what that does to its light
// (`under_sky`). `src/contact_shade.rs` owns the table and the texture and asserts this layout.

import bevy_pbr::render::pbr_lighting::perceptualRoughnessToRoughness;
import bevy_pbr::render::pbr_types::PbrInput;

// One tank. `hull` and `turret`: the rows that take a world position into the hull's and the turret
// node's frames. `blocks`: hull, turret, ground, thrown turret's ground (0: none). Slot 0 is no tank;
// its `blocks.x` holds the readers that are on.
struct Tank {
    hull: mat3x4<f32>,
    turret: mat3x4<f32>,
    blocks: vec4<u32>,
}

// One block of the texture, in its own axes: its low corner (m), its cells per metre, its size
// (cells) and its first texel, whose y is a layer.
struct Block {
    low: vec3<f32>,
    cells_per_m: f32,
    size: vec3<f32>,
    pad_a: f32,
    offset: vec3<f32>,
    pad_b: f32,
}

// `cells`: 4 m squares of the world, 128 x 128, by whole cell & 127, so they repeat every 512 m. Bit
// `t` of a cell's 64 names the tank of slot `t`, whose block refuses what only a repeat brought in.
struct Contact {
    cells: array<vec2<u32>, 16384>,
    tanks: array<Tank, 64>,
    blocks: array<Block>,
}

@group(MATERIAL_BIND_GROUP) @binding(152) var<storage, read> contact_table: Contact;
@group(MATERIAL_BIND_GROUP) @binding(153) var contact_blocks: texture_3d<f32>;

// The readers (`ARMS` in `src/contact_shade.rs`).
const GROUND: u32 = 1u;
const TANKS: u32 = 2u;
const BELTS: u32 = 4u;

const ACROSS: u32 = 128u;
const CELLS_PER_M: f32 = 0.25;

// A part's tag (`part_tag` in `src/contact_shade.rs`): slot, turret bit, at-rest bit, rest row.
const SLOT_SHIFT: u32 = 26u;
const TURRET_BIT: u32 = 0x02000000u;
const AT_REST_BIT: u32 = 0x01000000u;

fn is_on(reader: u32) -> bool {
    return (contact_table.tanks[0].blocks.x & reader) != 0u;
}

// The open share at `at`, facing `facing`, both in the frame `block` is fixed to, asked `off` cells
// off the surface. Outside the block is open. The clamp keeps the read off the neighbours in the
// texture, so any filtering sampler does.
fn open_in(block: u32, at: vec3<f32>, facing: vec3<f32>, off: f32, filtering: sampler) -> f32 {
    let size = contact_table.blocks[block].size;
    let cell = (at - contact_table.blocks[block].low) * contact_table.blocks[block].cells_per_m
        + facing * off;
    let within = min(cell, size - cell);
    if min(within.x, min(within.y, within.z)) < 0.0 {
        return 1.0;
    }
    let texel = contact_table.blocks[block].offset
        + clamp(cell, vec3<f32>(0.5), size - vec3<f32>(0.5));
    let shade = textureSampleLevel(
        contact_blocks,
        filtering,
        texel.xzy / vec3<f32>(textureDimensions(contact_blocks)),
        0.0,
    );
    return saturate(shade.a + dot(shade.rgb * 2.0 - vec3<f32>(1.0), facing));
}

// The open share of ground at `place` facing `normal`, both in the world's frame: what each tank
// near leaves of what the others left.
fn ground_open(place: vec3<f32>, normal: vec3<f32>, filtering: sampler) -> f32 {
    if !is_on(GROUND) {
        return 1.0;
    }
    let at = vec2<u32>(vec2<i32>(floor(place.xz * CELLS_PER_M)) & vec2<i32>(127));
    var near = contact_table.cells[at.y * ACROSS + at.x];
    var open = 1.0;
    for (var word = 0u; word < 2u; word++) {
        var bits = near[word];
        while bits != 0u {
            let slot = word * 32u + firstTrailingBit(bits);
            bits &= bits - 1u;
            let blocks = contact_table.tanks[slot].blocks;
            let from_world = contact_table.tanks[slot].hull;
            open *= open_in(
                blocks.z,
                vec4<f32>(place, 1.0) * from_world,
                vec4<f32>(normal, 0.0) * from_world,
                0.0,
                filtering,
            );
            if blocks.w != 0u {
                let from_world_of_turret = contact_table.tanks[slot].turret;
                open *= open_in(
                    blocks.w,
                    vec4<f32>(place, 1.0) * from_world_of_turret,
                    vec4<f32>(normal, 0.0) * from_world_of_turret,
                    0.0,
                    filtering,
                );
            }
        }
    }
    return open;
}

// The open share of a part tagged `tag`, now at `place` facing `normal` in the world's frame, by its
// own tank's hull or turret block.
fn part_open(
    reader: u32,
    tag: u32,
    place: vec3<f32>,
    normal: vec3<f32>,
    filtering: sampler,
) -> f32 {
    let slot = tag >> SLOT_SHIFT;
    if slot == 0u || !is_on(reader) {
        return 1.0;
    }
    var from_world: mat3x4<f32>;
    var block: u32;
    if (tag & TURRET_BIT) != 0u {
        from_world = contact_table.tanks[slot].turret;
        block = contact_table.tanks[slot].blocks.y;
    } else {
        from_world = contact_table.tanks[slot].hull;
        block = contact_table.tanks[slot].blocks.x;
    }
    return open_in(
        block,
        vec4<f32>(place, 1.0) * from_world,
        vec4<f32>(normal, 0.0) * from_world,
        0.5,
        filtering,
    );
}

// Cut A: the same for a part whose rest frame is its block's, at `rest` facing `facing` there. The
// tank's record is not read; `flags` carries the kind's hull and turret blocks in bytes 1 and 2.
fn rest_open(
    tag: u32,
    flags: u32,
    rest: vec3<f32>,
    facing: vec3<f32>,
    filtering: sampler,
) -> f32 {
    if (tag >> SLOT_SHIFT) == 0u || !is_on(TANKS) {
        return 1.0;
    }
    let block = select(flags >> 8u, flags >> 16u, (tag & TURRET_BIT) != 0u) & 255u;
    return open_in(block, rest, facing, 0.5, filtering);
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
    let bounced = vec3<f32>(open) / (vec3<f32>(1.0) - albedo * (1.0 - open));
    (*pbr_input).diffuse_occlusion = (*pbr_input).diffuse_occlusion * bounced;
    let roughness = perceptualRoughnessToRoughness((*pbr_input).material.perceptual_roughness);
    let facing = max(dot((*pbr_input).N, (*pbr_input).V), 0.0001);
    let mirrored = saturate(pow(facing + open, exp2(-16.0 * roughness - 1.0)) - 1.0 + open);
    (*pbr_input).specular_occlusion = (*pbr_input).specular_occlusion * mirrored;
}
