"""bins.py DRIVE_DIR...: one drive's 10 s bins on the simulated clock: tick mean, ticks over budget,
awake mean and max, CPUs busy, and the world's lag at the bin's last tick. Game state only."""

import sys
from pathlib import Path

import capread as c

for folder in sys.argv[1:]:
    d = c.Drive(Path(folder))
    lag = dict(zip((r["tick"] for r in d.rows), d.lag_ms()))
    print(f"== {d.name}: sim s | tick ms | late | awake mean / max | CPUs busy | lag at end ms")
    for b, rs in sorted(c.bins(d).items()):
        print(f"{b * 10:4.0f} | {c.mean(rs, lambda r: r['tick_us']) / 1e3:6.2f} | {sum(map(c.is_late, rs)):3d} | "
              f"{c.mean(rs, lambda r: r['awake']):5.0f} / {max(r['awake'] for r in rs):4d} | {c.busy(rs):.2f} | "
              f"{lag[rs[-1]['tick']]:.0f}")
