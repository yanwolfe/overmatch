#!/usr/bin/env python3
"""TEMPORARY counting, never merges (the game's building-destruction model, game state only).

Reads one counting drive's server log (`rest_count {json}` lines, `src/net/rest_count.rs` on this
lane) and prints the re-count's tables as JSON:

    analyse.py SERVER_LOG [--out FILE]

The window is the ticks with at least one awake piece; its halves split at the middle recorder
tick between the first and last of them. Shares are of awake piece-ticks over the window.
"""

import argparse
import json
import statistics
from pathlib import Path

ARMS = ["first", "m", "m_free", "m_step", "m_tank", "m_cascade", "p", "p_free", "p_normal"]
CENSORED = 64 | 128 | 256
CAUSES = {"reach": 1, "reach_by_tank": 32, "push": 2, "game_push": 4, "support": 8,
          "moved_no_cause": 16, "asleep": 64, "frozen_today": 128, "gone": 256}
SET_NAMES = ["no_push_test", "first_count_sum", "momentum_net", "normal_net", "half_tni_net",
             "momentum_sum"]
FLAGS = {"changed_t": 1, "changed_t1": 2, "cold_persist": 4, "cold_any": 8, "single": 16,
         "ground": 32, "b1_full": 64, "b1_tenth": 128, "no_history": 512, "among_rested": 1024,
         "cold_loaded": 4096, "cold_loaded_t1": 8192, "fixed_changed_t": 16384,
         "fixed_changed_t1": 32768, "cold_new_loaded": 1 << 16, "cold_new_loaded_t1": 1 << 17,
         "cold_lost_loaded": 1 << 18, "cold_lost_loaded_t1": 1 << 19}
B1_BIN_SHIFT = 24
BASE = ["rested_piece_ticks", "changed_t", "changed_t_or_t1", "cold_loaded", "b1_full", "b1_tenth",
        "fixed_changed_t_or_t1", "cold_persist", "cold_loaded_t_or_t1", "cold_new_loaded",
        "cold_new_loaded_t_or_t1", "cold_lost_loaded", "cold_lost_loaded_t_or_t1"]
SINGLE_GROUND_BASE = ["single_on_ground", "changed_t_or_t1", "fixed_changed_t_or_t1"]
ORIGINS = ["new_ids", "ids_seen_without_impulse", "ids_seen_with_impulse", "unknown_id",
           "pair_over_four_manifolds"]
PUSH_BINS = ["<0.01", "0.01-0.1", "0.1-0.5", "0.5-1", "1-2", "2-10", ">=10"]


def percentile(values, q):
    if not values:
        return None
    ordered = sorted(values)
    return ordered[min(len(ordered) - 1, int(q * len(ordered)))]


def lines(log):
    for line in Path(log).read_text(errors="replace").split("\n"):
        at = line.find("rest_count {")
        if at >= 0:
            yield json.loads(line[at + len("rest_count "):])


def share(a, b):
    return a / b if b else None


def arm_table(rows, name, first, mid):
    held = sum(r["sims"][name]["h"] for r in rows)
    awake = sum(r["awake"] for r in rows)
    halves = []
    for part in ([r for r in rows if r["t"] < mid], [r for r in rows if r["t"] >= mid]):
        halves.append(share(sum(r["sims"][name]["h"] for r in part), sum(r["awake"] for r in part)))
    ends = [e for r in rows for e in r["sims"][name]["e"]]
    thawed = [e for e in ends if e[1] & CENSORED == 0]
    switches = [r["sims"][name]["s"] + sum(1 for e in r["sims"][name]["e"] if e[1] & CENSORED == 0)
                for r in rows]
    started = sum(r["sims"][name]["s"] for r in rows)
    lengths = [e[0] for e in thawed]
    thaw_push = [sum(r["sims"][name]["tp"][k] for r in rows) for k in range(7)]
    pushes = sum(thaw_push)
    return {
        "held_share": share(held, awake),
        "held_share_halves": halves,
        "held_mean": held / len(rows),
        "holds_started_per_tick": started / len(rows),
        "thawed_hold_ticks_median_p90": [percentile(lengths, 0.5), percentile(lengths, 0.9)],
        "ended_hold_ticks_median_p90": [percentile([e[0] for e in ends], 0.5),
                                        percentile([e[0] for e in ends], 0.9)],
        "switches_per_tick_mean_p99": [statistics.fmean(switches), percentile(switches, 0.99)],
        "ticks_with_a_switch": sum(1 for s in switches if s) / len(switches),
        "ends": len(ends), "thaws": len(thawed),
        "thaws_per_held_piece_second": share(len(thawed), held / 32),
        "end_causes_share_of_ends": {k: share(sum(1 for e in ends if e[1] & bit), len(ends))
                                     for k, bit in CAUSES.items()},
        "thaw_causes_share_of_thaws": {k: share(sum(1 for e in thawed if e[1] & bit), len(thawed))
                                       for k, bit in CAUSES.items() if not bit & CENSORED},
        "push_thaws_by_change_over_m_vr": dict(zip(PUSH_BINS, [share(v, pushes) for v in thaw_push])),
        "candidates_mean": statistics.fmean(r["sims"][name]["c"] for r in rows),
    }


def events(masks):
    n = len(masks)
    out = {"n": n}
    out.update({k: share(sum(1 for m in masks if m & bit), n) for k, bit in FLAGS.items()})
    out["b1_bin_over_m_vr"] = dict(zip(PUSH_BINS, [share(sum(1 for m in masks if m >> B1_BIN_SHIFT == k), n)
                                                    for k in range(7)]))
    out["cold_new_loaded_t_or_t1"] = share(sum(1 for m in masks if m & (3 << 16)), n)
    out["cold_lost_loaded_t_or_t1"] = share(sum(1 for m in masks if m & (3 << 18)), n)
    out["single_and_ground"] = share(sum(1 for m in masks if m & 48 == 48), n)
    out["changed_t_or_t1"] = share(sum(1 for m in masks if m & 3), n)
    out["fixed_changed_t_or_t1"] = share(sum(1 for m in masks if m & (16384 | 32768)), n)
    out["cold_loaded_t_or_t1"] = share(sum(1 for m in masks if m & (4096 | 8192)), n)
    single_ground = [m for m in masks if m & 48 == 48]
    out["single_on_ground"] = {
        "n": len(single_ground),
        "changed_t_or_t1": share(sum(1 for m in single_ground if m & 3), len(single_ground)),
        "fixed_changed_t_or_t1": share(sum(1 for m in single_ground if m & (16384 | 32768)), len(single_ground)),
        "cold_loaded": share(sum(1 for m in single_ground if m & 4096), len(single_ground)),
    }
    return out


def summed(rows, *path):
    def get(r):
        for key in path:
            r = r[key]
        return r
    first = get(rows[0])
    if isinstance(first, list):
        if first and isinstance(first[0], list):
            return [[sum(get(r)[i][j] for r in rows) for j in range(len(first[i]))] for i in range(len(first))]
        return [sum(get(r)[i] for r in rows) for i in range(len(first))]
    return sum(get(r) for r in rows)


def norm(values):
    total = sum(values)
    return [v / total if total else None for v in values]


def analyse(log):
    rows = [r for r in lines(log) if r["awake"] > 0]
    if not rows:
        raise SystemExit("no tick with an awake piece")
    first, last = rows[0]["t"], rows[-1]["t"]
    mid = (first + last) / 2
    awake = sum(r["awake"] for r in rows)
    rested = sum(r["rested"] for r in rows)
    sets = summed(rows, "sets")
    meets = summed(rows, "meets")
    push_rest = summed(rows, "push_rest")
    unit = {"bins": summed(rows, "unit", "bins"), "sums": summed(rows, "unit", "sums"),
            "pairs": summed(rows, "unit", "pairs"), "dark": summed(rows, "unit", "dark")}
    ratio_bins = ["<0.5", "0.5-0.9", "0.9-1.1", "1.1-1.5", "1.5-1.9", "1.9-2.1", "2.1-2.5", ">=2.5"]
    census = {k: summed(rows, "census", k) for k in rows[0]["census"]}
    base = summed(rows, "base")
    resets = [m for r in rows for m in r["resets"]]
    pushes = [m for r in rows for m in r["push_events"]]
    halves = {}
    for label, part in (("first_half", [r for r in rows if r["t"] < mid]),
                        ("second_half", [r for r in rows if r["t"] >= mid])):
        part_awake = sum(r["awake"] for r in part)
        halves[label] = {"ticks": len(part), "awake_mean": part_awake / len(part),
                         "rested": share(sum(r["rested"] for r in part), part_awake),
                         "sets": dict(zip(SET_NAMES, [share(v, part_awake) for v in summed(part, "sets")]))}
    return {
        "window": {"ticks": len(rows), "first_t": first, "last_t": last, "seconds": len(rows) / 32,
                   "awake_mean": awake / len(rows), "awake_peak": max(r["awake"] for r in rows)},
        "rested_share": rested / awake,
        "rest_now_share": summed(rows, "rest_now") / awake,
        "movers_mean_moving_timerzero_timerstep": [v / len(rows) for v in summed(rows, "movers")],
        "tank_timer_ticks_zero_step_more": summed(rows, "tank_timers"),
        "sets_share_of_awake": dict(zip(SET_NAMES, [v / awake for v in sets])),
        "halves": halves,
        "t4_meets_among_rested": dict(zip(SET_NAMES[1:], [v / rested for v in meets])),
        "push_change_among_rested_neighbours": {name: dict(zip(PUSH_BINS, norm(push_rest[k])))
                                                for k, name in enumerate(SET_NAMES[1:])},
        "rested_neighbours_piece_ticks": sum(push_rest[0]),
        "unit": {
            "points_by_total_impulse_over_normal_momentum": dict(zip(ratio_bins, norm(unit["bins"]))),
            "points": sum(unit["bins"]), "points_without_normal_momentum": unit["dark"],
            "sum_ratio_all": share(unit["sums"][0], unit["sums"][1]),
            "sum_ratio_rested": share(unit["sums"][2], unit["sums"][3]),
            "pair_sum_tni_over_normal_momentum": share(unit["pairs"][0], unit["pairs"][1]),
            "pair_sum_tni_over_momentum": share(unit["pairs"][0], unit["pairs"][2]),
        },
        "census": {
            "warm_points": census["warm"], "warm_without_old_basis": census["warm_no_basis"],
            "angle_deg": dict(zip(["<1", "1-10", "10-45", "45-90", "90-135", ">=135"], norm(census["angle"]))),
            "angle_points": sum(census["angle"]),
            "wrong_over_point_substep_normal": dict(zip(["<0.01", "0.01-0.1", "0.1-0.3", "0.3-1", ">=1"],
                                                        norm(census["err_point"]))),
            "wrong_over_piece_substep_weight": dict(zip(["<0.01", "0.01-0.1", "0.1-0.3", "0.3-1", ">=1"],
                                                        norm(census["err_weight"]))),
            "cold_on_persisting_pairs": census["cold_persist"], "cold_on_new_pairs": census["cold_new"],
            "cold_share_of_points": share(census["cold_persist"], census["cold_persist"] + census["warm"]),
            "cold_end_share_of_manifold": dict(zip(["<0.01", "0.01-0.1", "0.1-0.25", "0.25-0.5", ">=0.5"],
                                                   norm(census["cold_share"]))),
            "cold_end_over_piece_substep_weight": dict(zip(["<0.01", "0.01-0.1", "0.1-0.3", "0.3-1", ">=1"],
                                                           norm(census["cold_weight"]))),
            "cold_origin_share": dict(zip(ORIGINS, norm(census["cold_origin"]))),
            "cold_origin_loaded_share_of_origin": dict(zip(ORIGINS, [share(a, b) for a, b in
                                                                     zip(census["cold_origin_loaded"],
                                                                         census["cold_origin"])])),
            "cold_loaded_by_origin": dict(zip(ORIGINS, norm(census["cold_origin_loaded"]))),
        },
        "base_rates_over_rested_piece_ticks": dict(zip(BASE[1:], [share(v, base[0]) for v in base[1:len(BASE)]])),
        "base_rates_single_on_ground": dict(zip(SINGLE_GROUND_BASE, [base[len(BASE)] / base[0]] + [
            share(v, base[len(BASE)]) for v in base[len(BASE) + 1:]])),
        "base_b1_over_m_vr": dict(zip(PUSH_BINS, norm(summed(rows, "base_b1")))),
        "timer_resets_of_rested_pieces": events(resets),
        "resets_per_tick": len(resets) / len(rows),
        "push_events_rested": events(pushes),
        "push_events_among_rested_neighbours": events([m for m in pushes if m & 1024]),
        "arms": {name: arm_table(rows, name, first, mid) for name in ARMS},
        "sanity": {"mismatch": summed(rows, "mismatch"), "transfers_bad_ticks": sum(1 for r in rows if not r["transfers_ok"]),
                   "unknown_body": summed(rows, "unknown_body"), "game_pushes": summed(rows, "pushed")},
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("log")
    parser.add_argument("--out")
    args = parser.parse_args()
    text = json.dumps(analyse(args.log), indent=1)
    if args.out:
        Path(args.out).write_text(text + "\n")
    print(text)


if __name__ == "__main__":
    main()
