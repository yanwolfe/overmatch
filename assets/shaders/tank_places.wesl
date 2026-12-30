// What a point of a tank's paint has round it, found by where it lies on the hull or the turret: how far the
// nearest seam is, and what boots, soot, fuel, rust and the rain off a fitting have left there. The cells and
// the places lie in the kind's table behind its edges (`src/tank_surface/seams.rs`); a seam's distance is a
// texture's. Design: `.agents/docs/design/tank-surfaces.md`.
//
// The bare numbers here are TASTE, judged by eye on both tanks; one that is not says so. How much of each a
// tank has is `Weather`'s (`tank_weather.wesl`).

import constants::MATERIAL_BIND_GROUP;
import super::surface_noise::{grain_at, surface_sampler};
import super::tank_edges::kind_table;

// Bricks of `ACROSS_BRICK` texels a side, `BRICKS` by `BRICKS` in each layer of them, 0 on a seam .. 1 as
// far from one as it tells. The last texels of a brick are the first ones of the brick beside it.
@group(MATERIAL_BIND_GROUP) @binding(111) var seams: texture_3d<f32>;
const ACROSS_BRICK: f32 = 8.0;
const BRICKS: u32 = 16u;

// The cells of the hull or of the turret.
struct Cells {
    // Their low corner in the frame of the body, m.
    low: vec3<f32>,
    // How many there are to a metre.
    per_metre: f32,
    // How many there are along each axis.
    size: vec3<u32>,
    // The first of them in the kind's table, in words.
    first: u32,
}

// The cell of `at`: one more than its brick, or 0, and over it the first of its places, or 0. All that is
// drawn lies in one, but for a far shape by as much as it strays.
fn cell_at(cells: Cells, at: vec3<f32>) -> u32 {
    let size = vec3<i32>(cells.size);
    let cell = clamp(vec3<i32>(floor((at - cells.low) * cells.per_metre)), vec3(0), size - 1);
    let nth = cells.first + u32(cell.x + size.x * (cell.y + size.y * cell.z));
    return kind_table[nth >> 2u][nth & 3u];
}

// Metres from `at` in `cell` to the nearest seam, `reach` where none is as near.
fn to_seam(cell: u32, cells: Cells, at: vec3<f32>, reach: f32) -> f32 {
    if (cell & 0xffffu) == 0u {
        return reach;
    }
    let brick = (cell & 0xffffu) - 1u;
    let corner = vec3<f32>(vec3(brick % BRICKS, brick / BRICKS % BRICKS, brick / (BRICKS * BRICKS)));
    let inside = fract((at - cells.low) * cells.per_metre);
    let texel = corner * ACROSS_BRICK + inside * (ACROSS_BRICK - 1.0) + 0.5;
    return reach * textureSampleLevel(
        seams, surface_sampler, texel / vec3<f32>(textureDimensions(seams)), 0.0).r;
}

// What has marked a point of the paint, each 0..1.
struct Stained {
    // Boots and knees, which rub away what lies on it.
    trodden: f32,
    soot: f32,
    fuel: f32,
    rust: f32,
    // What rain has carried off the fittings above.
    pale: f32,
    dark: f32,
}

// Metres of one step of a place's corner and of its size (`STEPS` in `src/tank_surface/seams.rs`).
const PLACE_STEP: f32 = 0.00025;
// How many of its lengths a run goes on for, and what is left of it there.
const RUN_GONE: f32 = 4.0;
const RUN_LEFT: f32 = 0.0183;
// How far aside a run strays, m: none is quite straight.
const RUN_WANDERS: f32 = 0.012;
// How far off the face it starts on fuel still runs, and rust and rain, m.
const FUEL_OFF: f32 = 0.30;
const RUN_OFF: f32 = 0.09;

// How steep a face is for water to run down it, 0..1: a level one keeps it, and it drips off an underside.
fn steepness(n: vec3<f32>) -> f32 {
    return smoothstep(0.30, 0.75, sqrt(max(1.0 - n.y * n.y, 0.0))) * smoothstep(-0.75, -0.25, n.y);
}

// What is left of a run `fallen` of its lengths down.
fn run_at(fallen: f32) -> f32 {
    return saturate((exp(-max(fallen, 0.0)) - RUN_LEFT) / (1.0 - RUN_LEFT));
}

// How much shows of a line `half` as wide where a pixel is `px` wide: one thinner than that would flicker.
fn shows(half: f32, px: f32) -> f32 {
    return smoothstep(0.25, 1.0, 2.0 * half / max(px, 1e-4));
}

// What marks `at`, whose face looks along `n`, from the places of its `cell`, `first` the lane of the kind's
// first place. `middle` and `fine` are the noise there (`Spots`). No mark shows farther from its place than
// `By::reach` in `src/tank_surface/seams.rs` says, or it would end at the edge of a cell.
fn stained_at(
    cell: u32, first: u32, cells: Cells, at: vec3<f32>, n: vec3<f32>, middle: f32, fine: f32, px: f32, level: f32,
) -> Stained {
    var out = Stained(0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    var lane = cell >> 16u;
    if lane == 0u {
        return out;
    }
    let steep = steepness(n);
    var last = false;
    while !last {
        let place = kind_table[first + lane];
        last = (place.y >> 31u) == 1u;
        lane++;
        let corner = vec3<f32>(vec3(place.x & 0xffffu, place.x >> 16u, place.y & 0xffffu)) * PLACE_STEP;
        let source = cells.low + corner;
        let to = at - source;
        let wide = f32(place.z & 0xffffu) * PLACE_STEP;
        let long = f32(place.z >> 16u) * PLACE_STEP;
        // As `By::lane` numbers them.
        let kind = (place.y >> 16u) & 0xffu;
        // The wall it runs down: rain's own, straight on past a bend; fuel and rust follow the face.
        let wall = normalize(select(n, unpack4x8snorm(place.w).xyz, kind >= 4u));
        let down = normalize(vec3(1e-4, -1.0, 0.0) + wall * wall.y);
        let across = cross(wall, down);
        let fallen = dot(to, down);
        let off = abs(dot(to, wall));
        // Whether it may run here, asked before any noise is read for it.
        var beside = abs(dot(to, across));
        let runs = kind >= 2u && steep > 0.0 && off < select(RUN_OFF, FUEL_OFF, kind == 2u)
            && fallen > -0.02 && fallen < RUN_GONE * long && beside < 1.1 * max(wide, 0.007) + RUN_WANDERS;
        if runs {
            let wander = RUN_WANDERS * grain_at(at, 1.1, 1.1, 12.0, level).w;
            beside = abs(dot(to, across) + wander * saturate(3.0 * fallen));
        }
        switch kind {
            case 0u: {
                // Boots, as far as `wide`, and `long` how often.
                let trodden = 1.0 - smoothstep(0.35, 1.15, length(to) / wide + 0.55 * middle);
                out.trodden = max(out.trodden, long * trodden);
            }
            case 1u: {
                // Soot rises.
                let mouth = length(vec3(to.x, min(to.y, 0.0) * 1.5 + max(to.y, 0.0) * 0.6, to.z)) / wide;
                let soot = max(exp(-mouth * mouth / 1.6) - 0.0036, 0.0);
                out.soot = max(out.soot, saturate(1.25 * soot * (1.0 + 0.5 * middle)));
            }
            case 2u: {
                let pool = 1.0 - smoothstep(0.7, 1.7, length(to) / wide + 0.7 * middle + 0.35 * fine);
                let run = (1.0 - smoothstep(0.25 * wide, 0.6 * wide, beside)) * step(0.0, fallen)
                    * run_at(fallen / long) * steep * (1.0 - smoothstep(0.67 * FUEL_OFF, FUEL_OFF, off));
                out.fuel = max(out.fuel, max(pool, run));
            }
            case 3u: {
                let run = (1.0 - smoothstep(0.15 * wide, 0.75 * wide, beside + 0.35 * wide * fine))
                    * smoothstep(-0.02, 0.01, fallen) * run_at(fallen / long) * steep
                    * (1.0 - smoothstep(0.55 * RUN_OFF, RUN_OFF, off)) * shows(0.5 * wide, px);
                out.rust = max(out.rust, run);
            }
            default: {
                // Rain, half as wide as `wide`: a broad fitting drips here and there along its edge, a bolt
                // from its middle.
                let half = max(wide, 0.007);
                var run = 0.0;
                if runs {
                    let thread = grain_at(source + across * dot(to, across), 30.0, 30.0, 13.0, level).w;
                    let spreads = beside + 0.25 * half * saturate(fallen / long);
                    run = smoothstep(-0.10, 0.35, thread + 0.6 * (1.0 - smoothstep(0.01, 0.03, wide)))
                        * (1.0 - smoothstep(0.45 * half, 1.1 * half, spreads))
                        * smoothstep(-0.012, 0.012, fallen) * run_at(fallen / long) * steep
                        * (1.0 - smoothstep(0.55 * RUN_OFF, RUN_OFF, off)) * shows(half, px);
                }
                if kind == 4u {
                    out.pale = max(out.pale, run);
                } else {
                    out.dark = max(out.dark, run);
                }
            }
        }
    }
    return out;
}
