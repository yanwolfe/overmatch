"""Kill line 1 restated: does the pair-energy reading hold on a judged piece's own side? (The game's
environment destruction model, game state only.)
python3 identity.py <runs dir> <bake>...

For each judged step failing by energy whose piece has a row the step before and kept its mass: its
energy change, KE at the step's end less KE at its start, against the work its contacts did on it
(the reading's own side, summed over kinds) plus gravity's, -m g (rise of its centre); and its
momentum change against the impulses read plus gravity's. Prints, per arm and bake, how many such
steps; the energy residual over the sum of |own work| by kind (median and 90th percentile of its
size, how many positive, signed median); the momentum residual over the sum of |impulse| by kind
(median, max), beside the probe's other outside acceleration, written as a length only; and how
many of all energy fails had a pusher at rest at the step's start (under 0.1 m/s) moving at its
end (over 1 m/s): a pusher the step itself set moving."""
import glob
import statistics
import sys

sys.path.insert(0, sys.path[0])
from read_build import G, Start, norm  # noqa: E402

runs = sys.argv[1]
for bake in sys.argv[2:]:
    for arm in ('build', 'stock'):
        ratios, momenta, fails, set_moving = [], [], 0, 0
        for path in sorted(glob.glob(f'{runs}/{arm}-{bake}-*.jsonl')):
            s = Start(path)
            s.read(None)
            for why, j in s.fails():
                if 'energy' not in why:
                    continue
                fails += 1
                step = s.first + j['at']
                row = next(r for r in s.steps[step]['p'] if r[0] == j['birth'])
                if row[10] is not None and row[10] < 0.1 and row[11] > 1.0:
                    set_moving += 1
                prior = s.steps.get(step - 1)
                prev = next((r for r in prior['p'] if r[0] == j['birth']), None) if prior else None
                if prev is None or abs(prev[1] - row[1]) > 1e-3:
                    continue  # No row before, or a piece that split in the step.
                work = sum(x[3] for x in row[9].values())
                scale = sum(abs(x[3]) for x in row[9].values())
                gravity = -row[1] * G * (row[2][1] - prev[2][1])
                residual = (row[5] - prev[5]) - work - gravity
                ratios.append(residual / max(scale, 1.0))
                # Momentum: m dv against the impulses read and gravity's; the probe writes the
                # other outside acceleration as a length only, so it is set beside, not removed.
                pushes = [sum(x[2][i] for x in row[9].values()) for i in range(3)]
                drift = [row[1] * (row[3][i] - prev[3][i]) - pushes[i]
                         + (row[1] * G * s.dt if i == 1 else 0.0) for i in range(3)]
                total = max(sum(norm(x[2]) for x in row[9].values()), 1e-3)
                momenta.append((norm(drift) / total, row[1] * row[8] * s.dt / total))
        if fails:
            size = sorted(abs(x) for x in ratios)
            p90 = size[int(0.9 * (len(size) - 1))] if size else None
            print(f'{arm} {bake}: {fails} energy fails, {len(ratios)} with a row before; |residual| over '
                  f'|own work|: median {statistics.median(size):.3f}, p90 {p90:.3f}; residual over own work '
                  f'positive in {sum(1 for x in ratios if x > 0)}, signed median {statistics.median(ratios):+.3f}; '
                  f'pusher set moving in the step {set_moving}; |m dv - impulses - gravity| over the '
                  f'impulses: median {statistics.median(d for d, _ in momenta):.3f}, max '
                  f'{max(d for d, _ in momenta):.3f}; other outside push over them, max {max(a for _, a in momenta):.3f}')
