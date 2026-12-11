"""Tabulates the carry probe's JSON lines (tmp/carry-probe.jsonl) as the report's table."""
import json
import sys

rows = [json.loads(line) for line in open(sys.argv[1])]
order = {"house_1": 0, "hall_1": 1, "fir_1": 2}
rows.sort(key=lambda r: (r["on_masonry"], order[r["kind"]], r["material"], r["bearing"], -r["nudge_mm"] if r["nudge_mm"] else 1))
print("| case | piece | bearing | nudge mm | borne ticks | peak pivot m/s (x belt) | peak rest | sink m (of thickness) | releases | throw tick, is release, gain | moved m | supports' peaks |")
print("|---|---|---|---|---|---|---|---|---|---|---|---|")
for r in rows:
    case = "(c)" if r["on_masonry"] else ("(b)" if r["kind"] == "fir_1" else "(a)")
    h, s, l = r["size_m"]
    piece = f'{r["kind"]} {r["material"]} {r["mass_kg"]:.1f} kg, {h:.3f}x{s:.3f}x{l:.2f}'
    sink = max(r["sink_rest"], r["sink_pivot"])
    red = []
    if r["peak_pivot"] > 3 * r["belt"]:
        red.append("FAST")
    if sink >= h:
        red.append("SUNK")
    if not r["borne"]:
        red.append("UNBORNE")
    flag = (" **" + ",".join(red) + "**") if red else ""
    rel = r["releases"]
    rel_s = f'{len(rel)}' + (f' first {rel[0]}' if rel else "")
    print(
        f'| {case}{flag} | {piece} | {r["bearing"]} | {r["nudge_mm"]:+.1f} | {r["borne_ticks"]} | '
        f'{r["peak_pivot"]:.3f} ({r["peak_pivot"] / r["belt"]:.1f}x) at {r["peak_tick"]} | {r["peak_rest"]:.3f} | '
        f'{sink:.4f} ({sink / h:.2f}); rest {r["sink_rest"]:.4f} | {rel_s} | '
        f'{r["throw_tick"]}, {r["throw_is_release"]}, {r["throw_gain"]:.3f} | {r["moved_m"]:.3f} | '
        f'{",".join(f"{p:.3f}" for p in r["support_peaks"])} |'
    )
belts = sorted({round(r["belt"], 4) for r in rows})
print("belts:", belts)
