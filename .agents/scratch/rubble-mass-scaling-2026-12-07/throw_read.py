"""The single-piece runs' reading: python3 throw_read.py throwsum.jsonl > throw-table.md

One THROWSUM record per run (the throw probe at this lane's instrument commit): a brick or a block
by the right run's middle station of the shipped tank on flat ground, at 1, 4, 16 and 64 times its
mass and inertia with its shape kept, three nudged starts each, in three drives:
- under: 2 s at rest under the station, then 8 s of a neutral pivot;
- straight-1, straight-5: the piece on the run's line ahead of the belts, the tank holding 1 or
  5 m/s until the piece is 2 s behind the belts.

Per run: the sink at rest (the piece's deepest point into the ground, mm): under a resting station
for the pivot, under its own weight before the belts reach it for the straights; the deepest sink
in the drive (mm); the peak speed (m/s) and its step; the releases (a step where the run's law bore
on the piece the step before and bears nothing now), the largest speed change in one and the sink
it entered with; and the throw step (of the peak's step and the two before it, the one that adds the
most speed), whether it is a release."""
import json
import sys

rows = [json.loads(line) for path in sys.argv[1:] for line in open(path) if line.strip()]
key = {'under': 0, 'straight-1': 1, 'straight-5': 2}


def order(r):
    drive, size = r['case'].split('/')
    return (size != 'brick', key[drive], float(r['scale']), float(r['nudge_mm'] or 0))


def span(values, fmt):
    lo, hi = min(values), max(values)
    return f'{lo:{fmt}}' if f'{lo:{fmt}}' == f'{hi:{fmt}}' else f'{lo:{fmt}} to {hi:{fmt}}'


print('Over the three nudges, the range of each reading:')
print()
print('| piece | drive | scale | mass (kg) | sink at rest (mm) | deepest sink in the drive (mm) | '
      'peak (m/s) | throw step a release | releases with dv over 0.1 m/s |')
print('|---|---|---|---|---|---|---|---|---|')
groups = {}
for r in sorted(rows, key=order):
    drive, size = r['case'].split('/')
    groups.setdefault((size, drive, r['scale']), []).append(r)
for (size, drive, scale), runs in groups.items():
    rest = [(r['rest_max'] if drive == 'under' else r['own_sunk']) * 1e3 for r in runs]
    throws = sum(bool((r['throw_step'] or {}).get('release')) for r in runs)
    big = sum(x['dv'] > 0.1 for r in runs for x in r['releases'])
    print(f"| {size} | {drive} | {scale} | {runs[0]['mass']:.1f} | {span(rest, '.2f')} | "
          f"{span([r['drive_max'] * 1e3 for r in runs], '.1f')} | {span([r['peak'] for r in runs], '.2f')} | "
          f"{throws} of {len(runs)} | {big} |")
print()
print('Each run:')
print()
print('| piece | drive | scale | nudge (mm) | mass (kg) | sink at rest (mm) | deepest sink in the '
      'drive (mm) | peak (m/s) | its step | releases | largest release dv (m/s), sink entering '
      '(mm) | throw step a release | sink entering it (mm) |')
print('|---|---|---|---|---|---|---|---|---|---|---|---|---|')
for r in sorted(rows, key=order):
    drive, size = r['case'].split('/')
    rest = r['rest_max'] if drive == 'under' else r['own_sunk']
    rest = '-' if rest is None else f'{rest * 1e3:.2f}'
    rel = r['releases']
    big = max(rel, key=lambda x: x['dv'], default=None)
    big = '-' if big is None else f"{big['dv']:.3f}, {big['sunk_entering'] * 1e3:.1f}"
    t = r['throw_step'] or {}
    print(f"| {size} | {drive} | {r['scale']} | {r['nudge_mm'] or '0'} | {r['mass']:.2f} | {rest} | "
          f"{r['drive_max'] * 1e3:.2f} | {r['peak']:.3f} | {r['peak_tick']} | {len(rel)} | {big} | "
          f"{'yes' if t.get('release') else 'no'} | {t.get('sunk_entering', 0) * 1e3:.1f} |")
