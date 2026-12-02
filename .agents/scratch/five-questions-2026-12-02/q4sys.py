"""q4sys.py CACHE_DIR DRIVE_DIR... : the quiet windows' climb by the system each sample serves
(question 4 of `hosted-profile-five-questions-2026-12-02.md`). Game state only.

A sample's system is its `q4.py` entry (the outermost game, Avian or Bevy transform frame inside the
innermost task or system boundary); where that entry is only a task-pool wrapper (the system's own
frame inlined away), the query its parallel closure folds over (`fold_over_table_range<(...)>`,
`QueryParIter<...>`), shortened to its data and filter types. Per system: the least-squares slope on
felled houses over the quiet windows (µs of CPU a tick a house, DERIVED), and the first and last
windows' cost a tick with sample counts.
"""

from __future__ import annotations

import collections
import gzip
import json
import os
import re
import sys
from pathlib import Path

from perfcache import Drive
from q4 import entry, slope, windows

NAMED = re.compile(r" @(src/|vendor/avian3d|bevy_transform-)")
TYPED = re.compile(r"^(fold_over_table_range<|fold_over_archetype_range<|<QueryParIter<|\{async_block#0\}<\(|par_for_each)")
NOISE = re.compile(r"(bevy_ecs|avian3d|overmatch|bevy_transform|core)::([a-z_0-9]+::)*")


def system(d: Drive, i: int) -> str:
    e = entry(d, i)
    if not e.startswith(("catch_unwind", "{closure#0} @async-executor", "(no frame)", "scope_with_executor")):
        return e
    fr = d.frames(i)
    typed = [f for f in fr if TYPED.search(f)]
    if typed:
        return "query " + NOISE.sub("", typed[0].split(" @")[0])[:230]
    named = [f for f in fr if NAMED.search(f) and "net::server::run" not in f]
    return re.sub(r":\d+$", "", named[-1]) if named else e


def main() -> int:
    cache_dir = Path(sys.argv[1])
    period_us = 1e6 / float(os.environ.get("OM_PERF_HZ", "1999"))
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
        tick_of = {i: d.tick_of(i) for i in server}
        table = []
        for ks, frozen, felled in windows(d, observe):
            kset = set(ks)
            table.append((len(ks), felled, collections.Counter(system(d, i) for i in server if tick_of[i] in kset)))
        names = set().union(*(c for *_, c in table))
        xs = [h for _, h, _ in table]
        fits = sorted(((slope(xs, [c[x] * period_us / n for n, _, c in table]), x) for x in names), reverse=True)
        total = sum(f for f, _ in fits)
        print(f"== {folder.parent.name}/{folder.name}: {len(table)} quiet windows; all systems' slopes sum to {total:.1f} us a tick a house")
        n0, _, c0 = table[0]
        n1, _, c1 = table[-1]
        for f, x in fits[:28]:
            print(f"   {f:6.2f}  {c0[x] * period_us / n0:7.1f} -> {c1[x] * period_us / n1:7.1f}  ({c0[x]} -> {c1[x]})  {x[:240]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
