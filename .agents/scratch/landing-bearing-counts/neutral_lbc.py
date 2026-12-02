#!/usr/bin/env python3
"""Landing-bearing counts (game state only): whether this branch's added instrumentation changed
the world. Compares two drives' `rest_diag` dumps line by line after removing every field and line
kind this branch adds (each point's other body and chunk, a group's inertia and rotation, a site
chunk's world centroid, a law or landing joint's world centroid, a landing's fragment sizes, and the
`tanks`, `landsum`, `cut` and `pieces` lines). Entities are renamed by first appearance and ticks
counted from the first group's birth, as `neutral_diff.py` does. Run it with this branch's drive as
A and the measurement lane's tip as B.

    neutral_lbc.py SERVER_LOG_A SERVER_LOG_B
"""

import json
import sys

KINDS = {"group", "state", "crumbled", "buried", "law", "landcause", "site"}


def lines(path):
    out = []
    with open(path, errors="replace") as f:
        for line in f:
            at = line.find("rest_diag {")
            if at >= 0:
                out.append(json.loads(line[at + len("rest_diag "):]))
    return out


def stripped(row):
    row = json.loads(json.dumps(row))
    k = row["k"]
    if k == "group":
        row.pop("inertia", None)
        row.pop("rot", None)
        row["pts"] = [p[:15] for p in row.get("pts", [])]
    elif k == "site":
        row["chunks"] = [c[:4] for c in row["chunks"]]
    elif k == "law":
        row["fail"] = [f[:6] for f in row.get("fail", [])]
        row["push"] = [p[:6] for p in row.get("push", [])]
    elif k == "landcause":
        row.pop("sizes", None)
        row["causes"] = [c[:4] for c in row.get("causes", [])]
    return row


def renamed(rows):
    rows = [stripped(r) for r in rows if r["k"] in KINDS]
    zero = min(r["born"] for r in rows if r["k"] == "group")
    names, out = {}, []
    for row in rows:
        if "e" in row:
            row["e"] = names.setdefault(row["e"], len(names))
        for key in ("tick", "born"):
            if key in row:
                row[key] -= zero
        out.append(row)
    return out


def main() -> int:
    a, b = renamed(lines(sys.argv[1])), renamed(lines(sys.argv[2]))
    last = min(max((r.get("tick") or 0) for r in a), max((r.get("tick") or 0) for r in b))
    ca = [r for r in a if (r.get("tick") or 0) <= last]
    cb = [r for r in b if (r.get("tick") or 0) <= last]
    differ = [i for i, (x, y) in enumerate(zip(ca, cb)) if x != y]
    print(f"lines a {len(ca)}, b {len(cb)} through tick {last} from birth; differing {len(differ)}"
          + ("" if len(ca) == len(cb) else " (counts differ)"))
    for i in differ[:3]:
        x, y = ca[i], cb[i]
        keys = sorted(k for k in set(x) | set(y) if x.get(k) != y.get(k))
        print(f"  line {i} kind {x.get('k')} tick {x.get('tick')}: fields differ {keys}")
    return 0 if not differ and len(ca) == len(cb) else 1


if __name__ == "__main__":
    sys.exit(main())
