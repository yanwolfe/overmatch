#!/usr/bin/env python3
"""TEMPORARY, never merges (game state only): one row per `cc_analyse.py` JSON, the go-line readings.

    table.py RESULT.json...
"""
import json
import sys


def f(value, digits=3):
    return "-" if value is None else f"{value:.{digits}f}"


print("| run | window ticks | awake/tick | resets/tick | push chg/tick | cold loaded / rested piece-tick "
      "| b1 >= m.vr (push chg) | arm M | tank-island awake/tick | s to last awake | creep rested 15-30 s "
      "| tick ms | narrow ms | solve+relax ms |")
for path in sys.argv[1:]:
    d = json.load(open(path))
    c = d["cost_us"].get("all") or {}
    creep = d["creep_mm_s"].get("15-30s", {}).get("rested_median_mean")
    solve = None
    if c:
        solve = (c["warm_start_us"] + c["solve_constraints_us"] + c["relax_velocities_us"]) / 1000
    print(f"| {path.split('/')[-1].removesuffix('.json')} | {d['window']['ticks']} | {f(d['window']['awake_mean'], 0)} "
          f"| {f(d['events']['resets_per_tick'], 2)} | {f(d['events']['push_changes_per_tick'], 1)} "
          f"| {f(d['census']['cold_loaded_per_rested_piece_tick'])} | {f(d['push_events']['b1_full'])} "
          f"| {f(d['arm_m']['held_share'])} | {f(d['tank_islands']['awake_pieces_per_tick'], 1)} "
          f"| {f(d['sleep']['s_felling_to_last_awake'], 2)} | {f(creep, 2)} "
          f"| {f(c.get('tick_us', 0) / 1000, 2)} | {f(c.get('narrow_phase_us', 0) / 1000, 2)} | {f(solve, 2)} |")
