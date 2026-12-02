#!/usr/bin/env python3
"""Landing-bearing counts, play causes (game state only): the moving owner's law runs that failed
joints in one drive: group size, spin, cause, and whether the group was in a recorded contact that
tick. Every number is MEASURED on that drive.

Usage: play_moving.py SERVER_LOG
"""
import json
import math
import sys
from collections import Counter


def main():
    runs = []
    for raw in open(sys.argv[1], errors="replace"):
        at = raw.find("rest_diag {")
        if at < 0 or '"k":"law"' not in raw or '"moving":true' not in raw:
            continue
        line = json.loads(raw[at + len("rest_diag "):])
        if line.get("fail"):
            runs.append(line)
    spins = sorted(math.sqrt(sum(s * s for s in r["spin"])) for r in runs)
    sizes = Counter(r["pre"][0] for r in runs)
    causes = Counter(f[1] for r in runs for f in r["fail"])
    opened = sum(1 for r in runs for f in r["fail"] if f[5])
    already = sum(1 for r in runs for f in r["fail"] if f[5] and r["pre"][1] > 0)
    print(f"runs failing joints: {len(runs)}; joints failed {sum(len(r['fail']) for r in runs)}, "
          f"opened {opened}; causes {dict(causes)}")
    print(f"group sizes (chunks: runs): {dict(sorted(sizes.items()))}")
    if spins:
        print(f"spin rad/s: min {spins[0]:.3f}, median {spins[len(spins) // 2]:.3f}, max {spins[-1]:.3f}")
    print(f"runs on groups that already held a cracked joint: {sum(1 for r in runs if r['pre'][1] > 0)}")
    print(f"pieces from their splits: {sum(len(r.get('split', [])) for r in runs)}, single-chunk "
          f"{sum(1 for r in runs for s in r.get('split', []) if s == 1)}")


if __name__ == "__main__":
    main()
