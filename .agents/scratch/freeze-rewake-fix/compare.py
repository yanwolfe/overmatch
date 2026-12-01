#!/usr/bin/env python3
"""Two order-test drives' per-tick rows compared (game state only): for each field of
`drive_price`'s world fingerprint, and for every work count both runs carry, the first recorder
tick where the two runs differ.

    python3 -I .agents/scratch/freeze-rewake-fix/compare.py SERVER_LOG_A SERVER_LOG_B
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from rows import drive_price, ticks  # noqa: E402

# Counts read off a clock rather than the world.
TIMING = {"process_cpu_reads"}


def fields(tick):
    out = dict(zip(drive_price.WORLD_FIELDS, drive_price.world(tick)))
    out.update({f"work.{name}": n for name, n in tick["work"].items() if name not in TIMING})
    return out


def main():
    a, b = ticks(sys.argv[1]), ticks(sys.argv[2])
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
