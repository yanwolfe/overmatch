import super::construction_bindings::surface;
import super::noise::noise_at;

// Wood where a break or a hole bares it, under a kind's own bark or in a wall: split along its fibres, one colour a
// kind (`own` in `src/construction_surface.rs`) or a substance, lighter and darker from fibre to fibre, and rough with them.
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

// The wood of `colour` `at` a point, m along the grain and across it, where a pixel spans `footprint` m. Fibres, finer ones
// over them, and staves of several, so a break still shows its grain from where no fibre is told apart.
fn split_wood(colour: vec3<f32>, at: vec2<f32>, footprint: f32) -> Split {
    let size = vec2(surface.fibre_run_m, surface.fibre_m);
    // Moved off the fibres' own lines, so that no two sizes end on one.
    let finer = fibres(at + 0.37, vec2(surface.finer_run, surface.finer_wide) * size, footprint);
    let fibre = fibres(at, size, footprint);
    let stave = fibres(at + 1.71, surface.stave_size * size, footprint);
    let shade = surface.finer_counts * finer.x + fibre.x + stave.x;
    let parted = shade + surface.groove_shade * min(shade, 0.0);
    let light = max(1.0 + surface.fibre_shade * parted, surface.darkest);
    // Each size stands off by a share of its own thickness.
    let rise = surface.finer_wide * surface.finer_counts * finer.y + fibre.y
        + surface.stave_size * surface.stave_relief * stave.y;
    return Split(colour * light, surface.fibre_relief * size.y * rise);
}
