#!/usr/bin/env python3
"""Landing-bearing counts, C1 go line 3 (game state only): house_0005's toppling wall (its groups of
150-250 chunks) at every landing tick, today against the seat at each ground, read three ways:
summed over the ticks, tick by tick (ticks where the seat reads under a third of today), and at
the tick whose cascade breaks the wall up. First-pass verdicts and the cascade's cracks.
MEASURED on the offline C1 replay.

Usage: go3.py C1_JSONL
"""
import json
import sys


def main():
    rows = [json.loads(l) for l in open(sys.argv[1])]
    lands = sorted((r for r in rows if r["id"] == "house_0005" and r["taken"] == "Landing"
                    and 150 <= r["n"] <= 250), key=lambda r: r["tick"])
    grounds = [g["ground"] for g in lands[0]["grounds"]]
    today_first = sum(r["today"]["first"] for r in lands)
    today_cascade = sum(r["today"]["cascade"]["cracked"] for r in lands)
    print(f"{len(lands)} landing ticks {lands[0]['tick']}-{lands[-1]['tick']}; today: first-pass {today_first}, "
          f"cascade cracked {today_cascade}")
    print("| ground | first-pass, summed | a third of today's? | ticks under a third of today (of all) | "
          "cascade cracked, summed | breakup tick: first, cascade, fragments |")
    print("|---|---:|---|---:|---:|---|")
    top = max(lands, key=lambda r: r["today"]["cascade"]["cracked"])
    for i, g in enumerate(grounds):
        first = sum(r["grounds"][i]["first"] for r in lands)
        under = sum(1 for r in lands if r["grounds"][i]["first"] < r["today"]["first"] / 3)
        cascade = sum(r["grounds"][i]["cascade"]["cracked"] for r in lands)
        t = top["grounds"][i]
        print(f"| {g} | {first} | {first >= today_first / 3} | {under} of {len(lands)} | {cascade} | "
              f"{t['first']}, {t['cascade']['cracked']}, {t['cascade']['fragments']} |")
    print(f"breakup tick {top['tick']}: today first {top['today']['first']}, cascade "
          f"{top['today']['cascade']['cracked']}, fragments {top['today']['cascade']['fragments']}")


if __name__ == "__main__":
    main()
