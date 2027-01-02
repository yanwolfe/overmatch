// How the faces of small rubble look: a brick's skin with old mortar on it, or its broken inside, each
// grained in three sizes, and dust on what looks up. The colours are the record's own.

import bevy_pbr::render::pbr_types::PbrInput;
import super::crumb_table::{crumb_look, crumb_table};
import super::noise::noise_at;

// The noise at `at` on a crumb, `per_m` to a metre, 0 once it is finer than a pixel `px` wide. It is
// flat, so a face is read aslant of the two planes it might run along.
fn grain(at: vec3<f32>, per_m: f32, apart: vec2<f32>, px: f32) -> f32 {
    let shown = 1.0 - smoothstep(0.25, 0.75, px * per_m);
    return shown * noise_at(vec2(at.x + 0.53 * at.y, at.z + 0.79 * at.y) * per_m + apart).x;
}

// Dresses `pbr_input` as the face `uv_b` names, `at` its place on the crumb.
fn broken(pbr_input: ptr<function, PbrInput>, uv: vec2<f32>, uv_b: vec2<f32>, px: f32) {
    let named = u32(round(uv_b.y));
    let crumb = crumb_table[named >> 1u];
    let at = vec3(uv, uv_b.x);
    let apart = 61.0 * unpack2x16unorm(crumb.seed);
    let sizes = crumb_look.grains_per_m;
    let grains = vec3(
        grain(at, sizes.x, apart, px),
        grain(at, sizes.y, apart.yx, px),
        grain(at, sizes.z, apart + 17.0, px),
    );
    var colour = unpack4x8unorm(crumb.core).rgb;
    let mortar = unpack4x8unorm(crumb.mortar).rgb;
    if (named & 1u) == 0u {
        let skin = unpack4x8unorm(crumb.skin);
        // Its noise runs from -1 to 1, so as much of the skin is covered as the record says.
        let edge = 2.0 * skin.a - 1.0;
        let clings = smoothstep(-0.12, 0.12, edge + 0.75 * grains.x + 0.25 * grains.y);
        colour = mix(skin.rgb, mortar, clings * step(0.004, skin.a));
    }
    colour *= max(1.0 + dot(grains, crumb_look.grains), 0.0);
    let lies = crumb_look.dust * saturate((*pbr_input).N.y) * (0.6 + 0.4 * grains.y);
    colour = mix(colour, mortar, saturate(lies));
    (*pbr_input).material.base_color = vec4(colour, 1.0);
}
