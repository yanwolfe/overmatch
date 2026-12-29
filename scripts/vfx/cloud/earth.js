// What is poured in for the film of a burst on earth: a kilogram of filler goes off in soft wet ground.
// Metres, seconds, thousands of kelvin. A number is a taste, found by eye on the page the look was
// settled on, unless it says otherwise.

/// Resolution: 0.1 m a cell is the finest this many cells fit a laptop's graphics card at.
export const CELLS = [208, 184, 208];
export const CELL_M = 0.1;
const FOOT = [10.4, 0.25, 10.4];

/// The film. Resolution: 48 moments, close together at first, when most happens.
export const FILM = {
    voxels: [96, 80, 96],
    across: 8,
    times: Array.from({ length: 48 }, (_, i) => 7 * (i / 47) ** 2.15),
    // The box at its largest, and the place in it, 0..1, that stays still while it grows.
    size: [20.6, 18.2, 20.6],
    foot: [0.5, 0, 0.5],
    at: [FOOT[0], 0, FOOT[2]],
    // What a voxel's full value stands for at the largest size, per metre.
    thickest: 14,
    brightest: 40,
};
/// How much light a metre of full smoke or soil stops, and how brightly a metre of fire glows.
export const SEEN = { smoke: 3.0, soil: 3.4, glow: 2.4 };

/// Resolution: no more than 3.2 cells a step at the fastest speed then in the box, m/s.
export const step = (t) =>
    Math.max(1.5e-4, Math.min(0.022, (3.2 * CELL_M) / (330 * Math.exp(-t / 0.01) + 22)));

/// The air and the source at a moment (`Now` in `fluid.js` says what each is).
export const air = (t) => ({
    seed: 0,
    lift: 8,
    weight: 2.1,
    swirl: 6 * Math.exp(-0.6 * t) + 0.8,
    stir: 1.7,
    cools: 7,
    cools_glowing: 4,
    smoke_fades: 0.18,
    soil_fades: 0.62,
    burns: 40,
    heat_per_fuel: 1.3,
    smoke_per_fuel: 1.0,
    spreads: 0.003 + 0.011 * Math.min(t, 3),
    calms: 2.5 * Math.exp(-t / 0.02),
    drag: 0.03,
    lost_at_walls: 6,
    // Resolution: Jacobi steps; more while the source swells.
    relaxed: t < 0.05 ? 90 : 36,
    source: t < 0.006
        ? { at: FOOT, radius: 0.5, speed: [0, 190, 0], spread: 110, pours: [900, 1900, 2300, 700],
            swells: 3000, uneven: 0.85, grip: 420 }
        : null,
});

let seed = 1000;
const chance = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
const either = () => chance() * 2 - 1;
const bell = () => chance() + chance() + chance() + chance() - 2;
chance();

/// The clods, eight numbers each: place, mass, speed, drag per metre. Most fly in fingers, each a string
/// of clods of all sizes, the steeper the faster. A skirt stands low round the foot, and streams run out
/// from it along the ground.
export function clods() {
    const list = [];
    const [x, y, z] = FOOT;
    const add = (place, mass, drag, speed, up, round) => list.push(...place, mass,
        speed * Math.cos(up) * Math.cos(round), speed * Math.sin(up), speed * Math.cos(up) * Math.sin(round),
        drag);
    for (let finger = 0; finger < 44; finger++) {
        const round = chance() * 6.2832;
        const up = Math.min(1.55, 1.56 - 0.74 * chance() ** 0.75 - 0.05 * chance());
        const speed = 52 * (0.35 + 0.75 * chance()) * Math.sin(up) ** 2.6;
        const wide = 0.01 + 0.035 * chance() * chance();
        const mass = 34 * (0.3 + 1.5 * chance() * chance());
        for (let i = 0; i < 409; i++) {
            const along = (0.1 + 0.9 * chance()) ** 0.8;
            const aside = (bell() * wide * 3) / Math.max(Math.cos(up), 0.25);
            const over = bell() * wide * 1.3;
            const drag = 0.05 + 0.21 * chance() * chance();
            const place = [x + either() * 0.35, y + 0.05 + chance() * 0.25, z + either() * 0.35];
            add(place, mass * (0.4 + 1.2 * chance()), drag, speed * along, up + over, round + aside);
        }
    }
    for (let i = 0; i < 2600; i++) {
        const round = chance() * 6.2832, up = 0.35 + 0.6 * chance(), speed = 52 * (0.06 + 0.2 * chance());
        const place = [x + either() * 0.35, y + 0.05, z + either() * 0.35];
        add(place, 34 * 0.7 * chance(), 0.12 + 0.25 * chance(), speed, up, round);
    }
    for (let stream = 0; stream < 11; stream++) {
        const round = ((stream + chance() * 0.8) / 11) * 6.2832;
        const speed = 46 * (0.45 + 0.7 * chance());
        const mass = 5 * (0.4 + 1.2 * chance());
        const [from_x, from_z] = [x + Math.cos(round) * 0.3, z + Math.sin(round) * 0.3];
        for (let i = 0; i < 900; i++) {
            const along = 0.1 + 0.9 * chance(), aside = bell() * 0.13;
            const up = Math.max(0.02, 0.05 + 0.22 * chance() * chance() + bell() * 0.05);
            const place = [from_x + either() * 0.25, 0.03 + chance() * 0.08, from_z + either() * 0.25];
            const weight = mass * (0.4 + 1.2 * chance());
            add(place, weight, 0.1 + 0.45 * chance() * chance(), speed * along, up, round + aside);
        }
    }
    return new Float32Array(list);
}
