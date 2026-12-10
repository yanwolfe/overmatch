"""The largest releases a start makes, by kinetic energy at their first step.
python3 first.py <n> <start jsonl>...

Per start, its n released pieces (parent -1) of greatest kinetic energy at their first step: kg,
chunks freed by the contact law, fastest chunk m/s, V m/s and its source (`read_build.py`), the
multiple of 2V + g dt, KE J, and the energy the hull's and run's contacts gave the pair, J."""
import sys

sys.path.insert(0, sys.path[0])
from read_build import G, Start  # noqa: E402

n = int(sys.argv[1])
for path in sys.argv[2:]:
    s = Start(path)
    g_dt = G * s.dt
    out = []
    for b in s.births:
        rows = s.rows(b)
        if not rows or b['parent'] != -1 or rows[0][0] != b['step']:
            continue
        step, r = rows[0]
        v, _ = s.reference(step, r)
        hull = sum(r[9][k][4] for k in ('hull', 'run') if k in r[9])
        out.append((r[5], r[1], b['freed'], r[6], v, r[6] / (2 * v + g_dt), hull, step - s.first, b['birth']))
    out.sort(reverse=True)
    print(f'{s.arm}-{s.bake}-{s.drive}: ' + '; '.join(
        f'+{rel} piece {e} {kg:.0f} kg freed {freed} fastest {fast:.2f} V {v:.2f} x {m:.2f} KE {ke:.0f} hull {hull:.0f}'
        for ke, kg, freed, fast, v, m, hull, rel, e in out[:n]))
