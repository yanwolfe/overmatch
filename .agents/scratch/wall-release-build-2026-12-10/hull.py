"""The hull through a start (the game's environment destruction model, game state only).
python3 hull.py <start jsonl>...
Per start: the hull's slowest speed in the 2 s after the first touch, m/s, and when; then at 0,
0.25, 0.5, 0.75, 1, 1.5 and 2 s its speed m/s, its height over its height at the touch m, its
turn rate rad/s, and its contact points on the construction (hull, belts)."""
import sys

sys.path.insert(0, sys.path[0])
from read_build import Start, norm  # noqa: E402

for path in sys.argv[1:]:
    s = Start(path)
    y0 = s.steps[s.first]['tank'][0][1]
    span = [(norm(st['tank'][1]), step - s.first) for step, st in s.steps.items()
            if s.first <= step <= s.first + round(2.0 / s.dt) and st['tank']]
    low, at = min(span)
    out = []
    for t in (0, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0):
        st = s.steps.get(s.first + round(t / s.dt))
        if not st or not st['tank']:
            continue
        pos, v, w, _ = st['tank']
        out.append(f"{t:g}s {norm(v):.2f} dy {pos[1] - y0:+.2f} w {norm(w):.2f} touch {st['touch'][0]},{st['touch'][1]}")
    print(f'{s.arm}-{s.bake}-{s.drive}: slowest {low:.2f} m/s at {at * s.dt:.2f} s | ' + ' | '.join(out))
