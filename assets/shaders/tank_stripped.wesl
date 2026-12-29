// What a tank's painted steel looks like where its paint is worn, scraped or struck off: one law for
// whoever takes it off, which says only how far gone it is there. Where two do, the larger counts.
// Design: `.agents/docs/design/tank-surfaces.md`.
//
// The bare numbers here are TASTE, judged by eye on both tanks.

import super::tank_dirt::Face;

// What lies under a tank's paint, colours linear.
struct Under {
    primer: vec3<f32>,
    steel: vec3<f32>,
    roughness: f32,
    metallic: f32,
}

// How far gone: up to here the paint is there, rubbed smooth and dark the more the nearer; from here on
// it is the primer; and from there on bare steel.
const PRIMER: f32 = 0.5;
const STEEL: f32 = 0.75;

// `painted`, gone by `gone`, 0..1. `soft`: how far on both sides of a step the two blend.
fn stripped(painted: Face, under: Under, gone: f32, soft: f32) -> Face {
    let rubbed = saturate(gone / PRIMER);
    let primed = smoothstep(PRIMER - soft, PRIMER + soft, gone);
    let bare = smoothstep(STEEL - soft, STEEL + soft, gone);
    var out = painted;
    out.albedo = mix(mix(painted.albedo * (1.0 - 0.26 * rubbed), under.primer, primed), under.steel, bare);
    let smooth_paint = mix(painted.roughness, min(painted.roughness, 0.40), 0.9 * rubbed);
    out.roughness = mix(mix(smooth_paint, 0.80, primed), under.roughness, bare);
    out.metallic = mix(painted.metallic * (1.0 - primed), under.metallic, bare);
    return out;
}
