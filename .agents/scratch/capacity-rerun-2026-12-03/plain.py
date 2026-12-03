"""plain.py DRIVE_DIR...: open-ground drives with nothing felled (30 tanks, one tank at rest, one
driving), the whole observation, one line per drive. Game state only. Estimators: `capread.py`."""

import sys
from pathlib import Path

import capread as c

for folder in sys.argv[1:]:
    d = c.Drive(Path(folder))
    w = c.whole(d.rows)
    tanks = d.rows[0]["tanks"]
    lag = d.lag_ms()
    step = c.mean(d.rows, lambda r: r["phases_us"]["physics_step_us"]) / 1e3
    narrow = c.mean(d.rows, lambda r: r["avian"]["narrow_phase_us"]) / 1e3
    print(f"{d.name}: {'VALID' if d.result['valid'] else 'INVALID ' + str(d.result['invalid'])}; {tanks} tanks, "
          f"{w['ticks']} ticks; mean {w['mean']:.3f} p50 {w['p50']:.3f} p99 {w['p99']:.3f} max {w['max']:.2f} ms; "
          f"late {w['late']}; CPUs busy {w['busy']:.3f}; mean / tank {w['mean'] / tanks:.3f} ms; physics step "
          f"{step:.3f} ms, narrow phase {narrow:.3f} ms, pairs {c.mean(d.rows, lambda r: r['avian']['pairs']):.0f}, "
          f"constraints {c.mean(d.rows, lambda r: r['avian']['constraints']):.1f}; lag worst {max(lag):.0f} end {lag[-1]:.0f} ms")
