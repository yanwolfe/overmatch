// The straw that the ground wears where no tufts stand: past their reach, and in the whole of a view that
// draws none, as the sight's. `terrain_blend.wesl` lays both of this file's laws over its ground.

import super::straw::{
    StrawLanes, chance, clear_at, ending, hidden, light_at, mean_light, metres_along, picture_tone, pressed,
    standing, strip_albedo, strip_width,
};

// What a view meets on its way down to a place of the ground.
struct Sighting {
    // The place, world, and the way from it to the eye, a unit vector.
    at: vec3<f32>,
    eye: vec3<f32>,
    // The normal of the ground's own plane.
    up: vec3<f32>,
    // The metres to the eye, and those the picture is high there.
    off: f32,
    picture_m: f32,
}

// THE CLOSING. The straw that is thinned out still hides the ground it stood on, more of it the flatter one
// looks. rgb: the mean albedo of what does, a: the share of the ground it hides. `spot` is the map's picture
// of the straw there.
fn closing(straw: StrawLanes, spot: vec4<f32>, seen: Sighting) -> vec4<f32> {
    let along = metres_along(seen.eye, seen.up);
    let tall = 1.0 - straw.strip.w * standing(straw.tall, seen.off);
    let short = 1.0 - straw.strip.w * standing(straw.short, seen.off);
    let open = (1.0 - hidden(straw, straw.full.x * spot.r * tall, straw.full.y * spot.g, along))
        * (1.0 - hidden(straw, straw.full.z * spot.a * short, straw.full.w, along));
    let albedo = strip_albedo(straw, picture_tone(spot.b), 0.5) * mean_light(straw, 1.0 - open);
    return vec4(albedo, 1.0 - open);
}

// Resolution: metres a side of the squares a line of sight is followed through. The tall straw of each stands
// in one row across the view, so that a square costs one look at the map's picture.
const ROW_M: f32 = 2.0;
// Resolution: the most squares, and the metres they are looked for in.
const ROWS: u32 = 8u;
const WAY_M: f32 = 10.0;
// Resolution: how far the feet of a row are strewn along the view, and how far its middle is moved, in
// squares: as far as hides that they are rows, and no farther than the next square.
const STREWN: f32 = 0.85;
const MOVED: f32 = 0.3;
// Resolution: the share of the numbers of chance over which a strip grows up, so that none springs up.
const GROWS_IN: f32 = 0.3;
// Resolution: a strip's outline in its column, which it may not leave: how far its tip may stand beside its
// foot, in columns, half its width at the foot and at the tip, and from which share of its height and of
// that half width on its edge is soft.
const TILTS: f32 = 0.6;
const HALF_WIDTHS: vec2<f32> = vec2(0.5, 0.3);
const SOFT_FROM: vec2<f32> = vec2(0.86, 0.62);
// Resolution: how many times as tall as it is drawn wide the straw of a place stands where its strips begin to show,
// and where they show whole. Far off a strip is a few pixels wide at the least, and one no taller is a dot: there
// `closing` alone tells of the straw.
const UPRIGHT: vec2<f32> = vec2(1.0, 3.0);
// Resolution: the share of the view hidden at which what stands behind is not looked for.
const ENOUGH: f32 = 0.95;
// Resolution: the level of the picture whose spots, 8 to a side in one, tell whether anything grows near.
const NEAR_LEVEL: f32 = 3.0;

// THE PAINTED STRAW: what tall straw a line of sight meets on its way down to the ground, where the tufts
// themselves have given way. rgb: its albedo, times a: the share of the view it hides. `picture` is the map's
// picture of the straw and `soles` the prints' world layer; world XZ is `map.xy * xz + map.zw` in each.
fn painted_straw(
    straw: StrawLanes,
    picture: texture_2d<f32>,
    picture_map: vec4<f32>,
    soles: texture_2d<f32>,
    soles_map: vec4<f32>,
    clamped: sampler,
    seen: Sighting,
) -> vec4<f32> {
    let gone = 1.0 - straw.strip.w * (1.0 - ending(straw.tall, seen.off));
    let width = strip_width(straw, seen.picture_m);
    if gone <= 0.0 || straw.full.y <= UPRIGHT.x * width {
        return vec4(0.0);
    }
    // Toward the eye the line of sight rises 1 m in each `along` metres.
    let p = seen.at.xz;
    let along = max(metres_along(seen.eye, seen.up), 1e-3);
    let level = seen.eye.xz - seen.up.xz * dot(seen.eye, seen.up);
    let toward = level / max(length(level), 1e-4);
    let across = vec2(-toward.y, toward.x);
    let tallest = straw.full.y * straw.foot.w;
    let way = min(tallest * along, WAY_M);
    let near = textureSampleLevel(picture, clamped,
        (p + 0.5 * way * toward) * picture_map.xy + picture_map.zw, NEAR_LEVEL).r;
    if near <= 0.0 {
        return vec4(0.0);
    }

    let strewn = STREWN * ROW_M;
    // From the eye's side, so that what is nearer hides what is farther. A row reaches `strewn` past its square.
    let far = way + 0.5 * strewn;
    let start = (p + far * toward) / ROW_M;
    let each = ROW_M / max(abs(toward), vec2(1e-4));
    let onward = -vec2<i32>(sign(toward));
    var square = vec2<i32>(floor(start));
    var next = mix(floor(start) + 1.0 - start, start - floor(start), step(vec2(0.0), toward)) * each;
    var painted = vec4(0.0);
    for (var row = 0u; row < ROWS; row++) {
        let seed = (bitcast<u32>(square.x) * 73856093u) ^ (bitcast<u32>(square.y) * 19349663u);
        let moved = MOVED * (vec2(chance(seed), chance(seed + 1u)) - 0.5);
        let middle = (vec2<f32>(square) + 0.5 + moved) * ROW_M;
        let ahead = dot(middle - p, toward);
        let rises = max(ahead, 0.0) / along;
        // A row leans as far as a tuft as a whole does, at 1 m of height.
        let sway = (straw.lean.z + straw.lean.w) * (2.0 * chance(seed + 2u) - 1.0) * rises * rises;
        // Which strip of the row, and where on it.
        let beside = (dot(p - middle, across) - sway) / width + ROW_M * chance(seed + 3u) / width;
        let strip = floor(beside);
        let own = seed + 7u * bitcast<u32>(i32(strip)) + 4u;
        let foot_at = ahead + strewn * (chance(own) - 0.5);
        let height_at = foot_at / along;
        if height_at > 0.0 && height_at < tallest {
            let foot = p + foot_at * toward;
            let spot = textureSampleLevel(picture, clamped, foot * picture_map.xy + picture_map.zw, 0.0);
            let trodden = textureSampleLevel(soles, clamped, foot * soles_map.xy + soles_map.zw, 0.0).r;
            let thick = straw.full.x * spot.r;
            let place_m = straw.full.y * spot.g;
            // Where few tufts grow the row has gaps, and as the tufts give way its strips grow up.
            let row_share = saturate(thick * straw.strip.z * ROW_M) * gone;
            let stands = saturate((row_share * (1.0 + GROWS_IN) - chance(own + 1u)) / GROWS_IN);
            let height = place_m * mix(straw.foot.z, straw.foot.w, chance(own + 2u)) * stands;
            if height_at < height && !pressed(straw, trodden, chance(own + 3u)) {
                let up = height_at / height;
                let lean = TILTS * (chance(own + 4u) - 0.5) * up;
                let off_middle = abs(beside - strip - 0.5 - lean) / mix(HALF_WIDTHS.x, HALF_WIDTHS.y, up);
                let cover = (1.0 - smoothstep(SOFT_FROM.x, 1.0, up))
                    * (1.0 - smoothstep(SOFT_FROM.y, 1.0, off_middle))
                    * smoothstep(UPRIGHT.x, UPRIGHT.y, place_m / width);
                let light = light_at(straw, clear_at(straw, up), hidden(straw, thick, place_m, along));
                let albedo = strip_albedo(straw, picture_tone(spot.b), chance(own + 5u)) * light;
                painted += (1.0 - painted.a) * cover * vec4(albedo, 1.0);
                if painted.a > ENOUGH {
                    break;
                }
            }
        }
        if min(next.x, next.y) > far + 0.5 * strewn {
            break;
        }
        if next.x < next.y {
            next.x += each.x;
            square.x += onward.x;
        } else {
            next.y += each.y;
            square.y += onward.y;
        }
    }
    return painted;
}
