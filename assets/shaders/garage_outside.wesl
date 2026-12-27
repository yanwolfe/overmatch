// What the Garage's two shaders of the world outside its doorway share (`garage_yard.wesl`,
// `garage_rain.wesl`).

import bevy_pbr::render::mesh_view_bindings::view;

/// A place or a direction of the game's in the axes of the room's file (`assets/garage/room.ron`),
/// which both shaders reckon in: x right and y into the building for someone facing the doors, z up.
/// The yard lies at negative y.
fn in_room(world: vec3<f32>) -> vec3<f32> {
    return vec3(world.x, -world.z, world.y);
}

/// 0..1, another for every whole `p`.
fn random(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}

/// The metres a pixel of the main pass spans at one metre from the eye. The window may have more: the
/// player's render scale.
fn across_a_pixel() -> f32 {
    return 2.0 / (view.clip_from_view[1][1] * view.main_pass_viewport.w);
}
