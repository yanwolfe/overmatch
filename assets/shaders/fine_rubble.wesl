import constants::MATERIAL_BIND_GROUP;

// How the surface of crushed rubble looks (`construction::view::crumbs::heap`): stones of three sizes, each
// of its own tone, in the dark of the gaps between them. The colour about it is the surface's own.

import bevy_pbr::render::pbr_types::PbrInput;
import super::noise::{lumps_at, noise_at};

// From `crumbs.ron`.
struct FineLook {
    // How many stones of each size lie along a metre, and how far apart the tones of each are.
    stones_per_m: vec3<f32>,
    tones: vec3<f32>,
    // How dark the gaps are, and how steep the stones' sides.
    gaps: f32,
    steep: f32,
}

@group(MATERIAL_BIND_GROUP) @binding(103) var<uniform> fine_look: FineLook;

// How much of a size's ground its stones cover, near enough: what the light between them and on them is
// told from, so that the surface is as light near as far.
const COVERED: f32 = 0.4;

// Dresses `pbr_input` at world point `at`, where a pixel is `px` metres wide.
fn stony(pbr_input: ptr<function, PbrInput>, at: vec3<f32>, px: f32) {
    // Drawn from the axis it looks along most: from above, a steep side's stones would be long streaks.
    let looks = abs((*pbr_input).N);
    var sides = mat2x3(vec3(1.0, 0.0, 0.0), vec3(0.0, 0.0, 1.0));
    if max(looks.x, looks.z) > looks.y {
        sides[1] = vec3(0.0, 1.0, 0.0);
        if looks.x > looks.z {
            sides[0] = vec3(0.0, 0.0, 1.0);
        }
    }
    let over = at * sides;
    var light = 1.0;
    var leans = vec2(0.0);
    for (var size = 0u; size < 3u; size++) {
        let per_m = fine_look.stones_per_m[size];
        let apart = 13.7 * f32(size);
        let shown = 1.0 - smoothstep(0.25, 0.75, px * per_m);
        let stone = lumps_at(over * per_m + apart);
        light *= 1.0 + shown * fine_look.gaps * (saturate(6.0 * stone.x) - COVERED);
        light *= 1.0 + shown * fine_look.tones[size] * noise_at(over * per_m * 0.7 - apart).x;
        leans += shown * stone.yz;
    }
    (*pbr_input).material.base_color = vec4((*pbr_input).material.base_color.rgb * light, 1.0);
    (*pbr_input).N = normalize((*pbr_input).N - fine_look.steep * (sides * leans));
}
