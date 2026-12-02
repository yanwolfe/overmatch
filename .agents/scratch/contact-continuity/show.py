#!/usr/bin/env python3
"""TEMPORARY, never merges (game state only): print the main readings of a `cc_analyse.py` JSON.

    show.py RESULT.json [--series]
"""
import json
import sys

d = json.load(open(sys.argv[1]))
for k in ("arm", "window", "events", "arm_m", "arm_m_tank_held_share", "arm_p_held_share",
          "tank_islands", "sanity"):
    print(k, json.dumps(d[k]))
print("sleep", json.dumps({k: v for k, v in d["sleep"].items() if k != "series"}))
if "--series" in sys.argv:
    for s in d["sleep"]["series"]:
        print("  ", s)
print("creep", json.dumps({k: v for k, v in d["creep_mm_s"].items() if k != "series_awake_median"}))
c = d["census"]
print("census", json.dumps({k: c[k] for k in (
    "cold_share_of_points", "cold_loaded_per_rested_piece_tick", "cold_origin_share",
    "cold_loaded_by_origin", "warm_without_old_basis_share", "wrong_over_piece_substep_weight",
    "base_b1_over_m_vr")}))
print("push_events", json.dumps(d["push_events"]))
print("resets", json.dumps(d["resets"]))
print("manifolds", json.dumps({k: v for k, v in d["manifolds"].items() if v["pairs_per_tick"]}))
print("new_ids", json.dumps(d["new_ids"]))
print("cost", json.dumps(d["cost_us"]))
