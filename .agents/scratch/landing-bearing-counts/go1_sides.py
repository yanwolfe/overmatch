#!/usr/bin/env python3
"""Landing-bearing counts, C1 go line 1 (game state only): house_0025's 837-chunk shell at its
landing two ticks after birth, single-site drive against all-18: each side's normal push, its
seat outcome, and the seat's blows, energy and cracks at each ground. MEASURED on the offline C1
replays of the two drives.

Usage: go1_sides.py C1_SINGLE C1_ALL18
"""
import json
import sys


def landing(path):
    rows = [json.loads(l) for l in open(path)]
    mine = [r for r in rows if r["id"] == "house_0025" and r["n"] == 837 and r["taken"] == "Landing"]
    return min(mine, key=lambda r: r["tick"])


def main():
    a, b = landing(sys.argv[1]), landing(sys.argv[2])
    print(f"ticks {a['tick']} / {b['tick']} (born {a['born']} / {b['born']}); today: energy "
          f"{a['today']['energy_j']:.2f} / {b['today']['energy_j']:.2f} J, blows {a['today']['blows']} / "
          f"{b['today']['blows']}, cascade {a['today']['cascade']['cracked']} / {b['today']['cascade']['cracked']}")
    for ga, gb in zip(a["grounds"], b["grounds"]):
        sa = {s["key"]: s for s in ga["seat"]["sides"]}
        sb = {s["key"]: s for s in gb["seat"]["sides"]}
        print(f"\n{ga['ground']}: energy {ga['seat']['energy_j']:.2f} / {gb['seat']['energy_j']:.2f} J, blows "
              f"{ga['seat']['blows']} / {gb['seat']['blows']}, first {ga['first']} / {gb['first']}, cascade "
              f"{ga['cascade']['cracked']} / {gb['cascade']['cracked']}, common cascade joints "
              f"{len(set(ga['cascade']['joints']) & set(gb['cascade']['joints']))}")
        for key in sorted(set(sa) | set(sb)):
            x, y = sa.get(key, {}), sb.get(key, {})
            print(f"  side {key}: normal push {x.get('n_force', float('nan')):.0f} / {y.get('n_force', float('nan')):.0f} N, "
                  f"points {x.get('points')} / {y.get('points')}, {x.get('where')} / {y.get('where')}"
                  f"{', uncarried' if 'uncarried' in x or 'uncarried' in y else ''}")


if __name__ == "__main__":
    main()
