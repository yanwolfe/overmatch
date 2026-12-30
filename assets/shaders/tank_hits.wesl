// What rounds have left on a tank, the visual layer of the game's damage model: a hole, or a bowl, cut into
// the surface where its record says one was made, with the paint broken round it. `src/tank_surface/hits.rs`
// lays the table; `tank_surface.wesl` puts the wear under it and the dirt round it.
// Design: `.agents/docs/design/tank-surfaces.md`.
//
// The metal a mark moved is no mesh: the eye's ray is followed from the face to where it meets the bowl
// or the wall of the hole, in closed form. Where marks overlap the ray that goes deepest counts, so they
// cut each other.
//
// The bare numbers here are TASTE, judged by eye on both tanks, but for what keeps a division finite: the
// powers of ten and the least fall of the eye's ray, RESOLUTION, for no pixel shows what they change. What
// tells a hole from a bowl and a bounce from a stop is in `assets/vfx/hull_marks.ron`.

import constants::MATERIAL_BIND_GROUP;
import super::surface_noise::{grain_at, noise_at};
import super::tank_dirt::Face;
import super::tank_stripped::{PRIMER, STEEL};

// One mark. Lengths without a unit are in half calibres.
struct Hit {
    // Where the round met the face, in the rest frame of what moves with it, m, and half its calibre, m.
    at: vec3<f32>,
    radius: f32,
    // The way out of the face, and what makes this outline unlike the next.
    normal: vec3<f32>,
    seed: f32,
    // The shot's way across the face, and the sine of its angle to `normal`.
    along: vec3<f32>,
    slant: f32,
    // Half the mark's length along the shot and half its width; how deep the bowl is, 0 for a hole, which
    // goes on along the shot; how high the metal stands up round it.
    size: vec2<f32>,
    deep: f32,
    lip: f32,
    // The struck material, bare: its colour, linear, and what its roughness is multiplied by.
    bare: vec3<f32>,
    rough: f32,
    metallic: f32,
    // How far out the paint is broken, the mark's own size 1, and how much farther whatever the size, m.
    bared: f32,
    film: f32,
    // How far past its rim it throws metal and shakes dirt off.
    thrown: f32,
    // No farther than this from `at` does it change anything, m, and no farther off its face.
    reach: f32,
    lift: f32,
    // What it moves with, as `RestFrame` numbers it.
    mover: u32,
    // How far before the struck plane a surface is no longer that face, m.
    stands: f32,
}

const CELLS: u32 = 1024u;
const HITS: u32 = 50u;
// The edge of a cell, m.
const CELL: f32 = 0.25;

struct Marked {
    // For each place of the table, which of `hits` reach into the cells that share it, a bit each.
    cells: array<vec2<u32>, CELLS>,
    hits: array<Hit, HITS>,
}

// One a slot.
@group(MATERIAL_BIND_GROUP) @binding(110) var<storage, read> marked: array<Marked>;

fn place_of(mover: u32, cell: vec3<i32>) -> u32 {
    let at = bitcast<vec3<u32>>(cell);
    return ((at.x * 73856093u) ^ (at.y * 19349663u) ^ (at.z * 83492791u) ^ (mover * 2654435761u)) % CELLS;
}

// What the hits near a place have done to it.
struct Struck {
    // Whether there is any.
    touched: bool,
    // How far gone the paint is, how softly that ends (`stripped`), and the share of the pixel it holds.
    gone: f32,
    soft: f32,
    share: f32,
    // How much of the dirt is shaken off.
    swept: f32,
    // The slope of the metal standing up round a mark.
    raised: vec3<f32>,
    // The share of the pixel that shows metal a round has moved; the rest says what it looks like there.
    inside: f32,
    slope: vec3<f32>,
    colour: vec3<f32>,
    roughness: f32,
    metallic: f32,
    // How much of the sky and of the sun gets down to it.
    open: f32,
    sunlit: f32,
}

// The outline of a mark, 1 for an even one, on the way `way` from its middle. A hole is punched truer than
// a bowl is pressed.
fn outline(way: vec2<f32>, seed: f32, hole: bool) -> f32 {
    return 1.0 + select(1.0, 0.35, hole) * (
        0.13 * sin(1.7 * way.x + seed) * sin(1.4 * way.y + 1.7 * seed)
        + 0.045 * sin(2.6 * way.y + 2.2 * way.x + 3.0 * seed)
        + 0.012 * sin(7.0 * way.x - 5.0 * way.y + seed));
}

// The place `p` facing `n` on what is numbered `mover` of the tank in `slot`, seen from the way `to_eye`
// by a pixel `px` metres wide; all in the rest frame. `strays` is `RestFrame`'s, `level` `noise_level`'s.
fn struck_at(
    slot: u32, mover: u32, strays: f32, p: vec3<f32>, n: vec3<f32>, to_eye: vec3<f32>, px: f32, level: f32,
) -> Struck {
    var out: Struck;
    out.open = 1.0;
    out.sunlit = 1.0;
    let near = marked[slot].cells[place_of(mover, vec3<i32>(floor(p / CELL)))];
    if all(near == vec2(0u)) {
        return out;
    }
    let ragged = grain_at(p, 21.0, 21.0, 6.0, level).w;
    let half_px = 0.5 * px;
    // How far down the deepest ray went, m.
    var deepest = 0.0;
    for (var word = 0u; word < 2u; word++) {
        var left = near[word];
        while left != 0u {
            let nth = 32u * word + firstTrailingBit(left);
            left &= left - 1u;
            let away = p - marked[slot].hits[nth].at;
            let reach = marked[slot].hits[nth].reach;
            if marked[slot].hits[nth].mover != mover || dot(away, away) >= reach * reach {
                continue;
            }
            let hit = marked[slot].hits[nth];
            // The face it met, which may curve away from the struck plane or be drawn in a far shape, and
            // nothing that stands before it, lies behind it or turns away from it.
            let before = dot(away, hit.normal);
            let still = select(hit.lift, hit.stands, before > 0.0) + strays;
            let same = smoothstep(0.20, 0.45, dot(n, hit.normal))
                * (1.0 - smoothstep(0.7 * still, still, abs(before)))
                * (1.0 - smoothstep(0.85 * reach, reach, length(away)));
            if same <= 0.0 {
                continue;
            }
            out.touched = true;
            let hole = hit.deep == 0.0;
            // 0 for a shot straight in, near 1 for one that glances.
            let flat = hit.slant * hit.slant * hit.slant * hit.slant;
            let across = cross(hit.normal, hit.along);
            let even = vec2(dot(away, hit.along), dot(away, across)) / (hit.radius * hit.size);
            let off = max(length(even), 1e-4);
            let way = even / off;
            let uneven = outline(way, hit.seed, hole);
            // The place with the rim at 1, and in metres from the middle, the rim and past the rim.
            let place = even * uneven;
            let r = off * uneven;
            let rim = hit.radius * length(way * hit.size) / uneven;
            let past = r * rim - rim;

            // Finer than this it is lost between the pixels.
            let distant = 1.0 - smoothstep(0.1, 0.5, px / rim);

            // Paint is a film and breaks by its own thickness past the moved metal, along a ragged line.
            let broken = rim * hit.bared + hit.film;
            let line = r * rim + 0.35 * ragged * rim * smoothstep(0.9, 1.3, r);
            let blur = min(half_px / broken, 1.0);
            var gone = saturate(PRIMER + (STEEL - PRIMER) * (1.0 - line / broken) / (0.16 + blur));
            // A flat shot throws its metal ahead of itself, a square one all round.
            let ahead = mix(1.0, 0.1 + 0.9 * smoothstep(0.55, 0.98, way.x), flat);
            let flung = max(hit.radius * hit.thrown * ahead, 1e-4);
            if past > 0.0 && past < flung {
                let streak = noise_at(vec3(0.9 * way, 0.11 * hit.seed), 1.0).w
                    + 0.7 * noise_at(vec3(3.1 * way, 0.23 * hit.seed), 2.0).w;
                let far = flung * (0.1 + 0.9 * saturate(streak + 0.15));
                gone = max(gone, 0.95 * distant * smoothstep(mix(0.30, 0.10, flat), 0.75, streak)
                    * (1.0 - smoothstep(0.3 * far, far, past))
                    * smoothstep(-0.25, 0.35, ragged + 0.5 * (1.6 - r)));
            }
            if gone * same > out.gone {
                out.gone = gone * same;
                out.soft = 0.05 + 0.20 * blur;
                // Smaller than the pixel, it holds no more of it than its own size.
                out.share = min(1.0, (broken * broken) / (half_px * half_px));
            }
            out.swept = max(out.swept, same * (1.0 - smoothstep(0.3, 1.0, past / max(flung, 1.5 * hit.radius))));

            // The metal pushed up round it, higher where the shot was going.
            if r >= 1.0 {
                let w = (r - 1.0) / 0.30;
                let high = hit.lip * max(1.0 + hit.slant * mix(0.5, 1.3, flat) * way.x, 0.08);
                let climb = hit.along * (way.x / hit.size.x) + across * (way.y / hit.size.y);
                out.raised -= climb * (uneven * 2.0 * w / 0.30 * high * exp(-w * w) * distant * same);
            }

            let inside = same * (1.0 - smoothstep(max(rim - half_px, 0.0), rim + half_px, r * rim))
                * min(1.0, (rim * rim) / (half_px * half_px));
            if inside <= 0.0 {
                continue;
            }
            // The eye's ray from the face on: along the shot, across it and out of the plate.
            let ray = -vec3(dot(to_eye, hit.along), dot(to_eye, across), max(dot(to_eye, hit.normal), 0.05));
            var run = 0.0;
            var slope = vec3(0.0);
            var open = 1.0;
            var sunlit = 1.0;
            if hole {
                // A round tube, leaning so far that its mouth is the outline.
                let down = min(hit.size.y / hit.size.x, 1.0);
                let axis = vec3(sqrt(1.0 - down * down), 0.0, -down);
                let mouth = vec3(place * hit.size, 0.0);
                let beside = mouth - axis * dot(mouth, axis);
                let slides = ray - axis * dot(ray, axis);
                let a = dot(slides, slides) + 1e-6;
                let b = dot(beside, slides);
                let c = min(dot(beside, beside) - hit.size.y * hit.size.y, 0.0);
                run = (sqrt(b * b - a * c) - b) / a;
                let wall = (beside + slides * run) / hit.size.y;
                slope = 2.6 * (hit.along * wall.x + across * wall.y);
                // Light falls in from the mouth alone: only the wall just under it is seen.
                open = exp(-5.0 * max(dot(mouth + ray * run, axis), 0.0));
                sunlit = open;
            } else {
                // A paraboloid, deeper on the side the shot was going to.
                let stride = ray.xy * uneven / hit.size;
                let a = hit.deep * dot(stride, stride);
                let b = 2.0 * hit.deep * dot(place, stride) - ray.z;
                let c = hit.deep * max(1.0 - r * r, 0.0);
                // Over the near rim `b` is below 0: each form of the root is 0/0 where the other holds.
                let root = sqrt(b * b + 4.0 * a * c);
                if b < 0.0 {
                    run = (root - b) / (2.0 * a);
                } else {
                    run = 2.0 * c / max(b + root, 1e-3);
                }
                let met = place + stride * run;
                let under = 1.0 - dot(met, met);
                let leans = hit.slant * mix(0.25, 0.55, flat);
                let deeper = 1.0 + leans * met.x;
                slope = hit.deep * (hit.along * ((2.0 * met.x * deeper - under * leans) / hit.size.x)
                    + across * (2.0 * met.y * deeper / hit.size.y));
                open = mix(1.0, 0.55, saturate(under));
            }
            if run * hit.radius >= deepest {
                deepest = run * hit.radius;
                out.slope = slope * distant;
                out.open = open;
                out.sunlit = sunlit;
                // Torn along the shot, scorched at the rim.
                let seen = away - to_eye * deepest;
                let tears = vec3(0.55 * dot(seen, across), 0.05 * dot(seen, hit.along), 0.0) / hit.radius;
                let torn = noise_at(tears + vec3(0.0, 0.0, 0.07 * hit.seed), level + log2(0.55 / hit.radius)).w;
                let fine = grain_at(p - to_eye * deepest, 60.0, 60.0, 7.0, level).w;
                let scorched = 0.55 * exp(-100.0 * (r - 1.02) * (r - 1.02));
                out.colour = hit.bare * 0.7 * (1.0 - 0.45 * saturate(0.35 - 0.8 * torn + 0.3 * fine))
                    * mix(vec3(1.0), vec3(0.55, 0.40, 0.26), scorched)
                    // The wall of a hole is burnt as it goes in, so its near edge meets the plate dark.
                    * select(1.0, open, hole);
                out.roughness = saturate(hit.rough * (0.50 + 0.12 * fine));
                out.metallic = hit.metallic;
            }
            out.inside = max(out.inside, inside);
        }
    }
    return out;
}

// `slope` without what of it runs along the normal `n`.
fn along_the_face(slope: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    return slope - n * dot(slope, n);
}

// `face`, dirt and all, whose plate faces `n`, with the metal the rounds have moved.
fn opened(face: Face, n: vec3<f32>, struck: Struck) -> Face {
    var out = face;
    let raised = normalize(face.normal - along_the_face(struck.raised, face.normal));
    let cut = normalize(n - along_the_face(struck.slope, n));
    out.albedo = mix(face.albedo, struck.colour, struck.inside);
    out.roughness = mix(face.roughness, struck.roughness, struck.inside);
    out.metallic = mix(face.metallic, struck.metallic, struck.inside);
    out.reflectance = mix(face.reflectance, vec3(0.5), struck.inside);
    out.normal = normalize(mix(raised, cut, struck.inside));
    return out;
}
