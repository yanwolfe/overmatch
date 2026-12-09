"""Whether the matter the bound frees reaches a body (the game's environment destruction model, game
state only); read on (e) and (g) as first built, where a buried cell was bounded and freed but the
departing piece kept its chunks' burial, and on the runs reported.

python3 read_vanish.py <runs dir>

Per start: the bodies `bounded::release` freed by 1 s after the first touch (the trace's `first`
lists) and of them those with no contact in their first step (`untraced`), and the bound-freed cells
no piece ever held (the probe's `freed` lines against its `birth` lines). Where the trace carries the
audit (`audit`: the body at its first step's start; `removed`, `retired`: when a piece lost its
`Piece` and when a split or the floor retired it), the vanished bodies' lines.
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, '..', 'wall-release-probe-2026-12-10'))
from read_release import Run  # noqa: E402


def main(runs):
    for name in sorted(f.removesuffix('.jsonl') for f in os.listdir(runs)
                       if f.endswith('.jsonl') and not f.endswith('-trace.jsonl')):
        run = Run(os.path.join(runs, name + '.jsonl'))
        window = {s['tick'] for step, s in run.steps.items() if 0 <= run.t(step) <= 1.0}
        heads, untraced, audit = {}, set(), []
        for line in open(os.path.join(runs, name + '-trace.jsonl')):
            d = json.loads(line)
            if 'first' in d and 'tick' in d:
                heads[d['step']] = d
            elif 'untraced' in d:
                untraced.add((d['step'], d['untraced']))
            elif 'audit' in d or 'removed' in d or 'retired' in d:
                audit.append(d)
        released = [(step, b) for step, d in heads.items() if d['tick'] in window for b in d['first']]
        lost = [(step, b) for step, b in released if (step, b) in untraced]
        held = {c for b in run.births for c in b['chunks']}
        freed = [c for step, cells in run.freed.items() if 0 < run.t(step) <= 1.0 for (_, c) in cells]
        never = [c for c in freed if c not in held]
        print(f'{name:16s} | released by 1 s {len(released)}, no contact in their first step {len(lost)} | '
              f'bound-freed cells {len(freed)}, never held by a piece {len(never)}: {sorted(never)}')
        gone = {b for _, b in lost}
        for d in audit:
            body = d.get('body', d.get('removed', d.get('retired')))
            if body in gone:
                print('   ', json.dumps(d))


if __name__ == '__main__':
    main(sys.argv[1])
