"""census_offset.py CENSUS_LINES TICKS_JSON_GZ : the census probe counts its own FixedLast runs from
the server's start, the recorder its ticks from its own start, so census tick = recorder tick +
offset. Freezes within 8 ticks of each other are one group; each group's pieces show up as the static body
count rising between two census lines, which brackets the offset. Groups and rises are paired in
order by size; a small group with no rise of its own (a piece thawed and frozen again inside one
census interval) is skipped. The offsets every pair admits are printed. Game state only."""

import gzip
import json
import sys

from census import LINE, parse


def offset(census_path: str, ticks_path: str, verbose: bool = False) -> range:
    census = []
    for line in open(census_path):
        m = LINE.search(line)
        if m:
            census.append((int(m[1]), parse(m[2])))
    rows = sorted((t for line in json.load(gzip.open(ticks_path, "rt")) for t in line["ticks"]), key=lambda t: t["tick"])
    groups: list[list[int]] = []
    for r in rows:
        n = r["work"].get("froze_pieces", 0)
        if not n:
            continue
        if groups and r["tick"] - groups[-1][1] <= 8:
            groups[-1][1] = r["tick"]
            groups[-1][2] += n
        else:
            groups.append([r["tick"], r["tick"], n])
    rises = [(a[0], b[0], b[1].get("bodies.body_s", 0) - a[1].get("bodies.body_s", 0)) for a, b in zip(census, census[1:])]
    rises = [r for r in rises if r[2] > 0]
    lo_off, hi_off = -10**9, 10**9
    pending = iter(groups)
    for lo, hi, by in rises:
        for first, last, pieces in pending:
            if pieces == by:
                break
            # A piece thawed and frozen again inside one census interval leaves no rise.
            assert pieces < by, f"freeze group at {first} of {pieces} has no rise of its size; next rise {by} at {lo}..{hi}"
            if verbose:
                print(f"freezes {first}..{last} ({pieces}): no rise of their own, skipped")
        else:
            raise AssertionError(f"the rise of {by} at {lo}..{hi} matches no freeze group")
        # The group's first switch lands after census line lo, its last by census line hi.
        lo_off, hi_off = max(lo_off, lo - first + 1), min(hi_off, hi - last)
        if verbose:
            print(f"freezes {first}..{last} ({pieces}) in census {lo}..{hi}: offset {lo - first + 1}..{hi - last}")
    assert lo_off <= hi_off, "no offset fits every pair"
    return range(lo_off, hi_off + 1)


if __name__ == "__main__":
    r = offset(sys.argv[1], sys.argv[2], verbose=True)
    print(f"census tick = recorder tick + {r.start}..{r.stop - 1}")
