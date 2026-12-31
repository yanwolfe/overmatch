import constants::MATERIAL_BIND_GROUP;

// How a belt's shoes look (`track::belt_draw::BeltShoes`): the finish of the track's own substance and its
// grain, the tank's dirt, and what the ground and the wheels keep bright. Every read is at a place in the
// shoe's own frame, never through UVs, so nothing swims as the belt runs.

import bevy_pbr::render::mesh_functions;
import bevy_pbr::render::pbr_types::PbrInput;
import super::surface_noise::noise_level;
import super::tank_dirt::{dirtied, is_dirty, on_shoe, Face};
import super::tank_grain::{patches, uneven, Grained};
import super::tank_polish::{by_ground, polished, Polish};
import super::track_belt::{belt_at, off_link, on_link};

// `ShoeLook` of `src/tank_surface/shoe.rs`.
struct ShoeLook {
    // rgb: the grain's second colour, linear. a: the share of the shoe it holds.
    second: vec4<f32>,
    polish: Polish,
    // The grain's relief, 0..1.
    relief: f32,
}

@group(MATERIAL_BIND_GROUP) @binding(101) var<uniform> shoe: ShoeLook;

// Metres between what two shoes show of the grain, so that no two of a belt look alike.
const APART: f32 = 0.37;

// Dress `pbr_input`, on the shoe `link` of the belt that the mesh instance `instance` draws for the tank in
// `slot`, at `place` in the world, `rubbed` so much there, where a pixel is `px` metres wide.
fn dress(
    pbr_input: ptr<function, PbrInput>,
    instance: u32,
    slot: u32,
    link: u32,
    rubbed: f32,
    place: vec3<f32>,
    px: f32,
) {
    let belt = belt_at(instance);
    let world_from_local = mesh_functions::get_world_from_local(instance);
    let local_from_world = mesh_functions::get_local_from_world(instance);
    // Belt from world, rotation only: a belt hangs from its tank unscaled.
    let turned = mat3x3(local_from_world[0].xyz, local_from_world[1].xyz, local_from_world[2].xyz);
    let stands = on_link(belt, link, (local_from_world * vec4(place, 1.0)).xyz, turned * (*pbr_input).world_normal);
    let at = stands[0];
    let normal = normalize(stands[1]);
    let level = noise_level(px);

    let grained = patches(
        Grained((*pbr_input).material.base_color.rgb, (*pbr_input).material.perceptual_roughness,
            (*pbr_input).material.metallic, vec3(0.0)),
        shoe.second, shoe.relief, at + vec3(0.0, 0.0, APART * f32(link)), level);
    var face = Face(grained.albedo, grained.roughness, grained.metallic,
        (*pbr_input).material.reflectance, uneven(normal, grained.tilt));
    let lies = on_shoe(link, rubbed, at, normal);
    if is_dirty(slot) {
        face = dirtied(face, slot, lies, level);
    }
    face = polished(face, shoe.polish, by_ground(lies, level));

    (*pbr_input).material.base_color = vec4(face.albedo, (*pbr_input).material.base_color.a);
    (*pbr_input).material.perceptual_roughness = face.roughness;
    (*pbr_input).material.metallic = face.metallic;
    (*pbr_input).material.reflectance = face.reflectance;
    (*pbr_input).N = normalize((world_from_local * vec4(off_link(belt, link, face.normal), 0.0)).xyz);
}
