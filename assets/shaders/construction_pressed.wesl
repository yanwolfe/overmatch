import bevy_pbr::render::mesh_functions;
import constants::MATERIAL_BIND_GROUP;
import super::construction_bindings::surface;
import super::construction_twigs::chance;
import super::noise::noise_at;

// Thin wood that tracks have pressed flat (`src/construction/view/pressed.rs`): the rods of a felled fence, its
// stakes, the twigs of a felled crown. Where a sole has been on a fallen piece, what of it lies near the ground
// goes down into the mud and is snapped. The server knows nothing of it.

// Lengths are metres, places and ways the mesh's own. What `assets/vfx/presentation.ron` states goes by its name
// there (`construction_pressed`).
struct Pressed {
    // The first node, and the ways to the next: x, then z, which is up cross x.
    first: vec3<f32>,
    step: f32,
    x: vec3<f32>,
    // What a node holds that no sole has been on.
    no_sole: f32,
    up: vec3<f32>,
    reach: f32,
    mud_linear: vec3<f32>,
    whole_to: f32,
    nodes: vec2<u32>,
    flattened: f32,
    lies: f32,
    uneven: f32,
    aside: f32,
    crumple: f32,
    snap: f32,
    gap: f32,
    rods_gone: f32,
    limbs_gone: f32,
    twigs_gone: f32,
    twig_snap: f32,
    mud: f32,
    mud_uneven: f32,
    mud_patch: f32,
    // A node each, row by row: how high the ground lies there over the first node. Then a chunk of the piece each:
    // 1 where it is thin enough to press.
    ground_then_thin: array<f32>,
}

// Only a piece that a sole has been on wears one that says anything.
@group(MATERIAL_BIND_GROUP) @binding(107) var<storage, read> pressed_table: Pressed;

// The share of a place's nearest nodes, by their nearness, at which a sole begins to count there and at which it
// counts whole: the edge of a track is as soft as a step of the table.
const EDGE_FROM: f32 = 0.3;
const EDGE_TO: f32 = 0.7;

struct Under {
    // How hard a sole has pressed here, 0..1.
    share: f32,
    // How high over the sole's ground this lies.
    over: f32,
    // The place along the table's x and z.
    at: vec2<f32>,
}

// Of the point `local` of the mesh's chunk `tag` (`construction_holes.wesl`; twigs are of none, and thin).
fn under(local: vec3<f32>, tag: f32) -> Under {
    let z = cross(pressed_table.up, pressed_table.x);
    let from_first = local - pressed_table.first;
    let at = vec2(dot(from_first, pressed_table.x), dot(from_first, z));
    let grid = at / pressed_table.step;
    let cell = vec2<i32>(floor(grid));
    let nodes = vec2<i32>(pressed_table.nodes);
    let thick = tag > 0.5 && pressed_table.ground_then_thin[nodes.x * nodes.y + i32(tag + 0.5) - 1] < 0.5;
    if thick || any(cell < vec2(0)) || any(cell > nodes - 2) {
        return Under(0.0, 0.0, at);
    }
    let f = grid - vec2<f32>(cell);
    var share = 0.0;
    var ground = 0.0;
    for (var k = 0; k < 4; k++) {
        let corner = vec2(k & 1, k >> 1u);
        let node = cell + corner;
        let height = pressed_table.ground_then_thin[node.y * nodes.x + node.x];
        if height > pressed_table.no_sole {
            let near = mix(1.0 - f, f, vec2<f32>(corner));
            share += near.x * near.y;
            ground += near.x * near.y * height;
        }
    }
    if share <= 0.0 {
        return Under(0.0, 0.0, at);
    }
    let over = dot(from_first, pressed_table.up) - ground / share;
    let reached = 1.0 - smoothstep(pressed_table.whole_to, pressed_table.reach, over);
    return Under(smoothstep(EDGE_FROM, EDGE_TO, share) * reached, over, at);
}

// Where a point of the mesh lies once pressed: down in the mud, some of it under, and pushed aside, near points
// alike.
fn trodden_down(local: vec3<f32>, tag: f32) -> vec3<f32> {
    if surface.pressed == 0u {
        return local;
    }
    let sole = under(local, tag);
    if sole.share <= 0.0 {
        return local;
    }
    // Moved off each other's lattice, so that no two of them turn at one place.
    let place = sole.at / pressed_table.crumple;
    let lies = pressed_table.flattened * sole.over + pressed_table.lies
        + pressed_table.uneven * noise_at(place + 7.3).x;
    let aside = pressed_table.aside * vec2(noise_at(place).x, noise_at(place.yx + 31.6).x);
    let z = cross(pressed_table.up, pressed_table.x);
    return local + sole.share
        * ((lies - sole.over) * pressed_table.up + aside.x * pressed_table.x + aside.y * z);
}

struct Trodden {
    // Nothing of the wood shows here: a gap where it snapped, or a length of it under the mud.
    gone: bool,
    // The share of what shows that mud covers.
    mud: f32,
}

// What a sole left of the wood at `world` (after `trodden_down`) of chunk `tag` on mesh instance `instance_index`,
// `uv` its place in its bark, m, or on a twig's picture.
fn trodden(world: vec3<f32>, instance_index: u32, tag: f32, uv: vec2<f32>, twig: bool) -> Trodden {
    if surface.pressed == 0u {
        return Trodden(false, 0.0);
    }
    let local_from_world = mesh_functions::get_local_from_world(instance_index);
    let sole = under((local_from_world * vec4(world, 1.0)).xyz, tag);
    if sole.share <= 0.0 {
        return Trodden(false, 0.0);
    }
    if twig {
        let bit = chance(vec2<i32>(floor(sole.at / pressed_table.twig_snap)));
        return Trodden(bit < pressed_table.twigs_gone * sole.share, 0.0);
    }
    let mud = sole.share * saturate(
        pressed_table.mud + pressed_table.mud_uneven * noise_at(sole.at / pressed_table.mud_patch).x);
    // Side by side in a picture of rods, each snaps for itself. A round limb snaps whole, and where goes by where
    // it lies, since limbs side by side may wear one stretch of the picture.
    let snap = pressed_table.snap;
    // A limb's bark may begin below 0.
    let limb = uv.x < 0.0 || uv.x >= surface.rods.x;
    let rod = select(i32(floor(uv.x / surface.rods.y)), -1, limb);
    let shifted = select(chance(vec2(rod, -1)), 0.5 * noise_at(0.5 * sole.at / snap).x, limb);
    let along = uv.y / snap + shifted;
    let nth = i32(floor(along));
    let nearest = i32(round(along));
    let snapped = snap * abs(along - f32(nearest))
        < sole.share * pressed_table.gap * chance(vec2(rod, nearest));
    let drowned = select(
        chance(vec2(-2 - rod, nth)) < pressed_table.rods_gone * sole.share,
        0.5 + 0.5 * noise_at(2.0 * sole.at / snap + 53.2).x < pressed_table.limbs_gone * sole.share,
        limb);
    return Trodden(snapped || drowned, mud);
}

// Whether the wood at `world` (before `trodden_down`) of chunk `tag` lies in the mud, where it casts no shadow.
fn in_the_mud(world: vec3<f32>, instance_index: u32, tag: f32) -> bool {
    if surface.pressed == 0u {
        return false;
    }
    let local_from_world = mesh_functions::get_local_from_world(instance_index);
    return under((local_from_world * vec4(world, 1.0)).xyz, tag).share > 0.5;
}
