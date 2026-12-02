"""q1probe.py DRIVE_DIR... : the narrow phase's chunks, from the chunk probe's counts (the session's
E3 drives on the probe build; question 1 of `hosted-profile-five-questions-2026-12-02.md`). Game
state only.

Per tick the probe records the scope's wall, the pairs and the chunks of `utils::par_for_each`'s
one call in `NarrowPhase::update_contacts`, and per chunk (the first three) its start and end (ns
from the scope's start), whether the main thread (the scope's caller) ran it and its length; per
half of the pair list (index below or above the chunk size), the pairs that ran the full contact
query and the pairs left touching. Bins of 10 s, slow when CPUs busy is under 1.38, as `q1.py`.
"""

from __future__ import annotations

import collections
import gzip
import json
import statistics
import sys
from pathlib import Path

BIN_S = 10.0
SLOW_BUSY = 1.38
# Bins 0 and 1 are left out: the clients' connect, then the first collapse, which reads slow on
# this build (CPUs busy under 1.38) before any pile has settled; the profiled drives' 10 s bin
# read fast, so `q1.py` leaves out bin 0 alone. The slow class here is the block at 170 to 230 s.
FIRST_BINS = 1


def main() -> int:
    for folder in sys.argv[1:]:
        rows = [t for line in json.load(gzip.open(Path(folder) / "ticks.json.gz", "rt")) for t in line["ticks"]]
        dt = rows[0]["dt_s"]
        bins = collections.defaultdict(list)
        for r in rows:
            bins[int((r["tick"] - 1) * dt // BIN_S)].append(r)
        slow = {b for b, rs in bins.items()
                if sum(r["tick_cpu_us"] for r in rs) / sum(r["tick_us"] for r in rs) < SLOW_BUSY}
        print(f"== {Path(folder).parent.name}/{Path(folder).name}: slow bins (s) "
              + ", ".join(f"{b * BIN_S:.0f}" for b in sorted(slow) if b > 0))
        for name in ("fast", "slow"):
            rs = [r for b, rsb in bins.items() if b > FIRST_BINS and (b in slow) == (name == "slow") for r in rsb
                  if r["work"].get("np_calls", 0) == 1 and r["work"].get("np_chunks", 0) >= 2]
            w = lambda r, k: r["work"].get(k, 0)  # noqa: E731
            m = lambda f: statistics.fmean(f(r) for r in rs)  # noqa: E731
            dur = lambda r, c: (w(r, f"np_c{c}_end_ns") - w(r, f"np_c{c}_start_ns")) / 1e6  # noqa: E731
            first_main = sum(w(r, "np_c0_main") for r in rs) / len(rs)
            second_main = sum(w(r, "np_c1_main") for r in rs) / len(rs)
            serial = sum(w(r, "np_c1_start_ns") >= w(r, "np_c0_end_ns") or w(r, "np_c0_start_ns") >= w(r, "np_c1_end_ns")
                         for r in rs) / len(rs)
            chunks = collections.Counter(w(r, "np_chunks") for r in rs)
            print(f"   {name}: {len(rs)} ticks; scope wall {m(lambda r: w(r, 'np_scope_ns')) / 1e6:.2f} ms over "
                  f"{m(lambda r: w(r, 'np_pairs')):.0f} pairs; chunks {dict(sorted(chunks.items()))}; first chunk "
                  f"{m(lambda r: w(r, 'np_c0_len')):.0f} pairs, {m(lambda r: dur(r, 0)):.2f} ms, on main {100 * first_main:.0f} %; "
                  f"second {m(lambda r: w(r, 'np_c1_len')):.0f} pairs, {m(lambda r: dur(r, 1)):.2f} ms, on main {100 * second_main:.0f} %; "
                  f"the two one after the other in {100 * serial:.0f} % of ticks")
            print(f"      longer chunk over shorter, median {statistics.median(max(dur(r, 0), dur(r, 1)) / max(min(dur(r, 0), dur(r, 1)), 1e-6) for r in rs):.2f}; "
                  f"full queries first half {m(lambda r: w(r, 'np_queried_0')):.0f}, second {m(lambda r: w(r, 'np_queried_1')):.0f}; "
                  f"touching first {m(lambda r: w(r, 'np_touching_0')):.0f}, second {m(lambda r: w(r, 'np_touching_1')):.0f}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
