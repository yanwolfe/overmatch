import constants::MATERIAL_BIND_GROUP;

// The sky's light that the tanks' bodies keep from the ground (`src/contact_shade.rs` owns the
// table and writes it): the law, and the one material binding it reads. A material of the ground
// binds the table at 152 and takes `ground_share` into the light it gets from the sky, never the
// sun's.
//
// Record 0 is the map: half its side (x, m) and its cells per metre (y), both floats, then its cells
// per side (z) and the table's blocks (w). Each block serves 32 tanks. It starts with a word per
// cell, four to a record, whose bit `t` says that the block's tank `t` stands near; then come the
// tanks, TANK_RECORDS each.
@group(MATERIAL_BIND_GROUP) @binding(152) var<storage, read> contact_table: array<vec4<u32>>;

// THE GROUND'S SHARE.

// All floats: the rows that take a world position into the frame of the tank's box, whose origin is
// the box's centre; then half the box's size (xyz, m) and the distance from its centre past which it
// hides nothing that shows (w, m).
const TANK_RECORDS = 4u;

const TAU = 6.283185307179586;

// One side of a polygon in Lambert's formula for the light it sends to a surface facing `up` at the
// origin: the angle from `a` to `b`, times the cosine of their plane's normal to `up`.
fn polygon_side(a: vec3<f32>, b: vec3<f32>, up: vec3<f32>) -> f32 {
    let turn = cross(a, b);
    let size = length(turn);
    if size == 0.0 {
        return 0.0;
    }
    return atan2(size, dot(a, b)) * dot(turn, up) / size;
}

// The share (0..1) of an even sky's light on a surface at `place` facing `normal` that a box of
// half-size `half_size` about the origin takes away. Exact: the box's outline, cut at the surface's
// horizon, is a polygon of darkness.
fn hidden_by_box(place: vec3<f32>, normal: vec3<f32>, half_size: vec3<f32>) -> f32 {
    // A box is its own mirror image, so the eye stands where it sees none but its positive faces.
    let mirror = select(vec3<f32>(-1.0), vec3<f32>(1.0), place >= vec3(0.0));
    let eye = abs(place);
    let up = normal * mirror;
    let seen = eye > half_size;
    if !any(seen) {
        return 1.0; // Inside the box.
    }
    // The outline of all three positive faces, in order. A corner on none of the faces seen folds
    // onto the corner the three share, which leaves the outline of those that are.
    var outline = array<vec3<f32>, 6>(
        vec3(1.0, -1.0, -1.0),
        vec3(1.0, 1.0, -1.0),
        vec3(-1.0, 1.0, -1.0),
        vec3(-1.0, 1.0, 1.0),
        vec3(-1.0, -1.0, 1.0),
        vec3(1.0, -1.0, 1.0),
    );
    for (var i = 0u; i < 6u; i++) {
        let corner = outline[i];
        let on_seen = any((corner > vec3(0.0)) & seen);
        outline[i] = select(vec3<f32>(1.0), corner, on_seen) * half_size - eye;
    }
    var sum = 0.0;
    // Where the outline comes up over the horizon and where it goes down: the horizon closes it.
    var rises = vec3(0.0);
    var sets = vec3(0.0);
    for (var i = 0u; i < 6u; i++) {
        var a = outline[i];
        var b = outline[(i + 1u) % 6u];
        let a_up = dot(a, up);
        let b_up = dot(b, up);
        if a_up <= 0.0 && b_up <= 0.0 {
            continue;
        }
        if a_up <= 0.0 || b_up <= 0.0 {
            let crossing = mix(a, b, a_up / (a_up - b_up));
            if a_up <= 0.0 {
                a = crossing;
                rises = crossing;
            } else {
                b = crossing;
                sets = crossing;
            }
        }
        sum += polygon_side(a, b, up);
    }
    sum += polygon_side(sets, rises, up);
    // Mirroring turns the outline round, and the sum's sign with it.
    return abs(sum) / TAU;
}

// The share (0..1) of the sky's light that the tanks leave to ground at `place` facing `normal`,
// both in the world's frame. Tanks add up, which counts sky behind two of them twice.
fn ground_share(place: vec3<f32>, normal: vec3<f32>) -> f32 {
    let map = contact_table[0];
    let across = map.z;
    let at = vec2<u32>(clamp(
        (place.xz + bitcast<f32>(map.x)) * bitcast<f32>(map.y),
        vec2(0.0),
        vec2(f32(across - 1u)),
    ));
    let cell = at.y * across + at.x;
    let words = (across * across + 3u) / 4u;
    var hidden = 0.0;
    for (var block = 0u; block < map.w; block++) {
        let start = 1u + block * (words + 32u * TANK_RECORDS);
        var near = contact_table[start + cell / 4u][cell % 4u];
        while near != 0u {
            let tank = start + words + firstTrailingBit(near) * TANK_RECORDS;
            near &= near - 1u;
            let box_from_world = mat3x4<f32>(
                bitcast<vec4<f32>>(contact_table[tank]),
                bitcast<vec4<f32>>(contact_table[tank + 1u]),
                bitcast<vec4<f32>>(contact_table[tank + 2u]),
            );
            let size = bitcast<vec4<f32>>(contact_table[tank + 3u]);
            let eye = vec4(place, 1.0) * box_from_world;
            if dot(eye, eye) < size.w * size.w {
                hidden += hidden_by_box(eye, vec4(normal, 0.0) * box_from_world, size.xyz);
            }
        }
    }
    return max(1.0 - hidden, 0.0);
}
