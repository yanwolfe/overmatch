// The twigs of a bare crown, cut out of kites (`src/construction/view.rs`, `Twigs`): a kite
// wears one spray of its kind's twig picture and shows only where the picture is covered. The main
// pass and the prepass (shadow casting) both ask `kept_samples`, each at its own count of samples a
// pixel (a light's view has one), so light passes where the eye does.
//
// WHAT A CROWN HIDES DEPENDS ON NO DISTANCE AND NO SETTING. Each level of the picture covers the
// same share of a spray's kite (`scripts/visuals/twig_picture.py`). The read keeps that share by two
// rules, each the answer to a loss MEASURED on a kite drawn at 200 to 700 m:
//
// - ONE WHOLE LEVEL. A blend of two levels thins a narrow spray by up to a third, and the eight taps
//   the shared sampler takes along a kite seen aslant leave nothing of it. `textureSampleLevel` at a
//   whole level does neither, whatever the sampler says.
// - EVERY SAMPLE OF A PIXEL AT ITS OWN PLACE. Under multisampling a fragment also runs where the kite
//   covers a sample but not the pixel's centre, and at that centre the picture is empty: read there,
//   a narrow spray loses up to three quarters at 4 samples and nothing at 1. The centre of what is
//   covered (`centroid`) lies too far inside, 15 % off either way.
//
// The level is the nearest to THE STEP FROM ONE SAMPLE TO THE NEXT: the longer side of the pixel's
// footprint over the square root of its samples. The whole side would pick one so coarse that all the
// samples of a pixel read the same twig, and a crown clumps into blots. Every level hides the same
// share, but not in the same places: where a pixel spans 8 texels, its cover at 4 samples is off by
// 0.46 of the mean cover on the level of the whole side and by 0.29 on that of the step (MEASURED on
// the picture).
//
// FROM THE PICTURE'S FAR LEVEL ON A SAMPLE IS KEPT BY CHANCE. Dozens of twigs cross a texel there, and one
// yes or no for all of them makes black blots of a crown. So a texel holds the share of it that they cover,
// and of a pixel's samples that share is kept: what each asks for is spread evenly over 0 to 1, and turned at
// random from pixel to pixel, so that kites one behind the other do not hide the same samples. The turn goes
// by the place in the picture and stays on the twigs as the eye moves. With anti-aliasing off a pixel has one
// sample to keep or lose, and a far crown is grainy.

import super::construction_bindings::{surface, secondary_sampler, twig_picture};
import constants::MULTISAMPLE_COUNT;

// A twig's palette lane in UV1.x: `construction::view::TWIG_LANE` (a test pins the two equal).
const TWIG_LANE: f32 = 4.0;

// Where the samples of a pixel lie from its centre, in pixels, y down: of 1, then of 2, then of 4, the
// counts the settings offer. The standard places of D3D, Metal and Vulkan.
const SAMPLE_PLACES = array<vec2<f32>, 7>(
    vec2(0.0, 0.0),
    vec2(0.25, 0.25), vec2(-0.25, -0.25),
    vec2(-0.125, -0.375), vec2(0.375, -0.125), vec2(-0.375, 0.125), vec2(0.125, 0.375),
);

fn is_twig(lane: f32) -> bool {
    return lane > TWIG_LANE - 0.5;
}

// One number in [0, 1] for each whole place, the same on every machine.
fn chance(place: vec2<i32>) -> f32 {
    var h = (u32(place.x) * 0x8da6b343u) ^ (u32(place.y) * 0xd8163841u);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    return f32((h ^ (h >> 16u)) >> 8u) / 16777215.0;
}

// The samples of its pixel, a bit each, at which a fragment of `lane` shows, `uv` its place in the
// picture: every one off a twig, none in a gap between twigs. Call it before any branch: it takes
// derivatives.
fn kept_samples(lane: f32, uv: vec2<f32>) -> u32 {
    let across = dpdx(uv);
    let down = dpdy(uv);
    if !is_twig(lane) {
        return ~0u;
    }
    let size = f32(textureDimensions(twig_picture).x);
    let footprint = max(length(across), length(down)) * size;
    let texels = footprint / sqrt(f32(MULTISAMPLE_COUNT));
    // Past the last level the read stays on it: the picture ends where a spray's share would.
    let level = round(log2(max(texels, 1.0)));
    let far = level >= f32(surface.twig_far_level);
    // One for each cell of the picture, a pixel wide at most.
    let turn = chance(vec2<i32>(floor(uv * size / exp2(floor(log2(max(footprint, 1.0)))))));
    var places = SAMPLE_PLACES;
    var kept = 0u;
    for (var k = 0u; k < MULTISAMPLE_COUNT; k++) {
        let place = places[MULTISAMPLE_COUNT - 1u + k];
        let at = uv + place.x * across + place.y * down;
        // Above 0, so a texel without a twig keeps none.
        let chosen = 1.0 - fract((f32(k) + 0.5) / f32(MULTISAMPLE_COUNT) + turn);
        let least = select(surface.twig_cutoff, chosen, far);
        if textureSampleLevel(twig_picture, secondary_sampler, at, level).r >= least {
            kept |= 1u << k;
        }
    }
    return kept;
}
