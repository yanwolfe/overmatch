"""Per-tick trace of one or more throw-probe cases: python3 tmp/p1_trace.py LOG [CASE].
Prints tick, the piece's ground sink (mm), its height, speed, and each role's impulse on it (N*s)
for ticks where something touches it."""
import json
import re
import sys

want = sys.argv[2] if len(sys.argv) > 2 else None
for line in open(sys.argv[1], errors="replace"):
    m = re.search(r"THROW (\{.*\})\s*$", line)
    if not m:
        continue
    row = json.loads(m.group(1))
    if want and row["case"] != want:
        continue
    sums = {k: round(v[2][1], 2) for k, v in row["sums"].items()}
    roles = sorted({c["role"] for c in row["contacts"]})
    print(f'{row["case"]} t{row["tick"]} piv={int(row["pivot"])} sunk={row["sunk"]*1e3:.2f}mm '
          f'low={row["low"]*1e3:.1f}mm v={row["speed"]:.3f} w={sum(x*x for x in row["w"])**0.5:.2f} '
          f'Jy={sums} roles={roles}')
