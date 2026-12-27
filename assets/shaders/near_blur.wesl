// What stands near an eye's lens, as soft as that eye sees it (src/near_blur.rs, which owns the law).
//
// Four passes over the part of the view the main pass drew. `widest` finds how far a disc of light
// reaches in each tile, and `spread` lets every tile know the discs of its neighbours that reach
// into it, so `gather` looks only as far round a pixel as something there spreads. `gather` draws
// the near things into a picture of half the size, with the share of the pupil they cover in alpha;
// `lay_over` puts it over the view, which keeps its own sharpness everywhere else.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_render::view::View;

// Resolution: how many tiles stand over one another in the drawn part (src/near_blur.rs, which makes
// their texture).
override TILES_HIGH: f32;
// Resolution: how many tiles a disc reaches at most. DERIVED: a tenth of the view's height, where a
// 4x glass spreads what stands 0.22 m before it, nearer than a sight draws (`optic_near_m`).
const REACH_TILES: i32 = 6;
// Resolution: how many places of its disc a pixel looks at. DERIVED: they stand a quarter of the
// disc's radius apart, 26 pixels at the widest on 1080 lines.
const SAMPLES: i32 = 48;
// Radians between one sample and the next on a sunflower's spiral, which covers a disc evenly.
const GOLDEN_ANGLE: f32 = 2.39996323;
// Resolution: a disc this wide in radius (pixels) fills one pixel of the half picture: nearer to sharp
// than that it would only lose detail.
const SHARP: f32 = 1.0;

struct Pupil {
    width_m: f32,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> pupil: Pupil;
@if(MULTISAMPLED)
@group(0) @binding(2) var depth: texture_depth_multisampled_2d;
@else
@group(0) @binding(2) var depth: texture_depth_2d;
@group(0) @binding(3) var colour: texture_2d<f32>;
@group(0) @binding(4) var reaches: texture_2d<f32>;

@group(0) @binding(0) var tiles: texture_2d<f32>;

@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var picture_sampler: sampler;

// The pixels the main pass drew, from the corner of a texture that may be larger.
fn drawn() -> vec2<i32> {
    return vec2<i32>(view.main_pass_viewport.zw);
}

fn tile_px() -> f32 {
    return ceil(view.main_pass_viewport.w / TILES_HIGH);
}

// The radius (pixels) of the disc over which the light of one pixel is spread.
fn reach(texel: vec2<i32>) -> f32 {
    // The projection is infinite and reversed: its depth is the near plane's distance over the
    // pixel's own, and the sky's is zero.
    let per_metre = textureLoad(depth, texel, 0) / view.clip_from_view[3][2];
    let px_per_radian = view.main_pass_viewport.w / 2.0 * view.clip_from_view[1][1];
    let widest = f32(REACH_TILES) * tile_px();
    return min(pupil.width_m / 2.0 * per_metre * px_per_radian, widest);
}

// How far what spreads its light this wide counts as a near thing. It grows over one more pixel, so
// that no line shows where the ground begins to be soft, on the ground or on a barrel before it.
fn nearness(radius: f32) -> f32 {
    return saturate(radius - SHARP);
}

@fragment
fn widest(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let side = i32(tile_px());
    let corner = vec2<i32>(in.position.xy) * side;
    let end = min(corner + side, drawn());
    var most = 0.0;
    for (var y = corner.y; y < end.y; y++) {
        for (var x = corner.x; x < end.x; x++) {
            most = max(most, reach(vec2<i32>(x, y)));
        }
    }
    // In tiles, so that the next pass needs no view.
    return vec4<f32>(most / f32(side), 0.0, 0.0, 0.0);
}

@fragment
fn spread(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let here = vec2<i32>(in.position.xy);
    let end = vec2<i32>(textureDimensions(tiles));
    var most = 0.0;
    for (var y = -REACH_TILES - 1; y <= REACH_TILES + 1; y++) {
        for (var x = -REACH_TILES - 1; x <= REACH_TILES + 1; x++) {
            let other = here + vec2<i32>(x, y);
            if any(other < vec2<i32>(0)) || any(other >= end) {
                continue;
            }
            let far = textureLoad(tiles, other, 0).x;
            // Between the nearest corners of the two tiles.
            let away = length(max(abs(vec2<f32>(f32(x), f32(y))) - 1.0, vec2<f32>(0.0)));
            if far > away {
                most = max(most, far);
            }
        }
    }
    return vec4<f32>(most, 0.0, 0.0, 0.0);
}

@fragment
fn gather(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let here = vec2<i32>(in.position.xy * 2.0);
    if any(here >= drawn()) {
        return vec4<f32>(0.0);
    }
    let radius = textureLoad(reaches, vec2<i32>(vec2<f32>(here) / tile_px()), 0).x * tile_px();
    if radius <= SHARP {
        return vec4<f32>(0.0);
    }

    // A near point sends this pixel its light divided by its own disc's area, for each share of the
    // looked-at disc that one sample stands for.
    var light = vec3<f32>(0.0);
    var cover = 0.0;
    var behind = vec3<f32>(0.0);
    var open = 0.0;
    for (var i = 0; i < SAMPLES; i++) {
        let out = sqrt((f32(i) + 0.5) / f32(SAMPLES)) * radius;
        let turn = f32(i) * GOLDEN_ANGLE;
        let texel = here + vec2<i32>(round(out * vec2<f32>(cos(turn), sin(turn))));
        if any(texel < vec2<i32>(0)) || any(texel >= drawn()) {
            continue;
        }
        let own = reach(texel);
        let seen = textureLoad(colour, texel, 0).rgb;
        let near = nearness(own);
        behind += seen * (1.0 - near);
        open += 1.0 - near;
        if own >= out {
            let share = near * radius * radius / (own * own * f32(SAMPLES));
            light += seen * share;
            cover += share;
        }
    }
    if cover == 0.0 {
        return vec4<f32>(0.0);
    }
    let covered = min(cover, 1.0);
    let soft = vec4<f32>(light / cover * covered, covered);

    // Where a near thing itself is in the view, what is seen beside it shows through its soft edge.
    var through = light / cover;
    if open > 0.0 {
        through = behind / open;
    }
    let whole = vec4<f32>(soft.rgb + through * (1.0 - covered), 1.0);
    // `lay_over` draws all of these pixels in part from here, and where a near thing stands in one of
    // them its own hard edge must not stay in the view.
    var most = 0.0;
    for (var y = -2; y <= 1; y++) {
        for (var x = -2; x <= 1; x++) {
            let texel = clamp(here + vec2<i32>(x, y), vec2<i32>(0), drawn() - 1);
            most = max(most, reach(texel));
        }
    }
    return mix(soft, whole, nearness(most));
}

@fragment
fn lay_over(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(picture));
    // The half picture's own drawn part ends here; a tap beyond it would mix in nothing.
    let end = max(view.main_pass_viewport.zw / 2.0 - 0.5, vec2<f32>(0.5));
    let at = clamp(in.position.xy / 2.0, vec2<f32>(0.5), end);
    return textureSampleLevel(picture, picture_sampler, at / size, 0.0);
}
