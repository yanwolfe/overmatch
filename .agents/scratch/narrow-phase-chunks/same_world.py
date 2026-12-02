#!/usr/bin/env python3
"""Same world (the game's server physics, game state only): two `drive_price.py local` drives'
recorder rows, compared on every non-timing field, row by row over their common ticks.

    python3 -I .agents/scratch/narrow-phase-chunks/same_world.py SERVER_LOG_A SERVER_LOG_B

Rows are read as `drive_price.analyse` reads them (`stats_rows`, then `read_tick_samples`). A
field is timing when a key on its path ends in `_us` or is `elapsed_s`, or is a count read off a
clock (`TIMING`). Prints the rows each log holds, the common rows, the fields a row carries, how
many rows differ, the first and last differing rows with their keys, and every key that ever
differs.
"""

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "scripts" / "aws"))
sys.path.insert(0, str(ROOT / "scripts" / "perf"))
from collapse import read_tick_samples  # noqa: E402
from drive_price import stats_rows  # noqa: E402

# Counts read off a clock rather than the world.
TIMING = {"process_cpu_reads"}


def flat(value, path=()):
    """(path, leaf) pairs of a JSON value, timing paths left out."""
    if path and (path[-1].endswith("_us") or path[-1] == "elapsed_s" or path[-1] in TIMING):
        return
    if isinstance(value, dict):
        for key in sorted(value):
            yield from flat(value[key], path + (key,))
    elif isinstance(value, list):
        for i, item in enumerate(value):
            yield from flat(item, path + (str(i),))
    else:
        yield ".".join(path), value


def rows(log):
    text = Path(log).read_text(errors="replace")
    batches = [row["loadtest"] for _, row in stats_rows(text)
               if "loadtest" in row and row["loadtest"]["elapsed_s"] is not None]
    return read_tick_samples(batches, None)[0]


def main():
    ra, rb = rows(sys.argv[1]), rows(sys.argv[2])
    common = min(len(ra), len(rb))
    differing, fields = [], None
    for i in range(common):
        fa, fb = dict(flat(ra[i])), dict(flat(rb[i]))
        fields = len(fa)
        if fa != fb:
            differing.append((ra[i]["tick"], sorted(k for k in fa.keys() | fb.keys() if fa.get(k) != fb.get(k))))
    print(json.dumps({"rows": [len(ra), len(rb)], "common": common, "fields_per_row": fields,
                      "rows_differing": len(differing), "first_differing": differing[:5],
                      "last_differing": differing[-3:],
                      "keys_ever_differing": sorted({k for _, keys in differing for k in keys})}, indent=1))


if __name__ == "__main__":
    main()
