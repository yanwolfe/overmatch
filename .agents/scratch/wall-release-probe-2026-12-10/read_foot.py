"""The foot pieces by ground overlap (the game's environment destruction model, game state only).

python3 read_foot.py <census p0.21> <census p0.5> <census p0.8> <runs dir>

Every piece born from house_0026's structure in the wall-release probe's 32 Hz starts whose chunks
include a foot chunk (under the ground, not held, read_census.py) and whose first solve met the
terrain overlapping it, binned by that overlap: how many, and the vertical speed after the launch
step (vy) and the fastest chunk's rise, each as median and most; split by whether the hull pressed
the piece in that step.
"""
import glob
import os
import sys
from statistics import median

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import read_release as rr  # noqa: E402

censuses = {'p0.21': sys.argv[1], 'p0.5': sys.argv[2], 'p0.8': sys.argv[3]}
runs_dir = sys.argv[4]
bins = [(0.0, 0.05), (0.05, 0.1), (0.1, 0.2), (0.2, 0.4), (0.4, 1.1)]
rows = []
for label, census in censuses.items():
    loose = rr.foot_chunks(census)
    for path in sorted(glob.glob(f"{runs_dir}/*-{label}-32.jsonl")):
        run = rr.Run(path)
        for b in run.structure_births():
            if not any((b['construction'], c) in loose for c in b['chunks']):
                continue
            x = rr.launch(run, b)
            if x and x['ground'] is not None and x['ground'] > 0:
                rows.append((label, x))
print('bake | ground overlap m | hull pressed it: count, vy median / most, rise most m/s | not pressed: same')
for label in censuses:
    for lo, hi in bins:
        cells = []
        for pressed in (True, False):
            xs = [x for (l, x) in rows if l == label and lo < x['ground'] <= hi
                  and (x['overlap'] is not None) == pressed]
            if xs:
                cells.append(f"{len(xs)}, {median(x['vy'] for x in xs):+.2f} / {max(x['vy'] for x in xs):+.2f}, "
                             f"{max(x['rise'] for x in xs):+.2f}")
            else:
                cells.append('-')
        print(f"{label} | {lo:.2f} to {hi:.2f} | {cells[0]} | {cells[1]}")
