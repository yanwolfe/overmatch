"""The carry probe's runs as the report's markdown table (tmp/carry-probe.jsonl)."""
import json
import sys

rows = [json.loads(line) for line in open(sys.argv[1])]
order = {"house_1": 0, "hall_1": 1, "fir_1": 2}
nudge_order = {0.0: 0, 0.5: 1, -0.5: 2}
rows.sort(key=lambda r: (r["on_masonry"], order[r["kind"]], r["material"] != "Brick", r["bearing"] != "Along", nudge_order[r["nudge_mm"]]))
print("| Case | Piece | Bearing | Nudge (mm) | Peak, m/s (× belt) | Deepest sink, m (of thickness) | Releases |")
print("|---|---|---|---|---|---|---|")
for r in rows:
    case = "(c)" if r["on_masonry"] else ("(b)" if r["kind"] == "fir_1" else "(a)")
    h, s, l = r["size_m"]
    piece = f'{r["kind"]} {r["material"]}, {r["mass_kg"]:.1f} kg, {h:.3f} × {s:.3f} × {l:.2f} m'
    if r["on_masonry"]:
        piece += ", on two house_1 Brick"
    sink = max(r["sink_rest"], r["sink_pivot"])
    peak = r["peak_pivot"]
    ratio = peak / r["belt"]
    red = ratio > 3 or sink >= h
    mark = "**" if red else ""
    rel = len(r["releases"])
    print(
        f'| {case} | {piece} | {r["bearing"]} | {r["nudge_mm"]:+.1f} | {mark}{peak:.3f} ({ratio:.1f}){mark} | '
        f'{sink:.4f} ({sink / h:.2f}) | {rel} |'
    )
