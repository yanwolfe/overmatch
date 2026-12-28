import super::construction_bindings::surface;
import super::noise::noise_at;

// The wood under a kind's own bark, where a break or a hole bares it: split along its fibres, one colour a
// kind (`own` in `src/construction_surface.rs`), lighter and darker from fibre to fibre, and rough with them.
// No picture: the timber's shows sawn boards, dry and dark.

// How a point lies among fibres `size` long and thick, m: x how light, in [-0.5, 0.5], y how fast that grows
// across the grain, per m; both 0 where a pixel, `footprint` m wide, spans one.
fn fibres(at: vec2<f32>, size: vec2<f32>, footprint: f32) -> vec2<f32> {
    let noise = noise_at(at / size);
    return 0.5 * vec2(noise.x, noise.z / size.y) * (1.0 - smoothstep(0.25, 1.0, footprint / size.y));
}

struct Split {
    colour: vec3<f32>,
    // Metres it rises per metre across the grain.
    slope: f32,
}

// The wood `at` a point, m along the grain and across it, where a pixel spans `footprint` m. Fibres, finer ones
// a third as thick, and staves of four, so a break still shows its grain from where no fibre is told apart.
// Taste, beside a fibre's 1: the finer count 0.6 in tone and in height, the staves 1 in tone and 0.4 in height.
fn split_wood(at: vec2<f32>, footprint: f32) -> Split {
    let size = vec2(surface.fibre_run_m, surface.fibre_m);
    // Moved off the fibres' own lines, so that no two sizes end on one.
    let finer = fibres(at + 0.37, vec2(0.6, 0.33) * size, footprint);
    let fibre = fibres(at, size, footprint);
    let stave = fibres(at + 1.71, 4.0 * size, footprint);
    let shade = 0.6 * finer.x + fibre.x + stave.x;
    // A groove is half as much darker again as a ridge is lighter, since less light gets into it; none is black.
    let light = max(1.0 + surface.fibre_shade * (shade + 0.5 * min(shade, 0.0)), 0.12);
    // Each size stands off by a share of its own thickness.
    let rise = 0.33 * 0.6 * finer.y + fibre.y + 4.0 * 0.4 * stave.y;
    return Split(surface.wood * light, surface.fibre_relief * size.y * rise);
}
