"""The steps around a traced run's deepest sink: python3 sink_steps.py TRACE.log CASE [SPAN]

TRACE.log is the throw probe's output under THROW_TRACE. Per step from SPAN before the deepest
sink to SPAN after it: the piece's height and lowest corner (m), its sink into the ground (mm),
speed (m/s) and spin (rad/s); the run's law points (k, N/m; spring k*depth, N) and the solver's
normal impulse by role over the step (N*s, along each point's normal); the piece's position along
the hull, from the hull's centre of mass (m, + towards the rear)."""
import json
import sys

log, case = sys.argv[1], sys.argv[2]
span = int(sys.argv[3]) if len(sys.argv) > 3 else 4
rows = {}
for line in open(log):
    if line.startswith('THROW '):
        r = json.loads(line[6:])
        if r['case'] == case:
            rows[r['tick']] = r
deep = max(rows, key=lambda t: rows[t]['sunk'])
print(f'{case}: deepest sink {rows[deep]["sunk"] * 1e3:.2f} mm at step {deep}')
for t in range(deep - span, deep + span + 1):
    if t not in rows:
        continue
    r = rows[t]
    run = [c for c in r['contacts'] if c['role'] == 'soft run']
    spring = sum(c.get('spring', 0.0) for c in run)
    by_role = {}
    for c in r['contacts']:
        by_role[c['role']] = by_role.get(c['role'], 0.0) + c['jn']
    impulses = ' '.join(f'{k} {v:+.1f}' for k, v in sorted(by_role.items()))
    faces = sorted({c.get('face', '-') for c in run})
    print(f"t{t} y={r['x'][1]:+.4f} low={r['low']:+.4f} sunk={r['sunk'] * 1e3:6.2f} mm "
          f"v={r['speed']:.3f} |w|={sum(x * x for x in r['w']) ** 0.5:.2f} run points {len(run)} "
          f"faces {faces} spring {spring / 1e3:.1f} kN | impulse (N*s): {impulses}")
