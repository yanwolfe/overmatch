"""The report's tables from `probes.py`'s readings (markdown). Game state only.

    tables.py READINGS_JSON
"""
from __future__ import annotations

import json
import sys

TRAJ = ["lit", "pp", "pg"]
ARMS = ["M", "R", "Ra"]
NAME = {"lit": "literal", "pp": "`pp`", "pg": "`pg`"}


def f(x, d=1):
    return "–" if x is None else f"{x:,.{d}f}"


def main():
    res = json.load(open(sys.argv[1]))
    A, B = res["A"], res["B"]
    print("### Probe A, per trajectory (hall tank, % of its weight)\n")
    print("| Trajectory | M held (s) | Standing load, L / R | Runs on loose pieces, L / R | of it lateral | Join vs addition, per station: mean (p95, max) | Per side: mean | Rows with standing / with both / with loose |")
    print("|---|---|---|---|---|---|---|---|")
    for t in TRAJ:
        a = A[t]["R_over_M_holds"]
        print(f"| {NAME[t]} | {A[t]['held_s']:.1f} | {a['stand']:.2f} ({a['stand_left']:.2f} / {a['stand_right']:.2f}) |"
              f" {a['loose']:.1f} ({a['loose_left']:.1f} / {a['loose_right']:.1f}) | {a['lateral']:.2f} |"
              f" {a['station']:.2f} ({a['station_p95']:.2f}, {a['station_max']:.1f}) | {a['side']:.2f} |"
              f" {a['rows_stand']} / {a['rows_both']} / {a['rows_loose']} of {a['rows']} |")
    print("\n### Probe A, context\n")
    print("| Trajectory | R, whole 600 s: standing | R, whole: join vs addition, mean (p95, max) | M over its own holds: standing | M: runs on loose pieces | Step A's world-vertical: R standing / runs +y / terrain over M's holds |")
    print("|---|---|---|---|---|---|")
    for t in TRAJ:
        w, m, a = A[t]["R_whole"], A[t]["M_over_M_holds"], A[t]["R_over_M_holds"]
        print(f"| {NAME[t]} | {w['stand']:.2f} | {w['station']:.2f} ({w['station_p95']:.2f}, {w['station_max']:.1f}) |"
              f" {m['stand']:.2f} | {m['loose']:.1f} | {a['fy_stand']:.2f} / {a['fy_runs+y']:.1f} / {a['fy_terrain']:.1f} |")
    print("\n### Probe B, islands and the hall tank's state (means over 600 s)\n")
    print("| Trajectory, arm | Hall: working / held before away / away s | Hall island (working) | House island | House island against M | Chunks fallen, house / hall | Tank islands | All awake |")
    print("|---|---|---|---|---|---|---|---|")
    for t in TRAJ:
        m_house = B[f"M-{t}"]["house"]["island"]
        for arm in ARMS:
            b = B[f"{arm}-{t}"]
            h, o = b["hall"], b["house"]
            print(f"| {NAME[t]}, {arm} | {h['working_s']:.0f} / {h['held_near_s']:.0f} / {h['away_s']:.0f} |"
                  f" {h['island']:.0f} ({f(h['island_working'], 0)}) | {o['island']:.0f} | ×{o['island'] / m_house:.2f} |"
                  f" {b['falls']['house_0046']} / {b['falls']['village_hall_0001']} | {b['tank_islands_while_awake']:.0f} | {b['awake_mean']:.0f} |")
    print("\n### Probe B, the house tank's run pairs (mean per tick over 600 s)\n")
    print("| Trajectory, arm | Run pairs (bounds overlap) | Queried | Touching (constraints) | Hook: bearing / non-bearing | Pieces touching the tank | Runs' normal force on pieces (% weight) |")
    print("|---|---|---|---|---|---|---|")
    for t in TRAJ:
        for arm in ARMS:
            o = B[f"{arm}-{t}"]["house"]
            print(f"| {NAME[t]}, {arm} | {o['edges']:.1f} | {o['queried']:.1f} | {o['touching']:.1f} |"
                  f" {o['hook_bears']:.1f} / {o['hook_bears_not']:.1f} | {o['touching_pieces']:.1f} | {o['run_normal_pc']:.1f} |")
    print("\n### Probe B, the hall tank's run pairs while working (mean per tick)\n")
    print("| Trajectory, arm | Working s | Run pairs | Queried | Touching | Hook: bearing / non-bearing | Island |")
    print("|---|---|---|---|---|---|---|")
    for t in TRAJ:
        for arm in ARMS:
            h = B[f"{arm}-{t}"]["hall"]
            print(f"| {NAME[t]}, {arm} | {h['working_s']:.0f} | {h['working_edges']:.1f} | {h['working_queried']:.1f} |"
                  f" {h['working_touching']:.1f} | {h['working_hook_bears']:.1f} / {h['working_hook_bears_not']:.1f} | {h['island_working']:.0f} |")
    print("\n### Probe B, the house tank's island by 100 s (island mean / house chunks fallen at the bin's end)\n")
    print("| Trajectory, arm | 0–100 | 100–200 | 200–300 | 300–400 | 400–500 | 500–600 |")
    print("|---|---|---|---|---|---|---|")
    for t in TRAJ:
        for arm in ARMS:
            bins = B[f"{arm}-{t}"]["house_by_100s"]
            print(f"| {NAME[t]}, {arm} | " + " | ".join(f"{i:.0f} / {n}" for i, n in bins) + " |")
    print("\n### Probe B, the world (mean per tick over 600 s; thaw counts summed)\n")
    print("| Trajectory, arm | Broad-phase candidates | Pairs | Queried | Touching | Constraints | Stationary queries | Pieces thawed | Frozen islands thawed by reach | Reach queries |")
    print("|---|---|---|---|---|---|---|---|---|---|")
    for t in TRAJ:
        for arm in ARMS:
            b = B[f"{arm}-{t}"]
            print(f"| {NAME[t]}, {arm} | {b['world_broad_phase_candidates']:,.0f} | {b['world_pairs']:,.0f} |"
                  f" {b['world_queried']:,.0f} | {b['world_touching_pairs']:,.0f} | {b['world_constraints']:,.0f} |"
                  f" {b['world_stationary_non_touching_queries']:.1f} | {b['sum_thawed_pieces']:,} | {b['sum_thaw_reach']:,} |"
                  f" {b['sum_reach_queries']:,} |")


if __name__ == "__main__":
    main()
