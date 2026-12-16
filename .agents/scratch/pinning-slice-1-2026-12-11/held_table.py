"""Held means held (b): the heap probe's lines read for the report (the game's track physics on
loose building pieces, game state only).

Reads the heap probe's stdout (`HEAP`, `HEAP-GATE` lines). Usage: python3 held_table.py <out>

Per run: steps; seconds from the stop phase's first step to the run's end, and whether the tank
and every piece sleep there; verdict changes and piece-steps freed under a station with the hull
under 0.05 m/s (`REST_M_S`), those frees by the gate that freed them (`fit`: the rests fix no
motion; `load`: the wrench is not returned; `stop`: a stop's press is not; `passed`: a press
passed down is not); the fastest piece within three steps of its release; the steps a stop
touched a judged piece, and those it freed it; the held piece-steps whose splits the cones'
search found; the pin's stage per step (wall µs: mean, 99th percentile, max) and per judged
piece-step.
"""

import json
import sys
from collections import Counter

AT_REST = 0.05  # m/s, the heap probe's `REST_M_S`.
STEP_S = 0.03125  # s, the fixed step.

runs, gates = {}, {}
for line in open(sys.argv[1]):
    if line.startswith("HEAP "):
        r = json.loads(line[5:])
        runs.setdefault(r["case"], []).append(r)
    elif line.startswith("HEAP-GATE "):
        r = json.loads(line[10:])
        gates.setdefault(r["case"], []).append(r)


def stats(values):
    values = sorted(values)
    return (sum(values) / len(values), values[min(len(values) - 1, int(0.99 * len(values)))],
            values[-1])


print("| run | steps | stop to end (s); asleep: tank, pieces awake | at rest: changes; freed |"
      " freed at rest by gate | fastest released (m/s) | stop: piece-steps judged; freed |"
      " held by the cones | pin µs mean / p99 / max | µs per judged piece-step |")
print("|---|---|---|---|---|---|---|---|---|---|")
for case in sorted(runs):
    rows = sorted(runs[case], key=lambda r: r["t"])
    stop = next((r["t"] for r in rows if r["phase"] == "stop"), None)
    end = rows[-1]
    tail = f"{(end['t'] - stop) * STEP_S:.2f}" if stop is not None else "-"
    rest = [r for r in rows if r["hull_v"] < AT_REST]
    by_gate = Counter(g["gate"] for r in gates.get(case, []) if r["hull_v"] < AT_REST
                      for g in r["gates"] if g["load"] > 0)
    released = max((r["released"][0] for r in rows if r["released"]), default=0.0)
    wall = stats([r["pin_us"] for r in rows])
    judged = sum(r["judged"] for r in rows)
    print(f"| {case} | {len(rows)} | {tail}; {end['tank_asleep']}, {end['awake']} |"
          f" {sum(r['flips'] for r in rest)}; {sum(r['freed'] for r in rest)} |"
          f" {', '.join(f'{k} {n}' for k, n in sorted(by_gate.items())) or 'none'} |"
          f" {released:.2f} | {sum(r['stop_judged'] for r in rows)};"
          f" {sum(r['stop_freed'] for r in rows)} | {sum(r['cones'] for r in rows)} |"
          f" {wall[0]:.0f} / {wall[1]:.0f} / {wall[2]:.0f} |"
          f" {sum(r['pin_us'] for r in rows) / max(judged, 1):.1f} |")
