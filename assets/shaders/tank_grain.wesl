// What breaks up the one colour of a finish without maps (`Grain` in `visuals.ron`), on a tank's parts and
// on its belts' shoes. The bare numbers are TASTE, judged by eye on both tanks: how a patch is drawn. What
// tells one visual from another is in `visuals.ron`.

import super::surface_noise::{grain_at, lost};

struct Grained {
    albedo: vec3<f32>,
    roughness: f32,
    metallic: f32,
    // What the relief adds to the normal, along the axes of the position.
    tilt: vec3<f32>,
}

// Patches of the colour `second` over the first, on the share of the surface in its a, and a surface as
// uneven as its `relief`, 0..1.
fn patches(first: Grained, second: vec4<f32>, relief: f32, p: vec3<f32>, level: f32) -> Grained {
    const BROAD: f32 = 1.6;
    const FINE: f32 = 24.0;
    let broad = grain_at(p, BROAD, BROAD, 0.0, level);
    let fine = grain_at(p, FINE, FINE, 2.0, level);
    // What the reads average away widens the edge between the two colours by the same variance
    // (five times, a smoothstep's own being a fifth of its half width squared), so the second colour
    // holds its authored share at every distance: within 0.05 for shares of 0.2 to 0.8, MEASURED.
    let edge = sqrt(0.048 + 0.103 * lost(level + log2(BROAD)) + 0.120 * lost(level + log2(FINE)));
    let share = smoothstep(-edge, edge,
        (second.a - 0.5) * 0.62 + 0.45 * broad.w + 0.49 * fine.w);
    var out: Grained;
    out.albedo = mix(first.albedo, second.rgb, share) * (1.0 + 0.16 * fine.w);
    out.roughness = clamp(
        first.roughness + 0.12 * share * (1.0 - first.roughness) + 0.05 * fine.w, 0.0, 1.0);
    out.metallic = first.metallic * (1.0 - 0.35 * share);
    out.tilt = fine.xyz * (0.004 + 0.053 * relief);
    return out;
}

// The unit normal `n` of a surface that `tilt` makes uneven.
fn uneven(n: vec3<f32>, tilt: vec3<f32>) -> vec3<f32> {
    return normalize(n - (tilt - n * dot(tilt, n)));
}
