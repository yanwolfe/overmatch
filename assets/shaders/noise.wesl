// Odd multipliers that scatter a lattice corner's numbers over all 32 bits.
const HASH_X: u32 = 0x9E3779B1u;
const HASH_Z: u32 = 0x85EBCA77u;
const HASH_MIX: u32 = 0xC2B2AE3Du;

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
