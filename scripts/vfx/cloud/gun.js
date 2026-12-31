// What is poured in for the film of a shot: the gas of 2.5 kg of powder leaves a muzzle in streams, each with
// grains that did not burn in the barrel. x right, y up, z back along the barrel. Metres, seconds, thousands of
// kelvin. A number is a taste, found by eye on the page the look was settled on, unless it says otherwise.

import { thrown } from "./clods.js";

/// Resolution: the finest that this many cells reach round the cloud with.
export const CELL_M = 0.07;
const after = (t, fall_s) => Math.exp(-t / fall_s);

/// The gun whose gas leaves in `streams`: `at`, the unit vector `along`, and `size`. A stream of a size is a
/// whole one made that much smaller: its speeds stay, its times shrink with it, its grains weigh its cube.
///
/// The gas comes in a burst that is gone after some `burst_s`, then trails off over some `trail_s` until
/// `until_s`, with so much smoke in it as `trail_smokes`. It brings fire along until `burning_s`. What its
/// grains shed starts at `grains.lit_s`, once they have flown into air enough to catch fire.
export function gun({ seed, throws, streams, burst_s, trail_s, until_s, trail_smokes, burning_s, spread, grains,
    stir_s, cools, cools_glowing, burns, smoke_per_fuel, smoke_fades, drag, slows_s }) {
    const moved = streams.map(({ at, along, size }) =>
        ({ at: at.map((place, axis) => place + along[axis] * 0.12), along, size }));
    return {
        /// Resolution: no more than 3.2 cells a step at the fastest speed then in the box, m/s.
        step: (t) => Math.max(1.5e-4, Math.min(0.022, (3.2 * CELL_M)
            / (800 * after(t, slows_s[0]) + 150 * after(t, slows_s[1]) + 40 * after(t, slows_s[2]) + 3))),
        /// The air and the sources at a moment (`Now` in `fluid.js` says what each is).
        air: (t) => {
            const burst = after(t, burst_s), trail = after(t, trail_s), burning = t < burning_s ? burst : 0;
            return {
                seed,
                lift: 3,
                weight: 0,
                swirl: 11 * Math.exp(-2 * t) + 1,
                stir: 1.7 + 4.5 * after(t, stir_s),
                cools,
                cools_glowing,
                smoke_fades,
                soil_fades: 0,
                burns,
                heat_per_fuel: 1.7,
                smoke_per_fuel,
                needs_air: 1,
                spreads: 0.0015 + 0.006 * Math.min(t, 2),
                calms: 0.5 * after(t, 0.01),
                drag,
                lost_at_sides: 6,
                sheds: { at_rest: 94, flying: 0, from: grains.lit_s, dying: 1 / grains.burn_s,
                    matter: [grains.smoke, 0, 1.4, 1.5] },
                sources: t < until_s
                    ? moved.map(({ at, along, size }) => ({
                        at,
                        // Resolution: a stream thinner than five cells across is no stream.
                        radius: Math.max(0.32 * size, 2.4 * CELL_M),
                        speed: along.map((part) => part * (420 * burst + 48 * trail)),
                        spread: spread * burst + 34 * trail,
                        pours: [3400 * burst + trail_smokes * trail, 0, 2100 * burning + 40 * trail,
                            1100 * burning],
                        swells: 3000 * burst + 60 * trail,
                        uneven: 0.9,
                        grip: 900 * burst + 260 * trail,
                        stream: 1,
                    }))
                    : [],
            };
        },
        /// The grains. They shed into cells, so they weigh by a cell's volume.
        clods: () => moved.reduce((all, { at, along, size }) => all.grains({ at, along,
            tongues: Math.round(64 * size), grains: Math.round(210 * size), speed: 430,
            mass: 0.00152 / CELL_M ** 3 * size, cone: grains.cone, drag: 0.4 / size }), thrown(throws)).list(),
    };
}
