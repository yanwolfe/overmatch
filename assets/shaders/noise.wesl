// Odd multipliers that scatter a lattice corner's numbers over all 32 bits.
const HASH_X: u32 = 0x9E3779B1u;
const HASH_Z: u32 = 0x85EBCA77u;
const HASH_MIX: u32 = 0xC2B2AE3Du;
const HALF_TURN: f32 = 3.14159265;

// Smooth value noise at `p`. x: the noise, in -1..1, its mean 0, yz: how fast it climbs along each axis of `p`.
// A lattice cell's four corners hashed, then interpolated on a smoothstep so the field is continuous across
// cells. The hash is of whole numbers: a float one may be rounded another way for the same corner in the next
// cell, which draws the cell's edge.
fn noise_at(p: vec2<f32>) -> vec3<f32> {
    let cell = floor(p);
    let f = p - cell;
    let w = f * f * (3.0 - 2.0 * f);
    let climbs = 6.0 * f * (1.0 - f);
    let at = vec2<u32>(vec2<i32>(cell)) * vec2(HASH_X, HASH_Z);
    var corners = (at.x + vec4(0u, HASH_X, 0u, HASH_X)) ^ (at.y + vec4(0u, 0u, HASH_Z, HASH_Z));
    corners = (corners ^ (corners >> vec4(15u))) * HASH_MIX;
    let values = vec4<f32>(corners >> vec4(16u)) / 32767.5 - 1.0;
    let sides = mix(values.xz, values.yw, w.x);
    let along_x = mix(values.y - values.x, values.w - values.z, w.y);
    return vec3(mix(sides.x, sides.y, w.y), climbs * vec2(along_x, sides.y - sides.x));
}

// Lumps strewn over `p`, one or none to a cell of 1, each an ellipse that lies its own way, half of them under 0.35
// of the highest. Like the noise, one fixed pattern: how far they stray and how long, wide and high they are is
// its form, from which the mean and the variance that `terrain_blend.wesl` states follow. x: how high the place stands, 0 between them to 1, yz: how fast that climbs along each axis of `p`.
// The four nearest cells are enough: a lump's middle strays 0.4 from its cell's and it reaches 0.6, so one from a
// cell farther off, whose middle is 1 away or more, never comes here.
fn lumps_at(p: vec2<f32>) -> vec3<f32> {
    let cell = floor(p - 0.5);
    var highest = vec3(0.0);
    for (var i = 0u; i < 4u; i++) {
        let corner = cell + vec2(f32(i & 1u), f32(i >> 1u));
        let at = vec2<u32>(vec2<i32>(corner)) * vec2(HASH_X, HASH_Z);
        var hash = at.x ^ at.y;
        hash = (hash ^ (hash >> 15u)) * HASH_MIX;
        hash = (hash ^ (hash >> 13u)) * HASH_X;
        // xy: where its middle lies, z: its size, w: its way.
        let drawn = unpack4x8unorm(hash ^ (hash >> 16u));
        let away = p - corner - 0.5 - 0.8 * (drawn.xy - 0.5);
        let ahead = vec2(cos(HALF_TURN * drawn.w), sin(HALF_TURN * drawn.w));
        let reach = 0.6 * mix(0.45, 1.0, drawn.z) * vec2(1.0, 0.65);
        let along = vec2(dot(away, ahead), dot(away, vec2(-ahead.y, ahead.x))) / reach;
        let high = drawn.z * sqrt(drawn.z);
        let stands = high * (1.0 - dot(along, along));
        if stands > highest.x {
            let falls = 2.0 * high * along / reach;
            highest = vec3(stands, falls.y * vec2(ahead.y, -ahead.x) - falls.x * ahead);
        }
    }
    return highest;
}
