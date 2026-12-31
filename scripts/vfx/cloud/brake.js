// What is poured in for the film of a shot through a muzzle brake of two baffles: some of the gas goes on
// ahead, most of it to both sides. `gun.js` says what each number is.

import { CELL_M, gun } from "./gun.js";
export { CELL_M };
export { OPEN as FACE } from "./fluid.js";

export const CELLS = [240, 104, 200];
const MUZZLE = [8.4, 3.64, 10.2];

/// The film. Resolution: 48 moments, close together at first, when most happens.
export const FILM = {
    voxels: [112, 48, 96],
    across: 8,
    times: Array.from({ length: 48 }, (_, i) => 4.2 * (i / 47) ** 2.3),
    // The box at its largest, and the place in it, 0..1, that stays still while it grows.
    size: [16.6, 7.2, 13.8],
    foot: [0.5, 0.5, 10.05 / 13.8],
    at: MUZZLE,
    // What a voxel's full value stands for at the largest size, per metre.
    thickest: 14,
    brightest: 60,
    // As in `earth.js`: size 1 is all of it, as wide as the one shot found filmed from the side
    // (.agents/scratch/effects/craters.md, section 3b).
    shown: 1,
};
/// How much light a metre of full smoke or soil stops, and how brightly a metre of fire glows.
export const SEEN = { smoke: 2.4, soil: 2, glow: 1.2 };

const [x, y, z] = MUZZLE;
const stream = (way, size, back) => {
    const long = Math.hypot(...way);
    return { at: [x, y, z + back], along: way.map((part) => part / long), size };
};

export const { step, air, clods } = gun({
    seed: 9,
    throws: 317760,
    // Ahead, through the rear baffle to both sides and a little back, and what the front one lets past.
    streams: [
        stream([0, 0, -1], 0.76, 0),
        stream([1, 0.05, 0.42], 0.64, 0.16),
        stream([-1, 0.03, 0.42], 0.64, 0.16),
        stream([0.95, 0.12, -0.12], 0.38, 0.02),
        stream([-0.95, 0.14, -0.12], 0.38, 0.02),
    ],
    burst_s: 0.0043,
    trail_s: 0.039,
    until_s: 0.14,
    trail_smokes: 120,
    burning_s: 0.015,
    spread: 190,
    grains: { lit_s: 0.0077, burn_s: 0.028, smoke: 0.25, cone: 0.46 },
    stir_s: 0.07,
    cools: 9,
    cools_glowing: 2.6,
    burns: 32,
    smoke_per_fuel: 0.32,
    smoke_fades: 1.15,
    drag: 1.0,
    slows_s: [0.009, 0.045, 0.18],
});
