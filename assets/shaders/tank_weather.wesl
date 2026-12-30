// What sun, rain and its crew leave on a tank's paint, over its number and under what wears, strikes or
// dirties it: each plate has its tone, it fades, takes on grime, holds dirt in its seams, pales along its edges,
// streaks where water runs down, and is stained by soot, fuel and rust. All of it is read where the part rests
// on its tank, so it moves with the part and knows which way is up. Design:
// `.agents/docs/design/tank-surfaces.md`.
//
// The bare numbers here are TASTE, judged by eye on both tanks; one that is not says so. How much of each
// a tank has is `Weather`'s. Whatever makes a paint lighter stops at 1: none gives back more light than it
// gets.

import super::surface_noise::grain_at;
import super::tank_dirt::Face;
import super::tank_edges::Plate;
import super::tank_places::{steepness, Stained};

// How much of each a tank has, 0..1 (`src/tank_surface/weather.rs`).
struct Weather {
    // The colour of the soil in its grime, linear.
    soil: vec3<f32>,
    fading: f32,
    grime: f32,
    streaks: f32,
    pale_edges: f32,
    plate_tones: f32,
    wash: f32,
    stains: f32,
}

// Where a point of the paint rests, in the frame of the hull or of the turret it rides, m.
struct Rests {
    at: vec3<f32>,
    // The way it faces.
    normal: vec3<f32>,
    // The box its part fills there.
    low: vec3<f32>,
    high: vec3<f32>,
    plate: Plate,
    // Whether it goes round with a wheel, and so has met every side of its turn.
    turns: bool,
    // How much of the sky it sees, 0..1.
    open: f32,
    // Metres to the nearest sharp edge of its part, `REACH` for none, and how often a hand or a boot is on
    // the part, 0..1.
    edge: f32,
    handled: f32,
    // Metres to the nearest seam, or as far as its texture tells.
    seam: f32,
    stained: Stained,
}

// The noise the paint breaks up by, one read each, −1..1: over a metre, over a hand and over a fingertip.
struct Spots {
    broad: f32,
    middle: f32,
    fine: f32,
}

// Repeats of the fine spots a metre.
const FINE: f32 = 26.0;

// What a wheel sees of the sky all round its turn. MEASURED on the outer faces of both tanks' wheels: 0.29
// and 0.46 on average.
const TURNING_OPEN: f32 = 0.36;

// The pixel up to which a pale edge or a dark seam is drawn whole, and the one from which it is gone, m:
// thinner lines would flicker.
const LINES_WHOLE: f32 = 0.03;
const LINES_GONE: f32 = 0.06;

// `level` is `noise_level`'s.
fn spots_at(at: vec3<f32>, level: f32) -> Spots {
    return Spots(
        grain_at(at, 1.3, 1.3, 9.0, level).w,
        grain_at(at, 5.5, 5.5, 10.0, level).w,
        grain_at(at, FINE, FINE, 11.0, level).w,
    );
}

fn grey_of(colour: vec3<f32>) -> vec3<f32> {
    return vec3(dot(colour, vec3(0.2126, 0.7152, 0.0722)));
}

// `painted`, a face as it left the works, after its time outdoors. `px` is the pixel's size in metres.
fn weathered(painted: Face, much: Weather, rests: Rests, spots: Spots, px: f32, level: f32) -> Face {
    var out = painted;
    let n = rests.normal;
    // DERIVED: a face of a wheel looks up for a third of its turn.
    let up = select(n.y, 0.32 * length(n.yz), rests.turns);
    // How deep in a hollow or a corner it lies: what it has lost of its sky, of which a wall and an underside
    // are let off a part.
    let nook = saturate(1.0 - rests.open / max(0.5 + 0.5 * select(n.y, 0.0, rests.turns), 0.12));

    // Plates: no two were painted at one time, from one distance, out of one tin. Each has its own tone,
    // bleaches from its upper edge down and darkens from its lower edge up; what faces the sky has had most
    // sun, and fittings are handled clean. Lighter is chalkier too, and darker browner.
    if !rests.turns {
        let wall = 1.0 - smoothstep(0.55, 0.9, abs(n.y));
        let tall = rests.plate.high - rests.plate.low;
        let rise = saturate((rests.at.y - rests.plate.low) / max(tall, 0.02)) + 0.10 * spots.broad;
        let bleached = wall * smoothstep(0.06, 0.35, tall)
            * (smoothstep(0.35, 1.0, rise) - 0.9 * (1.0 - smoothstep(0.0, 0.65, rise)));
        let sunny = smoothstep(0.35, 0.95, n.y) - 0.35 * wall - 0.6 * (1.0 - smoothstep(-0.8, -0.2, n.y));
        // In stops.
        let light = much.plate_tones * (0.34 * rests.plate.tone + 0.70 * bleached + 0.84 * sunny
            + select(0.0, 0.31, rests.plate.size < 0.0));
        out.albedo = mix(out.albedo, grey_of(out.albedo) * vec3(1.06, 1.0, 0.80), 0.32 * saturate(light));
        out.albedo = min(
            out.albedo * exp2(light) * mix(vec3(1.0), vec3(1.04, 0.99, 0.90), saturate(-light)), vec3(1.0));
    }
    // A large plate has less going on than a small one.
    let calm = 1.0 - 0.6 * smoothstep(0.3, 2.0, rests.plate.size);

    // Fading: the sun takes the paint's colour and its shine, most where it faces the open sky.
    let fades = much.fading * saturate(
        (0.34 + 0.66 * smoothstep(-0.05, 0.95, up)) * (0.35 + 0.65 * smoothstep(0.1, 0.8, rests.open))
        * (1.0 + 0.50 * spots.broad + 0.30 * calm * spots.middle)) * (1.0 - 0.6 * rests.stained.trodden);
    out.albedo = mix(out.albedo, grey_of(out.albedo) * vec3(1.02, 1.0, 0.90), 0.50 * fades);
    out.albedo = mix(out.albedo, vec3(0.355, 0.335, 0.265), 0.17 * fades);
    out.roughness = mix(out.roughness, 0.97, 0.8 * fades);

    // Grime: soil rubbed into the paint, thinly all over, more on what lies flat, most in the hollows.
    let hollow = smoothstep(0.05, 0.50, nook);
    let film = much.grime
        * (0.13 + 0.30 * smoothstep(0.60, 0.98, up) * saturate(0.65 + 0.9 * spots.broad) + 1.35 * hollow)
        * (1.0 + 0.45 * spots.broad + calm * (0.35 * spots.middle + 0.30 * spots.fine))
        * (1.0 - 0.7 * rests.stained.trodden);
    let hides = 1.0 - exp(-1.4 * max(film, 0.0));
    out.albedo = mix(out.albedo, much.soil * mix(0.62, 0.30, hollow), hides);
    out.roughness = mix(out.roughness, 0.94, hides);

    if rests.turns {
        return out;
    }

    let lines = 1.0 - smoothstep(LINES_WHOLE, LINES_GONE, px);

    // Seams: rain and wiping leave dirt where two parts meet, dark in the corner and thinner beside it.
    let deep = rests.seam / clamp(0.8 * px, 0.010, 0.016);
    let gathered = (0.72 * exp(-deep * deep) + 0.28 * (1.0 - smoothstep(0.008, 0.030, rests.seam)))
        * saturate(0.90 + 0.40 * spots.middle + 0.35 * spots.fine);
    let washes = much.wash * gathered * min(1.0, 0.026 / max(px, 1e-4)) * (1.0 - 0.6 * rests.stained.trodden) * lines;
    out.albedo = mix(out.albedo, much.soil * vec3(0.13, 0.12, 0.11), 0.96 * washes);
    out.roughness = mix(out.roughness, 0.9, washes);

    // Pale edges: along an edge paint is thin and dries first. The line is wider than a real one, or it
    // would be gone from a few metres off, and covers less of a pixel that outgrows it.
    let wide = clamp(0.8 * px, 0.004, 0.009);
    let line = (1.0 - smoothstep(0.6 * wide, 2.2 * wide, rests.edge + 0.004 * spots.fine))
        * saturate(0.75 + 0.5 * spots.middle + 0.3 * spots.fine);
    let pale = saturate(much.pale_edges * line * min(1.0, 0.016 / max(px, 1e-4))
        * (0.75 + 0.45 * max(rests.stained.trodden, smoothstep(0.3, 0.8, rests.handled))) * (0.55 + 0.45 * smoothstep(-0.3, 0.5, n.y))
        * select(1.0, 0.5, rests.plate.size < 0.0)) * lines;
    let dried = min(2.1 * mix(out.albedo, grey_of(out.albedo) * vec3(1.08, 1.0, 0.82), 0.5), vec3(1.0));
    out.albedo = mix(out.albedo, dried, pale);
    out.roughness = mix(out.roughness, 0.8, pale);

    // Streaks: rain carries what lies on top of a part down its sides, in threads of unlike length that
    // thin out as they fall. A low part has no wall for one to gather on, and drips only what stands on it.
    let runs = much.streaks * steepness(n);
    let tall = smoothstep(0.15, 0.55, rests.high.y - rests.low.y);
    if runs * max(tall, max(rests.stained.pale, rests.stained.dark)) > 0.0 {
        let upright = sqrt(max(1.0 - n.y * n.y, 0.0));
        let fallen = (rests.high.y - rests.at.y) / max(upright, 0.25);
        // Where the water came from, the same all the way down: the place across the way the wall faces, and
        // round a round part, as wide as its box, that way itself.
        let faces = normalize(n.xz);
        let half = 0.5 * (rests.high - rests.low);
        let off = rests.at.xz - (rests.low + half).xz;
        let across = rests.at.xz - faces * (dot(off, faces) - min(half.x, half.z));
        let start = vec3(across.x, rests.high.y, across.y);
        let gusts = grain_at(start, 1.7, 1.7, 14.0, level).w;
        let bands = grain_at(start, 6.5, 6.5, 15.0, level).w;
        let threads = grain_at(start, 24.0, 24.0, 16.0, level).w;
        let long = 0.18 + 0.75 * saturate(0.45 + 1.1 * gusts + 0.4 * bands);
        let thins = 0.45 * gusts - 0.55 * fallen / long;
        let ends = tall * (1.0 - smoothstep(0.35, 1.35, fallen / long));
        let soiled = max(ends * smoothstep(-0.05, 1.05, 0.80 * bands + 0.30 * threads + thins), 0.60 * rests.stained.pale);
        let washed = max(ends * smoothstep(0.05, 0.75, 0.75 * threads - 0.55 * bands + thins), 0.70 * rests.stained.dark);
        // They gather where something above lets the water go, and leave the stretches between alone.
        let gathers = runs * (0.25 + 0.75 * smoothstep(-0.10, 0.30, gusts));
        out.albedo = mix(out.albedo, much.soil * 1.10, 0.48 * gathers * soiled);
        out.albedo = mix(out.albedo, much.soil * vec3(0.27, 0.25, 0.23), 0.60 * gathers * washed);
        out.roughness = mix(out.roughness, 0.95, 0.6 * gathers * max(soiled, washed));
    }

    // Stains, each from its place: rust runs, fuel darkens and shines, soot covers all.
    let rust = much.stains * rests.stained.rust;
    let fuel = much.stains * rests.stained.fuel;
    let soot = much.stains * rests.stained.soot;
    out.albedo = mix(out.albedo, vec3(0.155, 0.062, 0.024) * (1.0 + 0.5 * spots.fine), 0.80 * rust);
    out.albedo = mix(out.albedo * (1.0 - 0.55 * fuel), vec3(0.013, 0.012, 0.011), 0.92 * soot);
    out.roughness = mix(mix(out.roughness, 0.95, soot), 0.30, 0.85 * fuel);
    return out;
}
