"""Slice 2 probes A and B over the nine drives' `ticks.json` (`extract.py`). Game state only
(hulls, belts, loose brick pieces, standing construction, ground).

    probes.py TMP_DIR OUT_JSON [E3_READINGS]   # TMP_DIR holds M-*, R-*, Ra-* run folders

The horizon is 600 s after the hall tank's first drive command; a recorder tick k sits at
(k - 1) * dt - 4 s on that clock (the server script's run lead, `harness::RUN_LEAD_S`), as E3's reader
places it. A hold is K0's: the hull's ground speed under 0.2 m/s while the drive commands motion,
for 3 s or more.

Probe A (risk 2), on arm R over arm M's hall-tank holds of the same trajectory, as shares of the
hall tank's weight, mean over the stretch's trace rows:
- per side and in all: the sampled support's load on standing construction (`stand`), the runs'
  normal force on loose pieces (`loose`; of it on frozen pieces, and through lateral normals);
- the join against the trial's addition: per station the two differ by at most the lesser of the
  station's standing load and its runs' load on loose pieces (the report states why). `station` is
  that bound summed over stations and sides, on the worse of two grid offsets; `side` is the coarser
  bound, the lesser of the two summed per side; with p95 and max over the stretch's rows;
- world-vertical forces, as Step A read them (`fy`).
The same over R's whole horizon, and over M's own holds on M, for reference.

Probe B (risk 3), per drive over the horizon: per tank, the run pairs (graph edges, asleep,
queried, touching, manifolds, points, the hook's bearing and non-bearing pairs) and the tank's own
island (awake pieces); the world's broad-phase candidates, pairs, touching pairs, constraints,
queries; thaws; chunks fallen.
"""
from __future__ import annotations

import json
import math
import os
import statistics
import sys

H = 600.0
LEAD_S = 4.0
HOLD_S = 3.0
SLOW = 0.2
AWAY_M = 30.0
TRAJ = ["lit", "pp", "pg"]
ARMS = ["M", "R", "Ra"]


def mean(xs):
    xs = list(xs)
    return statistics.fmean(xs) if xs else float("nan")


def pct(xs, q):
    xs = sorted(xs)
    if not xs:
        return float("nan")
    return xs[min(len(xs) - 1, int(q * len(xs)))]


def load(tmp, name):
    with open(os.path.join(tmp, name, "ticks.json")) as f:
        return json.load(f)


def t0_of(run):
    return next(r[0] for r in run["tanks"]["hall"]["rows"] if r[4] != 0)


def holds(rows, t0):
    out, start = [], None
    for r in rows:
        if r[0] < t0:
            continue
        if r[0] > t0 + H:
            break
        if r[3] < SLOW and abs(r[4]) > 0.5:
            start = start if start is not None else r[0] - t0
        else:
            if start is not None:
                out.append((start, r[0] - t0))
            start = None
    if start is not None:
        out.append((start, H))
    return [(a, b) for a, b in out if b - a >= HOLD_S]


def within(rows, t0, spans):
    return [r for r in rows if any(a <= r[0] - t0 < b for a, b in spans)]


def probe_a(rows, weight):
    """Shares of weight (%) over `rows` (trace rows of one tank)."""
    pc = lambda v: 100.0 * v / weight
    out = {"rows": len(rows)}
    for s, name in enumerate(["left", "right"]):
        out[f"stand_{name}"] = pc(mean(r[5][s][0] for r in rows))
        out[f"loose_{name}"] = pc(mean(r[5][s][1] for r in rows))
        out[f"lateral_{name}"] = pc(mean(r[5][s][3] for r in rows))
    out["stand"] = pc(mean(r[5][0][0] + r[5][1][0] for r in rows))
    out["loose"] = pc(mean(r[5][0][1] + r[5][1][1] for r in rows))
    out["loose_frozen"] = pc(mean(r[5][0][2] + r[5][1][2] for r in rows))
    out["lateral"] = pc(mean(r[5][0][3] + r[5][1][3] for r in rows))
    station = [sum(max(r[5][s][4], r[5][s][5]) for s in (0, 1)) for r in rows]
    double = [sum(r[5][s][6] for s in (0, 1)) for r in rows]
    side = [sum(max(0.0, min(r[5][s][0], r[5][s][1])) for s in (0, 1)) for r in rows]
    for key, xs in (("station", station), ("double", double), ("side", side)):
        out[key] = pc(mean(xs))
        out[f"{key}_p95"] = pc(pct(xs, 0.95))
        out[f"{key}_max"] = pc(max(xs, default=float("nan")))
    out["rows_both"] = sum(1 for r in rows if r[5][0][7] + r[5][1][7] > 0)
    out["rows_stand"] = sum(1 for r in rows if r[5][0][0] + r[5][1][0] > 0)
    out["rows_loose"] = sum(1 for r in rows if r[5][0][1] + r[5][1][1] > 0)
    names = ["fy_stand", "fy_terrain"] + [f"fy_runs{f}" for f in ["+y", "+x", "-x", "+z", "-z", "-y"]] + [
        "fy_belly", "fy_stops"]
    for i, key in enumerate(names):
        out[key] = pc(mean(r[7][i] for r in rows))
    out["speed"] = mean(r[3] for r in rows)
    return out


def recorder(run, t0_trace):
    ticks = run["ticks"]
    dt = ticks[0]["dt"]
    rel = lambda k: (k["tick"] - 1) * dt - LEAD_S
    return [k for k in ticks if 0 <= rel(k) <= H], rel


def probe_b(run):
    t0 = t0_of(run)
    ticks, rel = recorder(run, t0)
    out = {}
    for name in ("hall", "house"):
        tank = run["tanks"][name]
        rows = [r for r in tank["rows"] if t0 <= r[0] <= t0 + H]
        e = tank["e"]
        rq = [r[6] for r in rows]
        keys = ["edges", "asleep", "queried", "touching", "manifolds", "points", "hook_bears", "hook_bears_not"]
        tr = {k: mean(x[i] for x in rq) for i, k in enumerate(keys)}
        tr["awake_edges"] = tr["edges"] - tr["asleep"]
        island = {round(rel(k) / k["dt"]): dict((b, n) for b, n in k["by_tank"])[e] for k in ticks}
        tr["island"] = mean(island.values())
        # The island against touch: per trace row, its recorder tick's island (same clock, E3's
        # alignment), split by whether a live piece touches the tank through a solver point.
        dt = ticks[0]["dt"]
        paired = [(r[8], island[round((r[0] - t0) / dt)]) for r in rows if round((r[0] - t0) / dt) in island]
        tr["touch_share"] = mean(1.0 if t[0] > 0 else 0.0 for t, _ in paired)
        tr["touching_pieces"] = mean(t[0] for t, _ in paired)
        tr["island_touching"] = mean(n for t, n in paired if t[0] > 0)
        tr["island_free"] = mean(n for t, n in paired if t[0] == 0)
        tr["run_points"] = mean(t[1] for t, _ in paired)
        tr["run_normal_pc"] = 100.0 * mean(t[2] for t, _ in paired) / tank["weight"]
        hl = holds(tank["rows"], t0)
        tr["held_s"] = sum(b - a for a, b in hl)
        # Away: more than AWAY_M from the drive's origin, past the 22 m shuttle and its overrun
        # (E3's reading); a hold that starts away is no hold in the rubble.
        origin = rows[0][1:3]
        far = [r[0] - t0 for r in rows if math.dist(r[1:3], origin) > AWAY_M]
        tr["away_s"] = sum(b[0] - a[0] for a, b in zip(rows, rows[1:]) if math.dist(b[1:3], origin) > AWAY_M)
        tr["first_away_s"] = far[0] if far else None
        tr["held_near_s"] = sum(b - a for a, b in hl if not far or a < far[0])
        # Working: neither held nor away (E3's states); the island and run pairs while working.
        def state(r):
            if any(a <= r[0] - t0 < b for a, b in hl):
                return "held"
            return "away" if math.dist(r[1:3], origin) > AWAY_M else "working"
        work = [(r, island[round((r[0] - t0) / dt)]) for r in rows
                if round((r[0] - t0) / dt) in island and state(r) == "working"]
        tr["working_s"] = len(work) * dt
        tr["island_working"] = mean(n for _, n in work)
        for i, k in enumerate(keys):
            tr[f"working_{k}"] = mean(r[6][i] for r, _ in work)
        signs =[(r[4] > 0) - (r[4] < 0) for r in rows]
        signs = [s for s in signs if s]
        tr["legs"] = sum(1 for a, b in zip(signs, signs[1:]) if a != b)
        tr["driven_m"] = sum(math.hypot(b[1] - a[1], b[2] - a[2]) for a, b in zip(rows, rows[1:]))
        out[name] = tr
    loaded = [k for k in ticks if k["awake"] > 0]
    out["tank_islands_while_awake"] = mean(k["islands"]["awake_pieces_with_tank"] for k in loaded)
    out["awake_mean"] = mean(k["awake"] for k in ticks)
    for i, key in enumerate(run["avian"]):
        out[f"world_{key}"] = mean(k["avian"][i] for k in ticks)
    for i, key in enumerate(run["work"]):
        out[f"sum_{key}"] = sum(k["work"][i] for k in ticks)
    out["piece_belt_pairs"] = mean(k["piece_belt"][0] for k in ticks)
    out["piece_belt_manifolds"] = mean(k["piece_belt"][1] for k in ticks)
    world = [w for w in run["world"] if t0 <= w[1] <= t0 + H]
    out["world_awake_pairs"] = mean(w[2] for w in world)
    out["world_queried"] = mean(w[3] for w in world)
    out["world_touching"] = mean(w[4] for w in world)
    out["ticks"] = len(ticks)
    dt = ticks[0]["dt"]
    at = lambda ln: (ln[0] - 1) * dt - LEAD_S
    last = max((ln for ln in run["lines"] if at(ln) <= H), key=lambda ln: ln[0])
    out["falls"] = {t["id"]: t["falls"] for t in last[1]}
    out["end_line_s"] = at(last)
    # The house tank's island by 100 s, and the house's chunks fallen at each bin's end.
    e = run["tanks"]["house"]["e"]
    out["house_by_100s"] = []
    for b in range(int(H // 100)):
        isl = [dict((x, n) for x, n in k["by_tank"])[e] for k in ticks if b * 100 <= rel(k) < (b + 1) * 100]
        line = max((ln for ln in run["lines"] if at(ln) <= (b + 1) * 100), key=lambda ln: ln[0])
        out["house_by_100s"].append((round(mean(isl), 1), {t["id"]: t["falls"] for t in line[1]}["house_0046"]))
    return out


def main():
    tmp, out_path = sys.argv[1], sys.argv[2]
    e3 = None
    if len(sys.argv) > 3:
        with open(sys.argv[3]) as f:
            e3 = json.load(f)
    result = {"A": {}, "B": {}, "check": {}}
    for traj in TRAJ:
        runs = {arm: load(tmp, f"{arm}-{traj}") for arm in ARMS}
        m, r = runs["M"], runs["R"]
        t0m, t0r = t0_of(m), t0_of(r)
        spans = holds(m["tanks"]["hall"]["rows"], t0m)
        hall_r, hall_m = r["tanks"]["hall"], m["tanks"]["hall"]
        a = {"spans": [(round(x, 2), round(y, 2)) for x, y in spans],
             "held_s": sum(y - x for x, y in spans),
             "R_over_M_holds": probe_a(within(hall_r["rows"], t0r, spans), hall_r["weight"]),
             "R_whole": probe_a([x for x in hall_r["rows"] if t0r <= x[0] <= t0r + H], hall_r["weight"]),
             "M_over_M_holds": probe_a(within(hall_m["rows"], t0m, spans), hall_m["weight"]),
             "weight_n": hall_r["weight"]}
        result["A"][traj] = a
        for arm in ARMS:
            result["B"][f"{arm}-{traj}"] = probe_b(runs[arm])
        if e3:
            for arm in ("M", "R"):
                mine, theirs = result["B"][f"{arm}-{traj}"], e3[f"{arm}-{traj}"]
                result["check"][f"{arm}-{traj}"] = {
                    "held_s": (round(mine["hall"]["held_s"], 1), round(theirs["hall"]["held_s"], 1)),
                    "hall_legs": (mine["hall"]["legs"], theirs["hall"]["legs"]),
                    "hall_driven_m": (round(mine["hall"]["driven_m"], 1), round(theirs["hall"]["driven_m"], 1)),
                    "house_driven_m": (round(mine["house"]["driven_m"], 1), round(theirs["house"]["driven_m"], 1)),
                    "hall_island": (round(mine["hall"]["island"], 1), round(theirs["hall"]["island_mean"], 1)),
                    "house_island": (round(mine["house"]["island"], 1), round(theirs["house"]["island_mean"], 1)),
                    "tank_islands": (round(mine["tank_islands_while_awake"], 1),
                                     round(theirs["tank_islands_while_awake"], 1)),
                    "awake_mean": (round(mine["awake_mean"], 1), round(theirs["awake_mean"], 1)),
                }
    with open(out_path, "w") as f:
        json.dump(result, f, indent=1)
    show(result)


def show(res):
    print("== Probe A: hall tank, % of weight; R over M's holds | R whole run | M over its own holds")
    for traj, a in res["A"].items():
        print(f"-- {traj}: M holds {a['spans']} ({a['held_s']:.1f} s)")
        for key in ("R_over_M_holds", "R_whole", "M_over_M_holds"):
            x = a[key]
            print(f"  {key:15s} rows {x['rows']:6d}  stand {x['stand']:.3f} (L {x['stand_left']:.3f} R {x['stand_right']:.3f})"
                  f"  loose {x['loose']:.2f} (L {x['loose_left']:.2f} R {x['loose_right']:.2f}; frozen {x['loose_frozen']:.2f})"
                  f"  lateral {x['lateral']:.3f}")
            print(f"  {'':15s} join-addition bound: station {x['station']:.4f} (p95 {x['station_p95']:.3f}, max {x['station_max']:.2f})"
                  f"  two-station {x['double']:.4f}  side {x['side']:.4f} (p95 {x['side_p95']:.3f}, max {x['side_max']:.2f})"
                  f"  rows with both {x['rows_both']} / stand {x['rows_stand']} / loose {x['rows_loose']}")
            print(f"  {'':15s} fy: stand {x['fy_stand']:.2f} terrain {x['fy_terrain']:.1f} runs+y {x['fy_runs+y']:.1f}"
                  f" +x {x['fy_runs+x']:.2f} -x {x['fy_runs-x']:.2f} belly {x['fy_belly']:.1f} stops {x['fy_stops']:.1f}"
                  f"  speed {x['speed']:.2f} m/s")
    print("== Probe B")
    for name, b in res["B"].items():
        print(f"-- {name}: ticks {b['ticks']}, falls {b['falls']}")
        for tank in ("hall", "house"):
            t = b[tank]
            print(f"  {tank:5s} island {t['island']:6.1f}  run pairs {t['edges']:6.2f} (awake {t['awake_edges']:6.2f},"
                  f" queried {t['queried']:6.2f}, touching {t['touching']:5.2f}, manifolds {t['manifolds']:5.2f},"
                  f" points {t['points']:5.2f}; hook bears {t['hook_bears']:5.2f} / not {t['hook_bears_not']:5.2f})"
                  f"  held {t['held_s']:.1f} s (near {t['held_near_s']:.1f}) away {t['away_s']:.1f} s"
                  f" (from {t['first_away_s']}) legs {t['legs']} driven {t['driven_m']:.0f} m")
            print(f"        working {t['working_s']:.0f} s: island {t['island_working']:.1f}, run pairs {t['working_edges']:.1f},"
                  f" queried {t['working_queried']:.1f}, touching {t['working_touching']:.1f},"
                  f" bears {t['working_hook_bears']:.1f} / not {t['working_hook_bears_not']:.1f}")
            print(f"        touching {100 * t['touch_share']:.1f} % of rows, {t['touching_pieces']:.1f} pieces;"
                  f" island touching {t['island_touching']:.1f}, free {t['island_free']:.1f};"
                  f" run points on pieces {t['run_points']:.1f}, their normal force {t['run_normal_pc']:.1f} % of weight")
        print(f"  world: candidates {b['world_broad_phase_candidates']:.0f} pairs {b['world_pairs']:.0f}"
              f" queried {b['world_queried']:.0f} touching {b['world_touching_pairs']:.0f} constraints {b['world_constraints']:.0f}"
              f" stationary queries {b['world_stationary_non_touching_queries']:.0f}; piece-belt pairs {b['piece_belt_pairs']:.2f}"
              f"  tank islands {b['tank_islands_while_awake']:.1f} awake {b['awake_mean']:.1f};"
              f" thawed {b['sum_thawed_pieces']} reach thaws {b['sum_thaw_reach']} reach queries {b['sum_reach_queries']}")
    if res["check"]:
        print("== Reproduction against E3 (mine, E3's)")
        for name, c in res["check"].items():
            print(f"  {name}: {c}")


if __name__ == "__main__":
    main()
