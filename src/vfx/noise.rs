//! Value noise, for the pictures the game draws on the CPU: a number by chance at each corner of a lattice, and
//! smooth between them.

use bevy::math::Vec2;

/// A lattice point's value, in `[0, 1)`.
fn lattice(x: i32, y: i32, seed: u32) -> f32 {
    let z = (x as u32 as u64) | ((y as u32 as u64) << 32);
    let z = super::mix64(z ^ u64::from(seed).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    (z >> 40) as f32 / (1u64 << 24) as f32
}

/// Bilinear value noise with a smooth fade, in `[0, 1]`.
pub(crate) fn value_noise(p: Vec2, seed: u32) -> f32 {
    let cell = p.floor();
    let f = p - cell;
    let (x, y) = (cell.x as i32, cell.y as i32);
    let fade = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let a = lattice(x, y, seed);
    let b = lattice(x + 1, y, seed);
    let c = lattice(x, y + 1, seed);
    let d = lattice(x + 1, y + 1, seed);
    let top = a + (b - a) * fade.x;
    let bottom = c + (d - c) * fade.x;
    top + (bottom - top) * fade.y
}

/// Four octaves of [`value_noise`], in `[0, 1]`: each half as strong as the last, `finer` times as fine and
/// turned by `turn_rad` off its lattice.
pub(crate) fn fbm(p: Vec2, seed: u32, turn_rad: f32, finer: f32) -> f32 {
    let turn = Vec2::from_angle(turn_rad);
    let mut point = p;
    let mut amplitude = 0.5;
    let mut sum = 0.0;
    let mut total = 0.0;
    for octave in 0..4 {
        sum += amplitude * value_noise(point, seed.wrapping_add(octave * 0x9E37));
        total += amplitude;
        point = turn.rotate(point) * finer;
        amplitude *= 0.5;
    }
    sum / total
}
