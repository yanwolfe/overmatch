#!/usr/bin/env python3
"""Landing-bearing counts, review count a (game state only): on every resting record, each side's
centre of pressure (the solver's wrench of that side) against its candidates' outline at the base
ground, split by what the side is (the terrain, the ground off the grid, a moving piece, placed
matter, another body), with the share of push each way. MEASURED on the offline C1 replays.

Usage: review_a.py C1_JSONL...
"""
import json
import sys
from collections import defaultdict

KIND = {"0": "a moving piece", "1": "placed matter", "2": "placed matter", "3": "ground", "4": "other body"}


def main():
    for path in sys.argv[1:]:
        rows = [json.loads(l) for l in open(path)]
        count = defaultdict(lambda: defaultdict(int))
        push = defaultdict(lambda: defaultdict(float))
        for r in rows:
            if r["taken"] != "Resting":
                continue
            for s in r["grounds"][1]["seat"]["sides"]:
                kind, terrain, _ = s["key"].split(":")
                what = "terrain" if terrain == "true" else KIND[kind]
                where = s.get("where") if "uncarried" not in s or s.get("where") == "Outside" else "uncarried, other"
                count[what][where] += 1
                push[what][where] += abs(s.get("n_force", 0.0))
        name = path.rsplit("/", 1)[-1]
        for what in sorted(count):
            total = sum(push[what].values()) or 1.0
            cells = ", ".join(f"{w} {count[what][w]} ({push[what][w] / total:.1%} of push)"
                              for w in ["Inside", "Edge", "Outside", "uncarried, other"] if count[what][w])
            print(f"{name}: {what}: {cells}")


if __name__ == "__main__":
    main()
