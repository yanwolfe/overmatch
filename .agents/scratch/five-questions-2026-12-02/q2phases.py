"""q2phases.py SESSION_OUT FIRST_TICK LAST_TICK : the mean wall and process CPU of every recorder
phase over the ticks given, every hall drive side by side. Game state only."""

import gzip
import json
import statistics
import sys
from pathlib import Path

out, lo, hi = Path(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3])


def means(folder: Path):
    lines = json.load(gzip.open(folder / "ticks.json.gz", "rt"))
    rows = [t for line in lines for t in line["ticks"] if lo <= t["tick"] <= hi]
    keys = rows[0]["phases_us"].keys()
    wall = {k: statistics.fmean(r["phases_us"][k] for r in rows) for k in keys}
    cpu = {k: statistics.fmean(r["phases_cpu_us"][k] for r in rows) for k in keys}
    wall["tick_us"] = statistics.fmean(r["tick_us"] for r in rows)
    cpu["tick_us"] = statistics.fmean(r["tick_cpu_us"] for r in rows)
    return wall, cpu


drives = [(arm, f) for arm in ("hall-off", "hall-other", "hall-batch", "hall-idle") for f in sorted((out / arm).iterdir())]
table = {f"{arm}/{f.name}": means(f) for arm, f in drives}
names = list(table)
keys = list(next(iter(table.values()))[0])
print("phase, wall us (CPU us): " + " | ".join(names))
for k in keys:
    print(f"{k:28s} " + " | ".join(f"{table[n][0][k]:8.0f} ({table[n][1][k]:6.0f})" for n in names))
