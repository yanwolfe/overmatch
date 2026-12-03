"""sameworld.py DRIVE_A DRIVE_B: do two drives of one workload step one world? Compares, tick by
tick over their common ticks, the world fields `drive_price.WORLD_FIELDS` names (awake, and Avian's
constraints, pairs, points, touching pairs, colours), and prints the first tick that differs.
Game state only."""

import sys
from pathlib import Path

import capread as c
from drive_price import world

a, b = (c.Drive(Path(f)) for f in sys.argv[1:3])
ta, tb = {r["tick"]: r for r in a.rows}, {r["tick"]: r for r in b.rows}
common = sorted(set(ta) & set(tb))
differ = [t for t in common if world(ta[t]) != world(tb[t])]
print(f"{a.name} / {b.name}: {len(common)} common ticks ({len(ta)} / {len(tb)}); differ on {len(differ)}; "
      f"first {differ[0] if differ else 'none'}; last {differ[-1] if differ else 'none'}")
