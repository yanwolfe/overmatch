// Steel that something rubs so often that neither paint nor dirt stays on it (`polished_steel` in
// `visuals.ron`): the shoes by the ground and the wheels, the wheels by the shoes, an edge by hands and
// boots. The bare numbers here are TASTE, judged by eye on both tanks: where and how unevenly it shines.

import super::surface_noise::grain_at;
import super::tank_dirt::Face;

// What it looks like, its colour linear, and how much of that shows where it is rubbed most, 0..1.
struct Polish {
    colour: vec3<f32>,
    roughness: f32,
    metallic: f32,
    share: f32,
}

// `worn` where it is `rubbed`, 0..1.
fn polished(worn: Face, polish: Polish, rubbed: f32) -> Face {
    let bright = polish.share * saturate(rubbed);
    var out = worn;
    out.albedo = mix(worn.albedo, polish.colour, bright);
    out.roughness = mix(worn.roughness, polish.roughness, bright);
    out.metallic = mix(worn.metallic, polish.metallic, bright);
    out.reflectance = mix(worn.reflectance, vec3(0.5), bright);
    return out;
}

// How rubbed a wheel is at `at` from its hub, whose belt runs on it at `rim` metres: its teeth or its rim.
// `level` is `noise_level`'s, here and below.
fn by_belt(rim: f32, at: vec3<f32>, level: f32) -> f32 {
    let reaches = smoothstep(rim - 0.03, rim + 0.015, length(at.yz));
    if reaches <= 0.0 {
        return 0.0;
    }
    return reaches * saturate(0.7 + 0.8 * grain_at(at, 12.0, 12.0, 25.0, level).w);
}

// How rubbed a part is at `p`, `edge` metres from its nearest sharp edge, `handled` as often as that and
// `trodden` so much, both 0..1.
fn by_hands(handled: f32, trodden: f32, edge: f32, p: vec3<f32>, level: f32) -> f32 {
    let often = max(smoothstep(0.5, 1.0, handled), 0.8 * trodden) * (1.0 - smoothstep(0.003, 0.011, edge));
    if often <= 0.0 {
        return 0.0;
    }
    return often * saturate(0.55 + 0.9 * grain_at(p, 9.0, 9.0, 23.0, level).w);
}

// How rubbed the shoe `link` is at `at` in its own frame, y from the line of its pins toward the wheels,
// where what it runs on takes `off` of its dirt, 0..1: its high places, and by the ground far more than by
// the wheels.
fn by_ground(link: f32, at: vec3<f32>, off: f32, level: f32) -> f32 {
    if off <= 0.0 {
        return 0.0;
    }
    return off * select(0.25, 0.85, at.y < 0.0)
        * smoothstep(-0.45, 0.45, grain_at(at, 14.0, 14.0, 24.0 + link, level).w);
}
