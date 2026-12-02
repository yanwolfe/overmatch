#!/usr/bin/env python3
"""Landing-bearing counts (game state only): the relief of resting shells' undersides, the design's
unknown 9.2: the terrain side's clearance histogram (each underside chunk's lowest hull clearance)
on the last resting record of each shell of 600+ chunks, with the chunks the base ground engages
and its deepest engaged gap. MEASURED on the offline C1 replays.

Usage: relief.py C1_JSONL...
"""
import json
import sys

BINS = ["<0", "0-1 cm", "1-2", "2-5", "5-10", "10-20", "20-40", ">=40 cm"]


def main():
    print("| drive | site | n | tick | underside chunks by clearance (" + ", ".join(BINS) + ") | "
          "engaged at 4.68 MPa/m | deepest engaged gap mm | peak kPa |")
    print("|---|---|---:|---:|---|---:|---:|---:|")
    for path in sys.argv[1:]:
        last = {}
        for line in open(path):
            r = json.loads(line)
            if r["taken"] == "Resting" and r["n"] >= 600:
                last[(r["id"], r["n"])] = r
        for (site, n), r in sorted(last.items()):
            for s in r["grounds"][1]["seat"]["sides"]:
                if s.get("terrain") and "histogram" in s:
                    print(f"| {path.rsplit('/', 1)[-1][3:-6]} | {site} | {n} | {r['tick']} | {s['histogram'][0]} | "
                          f"{s['engaged_chunks']} of {s['chunks']} | {1e3 * s['deepest_engaged_gap_m']:.0f} | "
                          f"{s['peak_pa'] / 1e3:.0f} |")


if __name__ == "__main__":
    main()
