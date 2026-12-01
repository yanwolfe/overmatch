#!/usr/bin/env python3
"""Two order-test drives' per-tick rows compared (game state only): for each world-fingerprint
field (awake bodies, and the step's constraints, pairs, points, touching pairs and colours), and
for every work count both runs carry, the first recorder tick where the two runs differ.

    python3 -I .agents/scratch/freeze-rewake-fix/compare.py SERVER_LOG_A SERVER_LOG_B
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import rows  # noqa: E402

WORLD = ("constraints", "pairs", "points", "touching_pairs", "colors")
# Counts read off a clock rather than the world.
TIMING = {"process_cpu_reads"}


def fields(tick):
    out = {"awake": tick["awake"]}
    out.update({f"avian.{name}": tick["avian"][name] for name in WORLD})
    out.update({f"work.{name}": n for name, n in tick["work"].items() if name not in TIMING})
    return out


def main():
    a, b = rows.ticks(sys.argv[1]), rows.ticks(sys.argv[2])
    n = min(len(a), len(b))
    first = {}
    for ta, tb in zip(a[:n], b[:n]):
        fa, fb = fields(ta), fields(tb)
        for name in fa.keys() & fb.keys():
            if name not in first and fa[name] != fb[name]:
                first[name] = ta["tick"]
    print(f"compared {n} ticks ({len(a)} and {len(b)} recorded)")
    for name, tick in sorted(first.items(), key=lambda item: item[1]):
        print(f"{name}: first differs at tick {tick}")
    same = sorted(set(fields(a[0])) & set(fields(b[0])) - first.keys())
    print(f"identical in every compared tick: {len(same)} fields")


if __name__ == "__main__":
    main()
