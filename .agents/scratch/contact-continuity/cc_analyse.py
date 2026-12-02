#!/usr/bin/env python3
"""TEMPORARY, never merges (the game's building-destruction model, game state only).

Reads one contact-continuity drive's server log (`rest_count {json}` lines from
`src/net/rest_count.rs` on this lane, and the recorder's `server_stats` rows) and prints the
experiment's readings as JSON:

    cc_analyse.py SERVER_LOG [--max-t T] [--felling-t T] [--out FILE]

`--max-t` cuts the log at recorder tick T (W1 runs end where the wall clock does, so arms compare
over the ticks all of them reached). `--felling-t` is the recorder tick of a scripted felling (W3:
the event at 10 s, tick 320 at 32 Hz). The window is the ticks with at least one awake piece.
"""

import argparse
import json
import statistics
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(HERE.parent / "rest-per-piece-recount"))
sys.path.insert(0, str(ROOT / "scripts" / "aws"))
sys.path.insert(0, str(ROOT / "scripts" / "perf"))
import analyse as recount  # noqa: E402
from collapse import read_tick_samples  # noqa: E402
from drive_price import stats_rows  # noqa: E402

HZ = 32
KINDS = ["terrain", "tank", "piece", "trimesh", "compound", "other"]
SOURCES = ["reduced_last", "pruned_last", "supplement", "fresh_under_four", "fresh_full"]
AVIAN_STAGES = ["broad_phase_us", "narrow_phase_us", "prepare_constraints_us", "warm_start_us",
                "solve_constraints_us", "relax_velocities_us", "integrate_velocities_us",
                "integrate_positions_us", "store_impulses_us"]


def share(a, b):
    return a / b if b else None


def mean(values):
    values = [v for v in values if v is not None]
    return statistics.fmean(values) if values else None


def arm_name(text):
    for line in text.split("\n"):
        at = line.find("continuity_arm ")
        if at >= 0:
            return line[at + len("continuity_arm "):].strip()
    return "none"


def lines(text, max_t):
    out = []
    for line in text.split("\n"):
        at = line.find("rest_count {")
        if at >= 0:
            row = json.loads(line[at + len("rest_count "):])
            if max_t is None or row["t"] <= max_t:
                out.append(row)
    return out


def recorder(text, max_t):
    batches = [row["loadtest"] for _, row in stats_rows(text)
               if "loadtest" in row and row["loadtest"]["elapsed_s"] is not None]
    ticks, _ = read_tick_samples(batches, None)
    return [t for t in ticks if max_t is None or t["tick"] <= max_t]


def cost(ticks, window, cost_range, awake_by_t):
    """Mean wall times, µs, over all recorder ticks, the window's ticks and the ticks in
    `cost_range` (inclusive), with the awake pieces a tick and µs per awake piece-tick there."""
    def means(rows):
        if not rows:
            return None
        out = {"ticks": len(rows), "tick_us": mean(r["tick_us"] for r in rows),
               "physics_us": mean(r["physics_us"] for r in rows),
               "physics_step_us": mean(r["phases_us"].get("physics_step_us") for r in rows)}
        for stage in AVIAN_STAGES:
            out[stage] = mean(r["avian"][stage] for r in rows)
        awake = sum(awake_by_t.get(r["tick"], 0) for r in rows)
        out["awake_per_tick"] = awake / len(rows)
        out["tick_us_per_awake_piece"] = share(sum(r["tick_us"] for r in rows), awake)
        out["physics_step_us_per_awake_piece"] = share(
            sum(r["phases_us"].get("physics_step_us", 0) for r in rows), awake)
        return out
    out = {"all": means(ticks), "window": means([t for t in ticks if t["tick"] in window])}
    if cost_range:
        lo, hi = cost_range
        out["range"] = means([t for t in ticks if lo <= t["tick"] <= hi])
    return out


def sleep_series(rows, felling_t):
    """Every 5 s from the first awake tick: pieces awake / asleep / frozen, islands asleep."""
    out = []
    first = rows[0]["t"]
    for r in rows:
        if (r["t"] - first) % (5 * HZ) == 0:
            out.append({"t": r["t"], "s_after_felling": (r["t"] - felling_t) / HZ if felling_t else None,
                        "pieces_awake_asleep_frozen": r["sleep"]["pieces"],
                        "islands": r["sleep"]["islands"], "islands_asleep": r["sleep"]["islands_asleep"],
                        "islands_with_awake_piece": r["sleep"]["islands_with_awake_piece"]})
    return out


def creep(rows, felling_t):
    seconds = [r for r in rows if r.get("creep")]
    def window(lo, hi):
        part = [r["creep"] for r in seconds
                if felling_t is None or lo <= (r["t"] - felling_t) / HZ < hi]
        return {"seconds": len(part),
                "awake_median_mean": mean(c["awake"]["median"] for c in part),
                "awake_mean_mean": mean(c["awake"]["mean"] for c in part),
                "rested_median_mean": mean(c["rested"]["median"] for c in part),
                "rested_mean_mean": mean(c["rested"]["mean"] for c in part)}
    out = {"all": window(-1e9, 1e9)}
    if felling_t is not None:
        for lo, hi in ((0, 5), (5, 15), (15, 30), (30, 60), (60, 1e9)):
            out[f"{lo}-{hi}s"] = window(lo, hi)
        out["series_awake_median"] = [[round((r["t"] - felling_t) / HZ), r["creep"]["awake"]["median"],
                                       r["creep"]["awake"]["n"]] for r in seconds]
    return out


def manifolds(rows):
    census = [[sum(r["manifolds"]["census"][k][j] for r in rows) for j in range(6)] for k in range(6)]
    bins = [[sum(r["manifolds"]["bins"][k][j] for r in rows) for j in range(4)] for k in range(6)]
    n = len(rows)
    out = {}
    for k, kind in enumerate(KINDS):
        c = census[k]
        out[kind] = {"pairs_per_tick": c[0] / n, "over_four_per_tick": c[1] / n,
                     "over_four_share_of_pairs": share(c[1], c[0]),
                     "points_on_over_four_share": share(c[2], c[5]),
                     "manifolds_per_over_four_pair": share(c[3], c[1]),
                     "matcher_comparisons_per_tick": c[4] / n,
                     "over_four_by_manifolds_5-8_9-16_17-32_more": bins[k]}
    return out


def new_ids(rows):
    names = rows[0]["new_ids"]["sources"]
    sources = [[sum(r["new_ids"]["by_source"][s][j] for r in rows) for j in range(2)]
               for s in range(len(names))]
    kinds = [[sum(r["new_ids"]["by_kind"][k][j] for r in rows) for j in range(2)] for k in range(6)]
    all_n = sum(s[0] for s in sources)
    loaded_n = sum(s[1] for s in sources)
    return {"points": all_n, "loaded": loaded_n,
            "by_source_all": {name: share(sources[i][0], all_n) for i, name in enumerate(names)},
            "by_source_loaded": {name: share(sources[i][1], loaded_n) for i, name in enumerate(names)},
            "by_kind_all": {name: share(kinds[i][0], all_n) for i, name in enumerate(KINDS)},
            "by_kind_loaded": {name: share(kinds[i][1], loaded_n) for i, name in enumerate(KINDS)}}


def analyse(log, max_t, felling_t, cost_range=None):
    text = Path(log).read_text(errors="replace")
    every = lines(text, max_t)
    rows = [r for r in every if r["awake"] > 0]
    window = {r["t"] for r in rows}
    tables = recount_tables(rows)
    awake = sum(r["awake"] for r in rows)
    union = sum(r["tanks"]["union"] for r in rows)
    per_tank = [t for r in rows for t in r["tanks"]["per_tank"]]
    resets = sum(len(r["resets"]) for r in rows)
    pushes = sum(len(r["push_events"]) for r in rows)
    rested = sum(r["rested"] for r in rows)
    census = tables["census"]
    gaps = [b["t"] - a["t"] for a, b in zip(every, every[1:]) if b["t"] - a["t"] > 1]
    first_zero = None
    for a, b in zip(rows, rows[1:]):
        if b["t"] - a["t"] > 1:
            first_zero = a["t"] + 1
            break
    out = {
        "arm": arm_name(text),
        "window": {"ticks": len(rows), "first_t": rows[0]["t"], "last_t": rows[-1]["t"],
                   "awake_mean": awake / len(rows), "awake_peak": max(r["awake"] for r in rows),
                   "rested_share": share(rested, awake), "gaps_of_no_awake": len(gaps)},
        "events": {"resets_per_tick": resets / len(rows), "push_changes_per_tick": pushes / len(rows),
                   "resets_per_rested_piece_tick": share(resets, rested),
                   "push_changes_per_rested_piece_tick": share(pushes, rested)},
        "census": {
            "cold_share_of_points": census["cold_share_of_points"],
            "cold_loaded_share_of_cold": share(
                sum(v for v in census["cold_loaded_by_origin_n"]), census["cold_on_persisting_pairs"]),
            "cold_loaded_per_rested_piece_tick": share(sum(census["cold_loaded_by_origin_n"]), rested),
            "cold_origin_share": census["cold_origin_share"],
            "cold_loaded_by_origin": census["cold_loaded_by_origin"],
            "angle_deg": census["angle_deg"],
            "wrong_over_piece_substep_weight": census["wrong_over_piece_substep_weight"],
            "warm_without_old_basis_share": share(census["warm_without_old_basis"], census["warm_points"]),
            "base_rates": tables["base_rates_over_rested_piece_ticks"],
            "base_b1_over_m_vr": tables["base_b1_over_m_vr"],
        },
        "push_events": {k: tables["push_events_rested"][k] for k in
                        ("n", "b1_full", "b1_tenth", "cold_loaded_t_or_t1", "cold_new_loaded_t_or_t1",
                         "cold_lost_loaded_t_or_t1", "changed_t_or_t1")},
        "resets": {k: tables["timer_resets_of_rested_pieces"][k] for k in
                   ("n", "b1_full", "b1_tenth", "cold_loaded_t_or_t1", "cold_new_loaded_t_or_t1",
                    "cold_lost_loaded_t_or_t1", "changed_t_or_t1")},
        "arm_m": {k: tables["arms"]["m"][k] for k in ("held_share", "held_share_halves",
                                                    "thaws_per_held_piece_second")},
        "arm_m_tank_held_share": tables["arms"]["m_tank"]["held_share"],
        "arm_p_held_share": tables["arms"]["p"]["held_share"],
        "tank_islands": {"awake_pieces_per_tick": union / len(rows),
                         "share_of_awake": share(union, awake),
                         "per_tank_mean": mean(per_tank),
                         "piece_ticks": union},
        "sleep": {"first_zero_awake_t": first_zero,
                  "s_felling_to_first_zero": (first_zero - felling_t) / HZ if first_zero and felling_t else None,
                  "s_felling_to_last_awake": (rows[-1]["t"] + 1 - felling_t) / HZ if felling_t else None,
                  "series": sleep_series(rows, felling_t)},
        "creep_mm_s": creep(rows, felling_t),
        "manifolds": manifolds(rows),
        "new_ids": new_ids(rows),
        "sanity": tables["sanity"],
    }
    try:
        out["cost_us"] = cost(recorder(text, max_t), window, cost_range, {r["t"]: r["awake"] for r in rows})
    except (RuntimeError, ValueError, KeyError) as error:
        out["cost_us"] = {"error": str(error)}
    return out


def recount_tables(rows):
    """The recount's `analyse` over rows already read, with cold-loaded counts by origin."""
    real_lines = recount.lines
    recount.lines = lambda _log: iter(rows)
    try:
        tables = recount.analyse(None)
    finally:
        recount.lines = real_lines
    tables["census"]["cold_loaded_by_origin_n"] = [sum(r["census"]["cold_origin_loaded"][k] for r in rows)
                                                   for k in range(5)]
    return tables


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("log")
    parser.add_argument("--max-t", type=int)
    parser.add_argument("--felling-t", type=int)
    parser.add_argument("--cost-range", type=int, nargs=2)
    parser.add_argument("--out")
    args = parser.parse_args()
    text = json.dumps(analyse(args.log, args.max_t, args.felling_t, args.cost_range), indent=1)
    if args.out:
        Path(args.out).write_text(text + "\n")
    print(text)


if __name__ == "__main__":
    main()
