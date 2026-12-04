"""E3 held or working: one local E3 drive's world-state readings on a horizon of H simulated
seconds after the drive's first command. Game state only (hulls, belts, loose brick pieces,
standing construction, ground); no tick time is read.

    e3held.py H RUN_DIR [RUN_DIR...]   # each RUN_DIR holds trace.jsonl[.gz] and server.log[.gz]

Writes RUN_DIR/readings.json and prints a summary.

From the hold instrument's trace (`HOLDTRACE`, one row per tank per fixed tick), per tank (hall:
the first spawn pose; house: the second):
- held: the hull's ground speed under 0.2 m/s while the drive commands motion, in a stretch of
  3 s or more (the K0 reader's hold); `slow_s` counts every such tick, reversals included;
- belly: the hull proxies' net vertical force from loose pieces over half the weight (DIAG's);
- legs: drive-command reversals; driven: the hull's path length in the ground plane; deepest:
  the most distance from the drive's origin;
- away: the hull more than AWAY_M from the drive's origin, past its 22 m shuttle and the braking
  overrun (at most 23.9 m in any drive here): the tank has left the ground it works;
- working: neither held nor away. Each tick is in exactly one of held, away and working.
From the recorder's rows (`server_stats`, the hosted readers' island census): each tank's own
island's awake pieces (`contacts.awake_by_tank`, this lane's split of `awake_pieces_with_tank`),
all awake pieces, and per building the chunks fallen and its loose pieces awake, asleep and frozen.
A recorder tick k is placed at (k - 1) * dt - LEAD_S after the first command: the server script
starts on the recorder's first row and commands motion after its run lead (`harness::RUN_LEAD_S`,
4 s). Each run checks it: the first tick a tank's island holds an awake piece against the first
trace row where a piece touches that tank. A tick counts as the tank's held time when it lies
inside a hold.
"""
from __future__ import annotations

import gzip
import json
import math
import os
import statistics
import sys

SPAWNS = [(-388.987, 159.726), (137.568, -301.732)]
NAMES = ["hall", "house"]
BIN_S = 100.0
HOLD_S = 3.0
SLOW = 0.2
LEAD_S = 4.0
AWAY_M = 30.0


def opened(folder, name):
    plain = os.path.join(folder, name)
    return open(plain) if os.path.exists(plain) else gzip.open(plain + ".gz", "rt")


def trace_rows(folder):
    """Per tank entity: (t, x, z, speed, throttle command, belly share, pieces touching), streamed."""
    out = {}
    mass = {}
    with opened(folder, "trace.jsonl") as f:
        for line in f:
            try:
                r = json.loads(line)
            except ValueError:
                continue  # the last line, cut when the run ended
            weight = r["m"] * 9.81
            belly = sum(h[6] for h in r["hull"] if h[0] == "proxy" and h[1] == "piece") / weight
            out.setdefault(r["e"], []).append(
                (r["t"], r["pos"][0], r["pos"][2], math.hypot(r["wv"][0], r["wv"][2]), r["cmd"][0], belly,
                 r["chain"][0]["n"] if r["chain"] else 0))
            mass[r["e"]] = r["m"]
    return out


def stats_rows(folder):
    with opened(folder, "server.log") as f:
        for line in f:
            at = line.find("server_stats {")
            if at < 0:
                continue
            try:
                row = json.loads(line[at + len("server_stats "):])
            except ValueError:
                continue
            if "loadtest" in row:
                yield row


def holds_of(rows):
    out, start = [], None
    for r in rows:
        if r[3] < SLOW and abs(r[4]) > 0.5:
            start = start if start is not None else r[0]
        else:
            if start is not None:
                out.append((start, r[0]))
            start = None
    if start is not None:
        out.append((start, rows[-1][0]))
    return out


def stretches(rows, pred):
    out, start = [], None
    for r in rows:
        if pred(r):
            start = start if start is not None else r[0]
        else:
            if start is not None:
                out.append((start, r[0]))
            start = None
    if start is not None:
        out.append((start, rows[-1][0]))
    return out


def tank_reading(rows, t0, H):
    rows = [r for r in rows if t0 <= r[0] <= t0 + H]
    origin = rows[0][1:3]
    away = [(a - t0, b - t0) for a, b in stretches(rows, lambda r: math.dist(r[1:3], origin) > AWAY_M)]
    holds = holds_of(rows)
    long = [(a - t0, b - t0) for a, b in holds if b - a >= HOLD_S]
    slow = sum(b[0] - a[0] for a, b in zip(rows, rows[1:]) if b[3] < SLOW and abs(b[4]) > 0.5)
    belly = sum(b[0] - a[0] for a, b in zip(rows, rows[1:]) if b[5] > 0.5)
    signs = [(r[4] > 0) - (r[4] < 0) for r in rows]
    signs = [s for s in signs if s]
    legs = sum(1 for a, b in zip(signs, signs[1:]) if a != b)
    driven = sum(math.hypot(b[1] - a[1], b[2] - a[2]) for a, b in zip(rows, rows[1:]))
    deepest = max(math.dist(r[1:3], origin) for r in rows)
    held_by_bin = {}
    for a, b in long:
        for k in range(int(a // BIN_S), int(b // BIN_S) + 1):
            lo, hi = max(a, k * BIN_S), min(b, (k + 1) * BIN_S)
            if hi > lo:
                held_by_bin[k] = held_by_bin.get(k, 0.0) + hi - lo
    return {
        "covered_s": rows[-1][0] - t0, "held_s": sum(b - a for a, b in long), "holds": len(long),
        "longest_s": max((b - a for a, b in long), default=0.0),
        "hold_list": [(round(a, 1), round(b - a, 1)) for a, b in long], "slow_s": slow,
        "belly_s": belly, "legs": legs, "driven_m": driven, "deepest_m": deepest,
        "held_by_bin": {str(k): v for k, v in sorted(held_by_bin.items())}, "_long": long, "_away": away,
        "first_away_s": away[0][0] if away else None,
    }


def mean(xs):
    return statistics.fmean(xs) if xs else float("nan")


def read(folder, H):
    T = trace_rows(folder)
    pick = [min(T, key=lambda e: math.dist(T[e][0][1:3], s)) for s in SPAWNS]
    t0 = next(r[0] for r in T[pick[0]] if r[4] != 0)
    tanks = {name: tank_reading(T[e], t0, H) for name, e in zip(NAMES, pick)}
    ticks, lines = [], []
    for row in stats_rows(folder):
        lt = row["loadtest"]
        for k in lt["ticks"]:
            ticks.append(k)
        if lt["ticks"]:
            lines.append((lt["ticks"][-1]["tick"], lt["targets"], row["debris"]))
    ticks.sort(key=lambda k: k["tick"])
    dt = ticks[0]["dt_s"]
    rec = lambda k: (k["tick"] - 1) * dt
    rel = lambda k: rec(k) - LEAD_S
    ticks = [k for k in ticks if 0 <= rel(k) <= H]
    by_tank = lambda k, e: dict(k["contacts"]["awake_by_tank"])[e]
    out = {"run": os.path.basename(os.path.normpath(folder)), "horizon_s": H, "dt_s": dt,
           "ticks": len(ticks), "sim_covered_s": rel(ticks[-1]),
           "wall_at_horizon_s": ticks[-1]["elapsed_s"] - ticks[0]["elapsed_s"]}
    lags = [k["elapsed_s"] - rec(k) for k in ticks]
    out["lag_end_s"] = lags[-1]
    out["lag_jump_max_s"] = max(b - a for a, b in zip(lags, lags[1:]))
    for name, e in zip(NAMES, pick):
        tr = tanks[name]
        long = tr.pop("_long")
        away = tr.pop("_away")
        touch = next(r[0] for r in T[e] if r[6] > 0) - t0
        awake = next(rel(k) for k in ticks if by_tank(k, e) > 0)
        tr["align_s"] = awake - touch
        inside = lambda k, spans: any(a <= rel(k) < b for a, b in spans)
        state = lambda k: "held" if inside(k, long) else "away" if inside(k, away) else "working"
        isl = [(by_tank(k, e), state(k)) for k in ticks]
        tr["island_mean"] = mean([n for n, _ in isl])
        for name_ in ("held", "away", "working"):
            tr[f"island_{name_}"] = mean([n for n, st in isl if st == name_])
            tr[f"{name_}_ticks_s"] = sum(1 for _, st in isl if st == name_) * dt
        tr["island_by_bin"] = {}
        tr["island_state_by_bin"] = {}
        for b in range(int(H // BIN_S)):
            inbin = [(n, st) for (n, st), k in zip(isl, ticks) if b * BIN_S <= rel(k) < (b + 1) * BIN_S]
            tr["island_by_bin"][str(b)] = mean([n for n, _ in inbin])
            # Held against working inside one bin, so the two compare at the same stage of the drive.
            tr["island_state_by_bin"][str(b)] = {st: (sum(1 for _, x in inbin if x == st) * dt,
                                                      mean([n for n, x in inbin if x == st]))
                                                 for st in ("held", "working", "away")}
        out[name] = tr
    loaded = [k for k in ticks if k["awake"] > 0]
    out["awake_mean"] = mean([k["awake"] for k in ticks])
    out["awake_by_bin"] = {str(b): mean([k["awake"] for k in ticks if b * BIN_S <= rel(k) < (b + 1) * BIN_S])
                           for b in range(int(H // BIN_S))}
    # The hosted readers' measure: awake pieces in islands holding a tank, mean over the ticks with
    # any awake piece (both tanks together), over the horizon and over 0-560 s (the paired window).
    out["tank_islands_while_awake"] = mean([k["contacts"]["islands"]["awake_pieces_with_tank"] for k in loaded])
    out["tank_islands_while_awake_560"] = mean([k["contacts"]["islands"]["awake_pieces_with_tank"]
                                                for k in loaded if rec(k) <= 560])
    # The Mac's earlier W1 window (`friction-warm-start-report.md`): recorder ticks up to 14,300.
    w1 = [k for k in loaded if k["tick"] <= 14300]
    out["tank_islands_while_awake_w1"] = mean([k["contacts"]["islands"]["awake_pieces_with_tank"] for k in w1])
    out["awake_while_awake_w1"] = mean([k["awake"] for k in w1])
    out["awake_while_awake"] = mean([k["awake"] for k in loaded])
    # What the hosted measure leaves out: awake pieces in islands holding no tank.
    outside = lambda k: k["awake"] - k["contacts"]["islands"]["awake_pieces_with_tank"]
    out["awake_outside_tank_islands"] = mean([outside(k) for k in ticks])
    out["awake_outside_by_bin"] = {str(b): mean([outside(k) for k in ticks if b * BIN_S <= rel(k) < (b + 1) * BIN_S])
                                   for b in range(int(H // BIN_S))}
    # The split's check: the two tanks' own islands sum to the hosted measure on every tick.
    out["split_mismatch_ticks"] = sum(1 for k in ticks if sum(n for _, n in k["contacts"]["awake_by_tank"])
                                      != k["contacts"]["islands"]["awake_pieces_with_tank"])
    out["peak_awake"] = max(k["awake"] for k in ticks)
    at = lambda ln: (ln[0] - 1) * dt - LEAD_S
    last = max((ln for ln in lines if at(ln) <= H), key=lambda ln: ln[0])
    out["end_line_s"] = at(last)
    out["buildings"] = {t["id"]: {key: t[key] for key in ("falls", "awake", "sleeping", "frozen", "chunks", "dust")}
                        for t in last[1]}
    out["debris_end"] = last[2]
    out["falls_by_bin"] = {}
    for b in range(1, int(H // BIN_S) + 1):
        ln = max((ln for ln in lines if at(ln) <= b * BIN_S), key=lambda ln: ln[0])
        out["falls_by_bin"][str(b * 100)] = {t["id"]: t["falls"] for t in ln[1]}
    return out


def show(o):
    print(f"== {o['run']}: sim covered {o['sim_covered_s']:.1f} s of {o['horizon_s']} (wall {o['wall_at_horizon_s']:.1f} s;"
          f" lag at the horizon {o['lag_end_s']:.1f} s, largest jump {o['lag_jump_max_s']:.2f} s)")
    for name in NAMES:
        t = o[name]
        print(f"  {name}: held {t['held_s']:.1f} s in {t['holds']} holds (longest {t['longest_s']:.1f} s), slow {t['slow_s']:.1f} s,"
              f" belly {t['belly_s']:.1f} s, legs {t['legs']}, driven {t['driven_m']:.0f} m, deepest {t['deepest_m']:.2f} m")
        print(f"     state s: held {t['held_ticks_s']:.1f}, away {t['away_ticks_s']:.1f} (first {t['first_away_s']}), working {t['working_ticks_s']:.1f}")
        print(f"     island awake: mean {t['island_mean']:.1f}, held {t['island_held']:.1f}, away {t['island_away']:.1f}, working {t['island_working']:.1f};"
              f" by 100 s {[round(v) for v in t['island_by_bin'].values()]}; held s by bin {t['held_by_bin']};"
              f" alignment {t['align_s']:+.3f} s")
        print(f"     holds (start, length) {t['hold_list']}")
    print(f"  awake: mean {o['awake_mean']:.1f}, by 100 s {[round(v) for v in o['awake_by_bin'].values()]}, peak {o['peak_awake']};"
          f" tank islands while any awake {o['tank_islands_while_awake']:.1f} (recorder 0-560 s {o['tank_islands_while_awake_560']:.1f};"
          f" W1 window {o['tank_islands_while_awake_w1']:.1f}, all awake there {o['awake_while_awake_w1']:.1f})")
    print(f"  at {o['end_line_s']:.1f} s: {o['buildings']}; debris {o['debris_end']}")
    print(f"  falls by 100 s: {o['falls_by_bin']}")


if __name__ == "__main__":
    H = float(sys.argv[1])
    for folder in sys.argv[2:]:
        o = read(folder, H)
        with open(os.path.join(folder, "readings.json"), "w") as f:
            json.dump(o, f, indent=1)
        show(o)
