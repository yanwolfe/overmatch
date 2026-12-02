"""q3prepare.py CACHE_DIR FIRST_TICK LAST_TICK DRIVE_DIR... : inside `FactorPattern::prepare`
(`src/construction/fracture/parts.rs` 523 to 601 at the profiled commit), the hall fall's samples
by the line of `prepare` they are in and by their leaf: allocation (the allocator, `memcpy`,
`memset`), the B-tree sets, or the rest. Both callers (structure solve and seam pricing).
Game state only.
"""

from __future__ import annotations

import collections
import os
import sys
from pathlib import Path

from perfcache import Drive
from q3 import PARTS, parse, region

PHASES = [((524, 533), "graph build (a B-tree set per node)"),
          ((534, 535), "compare with the kept pattern"),
          ((536, 542), "keep the new pattern (clone)"),
          ((543, 562), "minimum-degree order (set erase and insert)"),
          ((563, 576), "front blocks"),
          ((577, 588), "column allocation"),
          ((589, 601), "prior lists and store")]


def leaf(frames: list[str]) -> str:
    top = frames[0]
    if any(k in top for k in ("jemalloc", "malloc", "free", "realloc", "__rust_", "sdallocx", "rallocx", "mallocx")):
        return "allocator"
    if any(k in top for k in ("memcpy", "memmove", "memset")):
        return "copy and fill"
    if any("collections/btree" in f for f in frames[:12]):
        return "B-tree set code"
    return "the rest"


def main() -> int:
    cache_dir, lo, hi = Path(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3])
    period_ms = 1e3 / float(os.environ.get("OM_PERF_HZ", "1999"))
    for folder in sys.argv[4:]:
        d = Drive(Path(folder), cache_dir)
        ks = {k for k, r in enumerate(d.rows) if lo <= r["tick"] <= hi}
        n = len(ks)
        by_phase, by_leaf = collections.Counter(), collections.Counter()
        total = 0
        for i in range(len(d.samples)):
            if not d.is_server(i) or d.tick_of(i) not in ks:
                continue
            frames = d.frames(i)
            r = region(frames)
            if r is None or not r[1].startswith("pattern rebuild"):
                continue
            total += 1
            parsed = [parse(f) for f in frames]
            line = next((ln for name, src, ln in parsed if src == PARTS and 523 <= ln <= 601
                         and (name == "prepare" or name.endswith("FactorPattern>::prepare"))), -1)
            by_phase[next((name for (a, b), name in PHASES if a <= line <= b), f"line {line}")] += 1
            by_leaf[leaf(frames)] += 1
        print(f"== {Path(folder).parent.name}/{Path(folder).name}: prepare {total} samples, {total * period_ms / n:.2f} ms a tick")
        for title, c in (("by line", by_phase), ("by leaf", by_leaf)):
            print("   " + title + ": " + "; ".join(f"{k} {v} ({v * period_ms / n:.2f} ms)" for k, v in c.most_common()))
    return 0


if __name__ == "__main__":
    sys.exit(main())
