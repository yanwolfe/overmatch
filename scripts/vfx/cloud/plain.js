// What is poured in for the film of a shot from a plain muzzle: all of the gas in one stream straight ahead.
// The powder is that of `brake.js`; its streams are smaller, so what is short there is longer here. `gun.js`
// says what each number is.

import { CELL_M, gun } from "./gun.js";
export { CELL_M };
export { OPEN as FACE } from "./fluid.js";

export const CELLS = [120, 120, 208];
const MUZZLE = [4.2, 4.2, 13.2];

/// The film. Resolution: 48 moments, close together at first, when most happens.
export const FILM = {
    voxels: [72, 72, 112],
    across: 8,
    times: Array.from({ length: 48 }, (_, i) => 4.2 * (i / 47) ** 2.3),
    // The box at its largest, and the place in it, 0..1, that stays still while it grows.
    size: [8.2, 8.2, 14.2],
    foot: [0.5, 0.5, 13 / 14.2],
    at: MUZZLE,
    // What a voxel's full value stands for at the largest size, per metre.
    thickest: 14,
    brightest: 60,
    // As in `earth.js`: size 1 is all of it.
    shown: 1,
};
/// How much light a metre of full smoke or soil stops, and how brightly a metre of fire glows. The smoke
/// weighs what that of `brake.js` does.
export const SEEN = { smoke: 3.6, soil: 2, glow: 1.2 };

export const { step, air, clods } = gun({
    seed: 12,
    throws: 634520,
    streams: [{ at: MUZZLE, along: [0, 0, -1], size: 1 }],
    burst_s: 0.0057,
    trail_s: 0.05,
    until_s: 0.18,
    trail_smokes: 140,
    burning_s: 0.02,
    spread: 200,
    grains: { lit_s: 0.0098, burn_s: 0.037, smoke: 0.28, cone: 0.44 },
    stir_s: 0.085,
    cools: 7,
    cools_glowing: 2.1,
    burns: 25,
    smoke_per_fuel: 1.7,
    // So that a target ahead is hidden about as long as trials of the time say
    // (.agents/scratch/effects/landing-guns.md, section 4).
    smoke_fades: 0.62,
    drag: 0.85,
    slows_s: [0.012, 0.055, 0.22],
});
