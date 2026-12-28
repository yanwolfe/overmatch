// Last year's straw, as the tufts (`tuft_mesh.wesl`) and the ground under and beyond them
// (`terrain_blend.wesl`) both draw it. `src/grass/look.rs` writes the lanes; each law that both of its
// readers need lives here, so a tuft and the paint that takes its place agree.

struct StrawLanes {
    // How the tall tufts and the short ones thin out: x: how far off all of them stand (m), y: where the last
    // begin to go (m), z: 1 over the metres in which they do, w: the least share over which one shrinks.
    tall: vec4<f32>,
    short: vec4<f32>,
    // rgb: the albedo of a rotted strip, w: the light left at a tuft's foot, over that at its tip.
    grey: vec4<f32>,
    // rgb: the albedo of a dry one, w: how pale one is on the darkest ground, 0 rotted to 1 bleached.
    dry: vec4<f32>,
    // rgb: the albedo of a bleached one, w: how much paler one is per unit of the ground's tone.
    bleached: vec4<f32>,
    // x: how far apart by chance strips lie in paleness, y: the share of its rank over which a tuft shrinks,
    // zw: the shares of ground under soles at which the first tufts and the last are pressed flat.
    chance: vec4<f32>,
    // xy: the least and the most a strip leans, over its height, z: how far a tuft as a whole leans with the
    // lay, w: how far it may lean a way of its own.
    lean: vec4<f32>,
    // x: the height from which a tuft leans less (m), y: how much paler than its middle one edge of a strip is,
    // and how much darker the other, z: how much of its height a leaning one may lose at its tip, w: the angle
    // over which a tuft's strips part.
    bend: vec4<f32>,
    // xy: how wide a tuft's strips stand side by side, near by and where few make a tuft (m), zw: the least
    // and the tallest strip, over the tuft's height.
    foot: vec4<f32>,
    // x: the width of a strip (m), y: the least width, as a share of the picture's height, z: how wide a tuft
    // is to whoever looks across it (m), w: 1 where the view draws tufts, 0 where the ground paints them all.
    strip: vec4<f32>,
    // The distances (m) over which xy: bent strips straighten, zw: all strips of a tuft but a few shrink away.
    detail: vec4<f32>,
    // What the map's picture of its straw stands for where a channel is full: x: tall tufts a square metre,
    // y: their mean height (m), z: short tufts a square metre. w: the mean height of a short one (m).
    full: vec4<f32>,
    // The mat's, which the ground alone wears (`terrain_blend.wesl`): x: 1 over how many times its size the scan's
    // crevices are laid over it once more, y: patches of the uneven one a metre, z: how much deeper or shallower
    // they make a crevice, w: how far its holes darken it, and as far its lumps lighten it.
    mat: vec4<f32>,
}

const TURN: f32 = 6.2831853;

fn toward(angle: f32) -> vec2<f32> {
    return vec2(cos(angle), sin(angle));
}

// One tuft, as `table::Tuft` packs it.
struct Tuft {
    // Two 16-bit shares: its place on its tile and half a tile to each side, x and z.
    place: u32,
    // The height of the ground under it, m.
    ground_m: f32,
    // Four bytes: the ground's climb to the east and to the south, over the steepest, the tone of the ground
    // over 255, and the way the straw lies, in turns from +X toward +Z.
    lie: u32,
    // Two bytes: its height, over the tallest, and how full the picture's channel of its sort is there. Then
    // a 16-bit share: its rank.
    grows: u32,
}

// What a tuft's record says.
struct Growing {
    // From its tile's lowest corner, m; y: the height of the ground, world.
    at: vec3<f32>,
    // Rise over run, to the east and to the south.
    climb: vec2<f32>,
    // The picture's, 1 its mean ground's.
    tone: f32,
    // The way the straw lies, a unit vector of world XZ.
    lay: vec2<f32>,
    // m.
    height: f32,
    share: f32,
    rank: f32,
}

// `tuft` read by the scales it is packed by: the metres of a tile, the tallest tuft's and the steepest climb.
fn unpacked(tuft: Tuft, tile_m: f32, tallest_m: f32, steepest: f32) -> Growing {
    let place = (2.0 * unpack2x16unorm(tuft.place) - 0.5) * tile_m;
    let lie = unpack4x8unorm(tuft.lie);
    let grows = unpack4x8unorm(tuft.grows);
    return Growing(
        vec3(place.x, tuft.ground_m, place.y),
        unpack4x8snorm(tuft.lie).xy * steepest,
        lie.z * 255.0 / 128.0,
        toward(TURN * lie.w),
        grows.x * tallest_m,
        grows.y,
        unpack2x16unorm(tuft.grows).y,
    );
}

// How far the tufts of `thinning` have given way for good at `d` metres, 0..1.
fn ending(thinning: vec4<f32>, d: f32) -> f32 {
    return saturate((d - thinning.y) * thinning.z);
}

// The share of the tufts of `thinning` that stands at `d` metres. `Thinning::standing` is this law.
fn standing(thinning: vec4<f32>, d: f32) -> f32 {
    return thinning.x / max(d, thinning.x) * (1.0 - ending(thinning, d));
}

// A number from 0 to 1 that `seed` decides, as good as by chance (PCG).
fn chance(seed: u32) -> f32 {
    let state = seed * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return f32((word >> 22u) ^ word) / 4294967295.0;
}

// The metres that a line of sight runs along ground of normal `up` for each metre it comes down to it. `eye`
// is the way to the eye, a unit vector.
fn metres_along(eye: vec3<f32>, up: vec3<f32>) -> f32 {
    // Resolution: a view flatter than this, 0.7 degrees, counts as that flat.
    let down = max(dot(eye, up), 0.012);
    return sqrt(1.0 - down * down) / down;
}

// How much of the ground tufts hide, `thick` a square metre and `height` tall, from a line of sight that
// runs `along` metres for each it comes down.
fn hidden(straw: StrawLanes, thick: f32, height: f32, along: f32) -> f32 {
    return 1.0 - exp(-thick * straw.strip.z * height * along);
}

// The albedo of a strip on ground of `tone`, the picture's (1 is its mean ground's), `lot` its chance, 0..1.
fn strip_albedo(straw: StrawLanes, tone: f32, lot: f32) -> vec3<f32> {
    let paleness = saturate(
        straw.dry.w + straw.bleached.w * tone + straw.chance.x * (lot - 0.5));
    let rotted = mix(straw.grey.rgb, straw.dry.rgb, saturate(2.0 * paleness));
    return mix(rotted, straw.bleached.rgb, saturate(2.0 * paleness - 1.0));
}

// The light that reaches a strip at `up` of its height, 0 its foot, over that at its tip, where straw this
// thick hides `closed` of the ground: what stands before a tuft hides its dark foot. Resolution: the dark ends
// at 0.8 of the height, over which a strip stands clear of the others.
fn light_at(straw: StrawLanes, up: f32, closed: f32) -> f32 {
    return mix(mix(straw.grey.w, 1.0, closed), 1.0, smoothstep(0.0, 0.8, up));
}

// The mean of `light_at` over a strip (DERIVED: the smoothstep's mean over 0..1 is 0.6).
fn mean_light(straw: StrawLanes, closed: f32) -> f32 {
    return mix(mix(straw.grey.w, 1.0, closed), 1.0, 0.6);
}

// Whether what `lot`, 0..1, stands for is pressed flat where soles have covered `trodden` of the ground.
fn pressed(straw: StrawLanes, trodden: f32, lot: f32) -> bool {
    return trodden > mix(straw.chance.z, straw.chance.w, lot);
}
