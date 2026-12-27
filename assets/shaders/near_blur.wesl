// What stands near an eye's lens, as soft as that eye sees it (src/near_blur.rs, which owns the law).
//
// Five passes over the part of the view the main pass drew. `widest_in_rows` and `widest` find how
// far a disc of light reaches in each tile, along its rows of pixels and then over them, and `spread`
// lets every tile know the discs of its neighbours that reach into it, so `gather` looks only as far
// round a pixel as something there spreads. `gather` draws the near things into a picture of half the
// size, with the share of the pupil they cover in alpha; `lay_over` puts it over the view, which
// keeps its own sharpness everywhere else.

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

struct Pupil {
    width_m: f32,
    past_m: f32,
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> pupil: Pupil;
@if(MULTISAMPLED)
@group(0) @binding(2) var depth: texture_depth_multisampled_2d;
@else
@group(0) @binding(2) var depth: texture_depth_2d;
@group(0) @binding(3) var colour: texture_2d<f32>;
@group(0) @binding(4) var reaches: texture_2d<f32>;

@group(0) @binding(1) var rows: texture_2d<f32>;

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

// The radius (pixels) of the disc over which the light of one pixel is spread: zero for all that the
// eye looks at, and so more than zero for a near thing alone.
fn reach(texel: vec2<i32>) -> f32 {
    // The projection is infinite and reversed: its depth is the near plane's distance over the
    // pixel's own, and the sky's is zero.
    let per_metre = textureLoad(depth, texel, 0) / view.clip_from_view[3][2];
    if per_metre * pupil.past_m < 1.0 {
        return 0.0;
    }
    let px_per_radian = view.main_pass_viewport.w / 2.0 * view.clip_from_view[1][1];
    let widest = f32(REACH_TILES) * tile_px();
    return min(pupil.width_m / 2.0 * per_metre * px_per_radian, widest);
}

// One pixel for each row of each tile. With one pixel to read a whole tile, all the passes together
// take more than twice as long (MEASURED on an M4, at 810 and 1080 lines).
@fragment
fn widest_in_rows(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let side = i32(tile_px());
    let y = i32(in.position.y);
    if y >= drawn().y {
        return vec4<f32>(0.0);
    }
    let start = i32(in.position.x) * side;
    let end = min(start + side, drawn().x);
    var most = 0.0;
    for (var x = start; x < end; x++) {
        most = max(most, reach(vec2<i32>(x, y)));
    }
    // In tiles, so that `spread` needs no view.
    return vec4<f32>(most / f32(side), 0.0, 0.0, 0.0);
}

@fragment
fn widest(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let side = i32(tile_px());
    let tile = vec2<i32>(in.position.xy);
    let start = tile.y * side;
    let end = min(start + side, drawn().y);
    var most = 0.0;
    for (var y = start; y < end; y++) {
        most = max(most, textureLoad(rows, vec2<i32>(tile.x, y), 0).x);
    }
    return vec4<f32>(most, 0.0, 0.0, 0.0);
}

// THROWAWAY, never merged: what `widest_in_rows` and `widest` do, in one pass.
@fragment
fn whole(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let side = i32(tile_px());
    let corner = vec2<i32>(in.position.xy) * side;
    let end = min(corner + side, drawn());
    var most = 0.0;
    for (var y = corner.y; y < end.y; y++) {
        for (var x = corner.x; x < end.x; x++) {
            most = max(most, reach(vec2<i32>(x, y)));
        }
    }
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
    // The first of the four pixels this one stands for; at an odd end of the drawn part there are fewer.
    let corner = vec2<i32>(in.position.xy) * 2;
    if any(corner >= drawn()) {
        return vec4<f32>(0.0);
    }
    let here = min(corner + 1, drawn() - 1);
    let radius = textureLoad(reaches, vec2<i32>(vec2<f32>(here) / tile_px()), 0).x * tile_px();
    if radius == 0.0 {
        return vec4<f32>(0.0);
    }

    // A near point sends this pixel its light divided by its own disc's area, for each share of the
    // looked-at disc that one sample stands for. The first sample is the pixel itself.
    var light = vec3<f32>(0.0);
    var cover = 0.0;
    var behind = vec3<f32>(0.0);
    var open = 0.0;
    for (var i = 0; i < SAMPLES; i++) {
        let out = sqrt(f32(i) / f32(SAMPLES)) * radius;
        let turn = f32(i) * GOLDEN_ANGLE;
        let texel = here + vec2<i32>(round(out * vec2<f32>(cos(turn), sin(turn))));
        if any(texel < vec2<i32>(0)) || any(texel >= drawn()) {
            continue;
        }
        let own = reach(texel);
        let seen = textureLoad(colour, texel, 0).rgb;
        if own == 0.0 {
            behind += seen;
            open += 1.0;
        } else if own >= out {
            let share = radius * radius / (own * own * f32(SAMPLES));
            light += seen * share;
            cover += share;
        }
    }
    if cover == 0.0 {
        return vec4<f32>(0.0);
    }
    let covered = min(cover, 1.0);
    let soft = light / cover * covered;

    // `lay_over` draws all of these pixels in part from here. Where a near thing stands in one of them,
    // its own hard edge must not stay in the view, and what is seen beside it shows through instead.
    var hides = false;
    for (var y = -1; y <= 2; y++) {
        for (var x = -1; x <= 2; x++) {
            let texel = clamp(corner + vec2<i32>(x, y), vec2<i32>(0), drawn() - 1);
            hides = hides || reach(texel) > 0.0;
        }
    }
    if !hides {
        return vec4<f32>(soft, covered);
    }
    var through = light / cover;
    if open > 0.0 {
        through = behind / open;
    }
    return vec4<f32>(soft + through * (1.0 - covered), 1.0);
}

@fragment
fn lay_over(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(picture));
    // The half picture's own drawn part ends here; a tap beyond it would mix in nothing.
    let end = ceil(view.main_pass_viewport.zw / 2.0) - 0.5;
    let at = clamp(in.position.xy / 2.0, vec2<f32>(0.5), end);
    return textureSampleLevel(picture, picture_sampler, at / size, 0.0);
}
