"""Slice 2 probes: one drive's compact per-tick readings, from its hold trace and server log.
Game state only (hulls, belts, loose brick pieces, standing construction, ground).

    extract.py RUN_DIR [RUN_DIR...]   # each holds trace.jsonl[.gz] and server.log[.gz]

Writes RUN_DIR/ticks.json:
- `tanks`: per tank (hall: nearest the first spawn pose; house: the second), its entity bits,
  weight (N) and per trace row: t, x, z, ground speed, throttle command, then
  - `co`: per side [sampled support on standing construction (load, N), runs' normal force on
    loose pieces (N), of it on frozen pieces, of it through lateral hull-frame normals, the sum
    over stations of the lesser of the two (on the grid, shifted half a station, on two-station
    bins), stations holding both];
  - `rq`: run pairs [graph edges, asleep, queried this step, touching, their manifolds, their
    points, the hook's bearing pairs, its non-bearing pairs];
  - `fy`: world-vertical force on the tank (N): sampled support on standing, on terrain; runs on
    pieces by the normal's dominant hull axis (+y, +x, -x, +z, -z, -y); hull proxies on pieces
    (belly); bump stops on pieces;
  - `touch`: live pieces touching the tank through a solver point, the runs' solver points on
    live pieces, and their normal force (N);
- `world`: per trace step, the world's awake pairs [all, queried, touching];
- `ticks`: per recorder tick: tick, dt, elapsed, awake, avian counts, work counts, the census's
  islands and per-tank awake islands, and the piece-belt pairs;
- `lines`: per stats line, its last tick and the buildings' targets.
"""
from __future__ import annotations

import gzip
import json
import math
import os
import sys

SPAWNS = [(-388.987, 159.726), (137.568, -301.732)]
NAMES = ["hall", "house"]
FACES = ["+y", "+x", "-x", "+z", "-z", "-y"]
AVIAN = ["broad_phase_candidates", "pairs", "touching_pairs", "points", "constraints",
         "stationary_non_touching_pairs", "stationary_non_touching_queries"]
WORK = ["thawed_pieces", "thaw_reach", "thaw_load", "thaw_support", "froze_pieces", "reach_movers",
        "reach_queries", "reach_finds"]


def opened(folder, name):
    plain = os.path.join(folder, name)
    return open(plain) if os.path.exists(plain) else gzip.open(plain + ".gz", "rt")


def fy_of(r):
    hull = r["hull"]
    samp = r["samp"]
    out = [sum(s["fy"] for s in samp if s["on"] == "standing"),
           sum(s["fy"] for s in samp if s["on"] == "terrain")]
    for face in FACES:
        out.append(sum(h[6] for h in hull if h[0].startswith("run") and h[1] == "piece" and h[2] == face))
    out.append(sum(h[6] for h in hull if h[0] == "proxy" and h[1] == "piece"))
    out.append(sum(h[6] for h in hull if h[0].startswith("stop") and h[1] == "piece"))
    return [round(v, 1) for v in out]


def touch_of(r):
    """Live pieces touching the tank through a solver point (any part), the runs' solver points on
    live pieces, and their normal force (N)."""
    runs = [h for h in r["hull"] if h[0].startswith("run") and h[1] == "piece"]
    return [r["chain"][0]["n"] if r["chain"] else 0, sum(h[3] for h in runs), round(sum(h[4] for h in runs), 1)]


def read_trace(folder):
    tanks, world = {}, []
    with opened(folder, "trace.jsonl") as f:
        for line in f:
            try:
                r = json.loads(line)
            except ValueError:
                continue  # the last line, cut when the run ended
            e = r["e"]
            t = tanks.setdefault(e, {"e": e, "weight": r["m"] * 9.81, "rows": []})
            if not t["rows"]:
                t["spawn"] = (r["pos"][0], r["pos"][2])
            t["rows"].append([r["t"], r["pos"][0], r["pos"][2], math.hypot(r["wv"][0], r["wv"][2]), r["cmd"][0],
                              r["co"], r["rq"], fy_of(r), touch_of(r)])
            if not world or world[-1][0] != r["s"]:
                world.append([r["s"], r["t"], *r["wq"]])
    pick = [min(tanks, key=lambda e: math.dist(tanks[e]["spawn"], s)) for s in SPAWNS]
    return {name: tanks[e] for name, e in zip(NAMES, pick)}, world


def read_log(folder):
    ticks, lines = [], []
    with opened(folder, "server.log") as f:
        for line in f:
            at = line.find("server_stats {")
            if at < 0:
                continue
            try:
                row = json.loads(line[at + len("server_stats "):])
            except ValueError:
                continue
            if "loadtest" not in row:
                continue
            lt = row["loadtest"]
            for k in lt["ticks"]:
                c = k["contacts"]
                ticks.append({
                    "tick": k["tick"], "dt": k["dt_s"], "elapsed": k["elapsed_s"], "awake": k["awake"],
                    "avian": [k["avian"][a] for a in AVIAN], "work": [k["work"].get(w, 0) for w in WORK],
                    "islands": c["islands"], "by_tank": c["awake_by_tank"],
                    "piece_belt": [c["kinds"]["piece_belt"][x] for x in ("pairs", "manifolds", "points")],
                })
            if lt["ticks"]:
                lines.append((lt["ticks"][-1]["tick"], lt["targets"]))
    ticks.sort(key=lambda k: k["tick"])
    return ticks, lines


def main():
    for folder in sys.argv[1:]:
        tanks, world = read_trace(folder)
        ticks, lines = read_log(folder)
        out = {"run": os.path.basename(os.path.normpath(folder)), "avian": AVIAN, "work": WORK, "faces": FACES,
               "tanks": tanks, "world": world, "ticks": ticks, "lines": lines}
        with open(os.path.join(folder, "ticks.json"), "w") as f:
            json.dump(out, f)
        print(f"{out['run']}: {len(tanks['hall']['rows'])} hall rows, {len(ticks)} recorder ticks")


if __name__ == "__main__":
    main()
