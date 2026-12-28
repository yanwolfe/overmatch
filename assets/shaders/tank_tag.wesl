// What a tank part's `MeshTag` says, as `src/tank_slot.rs` packs it (`tag`).

import bevy_pbr::render::mesh_functions::get_tag;

struct TankTag {
    // The tank's place in the tables, 0 for what is no tank.
    slot: u32,
    // Whose rest frame it is, as `Frame` numbers them.
    frame: u32,
    // The part's row of its kind's rest table.
    row: u32,
}

// The part rests in the turret node's own frame.
const FRAME_TURRET: u32 = 1u;

// Whether the part moves with the turret, whatever its rest frame.
fn rides_turret(tag: TankTag) -> bool {
    return (tag.frame & 1u) == 1u;
}

fn tank_tag(instance_index: u32) -> TankTag {
    let bits = get_tag(instance_index);
    return TankTag(bits >> 26u, (bits >> 24u) & 3u, bits & 0x00ffffffu);
}
