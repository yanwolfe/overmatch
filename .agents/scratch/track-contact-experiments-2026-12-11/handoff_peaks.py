"""Where each hand-off run peaks (the game's track physics on loose building pieces, game state only).

handoff_peaks.py <label>=<handoff.jsonl> ...

Per arm and run, the pivot's peak speed (ticks 64 to 511) and, at its tick: the piece's place along
the run in the hull's frame (z, m; the run's rear end is where the run last bears it), whether the
run bears it, and the run's law spring on it the tick before, at and after the peak.
"""
import json
import sys

BELT = 0.236

print(
    "| Arm | Case | Pivot peak (x belt) | Tick | z at peak (m) | z at last borne tick (m) | Borne | "
    "Law kN before / at / after |"
)
print("|---|---|---|---|---|---|---|---|")
for arg in sys.argv[1:]:
    label, path = arg.split("=")
    runs = {}
    for line in open(path):
        r = json.loads(line)
        runs.setdefault(r["case"], []).append(r)
    for case, rs in sorted(runs.items()):
        t = max(range(64, len(rs)), key=lambda i: rs[i]["speed"])
        last = max(r["t"] for r in rs if r["bears"])
        laws = " / ".join(f'{rs[i]["spring"] / 1e3:.1f}' for i in (t - 1, t, min(t + 1, len(rs) - 1)))
        print(
            f'| {label} | {case} | {rs[t]["speed"]:.3f} ({rs[t]["speed"] / BELT:.1f}) | {t} | '
            f'{rs[t]["z"]:+.3f} | {rs[last]["z"]:+.3f} | {rs[t]["bears"]} | {laws} |'
        )
