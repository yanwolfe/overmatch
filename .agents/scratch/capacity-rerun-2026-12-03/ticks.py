"""ticks.py DRIVE_DIR FIRST LAST: each tick from FIRST to LAST with its awake count and its five
largest additive stage times (`collapse.ram_parts`), ms. Game state only."""

import sys
from pathlib import Path

import capread as c
from collapse import ram_parts

d = c.Drive(Path(sys.argv[1]))
lo, hi = int(sys.argv[2]), int(sys.argv[3])
for r in d.rows:
    if lo <= r["tick"] <= hi:
        parts = sorted(ram_parts(r).items(), key=lambda kv: -kv[1])[:5]
        print(f"tick {r['tick']} sim {d.sim_s(r):.2f} s: {r['tick_us'] / 1e3:.1f} ms, awake {r['awake']}; "
              + ", ".join(f"{k} {v / 1e3:.1f}" for k, v in parts))
