"""The report's tables from the nine drives' readings (`e3held.py`'s readings.json), and one
compact readings file for the report to cite. Game state only.

    tables.py RUN_ROOT OUT_JSON   # RUN_ROOT/{P,M,R}-{lit,pp,pg}/readings.json
"""
from __future__ import annotations

import json
import os
import sys

ARMS = ["P", "M", "R"]
TRAJ = ["lit", "pp", "pg"]
ROOT, OUT = sys.argv[1], sys.argv[2]
R = {}
for a in ARMS:
    for t in TRAJ:
        path = os.path.join(ROOT, f"{a}-{t}", "readings.json")
        if os.path.exists(path):
            R[(a, t)] = json.load(open(path))
H = next(iter(R.values()))["horizon_s"]
bins = sorted(next(iter(R.values()))["awake_by_bin"], key=int)


def row(cells):
    print("| " + " | ".join(str(c) for c in cells) + " |")


def head(cells):
    row(cells)
    row(["---"] * len(cells))


f0 = lambda x: f"{x:.0f}"
f1 = lambda x: f"{x:.1f}"
pct = lambda x: f"{100 * x:.0f} %"

print(f"## Coverage (horizon {H:.0f} s after the first command)")
head(["run", "sim s covered", "wall s at the horizon", "world behind at the horizon, s", "largest jump, s", "alignment hall / house, s"])
for (a, t), o in R.items():
    row([f"{a} {t}", f1(o["sim_covered_s"]), f1(o["wall_at_horizon_s"]), f1(o["lag_end_s"]), f"{o['lag_jump_max_s']:.2f}",
         f"{o['hall']['align_s']:+.3f} / {o['house']['align_s']:+.3f}"])

print("\n## Q1: the tanks' state")
head(["run", "hall held s (share)", "holds >= 3 s; longest s", "hall away s (from s)", "hall working s", "hall belly s",
      "hall legs", "hall driven m", "hall deepest m", "house held / away s", "house legs", "house driven m"])
for (a, t), o in R.items():
    h, u = o["hall"], o["house"]
    first = f" (from {h['first_away_s']:.0f})" if h["first_away_s"] is not None else ""
    row([f"{a} {t}", f"{h['held_ticks_s']:.0f} ({pct(h['held_ticks_s'] / H)})", f"{h['holds']}; {h['longest_s']:.0f}",
         f"{h['away_ticks_s']:.0f}{first}", f0(h["working_ticks_s"]), f0(h["belly_s"]), h["legs"], f0(h["driven_m"]),
         f"{h['deepest_m']:.1f}", f"{u['held_ticks_s']:.0f} / {u['away_ticks_s']:.0f}", u["legs"], f0(u["driven_m"])])

print("\n## Q1b: the hall tank's held seconds by 100 s bin")
head(["run"] + [f"{int(b) * 100}-{int(b) * 100 + 100}" for b in bins])
for (a, t), o in R.items():
    row([f"{a} {t}"] + [f0(o["hall"]["held_by_bin"].get(b, 0.0)) for b in bins])

print("\n## Q2: awake pieces in the hall tank's island, by its state")
nz = lambda x, s: f0(x) if s > 0 else "-"
head(["run", "held s", "mean while held", "working s", "mean while working", "away s", "mean while away", "held / working",
      "by 100 s bin with 10 s or more held: held s, mean held / working s, mean working"])
for (a, t), o in R.items():
    h = o["hall"]
    ratio = f"{h['island_held'] / h['island_working']:.2f}" if h["held_ticks_s"] > 0 and h["working_ticks_s"] > 0 else "-"
    per = []
    for b, st in sorted(h["island_state_by_bin"].items(), key=lambda kv: int(kv[0])):
        if st["held"][0] >= 10:
            per.append(f"{int(b) * 100}-{int(b) * 100 + 100}: {st['held'][0]:.0f} s, {st['held'][1]:.0f} / "
                       f"{st['working'][0]:.0f} s, {st['working'][1]:.0f}")
    row([f"{a} {t}", f0(h["held_ticks_s"]), nz(h["island_held"], h["held_ticks_s"]), f0(h["working_ticks_s"]),
         nz(h["island_working"], h["working_ticks_s"]), f0(h["away_ticks_s"]), nz(h["island_away"], h["away_ticks_s"]), ratio,
         "; ".join(per) or "-"])

print("\n## Q3, Q4, Q5: awake pieces")
head(["run", "tank islands while any awake (hosted measure; recorder 0-560 s; W1 window)", "hall island mean",
      "house island mean", "all awake mean (W1 window, while any awake)", "peak awake"])
for (a, t), o in R.items():
    row([f"{a} {t}", f"{o['tank_islands_while_awake']:.0f} ({o['tank_islands_while_awake_560']:.0f}; {o['tank_islands_while_awake_w1']:.1f})",
         f0(o["hall"]["island_mean"]), f0(o["house"]["island_mean"]), f"{o['awake_mean']:.0f} ({o['awake_while_awake_w1']:.1f})",
         o["peak_awake"]])

for key, label in (("hall", "hall tank's island"), ("house", "house tank's island")):
    print(f"\n## Awake pieces in the {label}, by 100 s bin")
    head(["run"] + [f"{int(b) * 100}-{int(b) * 100 + 100}" for b in bins])
    for (a, t), o in R.items():
        row([f"{a} {t}"] + [f0(o[key]["island_by_bin"][b]) for b in bins])

print("\n## All awake pieces, by 100 s bin")
head(["run"] + [f"{int(b) * 100}-{int(b) * 100 + 100}" for b in bins])
for (a, t), o in R.items():
    row([f"{a} {t}"] + [f0(o["awake_by_bin"][b]) for b in bins])

print("\n## Buildings at the horizon")
head(["run", "hall: chunks fallen of", "hall loose: awake / asleep / frozen", "house: chunks fallen of",
      "house loose: awake / asleep / frozen"])
for (a, t), o in R.items():
    b = o["buildings"]
    hl, hs = b["village_hall_0001"], b["house_0046"]
    row([f"{a} {t}", f"{hl['falls']} of {hl['chunks']}", f"{hl['awake']} / {hl['sleeping']} / {hl['frozen']}",
         f"{hs['falls']} of {hs['chunks']}", f"{hs['awake']} / {hs['sleeping']} / {hs['frozen']}"])

print("\n## Hall chunks fallen by 100 s")
head(["run"] + sorted(next(iter(R.values()))["falls_by_bin"], key=int))
for (a, t), o in R.items():
    row([f"{a} {t}"] + [o["falls_by_bin"][k]["village_hall_0001"] for k in sorted(o["falls_by_bin"], key=int)])

# DERIVED: P against M, every pairing of the three trajectories of each (trajectories of two
# builds are unrelated, so no pairing is privileged).
print("\n## P against M, every pairing: M / P - 1")
for key, get in (("tank islands (hosted measure)", lambda o: o["tank_islands_while_awake"]),
                 ("hall island", lambda o: o["hall"]["island_mean"]),
                 ("house island", lambda o: o["house"]["island_mean"]),
                 ("all awake", lambda o: o["awake_mean"])):
    ps = [get(R[("P", t)]) for t in TRAJ if ("P", t) in R]
    ms = [get(R[("M", t)]) for t in TRAJ if ("M", t) in R]
    rs = sorted(m / p - 1 for m in ms for p in ps)
    if rs:
        print(f"- {key}: P {[round(p) for p in ps]}, M {[round(m) for m in ms]}; M / P - 1 over the {len(rs)} pairings "
              f"{100 * rs[0]:+.0f} % to {100 * rs[-1]:+.0f} %; means {100 * (sum(ms) / len(ms)) / (sum(ps) / len(ps)) - 100:+.0f} %")

with open(OUT, "w") as f:
    json.dump({f"{a}-{t}": o for (a, t), o in R.items()}, f, indent=1)
