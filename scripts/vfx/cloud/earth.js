// What is poured in for the film of a burst on earth: a kilogram of filler goes off in soft wet ground.
// Metres, seconds, thousands of kelvin. A number is a taste, found by eye on the page the look was
// settled on, unless it says otherwise.

import { thrown } from "./clods.js";

/// Resolution: a cell small enough for a cloud a third as high as wide.
export const CELLS = [208, 96, 208];
export const CELL_M = 0.085;
const FOOT = [8.84, 0.15, 8.84];
/// The ground: the floor of the box, all of it, and as good as without an end.
export const FACE = { down: [0, -1, 0], layer: 0, middle: 0, half: 1000, end: 1000 };

/// The film. Resolution: 48 moments, close together at first, when most happens.
export const FILM = {
    voxels: [96, 48, 96],
    across: 8,
    times: Array.from({ length: 48 }, (_, i) => 7 * (i / 47) ** 2.15),
    // The box at its largest, and the place in it, 0..1, that stays still while it grows.
    size: [17.4, 8.0, 17.4],
    foot: [0.5, 0, 0.5],
    at: [FOOT[0], 0, FOOT[2]],
    // What a voxel's full value stands for at the largest size, per metre.
    thickest: 14,
    brightest: 40,
    // What the game calls size 1 is so much of what was poured: lengths by this, times by its root. By it the
    // cloud is as large as filmed shells' (.agents/scratch/effects/craters.md, section 3).
    shown: 0.85,
};
/// How much light a metre of full smoke or soil stops, and how brightly a metre of fire glows.
export const SEEN = { smoke: 3.0, soil: 3.4, glow: 2.4 };

/// Resolution: no more than 3.2 cells a step at the fastest speed then in the box, m/s.
export const step = (t) =>
    Math.max(1.5e-4, Math.min(0.022, (3.2 * CELL_M) / (330 * Math.exp(-t / 0.01) + 22)));

/// The air and the source at a moment (`Now` in `fluid.js` says what each is).
export const air = (t) => ({
    seed: 0,
    lift: 12,
    weight: 1.0,
    swirl: 6 * Math.exp(-0.6 * t) + 0.8,
    stir: 1.7,
    cools: 4,
    cools_glowing: 4,
    smoke_fades: 0.18,
    soil_fades: 0.4,
    burns: 40,
    heat_per_fuel: 1.3,
    smoke_per_fuel: 1.0,
    spreads: 0.003 + 0.011 * Math.min(t, 3),
    calms: 2.5 * Math.exp(-t / 0.02),
    drag: 0.03,
    lost_at_sides: 6,
    sheds_from: 0,
    // Resolution: with twice as many no sum over the cloud moves by a hundredth (MEASURED on the earth's).
    relaxed: 100,
    source: t < 0.006
        ? { at: FOOT, radius: 0.5, speed: [0, 30, 0], spread: 95, pours: [500, 1100, 1300, 420],
            swells: 3000, uneven: 0.85, grip: 420 }
        : null,
});

/// The clods.
export const clods = () => thrown({
    foot: FOOT,
    seed: 1084,
    fingers: { count: 34, clods: 409, speed: 38, steepest: 1.3, flat: 1.0, bend: 1, held: 0, mass: 13,
        drag: [0.38, 0.9] },
    skirt: 1200,
    streams: { count: 11, clods: 700, speed: 32 },
});
