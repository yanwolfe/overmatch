"""Fixture 3's table (the game's track physics on loose building pieces, game state only).

Reads the heap probe's stdout (`HEAP` lines). Usage: python3 heap_table.py <out>

Per run: steps; the fastest piece over the run and the steps it passes the hull's speed plus the
1.25 m/s overlap speed (DESIGN section 7), with the verdicts and tank colliders of the pieces that
pass; the hull's highest rise over its start (the fixed heap's was 0.94 m, MEASURED by BUILD-B);
piece-steps freed under a footprint; awake pieces and the tank's sleep at the end; and the pin's
stage time per step, wall and CPU (mean, 99th percentile, max; µs).
"""

import json
import sys

OVERLAP_SPEED = 1.25  # m/s, DESIGN section 7.

runs = {}
for line in open(sys.argv[1]):
    if line.startswith("HEAP "):
        r = json.loads(line[5:])
        runs.setdefault(r["case"], []).append(r)


def stats(values):
    values = sorted(values)
    return (
        sum(values) / len(values),
        values[min(len(values) - 1, int(0.99 * len(values)))],
        values[-1],
    )


print("| run | steps | fastest piece (m/s, tick, phase), hull then | steps past hull + 1.25 m/s: count; verdicts; tank colliders touched | highest rise (m) | piece-steps freed | end: awake pieces, tank asleep | pin wall µs mean / p99 / max | pin CPU µs mean / p99 / max |")
print("|---|---|---|---|---|---|---|---|---|")
for case in sorted(runs):
    rows = sorted(runs[case], key=lambda r: r["t"])
    fast = max(rows, key=lambda r: r["fast"])
    past = [r for r in rows if r["fast"] > r["hull_v"] + OVERLAP_SPEED]
    verdicts = {}
    touched = {}
    for r in past:
        v = "pinned" if r["fast_pin"] else ("freed" if r["fast_freed"] else "neither")
        verdicts[v] = verdicts.get(v, 0) + 1
        for role in r["fast_tank"] or ["none"]:
            touched[role] = touched.get(role, 0) + 1
    rise = max(r["rise"] for r in rows)
    freed = sum(r["freed"] for r in rows)
    end = rows[-1]
    wall = stats([r["pin_us"] for r in rows])
    cpu = stats([r["pin_cpu_us"] for r in rows])
    fmt = lambda d: ", ".join(f"{k} {n}" for k, n in sorted(d.items())) or "none"
    print(
        f"| {case} | {len(rows)} | {fast['fast']:.2f} (t{fast['t']}, {fast['phase']}), hull {fast['hull_v']:.2f} | "
        f"{len(past)}; {fmt(verdicts)}; {fmt(touched)} | {rise:.3f} | {freed} | "
        f"{end['awake']}, {end['tank_asleep']} | {wall[0]:.0f} / {wall[1]:.0f} / {wall[2]:.0f} | "
        f"{cpu[0]:.0f} / {cpu[1]:.0f} / {cpu[2]:.0f} |"
    )
