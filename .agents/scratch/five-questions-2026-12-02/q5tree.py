"""q5tree.py CACHE_DIR DRIVE_DIR... : inside the freeze ticks' tree move (`collider_tree/update.rs`'s
`Insert<RigidBody>` observer), the samples by the first frame of the observer's own callees
(remove_proxy, add_proxy, `MovedProxies`), and the caller chain of the allocator samples. Game state
only."""

from __future__ import annotations

import collections
import sys
from pathlib import Path

from perfcache import Drive
from q5pairs import group


def main() -> int:
    cache_dir = Path(sys.argv[1])
    for folder in sys.argv[2:]:
        d = Drive(Path(folder), cache_dir)
        freeze = {k for k, r in enumerate(d.rows) if r["work"].get("froze_pieces", 0) > 0}
        callee, alloc = collections.Counter(), collections.Counter()
        for i in range(len(d.samples)):
            if not d.is_server(i) or d.tick_of(i) not in freeze:
                continue
            frames = d.frames(i)
            if group(frames) != "tree move":
                continue
            at = next(k for k, f in enumerate(frames) if "collider_tree/update.rs" in f)
            inner = [f for f in frames[:at] if " @vendor/avian3d" in f or " @obvhs" in f]
            callee[inner[-1].split(" @")[0][:90] + " @" + inner[-1].split(" @")[1][-40:] if inner else "(own code)"] += 1
            if "alloc" in frames[0] or "jemalloc" in frames[0]:
                alloc[" <- ".join(f.split(" @")[0][-60:] for f in frames[1:7])] += 1
        print(f"== {Path(folder).name}: tree move samples by callee")
        for k, v in callee.most_common():
            print(f"   {v:4d}  {k}")
        print("   allocator samples' callers:")
        for k, v in alloc.most_common(6):
            print(f"   {v:4d}  {k}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
