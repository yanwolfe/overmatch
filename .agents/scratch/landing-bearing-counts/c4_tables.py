#!/usr/bin/env python3
"""Landing-bearing counts, C4 (game state only): per placed site, the chunks whose hull the ground
reaches by more than 1 mm while the centroid is above it, with element, material and how far each
rises above the ground; and what the felling instrument then deposits and crushes against today.
MEASURED on the offline replays of the drives' `site` lines.

Usage: c4_tables.py C4_JSONL
"""
import json
import sys
from collections import Counter


def main():
    rows = [json.loads(l) for l in open(sys.argv[1])]
    print("| site | buried today | listed (hull under, centroid above) | by material | rising > 1 m | highest rise m | "
          "deepest dip mm | centroid rule matches today | felling today: supports, energy MJ, dusted, cracked | "
          "felling by hull: supports, energy MJ, dusted, cracked |")
    print("|---|---:|---:|---|---:|---:|---:|---|---|---|")
    over = []
    for r in rows:
        mats = Counter(c["material"] for c in r["chunks"])
        top = max((c["rise_m"] for c in r["chunks"]), default=0.0)
        dip = max((c["dip_m"] for c in r["chunks"]), default=0.0)
        t, h = r["felling_today"], r["felling_hull"]
        print(f"| {r['id']} | {r['buried_today']} | {r['listed']} | {dict(mats)} | {r['over_1m']} | {top:.2f} | "
              f"{1e3 * dip:.0f} | {r['centroid_rule_matches_today']} | {t['supports']}, {t['energy_j'] / 1e6:.1f}, "
              f"{t['dusted']}, {t['cracked']} | {h['supports']}, {h['energy_j'] / 1e6:.1f}, {h['dusted']}, {h['cracked']} |")
        over += [(r["id"], c) for c in r["chunks"] if c["rise_m"] > 1.0]
        if r.get("felling_recorded"):
            f = r["felling_recorded"]
            print(f"|  recorded felling of {r['id']}: supports {f['supports']}, energy {f['energy_j'] / 1e6:.1f} MJ, dusted "
                  f"{f['dusted']}, largest deposit error against 2 V crush {f['form_rel_error']:.2e} |")
    print(f"\nlisted chunks rising more than 1 m: {len(over)}")
    for site, c in over:
        print(f"  {site}: chunk {c['chunk']}, {c['element']} ({c['material']}), rises {c['rise_m']:.2f} m, dips "
              f"{1e3 * c['dip_m']:.0f} mm, centroid {c['centroid_m']:.2f} m above")
    print(f"\nhull check: largest difference between the hull's lowest clearance and the site line's "
          f"{max(r['hull_lowest_check_m'] for r in rows):.2e} m")


if __name__ == "__main__":
    main()
