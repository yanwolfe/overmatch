"""Fixture 2's table (the game's track physics on loose building pieces, game state only).

Reads the chunk probe's stdout (`CHUNK-SETUP` and `CHUNK` lines). Usage: python3 chunk_table.py <out>

Per run: first touch (a station bears on the chunk, a tank row touches it, or it is pinned); the
chunk's verdict steps (pinned, freed under a station, neither) and changes from touch, each change
listed with the chunk's tilt, the hull's kick there (KL5) and the change of the chunk's own
vertical impulse on the hull at that step (support patches plus solver rows, the flip's share of
the kick); KL1 over its pinned steps (the probe's `kl1`: a touching point's travel past its
support over the step, along and across the pair's normal, against the push-out of its sink); its
fastest speed beside the belts' fastest at that step and the line (belt + 1.25 m/s); the hull's
largest kick from touch; and its end: verdict, tilt, height.
"""

import json
import sys

OVERLAP_SPEED = 1.25  # m/s: the kill line's margin over the belt (DESIGN section 7).

runs, hull_mass = {}, {}
for line in open(sys.argv[1]):
    if line.startswith("CHUNK "):
        r = json.loads(line[6:])
        runs.setdefault(r["case"], []).append(r)
    elif line.startswith("CHUNK-SETUP "):
        r = json.loads(line[12:])
        hull_mass[r["case"]] = r["hull_mass"]


def kick(rows, i, mass):
    """N s: the hull's momentum change at step i less its change the step before (the second
    difference, as fixture 1's KL5)."""
    if i < 2:
        return 0.0
    v = [rows[j]["hv"] for j in (i - 2, i - 1, i)]
    return mass * sum(((v[2][k] - v[1][k]) - (v[1][k] - v[0][k])) ** 2 for k in range(3)) ** 0.5


print("| run | first touch (tick) | verdict steps from touch (pinned/freed/neither) | changes: tick,"
      " from-to, tilt (deg), KL5 kick (N s), the chunk's own step (N s) | KL1: worst pinned"
      " point along; across (mm), allowance (mm), excess (mm), steps over | fastest (m/s) at tick,"
      " belt then | largest hull kick from touch (N s, tick) | end: verdict, tilt (deg), centre"
      " height (m) |")
print("|---|---|---|---|---|---|---|---|")
for case in sorted(runs):
    rows = sorted(runs[case], key=lambda r: r["t"])
    touch = next((r["t"] for r in rows
                  if r["pin"] or r["load"] > 0 or any(t[1] > 0 for t in r["tank"])), None)
    if touch is None:
        print(f"| {case} | never | | | | | |")
        continue
    after = [r for r in rows if r["t"] >= touch]

    def verdict(r):
        return "P" if r["pin"] else ("F" if r["freed"] else "-")

    counts = {k: sum(verdict(r) == k for r in after) for k in "PF-"}
    mass = hull_mass[case]
    changes = [
        f"t{b['t']} {verdict(a)}-{verdict(b)} {b['tilt']:.0f} {kick(rows, b['t'], mass):.0f}"
        f" {abs(sum(b['j']) - sum(a['j'])):.0f}"
        for a, b in zip(after, after[1:])
        if verdict(a) != verdict(b)
    ]
    pinned = [r for r in after if r["pin"] and r["kl1"] is not None]
    if pinned:
        w = max(pinned, key=lambda r: r["kl1"][3])
        along, across, allowance, excess, _ = w["kl1"]
        over = sum(r["kl1"][3] > 0.0 for r in pinned)
        kl1 = (f"{along * 1e3:.4f}; {across * 1e3:.4f} (t{w['t']}), {allowance * 1e3:.4f},"
               f" {excess * 1e3:+.4f}, {over} of {len(pinned)}")
    else:
        kl1 = "never pinned on a support"
    hardest = max(range(touch, len(rows)), key=lambda i: kick(rows, i, mass))
    fast = max(after, key=lambda r: r["v"])
    end = rows[-1]
    shown = "; ".join(changes[:12]) + (f"; ... {len(changes)} in all" if len(changes) > 12 else "")
    print(
        f"| {case} | {touch} | {counts['P']}/{counts['F']}/{counts['-']} | {shown or 'none'} |"
        f" {kl1} | {fast['v']:.3f} at t{fast['t']}, belt {fast['belt']:.3f}"
        f" (line {fast['belt'] + OVERLAP_SPEED:.3f}) | {kick(rows, hardest, mass):.0f}, t{hardest} |"
        f" {verdict(end)}, {end['tilt']:.1f}, {end['at'][1]:.3f} |"
    )
