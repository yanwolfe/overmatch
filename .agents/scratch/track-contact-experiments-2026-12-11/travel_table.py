"""Speed against travel in the board probe's parked runs (the game's track physics on loose building
pieces, game state only).

travel_table.py <label> <board.jsonl>

Per parked run, from tick SPAWN on: the peak speed the body reports at the step's end, the range of
its centre's and its pressed end's heights, and the largest height change of the centre in one tick
against what the reported vertical speed would move it in that tick (|vy| x dt). A reported speed
the positions do not follow is a velocity the next step's contact correction cancels; one they do
follow is motion.
"""
import json
import sys

SPAWN = 8
DT = 1.0 / 32.0


def load(path):
    runs = {}
    for line in open(path):
        r = json.loads(line)
        runs.setdefault(r["case"], []).append(r)
    return runs


print(
    f"| Arm | Case | Peak speed from tick {SPAWN} | Centre height range (mm) | End height range (mm) | "
    "Largest centre move in a tick (mm) | Peak |vy| x dt (mm) |"
)
print("|---|---|---|---|---|---|---|")
label = sys.argv[1]
for case, rs in sorted(load(sys.argv[2]).items()):
    if case.startswith("phase3"):
        continue
    rs = rs[SPAWN:]
    speed = max(sum(x * x for x in r["v"]) ** 0.5 for r in rs)
    ys = [r["y"] for r in rs]
    ends = [r["end_y"] for r in rs]
    step = max(abs(b["y"] - a["y"]) for a, b in zip(rs, rs[1:]))
    vy = max(abs(r["v"][1]) for r in rs)
    print(
        f"| {label} | {case} | {speed:.3f} | {(max(ys) - min(ys)) * 1e3:.1f} | "
        f"{(max(ends) - min(ends)) * 1e3:.1f} | {step * 1e3:.1f} | {vy * DT * 1e3:.1f} |"
    )
