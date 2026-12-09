"""The wall-release trace's second round: what the freed buried matter does to the hull under (e) and
(g) (the game's environment destruction model, game state only).

python3 read_hold.py <runs dir> <census jsonl>

Per start of (e) and (g), from the probe: the pieces holding a buried chunk born by 1 s after the
first touch, the deepest of their terrain overlaps in their birth steps (the `static` kind's deepest
overlap, m), and the hull's largest one-step impulse on one of them by 1 s, N·s, with that piece's
mass, overlap and speed and the hull's speed before and after the step; when that step is the
piece's first, the trace's reading of it (`read_arms.py`'s, its groups' change of velocity along
its path). Then face-1-full-e step by step to +0.3 s: the hull's speed and the five pieces whose
hull contact carries the most impulse, each as entity:kg/buried chunks, impulse N·s, its speed m/s
and its terrain overlap m.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, '..', 'wall-release-probe-2026-12-10'))
sys.path.insert(0, HERE)
from read_release import Run, norm  # noqa: E402
from read_arms import DRIVES, Arm, attribute, buried_chunks, describe  # noqa: E402

UNTIL = 1.0


def holding(run, buried):
    house = next(c for cells in run.freed.values() for (c, _) in cells)
    return {b['birth']: sum(1 for c in b['chunks'] if (house, c) in buried) for b in run.births}


def overlap(r):
    ground = r[9].get('static')
    return ground[1] if ground else 0.0


def summary(arm, deep, buried):
    run = arm.run
    born = [b for b in run.births if deep[b['birth']] and 0 < run.t(b['step']) <= UNTIL + 1e-9]
    first = [run.row(b['step'], b['birth']) for b in born]
    sunk = max((overlap(r) for r in first if r), default=0.0)
    best = None
    for step, s in run.steps.items():
        if not 0 < run.t(step) <= UNTIL + 1e-9:
            continue
        for r in s['p']:
            hull = r[9].get('hull')
            if hull and deep.get(r[0]) and (best is None or norm(hull[2]) > best[0]):
                best = (norm(hull[2]), step, r)
    text = f'{len(born)} born, deepest in the terrain at birth {sunk:.3f} m'
    if best:
        j, step, r = best
        before, after = run.steps.get(step - 1), run.steps[step]
        text += (f'; hull\'s largest impulse on one {j:.0f} N·s at +{run.t(step):.3f} s, {r[0]} {r[1]:.0f} kg, '
                 f'{overlap(r):.3f} m in, at {norm(r[3]):.2f} m/s; hull {norm(before["tank"][1]):.2f} -> '
                 f'{norm(after["tank"][1]):.2f} m/s')
        st = arm.by_tick.get(after['tick'])
        if st and r[0] in st['head']['first']:
            text += '\n    its first step: ' + describe(attribute(st, r[0], buried, arm.house))
    return text


def steps(run, deep, until):
    for step in sorted(run.steps):
        if not -0.05 <= run.t(step) <= until:
            continue
        s = run.steps[step]
        rows = sorted(((norm(r[9]['hull'][2]), r) for r in s['p'] if r[9].get('hull')),
                      key=lambda jr: -jr[0])[:5]
        text = ' '.join(f'{r[0]}:{r[1]:.0f}/{deep.get(r[0], 0)} {j:.0f} {norm(r[3]):.2f} {overlap(r):.3f}'
                        for j, r in rows)
        print(f"  {run.t(step):+.3f} hull {norm(s['tank'][1]):.2f} | {text}")


def main(runs, census):
    buried = buried_chunks(census)
    for name in ('e', 'g'):
        for drive in DRIVES:
            arm = Arm(runs, drive, name)
            print(f'{arm.name:14s} | {summary(arm, holding(arm.run, buried), buried)}')
    run = Run(os.path.join(runs, 'face-1-full-e.jsonl'))
    print('== face-1-full-e, step by step')
    steps(run, holding(run, buried), 0.3)


if __name__ == '__main__':
    main(sys.argv[1], sys.argv[2])
