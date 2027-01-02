import super::construction_bindings::surface;
import super::construction_twigs::chance;
import super::noise::noise_at;

// Where a construction's matter gives, and what it looks like there. A law says how far a break reaches, as
// a smooth stretch; the matter ends at what it is laid of: a wall at the joints of its bricks, now and then
// through one, wood in splinters along its grain. So whoever draws a break, whatever made it, asks `given` where a
// row of the matter ends, `edge_at` how that end runs over the row, and `torn_at` what shows of it, and every player
// sees the same.

// What a chunk is laid of, as the hole table holds it (`construction::view::laid`), places in metres of the
// mesh's own frame.
struct Laid {
    // Its axes, unit, and what is added to a place along each: along the run of its units or its grain; up from a
    // bed joint, or across the grain; and in from its face, or across both.
    run: vec4<f32>,
    up: vec4<f32>,
    into: vec4<f32>,
    // A head, a course and a leaf, each with its joint, m, and by how much of a head each course is shifted. 0 in
    // matter laid of no units.
    head_m: f32,
    course_m: f32,
    leaf_m: f32,
    stagger: f32,
    // Its exposed linear colour, and every how many courses one is of headers, a head long where the others' units
    // are two.
    core: vec3<f32>,
    headers_every: f32,
}

// The records a `Laid` takes in the table.
const LAID_RECORDS: u32 = 5u;

// The place of `p` in what it is laid of: along, up and in, m.
fn place_of(laid: Laid, p: vec3<f32>) -> vec3<f32> {
    return vec3(
        dot(laid.run.xyz, p) + laid.run.w,
        dot(laid.up.xyz, p) + laid.up.w,
        dot(laid.into.xyz, p) + laid.into.w);
}

// A way of the mesh's frame, along the same axes.
fn way_of(laid: Laid, d: vec3<f32>) -> vec3<f32> {
    return vec3(dot(laid.run.xyz, d), dot(laid.up.xyz, d), dot(laid.into.xyz, d));
}

fn of_units(laid: Laid) -> bool {
    return laid.head_m > 0.0;
}

// How high and deep a row of it is, m: a course and a leaf, or a splinter.
fn row_size(laid: Laid) -> vec2<f32> {
    return select(surface.splinter_m, vec2(laid.course_m, laid.leaf_m), of_units(laid));
}

// The length of a unit of `course`, and by how much its joints lie back from whole lengths, m.
fn unit_of(laid: Laid, course: i32) -> vec2<f32> {
    let headers = course % i32(laid.headers_every) == 0;
    return vec2(
        laid.head_m * select(2.0, 1.0, headers),
        laid.head_m * laid.stagger * f32(course));
}

// What gives of a row, along it, m: nothing where it does not begin before it ends.
struct Given {
    ends: vec2<f32>,
    // How far each end is broken off unevenly, m.
    uneven: vec2<f32>,
}

// What gives of `row` where a break reaches from `reach.x` to `reach.y` along it. On average as much as it
// reaches, and nowhere more than half a unit off it.
fn given(laid: Laid, row: vec2<i32>, reach: vec2<f32>) -> Given {
    if of_units(laid) {
        let drawn = vec2(
            chance(vec2(2 * row.x, row.y)),
            chance(vec2(2 * row.x + 1, row.y)));
        let unit = unit_of(laid, row.x);
        let joint = round((reach + unit.y) / unit.x) * unit.x - unit.y;
        let broke = drawn < vec2(surface.broken_share);
        return Given(select(joint, reach, broke), select(vec2(surface.chipped_m), vec2(surface.broken_m), broke));
    }
    // A splinter tears as far through all its depth, and those beside each other hold together.
    let stave = i32(floor(f32(row.x) / 4.0));
    let drawn = vec2(chance(vec2(2 * row.x, 0)), chance(vec2(2 * row.x + 1, 0)));
    let held = vec2(chance(vec2(2 * stave, 1)), chance(vec2(2 * stave + 1, 1)));
    let strays = min(surface.splinter_strays * (reach.y - reach.x), surface.splinter_strays_m);
    return Given(reach + strays * (drawn + held - 1.0), vec2(0.5 * strays));
}

// Where the two ends of a row that gave lie `at` a place across it, m up and in, along the row.
fn edge_at(laid: Laid, gave: Given, at: vec2<f32>) -> vec2<f32> {
    if of_units(laid) {
        // Two sizes of chips, each end its own.
        let coarse = at / (0.5 * laid.course_m);
        let fine = at / (0.15 * laid.course_m);
        let begins = noise_at(coarse + 31.7 * gave.ends.x).x + 0.4 * noise_at(fine + gave.ends.x).x;
        let stops = noise_at(coarse + 31.7 * gave.ends.y).x + 0.4 * noise_at(fine + gave.ends.y).x;
        return gave.ends + gave.uneven * vec2(begins, stops);
    }
    // A splinter runs out to a point in its middle.
    let off = abs(2.0 * fract(at.x / surface.splinter_m.x) - 1.0);
    return gave.ends + gave.uneven * vec2(0.5 - off, off - 0.5);
}

// A place among the strips that wood tears in, ever one noise apart: as long as its fibres, and three of them wide.
fn strips_at(at: vec3<f32>) -> vec2<f32> {
    return vec2(at.x / surface.fibre_run_m, (at.y + at.z) / (3.0 * surface.fibre_m));
}

// Whether a grained face is torn off `at` a place of it `struck` beside a break (`HoleHit`): in strips along its
// grain, bark and weathered wood with the splinters under them.
fn stripped(laid: Laid, at: vec3<f32>, struck: f32) -> bool {
    if of_units(laid) || struck > surface.stripped {
        return false;
    }
    let strips = strips_at(at);
    let wide = noise_at(strips).x;
    let fine = noise_at(strips * vec2(2.0, 3.0) + 5.1).x;
    return struck < surface.stripped * (0.5 + 0.35 * wide + 0.25 * fine);
}

// `place` along the two axes that a side facing `way` runs along: the run or, on an end, the depth first.
fn on_side(place: vec3<f32>, way: vec3<f32>) -> vec2<f32> {
    let side = abs(way);
    return select(select(place.xy, place.xz, side.y > side.z), place.zy, side.x > max(side.y, side.z));
}

// How a bared side facing `way` leans at `place`, to one unit along `way`: mortar tears off in lumps.
fn lumps_on(place: vec3<f32>, way: vec3<f32>) -> vec3<f32> {
    let side = abs(way);
    let at = on_side(place, way);
    let sizes = surface.grains_per_m;
    let lean = -surface.bed_steep * (noise_at(at * sizes.x).yz + noise_at(at * sizes.y + 3.1).yz);
    let level = select(vec3(lean, 0.0), vec3(lean.x, 0.0, lean.y), side.y > side.z);
    return select(level, vec3(0.0, lean.y, lean.x), side.x > max(side.y, side.z));
}

// What the light of a bared side is multiplied by `at` a place on it: grained in three sizes, each until a pixel,
// `footprint` m wide, spans it.
fn grained(at: vec2<f32>, footprint: f32) -> f32 {
    let sizes = surface.grains_per_m;
    let shown = 1.0 - smoothstep(vec3(0.25), vec3(0.75), footprint * sizes);
    let grains = vec3(noise_at(at * sizes.x).x, noise_at(at * sizes.y + 7.7).x, noise_at(at * sizes.z + 17.0).x);
    return max(1.0 + dot(surface.grains * shown, grains), 0.0);
}

// How matter shows where it gave.
struct Torn {
    // The place on the picture of its own face to show, m along the run and up.
    picture: vec2<f32>,
    // The shares of it that are fresh core, and under mortar.
    core: f32,
    mortar: f32,
    // What its light is multiplied by: no two units were fired alike.
    light: f32,
    // And that of its core and its mortar, of which there is no picture.
    grain: f32,
}

// The share of a bared joint that mortar still covers `at` a place along it, m: in patches as large as a unit is
// high, which crumble at their edges.
fn bedded_at(laid: Laid, at: vec2<f32>) -> f32 {
    let patches = noise_at(at / laid.course_m).x + 0.35 * noise_at(at / (0.2 * laid.course_m) + 3.1).x;
    return smoothstep(-0.35, 0.35, patches + 2.0 * surface.bedded_share - 1.0);
}

// What shows at `place`, on a side of the matter that faces `way`, both along its axes. `crushed` where a
// round or a burst ground it, which leaves no face of a unit. `joint_m` is how wide its joints are, and a pixel
// spans `footprint` m. For matter laid of units.
fn torn_at(laid: Laid, place: vec3<f32>, way: vec3<f32>, crushed: bool, joint_m: f32, footprint: f32) -> Torn {
    // A hair inside the unit that faces here.
    let inside = place - 1e-3 * way;
    let course = i32(floor(inside.y / laid.course_m));
    let leaf = i32(floor(inside.z / laid.leaf_m));
    let unit = unit_of(laid, course);
    let nth = floor((inside.x + unit.y) / unit.x);
    let size = vec3(unit.x, laid.course_m, laid.leaf_m);
    let middle = vec3((nth + 0.5) * unit.x - unit.y, (f32(course) + 0.5) * size.y, (f32(leaf) + 0.5) * size.z);
    let off = place - middle;
    let own = chance(vec2(i32(nth) * 31 + leaf, course));

    var torn: Torn;
    torn.light = mix(1.0 - surface.unit_apart, 1.0 + surface.unit_apart, own);
    // How far it lies from the nearest joint of each kind, m.
    let from_joint = 0.5 * size - abs(off);
    let blur = max(footprint, 1e-4);
    let at_joint = 1.0 - smoothstep(vec3(0.5 * joint_m - blur), vec3(0.5 * joint_m + blur), from_joint);
    let side = abs(way);
    let at = on_side(place, way);
    torn.grain = grained(at, footprint);
    // What is left of its bed on a unit that came out whole.
    let bedded = bedded_at(laid, at + own);
    if crushed {
        torn.picture = middle.xy + 0.5 * off.zy;
        torn.core = 1.0;
        // A joint shows where the break crosses it, and no line of it where the break runs along it.
        let across = at_joint * (1.0 - side * side);
        torn.mortar = max(across.x, max(across.y, across.z));
    } else if side.x > side.y && side.x > side.z {
        // An end: of a whole unit at its joint, else where it broke.
        torn.picture = middle.xy + vec2(0.9 * off.z, off.y);
        torn.core = smoothstep(0.0, 0.5 * joint_m, from_joint.x - 0.5 * joint_m);
        torn.mortar = max(at_joint.y, (1.0 - torn.core) * bedded);
    } else if side.y > side.z {
        torn.picture = middle.xy + vec2(off.x, off.z * 0.8 * laid.course_m / laid.leaf_m);
        torn.core = 0.0;
        torn.mortar = max(at_joint.x, bedded);
    } else {
        torn.picture = place.xy;
        torn.core = 0.0;
        torn.mortar = bedded;
    }
    return torn;
}
