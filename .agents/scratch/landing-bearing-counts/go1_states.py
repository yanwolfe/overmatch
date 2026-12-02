#!/usr/bin/env python3
"""Landing-bearing counts, C1 go line 1 (game state only): whether house_0025's felled shell holds
the same state in its single-site drive and in the all-18 drive, tick by tick from its birth: the
body's pose, velocity and spin, the joints cracked and separated, and the solver's total push on
the shell. Every number is MEASURED on the two drives' records.

Usage: go1_states.py SINGLE_LOG ALL18_LOG GROUP_SIZE [TICKS_FROM_BIRTH]   (the shell is 837)
"""
import json
import math
import sys


def shell(path, n):
    groups, states = {}, {}
    born = None
    for raw in open(path, errors="replace"):
        at = raw.find("rest_diag {")
        if at < 0:
            continue
        line = json.loads(raw[at + len("rest_diag "):])
        if line["k"] == "group" and line.get("id") == "house_0025" and line["n"] == n:
            born = line["born"] if born is None else born
            if line["born"] == born:
                groups[line["tick"] - born] = line
        elif line["k"] == "state" and born is not None:
            states.setdefault(line["e"], {})[line["tick"] - born] = line
    return groups, states


def main():
    n = int(sys.argv[3])
    a, sa = shell(sys.argv[1], n)
    b, sb = shell(sys.argv[2], n)
    upto = int(sys.argv[4]) if len(sys.argv) > 4 else 3
    for k in range(upto + 1):
        if k not in a or k not in b:
            print(k, "record in", "a" if k in a else "", "b" if k in b else "")
            continue
        ra, rb = a[k], b[k]
        diff = lambda key: max(abs(x - y) for x, y in zip(ra[key], rb[key]))
        push = lambda r: [sum(p[3 + i] for p in r["pts"]) for i in range(3)]
        pa, pb = push(ra), push(rb)
        st_a = sa.get(ra["e"], {}).get(k)
        st_b = sb.get(rb["e"], {}).get(k)
        same_state = (st_a is not None and st_b is not None
                      and st_a["cracked"] == st_b["cracked"] and st_a["separated"] == st_b["separated"])
        land = lambda r: round(r["land"]["energy"], 2) if r.get("land") else None
        print(f"{k}: n {ra['n']}/{rb['n']}, frame max diff {diff('frame'):.2e}, v {diff('v'):.2e} m/s, "
              f"w {diff('w'):.2e} rad/s, com {diff('com'):.2e} m; cracked/separated same: {same_state} "
              f"({len(st_a['cracked']) if st_a else '?'}/{len(st_b['cracked']) if st_b else '?'}); "
              f"points {len(ra['pts'])}/{len(rb['pts'])}; push N {[round(x) for x in pa]} / "
              f"{[round(x) for x in pb]} (diff {math.dist(pa, pb):.0f}); landing J {land(ra)} / {land(rb)}")


if __name__ == "__main__":
    main()
