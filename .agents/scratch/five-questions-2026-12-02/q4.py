"""q4.py CACHE_DIR DRIVE_DIR... : what a felled house adds to every later quiet tick, by function
(question 4 of `hosted-profile-five-questions-2026-12-02.md`). Game state only.

Quiet windows as the capacity re-run's `quiet.py`: runs of at least 160 ticks (5 s) with no awake
piece, inside the observation; felled houses and frozen pieces are the tick lines' own per-target
counts (median over the window). Per window, the server's samples inside its ticks, per tick, by
its system or task entry (the outermost frame inside the innermost task or system boundary that
is game, Avian or Bevy transform code) and by function (`perf_read.site`). Then per entry and
function: its cost a tick in the first window and the last, and the least-squares slope on felled
houses over every window (µs a house, DERIVED). Sample counts beside every figure.
"""

from __future__ import annotations

import collections
import gzip
import json
import os
import re
import statistics
import sys
from pathlib import Path

from perfcache import Drive, pr

ENTRY = re.compile(r" @(src/|vendor/|bevy_transform-|bevy_replicon|lightyear)")
LINE = re.compile(r":\d+$")


def windows(d: Drive, observe_s: float):
    lines = d.lines
    rows = []
    for line in lines:
        frozen = sum(t["frozen"] for t in line["targets"])
        felled = sum(1 for t in line["targets"] if t["falls"] > 0)
        rows += [(k, frozen, felled) for k in line["ks"]]
    out, start = [], None
    for i, (k, _, _) in enumerate(rows + [(None, 0, 0)]):
        awake = 1 if k is None else d.rows[k]["awake"]
        if awake == 0 and start is None:
            start = i
        elif awake != 0 and start is not None:
            if i - start >= 160:
                seg = rows[start:i]
                out.append(([k for k, _, _ in seg], statistics.median(f for _, f, _ in seg),
                            statistics.median(h for _, _, h in seg)))
            start = None
    return out


def entry(d: Drive, i: int) -> str:
    cut = d.cut(i)
    for f in reversed(cut):
        if ENTRY.search(d.table[f]):
            return LINE.sub("", d.table[f])
    return LINE.sub("", d.table[cut[-1]]) if cut else "(no frame)"


def slope(xs, ys):
    mx, my = statistics.fmean(xs), statistics.fmean(ys)
    sxx = sum((x - mx) ** 2 for x in xs)
    return sum((x - mx) * (y - my) for x, y in zip(xs, ys)) / sxx if sxx else float("nan")


def main() -> int:
    cache_dir = Path(sys.argv[1])
    top = 22
    for folder in sys.argv[2:]:
        folder = Path(folder)
        d = Drive(folder, cache_dir)
        raw = json.load(gzip.open(folder / "ticks.json.gz", "rt"))
        observe = json.loads((folder / "results.json").read_text())["observe_s"]
        index = {r["tick"]: k for k, r in enumerate(d.rows)}
        d.lines = [dict(targets=line["targets"],
                        ks=[index[t["tick"]] for t in line["ticks"] if t["elapsed_s"] <= observe])
                   for line in raw]
        server = [i for i in range(len(d.samples)) if d.is_server(i)]
        span = d.samples[server[-1]][4] - d.samples[server[0]][4]
        period_us = 1e6 / float(os.environ.get("OM_PERF_HZ", "1999"))
        tick_of = {i: d.tick_of(i) for i in server}
        ws = windows(d, observe)
        print(f"== {folder.parent.name}/{folder.name}: {len(server)} server samples over {span:.0f} s, a sample "
              f"{period_us:.0f} us of CPU; {len(ws)} quiet windows")
        per_entry, per_site, per_owner = [], [], []
        for ks, frozen, felled in ws:
            kset = set(ks)
            inside = [i for i in server if tick_of[i] in kset]
            n = len(ks)
            e = collections.Counter(entry(d, i) for i in inside)
            s = collections.Counter(pr.site(d.frames(i)) for i in inside)
            o = collections.Counter(d.owner(i) for i in inside)
            per_entry.append((n, felled, frozen, e))
            per_site.append((n, felled, frozen, s))
            per_owner.append((n, felled, frozen, o))
            rows = [d.rows[k] for k in ks]
            print(f"   window ticks {rows[0]['tick']}-{rows[-1]['tick']} ({n}), felled {felled:.0f}, frozen {frozen:.0f}: "
                  f"tick median {statistics.median(r['tick_us'] for r in rows):.0f} us, tick CPU median "
                  f"{statistics.median(r['tick_cpu_us'] for r in rows):.0f} us; samples {len(inside)} "
                  f"({len(inside) * period_us / n:.0f} us a tick)")
        for title, table in (("entry", per_entry), ("owner", per_owner), ("function", per_site)):
            names = set().union(*(c for *_, c in table))
            fits = []
            for name in names:
                ys = [c[name] * period_us / n for n, _, _, c in table]
                xs = [h for _, h, _, _ in table]
                fits.append((slope(xs, ys), name, ys[0], ys[-1], table[0][3][name], table[-1][3][name]))
            fits.sort(reverse=True)
            total = sum(f[0] for f in fits)
            print(f"\n   by {title}: slope on felled houses, us a tick a house (all {title}s sum to {total:.1f}); "
                  f"first window -> last, us a tick (samples)")
            for sl, name, y0, y1, c0, c1 in fits[:top]:
                print(f"     {sl:6.2f}  {y0:7.1f} -> {y1:7.1f}  ({c0} -> {c1})  {name[:150]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
