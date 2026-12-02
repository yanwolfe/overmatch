#!/usr/bin/env python3
"""TEMPORARY, never merges (the game's building-destruction model, game state only): awake pieces in
each tank's island, per tick, in each half of a common tick range, so one drive yields four
sub-samples (two tanks at separate breaches, two halves).

    tank_split.py MAX_T SERVER_LOG...
"""
import sys
from pathlib import Path
from statistics import fmean

sys.path.insert(0, str(Path(__file__).parent))
import cc_analyse  # noqa: E402

max_t = int(sys.argv[1])
for path in sys.argv[2:]:
    rows = [r for r in cc_analyse.lines(open(path, errors="replace").read(), max_t) if r.get("tanks")]
    half = len(rows) // 2
    cells = []
    for part in (rows[:half], rows[half:]):
        tanks = len(part[0]["tanks"]["per_tank"])
        cells += [fmean(r["tanks"]["per_tank"][k] for r in part) for k in range(tanks)]
        cells.append(fmean(r["tanks"]["union"] for r in part))
    print(Path(path).parent.name, "ticks", rows[0]["t"], rows[-1]["t"],
          "| first half: tank0 %.1f tank1 %.1f union %.1f | second half: tank0 %.1f tank1 %.1f union %.1f" % tuple(cells))
