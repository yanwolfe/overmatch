"""Kill line 1 restated, its contact-energy failures by size, by pinch and by pusher (the game's
environment destruction model, game state only).
python3 energy.py <runs dir> <bake>...

Per arm and bake, over the judged steps `read_build.py` fails by energy: how many, in bands of the
net pair energy; how many hold contacts of two or more kinds pushing (impulse over 0.001 N·s), a
floor on the pinches, since one kind's sum can hold several bodies; the one-kind steps, largest
first; and the steps whose V, the pusher's speed, is under 0.1 m/s, where a gain cannot be the
ram's, with those of 1 J or more. In a pinch the reading, a contact's impulse times the mean of the
two bodies' velocities at the step's start and end at its point, can credit one contact with the
energy another gave."""
import glob
import sys
from collections import Counter

sys.path.insert(0, sys.path[0])
from read_build import G, Start, norm  # noqa: E402

BANDS = ((1, '<1 J'), (10, '1-10 J'), (100, '10-100 J'), (1000, '0.1-1 kJ'), (float('inf'), '>=1 kJ'))
STILL = 0.1  # m/s: a pusher this slow can give a piece at most (2V)²/2, 0.02 J a kilogram


def kinds_at(s, j):
    for r in s.steps[s.first + j['at']]['p']:
        if r[0] == j['birth']:
            return r[9]
    raise KeyError(j['birth'])


runs = sys.argv[1]
for bake in sys.argv[2:]:
    for arm in ('build', 'stock'):
        bands, pinch, single, still, total = Counter(), 0, [], [], 0
        for path in sorted(glob.glob(f'{runs}/{arm}-{bake}-*.jsonl')):
            s = Start(path)
            s.read(None)
            for why, j in s.fails():
                if 'energy' not in why:
                    continue
                total += 1
                bands[next(name for top, name in BANDS if j['net'] < top)] += 1
                pushing = [k for k, x in kinds_at(s, j).items() if norm(x[2]) > 1e-3]
                case = (round(j['net'], 2), round(j['kg']), s.drive, j['birth'], j['clause'], pushing)
                if len(pushing) > 1:
                    pinch += 1
                else:
                    single.append(case)
                if (j['line'] - G * s.dt) / 2 < STILL:
                    still.append(case)
        if total:
            print(f'{arm} {bake}: {total} fail by energy; ' + ', '.join(f'{name} {bands[name]}' for _, name in BANDS)
                  + f'; two or more kinds pushing {pinch}; one kind {len(single)}, largest: {sorted(single, reverse=True)[:6]}'
                  + f'; V under {STILL} m/s {len(still)}, of 1 J or more: {sorted(c for c in still if c[0] >= 1)}')
