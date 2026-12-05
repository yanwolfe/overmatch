"""E3 ruler: on the lost state's first form's trajectory 0 drive, the hall tank's return before
recorder tick 6318: where its distance from its origin was least, and the last tick it travelled
forward (row forward velocity above zero) on that return. Game state only. Output in
`leg-replay.txt`."""
import math
import sys
from pathlib import Path

sys.path.insert(0, ".agents/scratch/e3-ruler-2026-12-04")
import readings  # noqa: E402

rows = readings.ticks(Path("tmp/e3-t0"))
series = [tick["tanks_at"][0] for tick in rows]
first = next(i for i, row in enumerate(series) if any(row["drive"]))
origin = series[first - 1]["at_m"]
end = next(i for i, tick in enumerate(rows) if tick["tick"] == 6318)
start = max(i for i in range(first, end) if series[i]["drive"][0] > 0) + 1  # the return's first tick
away = [math.dist(series[i]["at_m"], origin) for i in range(start, end)]
least = min(range(len(away)), key=away.__getitem__)
forward = [i for i in range(start, end) if series[i]["forward_m_s"] > 0]
print(f"return from tick {rows[start]['tick']}; least distance {away[least]:.3f} m at tick {rows[start + least]['tick']}")
last = forward[-1]
print(f"last forward tick {rows[last]['tick']}: {math.dist(series[last]['at_m'], origin):.3f} m, "
      f"forward {series[last]['forward_m_s']:.4f} m/s; forward ticks after the least: "
      f"{[rows[i]['tick'] for i in forward if i >= start + least]}")
for i in range(start + least - 2, start + least + 6):
    print(f"  tick {rows[i]['tick']}: {math.dist(series[i]['at_m'], origin):.3f} m, forward {series[i]['forward_m_s']:.4f} m/s")
