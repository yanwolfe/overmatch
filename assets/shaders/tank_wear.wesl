// Where hands and boots have worn a tank's paint: first smooth, then off its edges in flakes. Design:
// `.agents/docs/design/tank-surfaces.md`. The bare numbers here are TASTE, judged by eye on both tanks.

import super::surface_noise::{grain_at, lost};
import super::tank_edges::REACH;
import super::tank_stripped::{PRIMER, STEEL};

// Repeats of the flakes a metre: the largest are two centimetres wide, which the driver's camera still sees.
const FLAKES: f32 = 14.0;
// The pixel from which wear has melted into the paint, and the one up to which all of it is drawn, m.
const MELTED: f32 = 0.020;
const DRAWN: f32 = 0.008;

// How far gone the paint is (`stripped`) and how softly it ends, at `at` in the part's rest frame, `gap`
// metres from its nearest sharp edge. `used`: how often hands are there times `worn`, how worn the tank
// is. `level` is `noise_level`'s.
fn worn_off(used: f32, worn: f32, gap: f32, at: vec3<f32>, level: f32) -> vec2<f32> {
    // The edge, wider on an older tank, and nothing of it left where the lists end.
    let wide = 0.006 + 0.007 * worn;
    let last = exp(-REACH / wide);
    let rim = (exp(-gap / wide) - last) / (1.0 - last);
    let broad = grain_at(at, 8.0, 8.0, 6.0, level).w;
    let fine = grain_at(at, FLAKES, FLAKES, 5.0, level).w;
    // Flakes: paint comes off whole where this passes 0, nearly all along the edges, and in the middle of a
    // large one down to steel.
    let much = sqrt(used);
    let flake = 0.72 * fine + 0.28 * broad - 1.03 + 0.61 * much + rim * (0.42 + 0.25 * much);
    let deep = 0.03 + 0.20 * smoothstep(0.0, 0.35, broad);
    let rubbed = 0.44 * saturate(1.5 * used * (0.75 + 0.55 * rim));
    // `PRIMER` where a flake begins, `STEEL` at `deep`.
    let gone = max(rubbed, PRIMER + (STEEL - PRIMER) * flake / deep);
    // A pixel wider than a flake sees the average of many.
    return vec2(min(gone, 1.0), 0.05 + 0.2 * lost(level + log2(FLAKES)));
}
