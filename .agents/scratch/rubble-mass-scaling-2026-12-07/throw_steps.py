"""Each start's fastest piece, its step: python3 throw_steps.py heap-N.jsonl [CASE] > throws-N.txt

Per start (the record's `throw`, the fastest piece a run or a stop bore on over the whole start):
the phase and step, the piece's mass (kg), its speed after the step (m/s) and its parts (up and
along the ground), its speed before, its run law last step and in it (N), and its three hardest
pairs by step impulse: what it meets, the direction that pushes the piece, the step's mean force
(N) and the deepest point (m). Then, per case, the counts of the hardest pair's partner."""
import json
import sys

rows = [json.loads(line) for line in open(sys.argv[1]) if line.strip()]
only = sys.argv[2] if len(sys.argv) > 2 else None
hardest = {}
for r in rows:
    if only and r['case'] != only:
        continue
    t = r.get('throw')
    if not t:
        continue
    a = r.get('approach', {}).get('ticks', 0)
    phase = 'approach' if t['tick'] < a else 'drive' if t['tick'] < a + r['drive']['ticks'] else 'stop'
    v = t['v_after']
    speed = sum(x * x for x in v) ** 0.5
    before = t['v_before']
    sb = '-' if before is None else f'{sum(x * x for x in before) ** 0.5:.2f}'
    pairs = sorted(t['pairs'], key=lambda p: -p['step_n'])
    if pairs:
        hardest.setdefault(r['case'], {}).setdefault(pairs[0]['with'], 0)
        hardest[r['case']][pairs[0]['with']] += 1
    top = '; '.join(f"{p['with']} push ({p['push'][0]:+.2f}, {p['push'][1]:+.2f}, {p['push'][2]:+.2f}) "
                    f"{p['step_n'] / 1e3:.1f} kN, deepest {p['pen_max']:.3f} m" for p in pairs[:3])
    print(f"{r['case']} seed {r['seed']}: {phase} step {t['tick']}, {t['mass']:.0f} kg, {speed:.2f} m/s "
          f"(up {v[1]:+.2f}, along the ground {(v[0] ** 2 + v[2] ** 2) ** 0.5:.2f}), before {sb}; run law "
          f"{t['law_before_n'] / 1e3:.1f} -> {t['law_now_n'] / 1e3:.1f} kN | {top}")
print()
for case, counts in sorted(hardest.items()):
    print(f'{case}: the hardest pair on the fastest piece meets {counts}')
