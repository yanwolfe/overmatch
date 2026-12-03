"""e3blocks.py DRIVE_DIR...: an E3 drive split at the 2 December re-run's slow blocks (170-230,
390-450 and 490-550 simulated s, MEASURED there) against the rest from 10 s: ticks, tick mean, CPUs
busy, Avian's narrow phase (wall ms, pairs, us a pair), awake. On a build that steps the 2 December
world these are the same ticks, so the narrow phase in the blocks reads against that run's 12.06 ms.
Game state only."""

import sys
from pathlib import Path

import capread as c

BLOCKS = ((170, 230), (390, 450), (490, 550))

for folder in sys.argv[1:]:
    d = c.Drive(Path(folder))
    inside = [r for lo, hi in BLOCKS for r in d.window(lo, hi)]
    ticks = {r["tick"] for r in inside}
    rest = [r for r in d.window(10, float("inf")) if r["tick"] not in ticks]
    parts = [(f"{lo}-{hi} s", d.window(lo, hi)) for lo, hi in BLOCKS]
    for name, rows in (*parts, ("2 Dec slow blocks", inside), ("rest from 10 s", rest)):
        narrow = c.mean(rows, lambda r: r["avian"]["narrow_phase_us"]) / 1e3
        pairs = c.mean(rows, lambda r: r["avian"]["pairs"])
        print(f"{d.name} {name}: {len(rows)} ticks; tick mean {c.mean(rows, lambda r: r['tick_us']) / 1e3:.2f} ms; "
              f"late {100 * sum(map(c.is_late, rows)) / len(rows):.1f} %; CPUs busy {c.busy(rows):.3f}; narrow "
              f"{narrow:.2f} ms over {pairs:,.0f} pairs, {1e3 * narrow / pairs:.3f} us a pair; awake "
              f"{c.mean(rows, lambda r: r['awake']):.0f}")
