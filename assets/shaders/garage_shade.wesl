import constants::MATERIAL_BIND_GROUP;

// The patch under the Garage's tank (`src/garage/shade.rs`): black, as strongly as the tank whose tag
// it carries hides the sky from the floor.

import bevy_pbr::render::forward_io::VertexOutput;
import super::contact::ground_open_under;
import super::tank_tag::tank_tag;

@group(MATERIAL_BIND_GROUP) @binding(154) var blocks_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let slot = tank_tag(in.instance_index).slot;
    let up = vec3<f32>(0.0, 1.0, 0.0);
    let open = ground_open_under(slot, in.world_position.xyz, up, blocks_sampler);
    return vec4<f32>(0.0, 0.0, 0.0, 1.0 - open);
}
