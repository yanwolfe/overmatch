// What a burst throws: clods, eight numbers each: place, mass, speed, drag per metre. Metres, seconds.

/// `foot` is where they start. Most fly in `fingers`, each a string of clods of all sizes. One rises at
/// `steepest` rad or up to `flat` less, the higher `bend` the nearer to the steepest, and a flat one is the
/// slower by the power `held`. A `skirt` stands low round the foot, and `streams` run out from it along the
/// face. Drags are the least and how much more there may be.
export function thrown({ foot: [x, y, z], seed, fingers, skirt, streams }) {
    const chance = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
    const either = () => chance() * 2 - 1;
    const bell = () => chance() + chance() + chance() + chance() - 2;
    chance();
    const list = [];
    const add = (place, mass, drag, speed, up, round) => list.push(...place, mass,
        speed * Math.cos(up) * Math.cos(round), speed * Math.sin(up), speed * Math.cos(up) * Math.sin(round),
        drag);
    for (let finger = 0; finger < fingers.count; finger++) {
        const round = chance() * 6.2832;
        const up = Math.min(1.55, fingers.steepest - fingers.flat * chance() ** fingers.bend - 0.05 * chance());
        const speed = fingers.speed * (0.35 + 0.75 * chance()) * Math.sin(up) ** fingers.held;
        const wide = 0.01 + 0.035 * chance() * chance();
        const mass = fingers.mass * (0.3 + 1.5 * chance() * chance());
        for (let i = 0; i < fingers.clods; i++) {
            const along = (0.1 + 0.9 * chance()) ** 0.8;
            const aside = (bell() * wide * 3) / Math.max(Math.cos(up), 0.25);
            const over = bell() * wide * 1.3;
            const drag = fingers.drag[0] + fingers.drag[1] * chance() * chance();
            const place = [x + either() * 0.35, y + 0.05 + chance() * 0.25, z + either() * 0.35];
            add(place, mass * (0.4 + 1.2 * chance()), drag, speed * along, up + over, round + aside);
        }
    }
    for (let i = 0; i < skirt; i++) {
        const round = chance() * 6.2832, up = 0.35 + 0.6 * chance();
        const speed = fingers.speed * (0.06 + 0.2 * chance());
        const place = [x + either() * 0.35, y + 0.05, z + either() * 0.35];
        add(place, fingers.mass * 0.7 * chance(), 0.12 + 0.25 * chance(), speed, up, round);
    }
    for (let stream = 0; stream < streams.count; stream++) {
        const round = ((stream + chance() * 0.8) / streams.count) * 6.2832;
        const speed = streams.speed * (0.45 + 0.7 * chance());
        const mass = 5 * (0.4 + 1.2 * chance());
        const [from_x, from_z] = [x + Math.cos(round) * 0.3, z + Math.sin(round) * 0.3];
        for (let i = 0; i < streams.clods; i++) {
            const along = 0.1 + 0.9 * chance(), aside = bell() * 0.13;
            const up = Math.max(0.02, 0.05 + 0.22 * chance() * chance() + bell() * 0.05);
            const place = [from_x + either() * 0.25, y - 0.22 + chance() * 0.08, from_z + either() * 0.25];
            const weight = mass * (0.4 + 1.2 * chance());
            add(place, weight, 0.1 + 0.45 * chance() * chance(), speed * along, up, round + aside);
        }
    }
    return new Float32Array(list);
}
