"""q5drill.py CACHE_DIR DRIVE_DIR [MIN_FROZE] : inside the large freeze ticks, each top entry's
functions and two whole stacks. Game state only."""

from __future__ import annotations

import collections
import sys
from pathlib import Path

from perfcache import Drive, pr
from q5 import entry


def main() -> int:
    cache_dir, folder = Path(sys.argv[1]), Path(sys.argv[2])
    least = int(sys.argv[3]) if len(sys.argv) > 3 else 10
    d = Drive(folder, cache_dir)
    freeze = {k for k, r in enumerate(d.rows) if r["work"].get("froze_pieces", 0) >= least}
    inside = [i for i in range(len(d.samples)) if d.is_server(i) and d.tick_of(i) in freeze]
    by_entry = collections.defaultdict(list)
    for i in inside:
        by_entry[entry(d, i)].append(i)
    for name, ids in sorted(by_entry.items(), key=lambda x: -len(x[1]))[:9]:
        sites = collections.Counter(pr.site(d.frames(i)) for i in ids)
        print(f"\n## {len(ids)} samples in {len(freeze)} ticks: {name[:170]}")
        for s, c in sites.most_common(8):
            print(f"   {c:4d}  {s[:170]}")
        for i in ids[:2]:
            print("   stack:")
            for f in d.frames(i)[:34]:
                print(f"      {f[:170]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
