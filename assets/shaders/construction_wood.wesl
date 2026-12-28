import super::construction_bindings::surface;

// The wood under a kind's own bark, where a break or a hole bares it: green wood split along its fibres,
// one colour a kind (`Bark::wood_linear`), lighter and darker from fibre to fibre. No picture: the
// timber's shows sawn boards, dry and dark.

// One number in [0, 1] for each whole place, the same on every machine.
fn chance(place: vec2<i32>) -> f32 {
    var h = (u32(place.x) * 0x8da6b343u) ^ (u32(place.y) * 0xd8163841u);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    return f32((h ^ (h >> 16u)) >> 8u) / 16777215.0;
}

// How much lighter or darker than its wood, in [-0.5, 0.5], a point lies among fibres `size` long and
// thick, m; 0 where a pixel, `footprint` m wide, spans one.
fn fibres(at: vec2<f32>, size: vec2<f32>, footprint: f32) -> f32 {
    let place = at / size;
    let base = floor(place);
    let share = smoothstep(vec2(0.0), vec2(1.0), place - base);
    let corner = vec2<i32>(base);
    let near = mix(chance(corner), chance(corner + vec2(1, 0)), share.x);
    let far = mix(chance(corner + vec2(0, 1)), chance(corner + vec2(1, 1)), share.x);
    return (mix(near, far, share.y) - 0.5) * (1.0 - smoothstep(0.25, 1.0, footprint / size.y));
}

// The wood's colour `at` a point, m along the grain and across it, where a pixel spans `footprint` m.
// Fibres, and strands of four, so a break still shows its grain from where no fibre is told apart.
fn split_wood(at: vec2<f32>, footprint: f32) -> vec3<f32> {
    let size = vec2(surface.fibre_run_m, surface.fibre_m);
    let shade = fibres(at, size, footprint) + fibres(at, 4.0 * size, footprint);
    return surface.wood * (1.0 + surface.fibre_shade * shade);
}
