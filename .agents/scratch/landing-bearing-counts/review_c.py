#!/usr/bin/env python3
"""Landing-bearing counts, review count c and go line 3 (game state only): house_0005's toppling
wall at its landing (the 199-chunk group's largest landing), today against the seat at each
ground: first-pass and cascade cracks, fragments, the landing energy the group may spend, and
the landing face's gaps (the terrain side's clearance histogram over all candidate chunks and
over the engaged ones). MEASURED on the offline C1 replay.

Usage: review_c.py C1_JSONL
"""
import json
import sys

BINS = ["<0", "0-1 cm", "1-2", "2-5", "5-10", "10-20", "20-40", ">=40 cm"]


def main():
    rows = [json.loads(l) for l in open(sys.argv[1])]
    lands = [r for r in rows if r["id"] == "house_0005" and r["taken"] == "Landing"]
    r = max(lands, key=lambda r: r["today"]["energy_j"])
    t = r["today"]
    print(f"tick {r['tick']} (born {r['born']}), n {r['n']}, speed {r['speed']:.2f} m/s; today: energy "
          f"{t['energy_j']:.0f} J, blows {t['blows']}, first {t['first']}, cascade {t['cascade']['cracked']} cracked, "
          f"{t['cascade']['separated']} separated, {t['cascade']['fragments']} fragments (largest {t['cascade']['largest_fragment']})")
    print("| ground | energy J | blows | first | cascade cracked | separated | fragments | largest | third of today's first? |")
    print("|---|---:|---:|---:|---:|---:|---:|---:|---|")
    for g in r["grounds"]:
        c = g["cascade"]
        print(f"| {g['ground']} | {g['seat']['energy_j']:.0f} | {g['seat']['blows']} | {g['first']} | {c['cracked']} | "
              f"{c['separated']} | {c['fragments']} | {c['largest_fragment']} | {g['first'] >= t['first'] / 3} |")
    for g in r["grounds"]:
        for s in g["seat"]["sides"]:
            if s.get("terrain") and "histogram" in s:
                h = s["histogram"]
                print(f"{g['ground']}: face gaps, all chunks {dict(zip(BINS, h[0]))}; engaged {dict(zip(BINS, h[1]))}; "
                      f"engaged {s['engaged_chunks']} of {s['chunks']} chunks over {s['engaged_area_m2']:.2f} m^2, peak "
                      f"{s['peak_pa'] / 1e3:.0f} kPa, deepest engaged gap {1e3 * s['deepest_engaged_gap_m']:.0f} mm")


if __name__ == "__main__":
    main()
