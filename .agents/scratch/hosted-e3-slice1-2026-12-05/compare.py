"""compare.py BEFORE AFTER: two `read.py` outputs of one workload's three trajectories, paired by
trajectory. Game state only: ticks of the game server, its loose building pieces and its tanks.

A server-driven drive steps the same world on every build that changes no result, so a trajectory's
60 s bins hold the same ticks on both builds when their awake counts match. Per trajectory it prints
each stage's whole-run mean on both builds and their ratio, and the ratio of the mean tick per bin
over the bins both builds simulated whole (the last bin is cut by the 600 wall s, at a different
simulated second on each build, and is left out). The belts' pass is compared as one row: the
before build's `belt_contacts` against the after build's `belt_read + belt_settle + belt_close`.
"""

from __future__ import annotations

import re
import statistics
import sys
from pathlib import Path

BELTS = ("belt_contacts", "belt_read", "belt_settle", "belt_close")


def drives(path: Path) -> list[dict]:
    out = []
    for block in path.read_text().split("\n== ")[0:]:
        if "trajectory" not in block.split("\n", 1)[0]:
            continue
        stages, bins, section = {}, [], None
        for line in block.splitlines():
            if line.startswith("stage, ms a tick"):
                section = "stage"
            elif line.startswith("60 s bins"):
                section = "bins"
            elif line.startswith(("belts,", "over-budget", "falls")):
                section = None
            elif section == "stage" and (m := re.match(r"\s+(.+?)\s+(-?[\d.]+) \|", line)):
                stages[m.group(1)] = float(m.group(2))
            elif section == "bins" and (m := re.match(r"\s+(\d+) \|\s+([\d.]+) \|.*?\|\s+(\d+) \|", line)):
                bins.append((int(m.group(1)), float(m.group(2)), int(m.group(3))))
        stages["belts' pass"] = sum(stages.pop(name, 0.0) for name in BELTS)
        tick = float(re.search(r"tick: mean ([\d.]+) ms", block).group(1))
        out.append({"tick": tick, "stages": stages, "bins": bins})
    return out


def main() -> int:
    before, after = (drives(Path(p)) for p in sys.argv[1:3])
    for t, (b, a) in enumerate(zip(before, after)):
        print(f"== trajectory {t}: mean tick {b['tick']:.2f} -> {a['tick']:.2f} ms, ratio {a['tick'] / b['tick']:.3f}")
        paired = [(x, y) for x, y in zip(b["bins"][:-1], a["bins"][:-1]) if x[0] == y[0]]
        same = all(x[2] == y[2] for x, y in paired)
        ratios = [y[1] / x[1] for x, y in paired]
        print(f"  {len(paired)} whole 60 s bins, awake means {'identical' if same else 'DIFFER'}; tick ratio per bin "
              f"{min(ratios):.3f} to {max(ratios):.3f}, median {statistics.median(ratios):.3f}")
        for name in sorted(b["stages"], key=b["stages"].get, reverse=True):
            x, y = b["stages"][name], a["stages"].get(name, 0.0)
            if max(x, y) >= 0.03:
                print(f"  {name:24} {x:6.2f} -> {y:6.2f} ms ({y - x:+.2f}, ratio {y / x if x else float('nan'):.3f})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
