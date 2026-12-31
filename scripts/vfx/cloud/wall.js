// What is poured in for the film of a burst on the face of a wall: a kilogram of filler goes off on
// brick. Metres, seconds, thousands of kelvin. y leads away from the wall and z is up. A number is a taste,
// found by eye on the page the look was settled on, unless it says otherwise.
import { thrown } from "./clods.js";

/// Resolution: 0.1 m a cell is the finest this many cells fit a laptop's graphics card at.
export const CELLS = [176, 152, 192];
export const CELL_M = 0.1;
const WALL = 4.0;
const FOOT = [8.8, WALL + 0.25, 8.4];
/// A wall ends, 3.5 m to each side of the burst and 2 m above it: against one without an end the cloud has
/// a flat back wherever it reaches past the real one.
export const FACE = { down: [0, 0, -1], layer: WALL / CELL_M, middle: FOOT[0], half: 3.5, end: FOOT[2] + 2 };

/// The film. Resolution: 48 moments, close together at first, when most happens.
export const FILM = {
    voxels: [96, 64, 96],
    across: 8,
    times: Array.from({ length: 48 }, (_, i) => 7 * (i / 47) ** 2.15),
    // The box at its largest, and the place in it, 0..1, that stays still while it grows.
    size: [17.6, 15.2, 19.2],
    foot: [0.5, WALL / 15.2, FOOT[2] / 19.2],
    at: [FOOT[0], WALL, FOOT[2]],
    // What a voxel's full value stands for at the largest size, per metre.
    thickest: 14,
    brightest: 40,
    // As in `earth.js`. ASSUMED, for no burst on a wall was found measured: beside filmed shells a cloud of earth
    // poured as tall as this one took this share.
    shown: 0.46,
};
/// How much light a metre of full smoke or soil stops, and how brightly a metre of fire glows.
export const SEEN = { smoke: 3.0, soil: 3.4, glow: 2.4 };

/// Resolution: no more than 3.2 cells a step at the fastest speed then in the box, m/s.
export const step = (t) =>
    Math.max(1.5e-4, Math.min(0.022, (3.2 * CELL_M) / (330 * Math.exp(-t / 0.01) + 20)));

/// The air and the source at a moment (`Now` in `fluid.js` says what each is).
export const air = (t) => ({
    seed: 11,
    lift: 34,
    weight: 0.9,
    swirl: 6 * Math.exp(-0.6 * t) + 0.8,
    stir: 1.8,
    cools: 0.8,
    cools_glowing: 1.5,
    smoke_fades: 0.36,
    soil_fades: 0.1,
    burns: 40,
    heat_per_fuel: 1.3,
    smoke_per_fuel: 1.0,
    needs_air: 0,
    spreads: 0.003 + 0.011 * Math.min(t, 3),
    calms: 2.5 * Math.exp(-t / 0.02),
    drag: 0.05,
    lost_at_sides: 6,
    // Black soot and pale dust stay two colours only if the dust comes once the soot has left the wall.
    sheds: { at_rest: 0.25, flying: 0.16, from: 0.015, dying: 0, matter: [0, 1, 0, 0] },
    sources: t < 0.006
        ? [{ at: FOOT, radius: 0.48, speed: [0, 60, 0], spread: 60, pours: [24000, 0, 2300, 700],
            swells: 3000, uneven: 0.85, grip: 420, stream: 0 }]
        : [],
});

/// The clods: finer than earth's, so the air stops them sooner, and thrown flatter.
export const clods = () => thrown(951280)
    .fingers({ foot: FOOT, count: 38, clods: 395, speed: 46, steepest: 1.56, flat: 1.0, bend: 0.75, held: 2.6,
        mass: 27, drag: [0.1, 0.42] })
    .skirt({ foot: FOOT, clods: 3600, speed: 46, mass: 27 })
    .streams({ foot: FOOT, count: 15, clods: 800, speed: 34, mass: 5 })
    .list();
