import super::construction_bindings::surface;
import super::noise::noise_at;

// How plaster has worn on the matter it is laid on, by its place on the wall alone: it costs no picture of its
// own, and a construction's number moves the pattern, so no two houses side by side wear one.
//
// It comes off where its losses add up to one: in patches, sooner at the building's corners and at its foot,
// along a ragged line. Where they are nearly so much the wash is gone from it, in runs down the wall. The foot
// draws up water.
//
// A PATCH NEVER BLENDS. A place shows the coat or what is under it, so the arrays are read once either way.

struct Coat {
    // The matter under it shows.
    gone: bool,
    // What the colour of what shows is multiplied by.
    light: vec3<f32>,
    // The share of it that is soaked.
    damp: f32,
}

// Noise `size` m wide with half as much finer over it, in [-1, 1]; none where a pixel, `footprint` m wide,
// spans it.
fn uneven(at: vec2<f32>, size: vec2<f32>, footprint: f32) -> f32 {
    // Moved off the coarser one's lines, so that no two sizes end on one.
    let noise = (noise_at(at / size).x + 0.5 * noise_at(at / (0.4 * size) + 7.7).x) / 1.5;
    return noise * (1.0 - smoothstep(0.25, 1.0, footprint / size.x));
}

// The coat `at` a place on its wall, m along it and down from the ground: `end_m` is how far along to either side
// of the frame's middle the wall turns a corner, `number` the construction's.
fn coat_at(at: vec2<f32>, end_m: f32, number: u32, footprint: f32) -> Coat {
    let height = -at.y;
    // The golden ratio's two-dimensional step: numbers near each other lie far apart, and none so far off that
    // a place loses its millimetres.
    let place = at + 64.0 * fract(f32(number) * vec2(0.7548777, 0.5698403));
    let patches = uneven(place, vec2(surface.coat_patch_m), footprint);
    let ragged = uneven(place, vec2(surface.coat_ragged_m), footprint);
    let corner = saturate(1.0 - (end_m - abs(at.x)) / surface.coat_corner_m);
    let foot = saturate(1.0 - height / surface.coat_foot_m);
    let lost = patches + surface.coat_ragged * ragged + surface.coat_corner * corner + surface.coat_foot * foot;

    var coat: Coat;
    coat.gone = lost > 1.0;
    // What draws up water dries from above, to an uneven line.
    coat.damp = 1.0 - smoothstep(0.0, 1.0, height / surface.coat_damp_m + patches);
    if coat.gone {
        // Under the edge of what is left it lies in its shade.
        coat.light = vec3(mix(surface.coat_rim_shade, 1.0, smoothstep(1.0, 1.0 + surface.coat_rim, lost)));
    } else {
        let run = noise_at(place / surface.coat_run_m).x;
        let soiled = smoothstep(1.0 - surface.coat_soiled, 1.0, lost + surface.coat_runs * run);
        coat.light = mix(vec3(1.0), surface.coat_soil, soiled);
    }
    coat.light *= mix(vec3(1.0), surface.coat_damp, coat.damp);
    return coat;
}
