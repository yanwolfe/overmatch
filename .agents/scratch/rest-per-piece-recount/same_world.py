#!/usr/bin/env python3
"""TEMPORARY counting, never merges (the game's building-destruction model, game state only).

Same world: compare two drives' recorder rows (`server_stats` -> `loadtest` -> `ticks`, read by
`scripts/aws/drive_price.py`'s row reader) on every non-timing field, and two counting drives'
`rest_count` lines on their common ticks.

    same_world.py rows MAIN_SERVER_LOG COUNTING_SERVER_LOG
    same_world.py counts RUN1_SERVER_LOG RUN2_SERVER_LOG

A field is timing when any key on its path ends in `_us` or is `elapsed_s` (the first count's
rule: everything but keys ending `_us` and `elapsed_s`). Lists inside `rest_count` lines are
compared sorted where their order follows entity or hash order (`e`, `resets`, `push_events`);
`shot` (the shot clock) is dropped.
"""

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "scripts" / "aws"))
sys.path.insert(0, str(ROOT / "scripts" / "perf"))
from collapse import read_tick_samples  # noqa: E402
from drive_price import stats_rows  # noqa: E402


def flat(value, path=()):
    """(path, leaf) pairs of a JSON value, timing paths left out."""
    if path and (path[-1].endswith("_us") or path[-1] == "elapsed_s"):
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
    ticks, _ = read_tick_samples(batches, None)
    return ticks


def cmd_rows(a, b):
    ra, rb = rows(a), rows(b)
    common = min(len(ra), len(rb))
    differing = []
    fields = None
    for i in range(common):
        fa, fb = dict(flat(ra[i])), dict(flat(rb[i]))
        fields = len(fa)
        if fa != fb:
            keys = sorted(k for k in fa.keys() | fb.keys() if fa.get(k) != fb.get(k))
            differing.append((i + 1, keys))
    print(json.dumps({"rows": [len(ra), len(rb)], "common": common, "fields_per_row": fields,
                      "rows_differing": len(differing),
                      "first_differing": differing[:5],
                      "last_differing": differing[-3:],
                      "keys_ever_differing": sorted({k for _, keys in differing for k in keys})}, indent=1))


SORTED = {"e", "resets", "push_events"}


def normal(value, key=None):
    if isinstance(value, dict):
        return {k: normal(v, k) for k, v in value.items() if k != "shot"}
    if isinstance(value, list):
        items = [normal(v) for v in value]
        return sorted(items, key=json.dumps) if key in SORTED else items
    return value


def counts(log):
    out = {}
    for line in Path(log).read_text(errors="replace").split("\n"):
        at = line.find("rest_count {")
        if at >= 0:
            row = json.loads(line[at + len("rest_count "):])
            out[row["t"]] = normal(row)
    return out


def cmd_counts(a, b):
    ca, cb = counts(a), counts(b)
    common = sorted(ca.keys() & cb.keys())
    differing = [t for t in common if ca[t] != cb[t]]
    print(json.dumps({"ticks": [len(ca), len(cb)], "common": len(common),
                      "differing": len(differing), "first_differing": differing[:10]}, indent=1))


if __name__ == "__main__":
    {"rows": cmd_rows, "counts": cmd_counts}[sys.argv[1]](*sys.argv[2:])
