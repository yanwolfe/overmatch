"""The carry probe's 36 runs, arms side by side (the game's track physics on loose building pieces,
game state only), in the landing report's columns: peak speed over the pivot against the belt's,
deepest sink against the piece's thickness, and releases (the run going from bearing the piece by a
law to not bearing it).

carry_compare.py <label>=<carry jsonl> ...

A bold cell fails the guard's clauses: a peak over three times the belt, or a sink of the whole
thickness. Also prints, per arm, the rest window's peak (the 2 s before the pivot).
"""
import json
import sys

arms = []
for arg in sys.argv[1:]:
    label, path = arg.split("=", 1)
    rows = {}
    for line in open(path):
        r = json.loads(line)
        rows[(r["on_masonry"], r["kind"], r["material"], r["bearing"], r["nudge_mm"])] = r
    arms.append((label, rows))

order = {"house_1": 0, "hall_1": 1, "fir_1": 2}
nudge_order = {0.0: 0, 0.5: 1, -0.5: 2}
keys = sorted(
    arms[0][1],
    key=lambda k: (k[0], order[k[1]], k[2] != "Brick", k[3] != "Along", nudge_order[k[4]]),
)


def cell(r):
    h = r["size_m"][0]
    peak, sink = r["peak_pivot"], max(r["sink_rest"], r["sink_pivot"])
    ratio = peak / r["belt"]
    p = f"{peak:.3f} ({ratio:.1f})"
    s = f"{sink:.4f} ({sink / h:.2f})"
    return (f"**{p}**" if ratio > 3 else p), (f"**{s}**" if sink >= h else s), str(len(r["releases"]))


head = ["Case", "Piece", "Bearing", "Nudge"]
for label, _ in arms:
    head += [f"Peak {label}"]
for label, _ in arms:
    head += [f"Sink {label}"]
for label, _ in arms:
    head += [f"Rel. {label}"]
print("| " + " | ".join(head) + " |")
print("|" + "---|" * len(head))
for k in keys:
    r0 = arms[0][1][k]
    case = "(c)" if k[0] else ("(b)" if k[1] == "fir_1" else "(a)")
    h, s, l = r0["size_m"]
    piece = f'{k[1]} {k[2]}, {r0["mass_kg"]:.1f} kg, {h:.3f} × {s:.3f} × {l:.2f} m'
    if k[0]:
        piece = "house_1 Wood on two house_1 Brick"
    cells = [cell(rows[k]) for _, rows in arms]
    line = [case, piece, k[3], f"{k[4]:+.1f}"]
    line += [c[0] for c in cells] + [c[1] for c in cells] + [c[2] for c in cells]
    print("| " + " | ".join(line) + " |")

print()
print("| Arm | Runs failing (of 36) | Failing peaks | Failing sinks | Rest-window peak, max (m/s) | Belt (m/s) |")
print("|---|---|---|---|---|---|")
for label, rows in arms:
    fail_peak = sum(1 for r in rows.values() if r["peak_pivot"] / r["belt"] > 3)
    fail_sink = sum(1 for r in rows.values() if max(r["sink_rest"], r["sink_pivot"]) >= r["size_m"][0])
    fail = sum(
        1
        for r in rows.values()
        if r["peak_pivot"] / r["belt"] > 3 or max(r["sink_rest"], r["sink_pivot"]) >= r["size_m"][0]
    )
    rest = max(r["peak_rest"] for r in rows.values())
    belts = [r["belt"] for r in rows.values()]
    print(f"| {label} | {fail} | {fail_peak} | {fail_sink} | {rest:.3f} | {min(belts):.4f}-{max(belts):.4f} |")
