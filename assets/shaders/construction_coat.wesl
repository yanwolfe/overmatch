import super::construction_bindings::{surface, Wash};
import super::noise::noise_at;

// How plaster has worn on the matter it is laid on, by its place on the wall alone: it costs no picture of its
// own, and a construction's number moves the pattern and says what it is washed in and how wet it stands, so no
// two houses side by side are alike.
//
// It comes off where its losses add up to one: in patches, sooner at the building's corners and at its foot,
// along a ragged line, and sooner on an old wash; and about a hole, a good way past the edge of what gave under
// it. Where they are nearly so much the lime is gone from it, in runs down the wall, and the clay shows: of the
// oldest wash only islands are left. The foot draws up water. Without, a house has its plinth, and rain and wheels
// have splashed it.
//
// A PATCH NEVER BLENDS. A place shows the coat or what is under it, so the arrays are read once either way.

struct Coat {
    // The matter under it shows.
    gone: bool,
    // What the picture's colour of what shows is multiplied by.
    light: vec3<f32>,
    // The share of it that is soaked.
    damp: f32,
}

// Noise `size` m wide with half as much finer over it, in [-1, 1]; none where a pixel, `footprint` m wide,
// spans it. Its numbers are Resolution: one finer octave breaks an edge as far as a wall is looked at from, a
// third costs a read more; and it is gone before it is smaller than a pixel, or it shimmers.
fn uneven(at: vec2<f32>, size: vec2<f32>, footprint: f32) -> f32 {
    // Moved off the coarser one's lines, so that no two sizes end on one.
    let noise = (noise_at(at / size).x + 0.5 * noise_at(at / (0.4 * size) + 7.7).x) / 1.5;
    return noise * (1.0 - smoothstep(0.25, 1.0, footprint / size.x));
}

// A wall whose corners are said to lie farther off than this has none: a room's (`NO_CORNER_M` in
// `src/construction/view.rs`).
const NO_CORNER: f32 = 1e5;

// The coat `at` a place on its wall, m along it and down from the ground: `end_m` is how far along to either side
// of the frame's middle the wall turns a corner, `number` the construction's, `wash` what it is limed in, `bare` the
// colour of what is under it, and `struck` how far beside a hole it lies (`HoleHit`).
fn coat_at(
    at: vec2<f32>,
    end_m: f32,
    number: u32,
    wash: Wash,
    bare: vec3<f32>,
    footprint: f32,
    struck: f32,
) -> Coat {
    let height = -at.y;
    let without = end_m < NO_CORNER;
    // The golden ratio's step in three dimensions: numbers near each other lie far apart.
    let own = fract(f32(number) * vec3(0.8191725, 0.6710436, 0.5497005));
    // From -1 on this spring's wash to 1 on the oldest.
    let aged = 2.0 * wash.age - 1.0;
    // None so far off that a place loses its millimetres. Walls that meet are seldom as long, and those that are
    // as long face away from each other, so their lengths keep two that are seen at once apart.
    let place = at + 64.0 * own.xy + select(0.0, 8.0 * end_m, without);
    let patches = uneven(place, vec2(surface.coat_patch_m), footprint);
    let ragged = uneven(place, vec2(surface.coat_ragged_m), footprint);
    let corner = saturate(1.0 - (end_m - abs(at.x)) / surface.coat_corner_m);
    let foot = saturate(1.0 - height / surface.coat_foot_m);
    let worn = patches + surface.coat_ragged * ragged + surface.coat_corner * corner + surface.coat_foot * foot
        + surface.coat_age * aged;
    // Broken off short: in a quarter of the bits that wear takes.
    let chips = uneven(place, vec2(0.25 * surface.coat_ragged_m), footprint);
    let lost = max(worn, 2.0 - struck + surface.coat_ragged * (ragged + chips));

    var coat: Coat;
    coat.gone = lost > 1.0;
    // What draws up water dries from above, to an uneven line, higher on one house than on another.
    let drawn_m = surface.coat_damp_m * (1.0 + surface.coat_damp_apart * (2.0 * own.z - 1.0));
    coat.damp = 1.0 - smoothstep(0.0, 1.0, height / drawn_m + patches);
    if coat.gone {
        // Under the edge of what is left it lies in its shade.
        coat.light = bare * mix(surface.coat_rim_shade, 1.0, smoothstep(1.0, 1.0 + surface.coat_rim, lost));
    } else {
        // Drawn by hand along a string, as high as whoever limed the house liked it.
        let plinth_m = surface.coat_plinth_m * (1.0 + surface.coat_plinth_apart * (2.0 * own.x - 1.0));
        let on_plinth = without && height + surface.coat_plinth_waver_m * ragged < plinth_m;
        let run = noise_at(place / surface.coat_run_m).x;
        let bared = lost + surface.coat_bared * aged + surface.coat_runs * run;
        coat.light = mix(
            select(wash.colour, wash.other, on_plinth),
            surface.coat_soil,
            smoothstep(1.0 - surface.coat_soiled, 1.0, bared));
    }
    // Thick at the ground and single drops at the top, more of them where a wheel or a gutter sends them.
    let sent = 1.0 - height / surface.coat_splash_m + surface.coat_clumps * (ragged + patches);
    if without && sent + surface.coat_drops > 0.0 {
        let drops = uneven(place, vec2(surface.coat_drop_m), footprint);
        coat.light *= mix(vec3(1.0), surface.coat_splash, smoothstep(0.0, 1.0, sent + surface.coat_drops * drops));
    }
    coat.light *= mix(vec3(1.0), surface.coat_damp, coat.damp);
    return coat;
}
