"""The follow-up's reading, each phase's fastest piece:
python3 phase_read.py phase-16.jsonl heap-16.jsonl > phase-16.txt

phase-N.jsonl holds the first 12 seeds of both drives, rerun with the instrument's per-phase throw
records (`throws`); heap-N.jsonl is the full run at the same scale. First, whether every reading the
full run has is the same, bit for bit, in the rerun. Then, per start and phase, the fastest piece a
run or a stop bore on: its speed after its step (m/s) and that speed's parts (up, along the ground),
its mass (kg), its run law last step and in that step (kN): loaded (the law bears in the step), a
release (it bore last step and bears nothing now) or none; and its hardest pair by step impulse."""
import json
import sys

rerun = [json.loads(line) for line in open(sys.argv[1]) if line.strip()]
full = {(r['case'], r['seed']): r for r in map(json.loads, open(sys.argv[2])) if r}
same = sum({k: v for k, v in r.items() if k != 'throws'} == full[(r['case'], r['seed'])]
           for r in rerun)
print(f'{sys.argv[1]}: {same} of {len(rerun)} starts equal the full run bit for bit, '
      f'every reading but the per-phase throws')
kinds = {}
for r in sorted(rerun, key=lambda r: (r['case'], r['seed'])):
    for phase, t in r['throws'].items():
        if not t:
            continue
        v = t['v_after']
        speed = sum(x * x for x in v) ** 0.5
        kind = 'loaded' if t['law_now_n'] > 0 else 'release' if t['law_before_n'] > 0 else 'none'
        top = max(t['pairs'], key=lambda p: p['step_n'], default=None)
        hard = '-' if top is None else f"{top['with']} {top['step_n'] / 1e3:.1f} kN"
        key = (r['case'], phase)
        kinds.setdefault(key, []).append((speed, kind, top['with'] if top else '-', v[1]))
        print(f"{r['case']} seed {r['seed']} {phase}: {speed:.2f} m/s (up {v[1]:+.2f}, along the "
              f"ground {(v[0] ** 2 + v[2] ** 2) ** 0.5:.2f}), {t['mass']:.0f} kg, run law "
              f"{t['law_before_n'] / 1e3:.1f} -> {t['law_now_n'] / 1e3:.1f} kN ({kind}), hardest {hard}")
print()
for (case, phase), rows in sorted(kinds.items()):
    speeds = sorted(s for s, *_ in rows)
    count = lambda i: {k: sum(1 for row in rows if row[i] == k) for k in sorted({row[i] for row in rows})}
    down = sum(1 for row in rows if row[3] < 0)
    print(f'{case}, {phase}: speeds {speeds[0]:.2f} to {speeds[-1]:.2f} m/s, median '
          f'{speeds[len(speeds) // 2]:.2f}; run law {count(1)}; hardest pair {count(2)}; moving down in '
          f'{down} of {len(rows)}')
