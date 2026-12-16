"""Fixture 4's table (the wake on the heap): per run, the step a dropped box wakes the parked tank,
the hull's vertical speed and what carried it there, and what followed over the 2 s window.
Usage: python3 wake_table.py <wake_probe output>."""
import json
import sys
from collections import defaultdict

wake, heap = defaultdict(list), defaultdict(list)
for line in open(sys.argv[1]):
    tag, _, body = line.partition(' ')
    if tag == 'WAKE':
        row = json.loads(body)
        wake[row['case']].append(row)
    elif tag == 'HEAP':
        row = json.loads(body)
        if row['phase'] == 'wake':
            heap[row['case']].append(row)

print('| run | wake step: hull vy (m/s); support, run face, bump stop (kN up); clamp (kN) | '
      'then: lowest vy (m/s), sink (cm), largest bump stop (kN) | fastest piece after (m/s) | '
      'pinned, freed the step after |')
print('|---|---|---|---|---|')
for case in sorted(wake):
    rows, steps = wake[case], heap[case]
    k = next(i for i, row in enumerate(rows) if not row['asleep'])
    at = rows[k]
    solver = at['solver_y']
    clamp = at.get('free_n')
    clamp = '-' if clamp is None else f"{clamp / 1e3:.0f}"
    after = rows[k:]
    stops = max(row['solver_y'].get('bump stop', 0.0) for row in after)
    fast = max(step['fast'] for step in steps[k:])
    nxt = steps[k + 1]
    print(f"| {case} | {at['vy']:+.3f}; {at['support_y'] / 1e3:.0f}, "
          f"{solver.get('run face', 0.0) / 1e3:.0f}, {solver.get('bump stop', 0.0) / 1e3:.0f}; {clamp} | "
          f"{min(row['vy'] for row in after):+.3f}, {-min(row['dy'] for row in after) * 100:.1f}, "
          f"{stops / 1e3:.0f} | {fast:.2f} | {nxt['pinned']}, {nxt['freed']} |")
print(f"\nHull weight {rows[0]['hull_weight'] / 1e3:.0f} kN; box {rows[0]['weight']:.0f} N.")
