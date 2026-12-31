// What is thrown: clods of soil and grains of powder, eight numbers each: place, mass, speed, drag per
// metre. Metres, seconds.

/// Throws of one chance, `seed`, that add to one list. Drags are the least and how much more there may be.
export function thrown(seed) {
    const chance = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
    const either = () => chance() * 2 - 1;
    const bell = () => chance() + chance() + chance() + chance() - 2;
    chance();
    const list = [];
    const add = (place, mass, drag, speed, up, round) => list.push(...place, mass,
        speed * Math.cos(up) * Math.cos(round), speed * Math.sin(up), speed * Math.cos(up) * Math.sin(round),
        drag);
    const throws = {
        list: () => new Float32Array(list),
        /// Strings of clods of all sizes from `foot`. One rises at `steepest` rad or up to `flat` less, the
        /// higher `bend` the nearer to the steepest, and a flat one is the slower by the power `held`.
        fingers({ foot: [x, y, z], count, clods, speed: fastest, steepest, flat, bend, held, mass: most,
            drag: [least, more] }) {
            for (let finger = 0; finger < count; finger++) {
                const round = chance() * 6.2832;
                const up = Math.min(1.55, steepest - flat * chance() ** bend - 0.05 * chance());
                const speed = fastest * (0.35 + 0.75 * chance()) * Math.sin(up) ** held;
                const wide = 0.01 + 0.035 * chance() * chance();
                const mass = most * (0.3 + 1.5 * chance() * chance());
                for (let i = 0; i < clods; i++) {
                    const along = (0.1 + 0.9 * chance()) ** 0.8;
                    const aside = (bell() * wide * 3) / Math.max(Math.cos(up), 0.25);
                    const over = bell() * wide * 1.3;
                    const drag = least + more * chance() * chance();
                    const place = [x + either() * 0.35, y + 0.05 + chance() * 0.25, z + either() * 0.35];
                    add(place, mass * (0.4 + 1.2 * chance()), drag, speed * along, up + over, round + aside);
                }
            }
            return throws;
        },
        /// Clods that stand low round `foot`.
        skirt({ foot: [x, y, z], clods, speed: fastest, mass }) {
            for (let i = 0; i < clods; i++) {
                const round = chance() * 6.2832, up = 0.35 + 0.6 * chance();
                const speed = fastest * (0.06 + 0.2 * chance());
                const place = [x + either() * 0.35, y + 0.05, z + either() * 0.35];
                add(place, mass * 0.7 * chance(), 0.12 + 0.25 * chance(), speed, up, round);
            }
            return throws;
        },
        /// Low streams that run out from `foot` along the face, each of its own length and weight.
        streams({ foot: [x, y, z], count, clods, speed: fastest, mass: most }) {
            for (let stream = 0; stream < count; stream++) {
                const round = ((stream + chance() * 0.8) / count) * 6.2832;
                const speed = fastest * (0.45 + 0.7 * chance());
                const mass = most * (0.4 + 1.2 * chance());
                const [from_x, from_z] = [x + Math.cos(round) * 0.3, z + Math.sin(round) * 0.3];
                for (let i = 0; i < clods; i++) {
                    const along = 0.1 + 0.9 * chance(), aside = bell() * 0.13;
                    const up = Math.max(0.02, 0.05 + 0.22 * chance() * chance() + bell() * 0.05);
                    const place = [from_x + either() * 0.25, y - 0.22 + chance() * 0.08,
                        from_z + either() * 0.25];
                    const weight = mass * (0.4 + 1.2 * chance());
                    add(place, weight, 0.1 + 0.45 * chance() * chance(), speed * along, up, round + aside);
                }
            }
            return throws;
        },
        /// Grains of powder in tongues from `at`, up to `cone` rad off the way `along`, which never leads
        /// straight up.
        grains({ at, along, tongues, grains, speed: fastest, mass: most, cone, drag: least }) {
            const [x, , z] = along, level = Math.hypot(x, z);
            const across = [-z / level, 0, x / level];
            const over = [across[1] * z - across[2] * along[1], across[2] * x - across[0] * z,
                across[0] * along[1] - across[1] * x];
            const turned = (a, b, c) => at.map((_, i) => along[i] * a + over[i] * b + across[i] * c);
            for (let tongue = 0; tongue < tongues; tongue++) {
                const round = chance() * 6.2832, off = cone * chance() ** 0.85;
                const speed = fastest * (0.3 + 0.8 * chance()) * (1 - (0.35 * off) / cone);
                const wide = 0.02 + 0.07 * chance();
                const mass = most * (0.25 + 1.6 * chance() * chance());
                const drag = least * (0.7 + 0.7 * chance());
                for (let i = 0; i < grains; i++) {
                    const fast = speed * (0.55 + 0.45 * chance());
                    const up = off * Math.cos(round) + bell() * wide;
                    const side = off * Math.sin(round) + bell() * wide;
                    const from = turned(chance() * 0.3, either() * 0.12, either() * 0.12);
                    const weight = mass * (0.4 + 1.2 * chance());
                    list.push(...at.map((place, axis) => place + from[axis]), weight,
                        ...turned(fast * Math.cos(up) * Math.cos(side), fast * Math.sin(up),
                            fast * Math.sin(side)),
                        drag * (0.8 + 0.4 * chance()));
                }
            }
            return throws;
        },
    };
    return throws;
}
