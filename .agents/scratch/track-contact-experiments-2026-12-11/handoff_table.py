"""The hand-off probe's runs (the game's track physics on loose building pieces, game state only).

handoff_table.py summary <label> <handoff.jsonl>
handoff_table.py ticks <label> <handoff.jsonl> "<case>" <from> <to>

summary, per run: the peak speed in the carry probe's window (ticks 64 to 319) and after it (320
to 511), against the belt's; the last tick the run bore the piece by a law; the hand-off, ticks
from 24 before that last tick to 8 after it: its peak speed and vertical speed, the ground
manifolds' range and the share of ground points that started warm.
"""
import json
import sys


def load(path):
    runs = {}
    for line in open(path):
        r = json.loads(line)
        runs.setdefault(r["case"], []).append(r)
    return runs


def summary(label, path):
    print(
        "| Arm | Case | Peak 64-319 (x belt) | Peak 320-511 (x belt) | Last borne tick | Hand-off peak "
        "(x belt) | Hand-off peak vy | Ground manifolds in hand-off | Warm/points in hand-off |"
    )
    print("|---|---|---|---|---|---|---|---|---|")
    for case, rs in sorted(load(path).items()):
        belt = max(abs(r["belt"]) for r in rs[64:])
        early = max(r["speed"] for r in rs[64:320])
        late = max(r["speed"] for r in rs[320:])
        borne = [r["t"] for r in rs if r["bears"]]
        last = max(borne) if borne else None
        if last is None:
            window = []
        else:
            window = rs[max(last - 24, 0) : min(last + 9, len(rs))]
        if window:
            peak = max(r["speed"] for r in window)
            vy = max(abs(r["vy"]) for r in window)
            gm = [r["ground"][0] for r in window]
            pts = sum(r["ground"][1] for r in window)
            warm = sum(r["ground"][2] for r in window)
            hand = f"{peak:.3f} ({peak / belt:.1f}) | {vy:.3f} | {min(gm)}-{max(gm)} | {warm}/{pts}"
        else:
            hand = "- | - | - | -"
        print(
            f"| {label} | {case} | {early:.3f} ({early / belt:.1f}) | {late:.3f} ({late / belt:.1f}) | "
            f"{last} | {hand} |"
        )


def ticks(label, path, case, lo, hi):
    rs = load(path)[case]
    print(f"== {label} {case}, ticks {lo} to {hi - 1}")
    print(" tick  speed     vy       z  borne law kN  ground m/p/warm")
    for r in rs[lo:hi]:
        g = r["ground"]
        print(
            f'{r["t"]:5d} {r["speed"]:6.3f} {r["vy"]:+.3f} {r["z"]:+.3f} {str(r["bears"]):5s} '
            f'{r["spring"] / 1e3:6.1f}  {g[0]:2d}/{g[1]:2d}/{g[2]:2d}'
        )


if sys.argv[1] == "summary":
    summary(sys.argv[2], sys.argv[3])
else:
    ticks(sys.argv[2], sys.argv[3], sys.argv[4], int(sys.argv[5]), int(sys.argv[6]))
