#!/usr/bin/env python3
"""TEMPORARY, never merges (the game's building-destruction model, game state only): per felled
construction, the seconds from its felling to zero awake pieces, from the server's 1 s stats lines.

A stats line carries the ticks of its period and, per target construction, its awake pieces. The
felling is the start of the first period with an awake piece; zero awake is the end of the last
period with one. Resolution: one period (about 32 ticks). A construction still awake at the last
line is censored and printed with ">".

    houses.py SERVER_LOG [--json]
"""
import json
import sys

TICK_HZ = 32  # the server's fixed tick rate


def per_house(path):
    close, awake = [], {}
    total = 0
    for line in open(path, errors="replace"):
        if '"loadtest"' not in line:
            continue
        row = json.loads(line[line.index("{"):])
        total += row["ticks"]
        close.append(total)
        for target in row["loadtest"]["targets"]:
            awake.setdefault(target["id"], []).append(target["awake"])
    out = {}
    for house, counts in awake.items():
        periods = [i for i, n in enumerate(counts) if n]
        if not periods:
            out[house] = None
            continue
        first, last = periods[0], periods[-1]
        start = close[first - 1] if first else 0
        out[house] = {"s": (close[last] - start) / TICK_HZ, "censored": last == len(counts) - 1,
                      "peak_awake": max(counts)}
    return out


if __name__ == "__main__":
    result = per_house(sys.argv[1])
    if "--json" in sys.argv:
        print(json.dumps(result))
    else:
        for house, r in result.items():
            print(house, "-" if r is None else f"{'>' if r['censored'] else ''}{r['s']:.1f} s peak {r['peak_awake']}")
