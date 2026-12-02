"""q5.py CACHE_DIR DRIVE_DIR... : what a freeze tick spends in `publication_ecs` (question 5 of
`hosted-profile-five-questions-2026-12-02.md`). Game state only.

A freeze tick is a tick whose work counts show pieces frozen (`froze_pieces > 0`). Its baseline is
the ticks two to six either side that froze, thawed and spawned nothing. Per class, the recorder's
`publication_ecs` and tick, and the server's samples a tick by system or task entry and by function
(`perf_read.site`); the freeze tick's excess over its baseline, by entry and by function, with
sample counts. Then per freeze tick: pieces frozen against its `publication_ecs`, and the excess
samples in the top entry against pieces frozen (does the work scale with what froze?).
"""

from __future__ import annotations

import collections
import os
import re
import statistics
import sys
from pathlib import Path

from perfcache import Drive, pr

ENTRY = re.compile(r" @(src/|vendor/|bevy_transform-|bevy_replicon|lightyear)")
LINE = re.compile(r":\d+$")


def entry(d: Drive, i: int) -> str:
    cut = d.cut(i)
    for f in reversed(cut):
        if ENTRY.search(d.table[f]):
            return LINE.sub("", d.table[f])
    return LINE.sub("", d.table[cut[-1]]) if cut else "(no frame)"


def main() -> int:
    cache_dir = Path(sys.argv[1])
    period_us = 1e6 / float(os.environ.get("OM_PERF_HZ", "1999"))
    for folder in sys.argv[2:]:
        folder = Path(folder)
        d = Drive(folder, cache_dir)
        w = lambda r, k: r["work"].get(k, 0)  # noqa: E731
        quiet = lambda r: w(r, "froze_pieces") == 0 and w(r, "thawed_pieces") == 0 and w(r, "colliders_added") == 0  # noqa: E731
        freeze = [k for k, r in enumerate(d.rows) if w(r, "froze_pieces") > 0]
        base = sorted({j for k in freeze for j in (*range(k - 6, k - 1), *range(k + 2, k + 7))
                       if 0 <= j < len(d.rows) and quiet(d.rows[j])})
        server = [i for i in range(len(d.samples)) if d.is_server(i)]
        by_tick: dict[int, list[int]] = collections.defaultdict(list)
        for i in server:
            k = d.tick_of(i)
            if k is not None:
                by_tick[k].append(i)
        print(f"== {folder.parent.name}/{folder.name}: {len(freeze)} freeze ticks, {len(base)} baseline ticks; "
              f"a sample {period_us:.0f} us")
        classes = {}
        for name, ks in (("freeze", freeze), ("baseline", base)):
            rows = [d.rows[k] for k in ks]
            e = collections.Counter(entry(d, i) for k in ks for i in by_tick[k])
            s = collections.Counter(pr.site(d.frames(i)) for k in ks for i in by_tick[k])
            classes[name] = (len(ks), e, s)
            print(f"   {name}: tick mean {statistics.fmean(r['tick_us'] for r in rows):.0f} us, publication_ecs mean "
                  f"{statistics.fmean(r['phases_us']['publication_ecs_us'] for r in rows):.0f} us (CPU "
                  f"{statistics.fmean(r['phases_cpu_us']['publication_ecs_us'] for r in rows):.0f}); samples "
                  f"{sum(e.values())} ({sum(e.values()) * period_us / len(ks):.0f} us a tick)")
        (nf, ef, sf), (nb, eb, sb) = classes["freeze"], classes["baseline"]
        for title, cf, cb in (("entry", ef, eb), ("function", sf, sb)):
            excess = sorted(((cf[x] * period_us / nf - cb[x] * period_us / nb, x) for x in set(cf) | set(cb)), reverse=True)
            print(f"\n   excess a freeze tick by {title}, us (freeze samples, baseline samples):")
            for ex, x in excess[:16]:
                print(f"     {ex:8.1f}  ({cf[x]}, {cb[x]})  {x[:160]}")
        top = max(set(ef), key=lambda x: ef[x] * period_us / nf - eb[x] * period_us / nb)
        print(f"\n   per freeze tick: pieces frozen, publication_ecs us, samples in {top[:80]}")
        for k in freeze:
            r = d.rows[k]
            n = sum(entry(d, i) == top for i in by_tick[k])
            print(f"     tick {r['tick']}: froze {w(r, 'froze_pieces')}, publication_ecs {r['phases_us']['publication_ecs_us']:.0f}, "
                  f"tick {r['tick_us']:.0f}, samples {len(by_tick[k])}, in top entry {n}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
