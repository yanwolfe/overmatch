// What is poured in for the film of the dust that a gun's blast tears off the ground all round, under a
// muzzle that stands low over it. Metres, seconds. A number is a taste, found by eye on the page the look was
// settled on, unless it says otherwise.

import { thrown } from "./clods.js";
export { GROUND as FACE } from "./fluid.js";

/// Resolution: a cloud this flat needs cells this small.
export const CELLS = [208, 40, 208];
export const CELL_M = 0.07;
const FOOT = [7.28, 0.12, 7.28];

/// The film. Resolution: 48 moments, close together at first, when most happens.
export const FILM = {
    voxels: [96, 24, 96],
    across: 8,
    times: Array.from({ length: 48 }, (_, i) => 3 * (i / 47) ** 2),
    // The box at its largest, and the place in it, 0..1, that stays still while it grows.
    size: [14.4, 2.7, 14.4],
    foot: [0.5, 0, 0.5],
    at: [FOOT[0], 0, FOOT[2]],
    // What a voxel's full value stands for at the largest size, per metre.
    thickest: 10,
    brightest: 1,
    // As in `earth.js`: size 1 is all of it.
    shown: 1,
};
/// How much light a metre of full smoke or soil stops, and how brightly a metre of fire glows.
export const SEEN = { smoke: 3, soil: 4.2, glow: 0 };

/// Resolution: no more than 3.2 cells a step at the fastest speed then in the box, m/s.
export const step = (t) =>
    Math.max(1.5e-4, Math.min(0.022, (3.2 * CELL_M) / (90 * Math.exp(-t / 0.05) + 6)));

/// The air and the source at a moment (`Now` in `fluid.js` says what each is).
export const air = (t) => ({
    seed: 71,
    lift: 0,
    weight: 0.5,
    swirl: 6 * Math.exp(-1.2 * t) + 0.8,
    stir: 2.4,
    cools: 3,
    cools_glowing: 0,
    smoke_fades: 0.4,
    soil_fades: 0.55,
    burns: 0,
    heat_per_fuel: 0,
    smoke_per_fuel: 0,
    needs_air: 0,
    spreads: 0.0012 + 0.004 * t,
    calms: 0,
    drag: 0.2,
    lost_at_sides: 6,
    sheds: { at_rest: 0.25, flying: 0.16, from: 0, dying: 0, matter: [0, 1, 0, 0] },
    sources: t < 0.08
        ? [{ at: FOOT, radius: 0.55, speed: [0, 1, 0], spread: 60 * Math.exp(-t / 0.04),
            pours: [0, 16, 0, 0], swells: 60, uneven: 1, grip: 170, stream: 0 }]
        : [],
});

/// The clods: low streams alone. Those start up to 0.22 m under their foot, and a clod under the ground is gone,
/// so theirs is higher than the source's.
export const clods = () =>
    thrown(476140)
        .streams({ foot: [FOOT[0], 0.25, FOOT[2]], count: 13, clods: 900, speed: 52, mass: 4 })
        .list();
