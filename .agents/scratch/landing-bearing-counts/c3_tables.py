#!/usr/bin/env python3
"""Landing-bearing counts, C3 (game state only): the first moving owner's law at T+1 of each felled
shell, replayed with the seat's presses as sources and the recorded spin, on the shell as released
and with every joint whole, at each ground; beside today's run and today's run at zero spin.
MEASURED on the offline replays.

Usage: c3_tables.py C3_JSONL...
"""
import json
import sys


def total(causes):
    return sum(causes.values())


def main():
    print("| drive | site | shell | spin rad/s | push / weight | today (released) | today at zero spin | today (whole) | "
          "ground | supported, released: spin / zero spin / spin only | supported, whole: spin / zero spin / spin only | uncarried sides (released) |")
    print("|---|---|---:|---:|---:|---:|---:|---:|---|---|---|---:|")
    for path in sys.argv[1:]:
        name = path.rsplit("/", 1)[-1][3:-6]
        for line in open(path):
            r = json.loads(line)
            if "missing" in r:
                print(f"| {name} | {r['id']} | missing: {r['missing']} |")
                continue
            spin = sum(x * x for x in r["spin"]) ** 0.5
            for g in r["grounds"]:
                rel, whole = g["released"], g["whole"]
                cell = lambda s: (f"{total(s['supported']['spin'])} / {total(s['supported']['still'])} / "
                                  f"{s['supported']['spin_only']}")
                print(f"| {name} | {r['id']} | {r['shell']} | {spin:.3f} | {r['push_over_weight']:.2f} | "
                      f"{total(r['today_released'])} | {total(r['today_released_still'])} | {total(r['today_whole'])} | "
                      f"{g['ground']} | {cell(rel)} | {cell(whole)} | {rel['seat']['uncarried']} |")


if __name__ == "__main__":
    main()
