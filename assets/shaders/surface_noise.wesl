import constants::MATERIAL_BIND_GROUP;

// The one noise a tank's surface breaks up by (`src/tank_surface.rs`, `NOISE`): four octaves,
// repeating in all three directions (`scripts/visuals/surface_noise.py`), its slope in rgb and its
// height in a. It is read at a place itself, no projection and no seam, at the level whose texel is
// the pixel's size, so detail smaller than a pixel becomes its average.

@group(MATERIAL_BIND_GROUP) @binding(107) var noise: texture_3d<f32>;
// Repeating and trilinear: what a tank's surface or belt reads its maps and the noise through.
@group(MATERIAL_BIND_GROUP) @binding(102) var surface_sampler: sampler;

// What a stored slope of 0..1 spans either side of 0 (`scripts/visuals/surface_noise.py`).
const NOISE_SLOPE: f32 = 12.0;
// A rotation that cuts the noise at a crooked angle: no plate runs along its repeat.
const CROOKED = mat3x3<f32>(
    vec3(0.36, 0.48, -0.80),
    vec3(-0.80, 0.60, 0.0),
    vec3(0.48, 0.64, 0.60),
);
// Sets two reads of one place apart, so that they do not show the same spots.
const APART = vec3<f32>(0.31, 0.57, 0.83);

// The level of one repeat a metre where a pixel is `px` metres wide.
fn noise_level(px: f32) -> f32 {
    return log2(max(px, 1e-6) * f32(textureDimensions(noise).x));
}

// The noise at `at`, in repeats: slope (xyz) and height, −1..1 (w).
fn noise_at(at: vec3<f32>, level: f32) -> vec4<f32> {
    let texel = textureSampleLevel(noise, surface_sampler, at, level);
    return vec4((texel.xyz * 2.0 - 1.0) * NOISE_SLOPE, texel.w * 2.0 - 1.0);
}

// The noise of `per_metre` repeats across and `along` down Z, at `p` metres; its slope is given along
// the axes of `p`. `level` is `noise_level`'s. `nth` tells the reads of one place apart.
fn grain_at(p: vec3<f32>, per_metre: f32, along: f32, nth: f32, level: f32) -> vec4<f32> {
    let stretched = p * vec3(per_metre, per_metre, along);
    let sampled = noise_at(CROOKED * stretched + nth * APART, level + log2(per_metre));
    return vec4(sampled.xyz * CROOKED, sampled.w);
}

// How much of the noise's variance a read at `level` averages away. MEASURED on the shipped file.
fn lost(level: f32) -> f32 {
    return smoothstep(0.5, 6.0, level);
}
